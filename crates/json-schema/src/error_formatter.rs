//! `ErrorFormatter`: turns a [`ValidationError`] tree into messages.
//!
//! The messages are keyed by data path, or in a flat or nested list, or
//! in the JSON Schema output formats (flag, basic, detailed, verbose).
//! Custom messages come from a schema's `$error` keyword.
//!
//! Upstream: opis/json-schema src/Errors/ErrorFormatter.php

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;

use crate::errors::ValidationError;
use crate::uri::Uri;
use crate::{json_pointer, php};

/// A message formatter: the error and the message to use (`None` for
/// the error's own).
pub type MessageFormatter<'a> = &'a dyn Fn(&ValidationError, Option<&str>) -> Value;
/// A formatter of one error.
pub type ErrorFormatterFn<'a> = &'a dyn Fn(&ValidationError) -> Value;
/// A key formatter.
pub type KeyFormatter<'a> = &'a dyn Fn(&ValidationError) -> String;
/// A nested formatter: the error and its formatted sub errors.
pub type NestedFormatter<'a> = &'a dyn Fn(&ValidationError, &[Value]) -> Value;

/// An output mode of [`ErrorFormatter::format_output`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    /// `flag`.
    Flag,
    /// `basic`.
    Basic,
    /// `detailed`.
    Detailed,
    /// `verbose`.
    Verbose,
}

impl OutputMode {
    /// The mode named `mode` (`None` for an unknown name, which gives
    /// `['valid' => false]`).
    pub fn from_name(mode: &str) -> Option<Self> {
        match mode {
            "flag" => Some(Self::Flag),
            "basic" => Some(Self::Basic),
            "detailed" => Some(Self::Detailed),
            "verbose" => Some(Self::Verbose),
            _ => None,
        }
    }
}

/// Whether several messages may share a key in [`ErrorFormatter::format`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Multiple {
    /// `$multiple = true`: a list of messages per key.
    List,
    /// `$multiple = false`: the first message of each key.
    First,
}

fn string_value(value: &Value) -> String {
    php::text(php::string_of(value).as_bytes())
}

fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// `isset($object->{$name})`.
fn isset(object: &Value, name: &Key) -> Option<Value> {
    match php::property(object, &Key::from_bytes(&name.bytes())) {
        Value::Null => None,
        value => Some(value),
    }
}

fn isset_str(object: &Value, name: &str) -> Option<Value> {
    isset(object, &Key::from(name))
}

/// `ErrorFormatter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ErrorFormatter;

impl ErrorFormatter {
    /// `new ErrorFormatter()`.
    pub const fn new() -> Self {
        Self
    }

    /// `format($error, $multiple, $formatter, $key_formatter)`.
    pub fn format(
        self,
        error: &ValidationError,
        multiple: Multiple,
        formatter: Option<MessageFormatter<'_>>,
        key_formatter: Option<KeyFormatter<'_>>,
    ) -> PhpArray {
        let mut keys: Vec<(String, Vec<Value>)> = Vec::new();
        for (error, message) in Self::get_errors(error) {
            let key = key_formatter.map_or_else(|| self.format_error_key(error), |f| f(error));
            let message = string_value(&message);
            let format_one = || {
                formatter.map_or_else(
                    || Value::from(self.format_error_message(error, Some(&message))),
                    |f| f(error, Some(&message)),
                )
            };
            match keys.iter_mut().find(|(k, _)| *k == key) {
                Some((_, values)) => {
                    if multiple == Multiple::List {
                        values.push(format_one());
                    }
                }
                None => keys.push((key, vec![format_one()])),
            }
        }
        let mut out = PhpArray::new();
        for (key, mut values) in keys {
            let value = match multiple {
                Multiple::List => list(values),
                Multiple::First => values.swap_remove(0),
            };
            out.insert(Key::from_bytes(key.as_bytes()), value);
        }
        out
    }

    /// `formatOutput($error, $mode)`.
    pub fn format_output(
        self,
        error: Option<&ValidationError>,
        mode: Option<OutputMode>,
    ) -> PhpArray {
        let mut out = PhpArray::new();
        let Some(error) = error else {
            out.insert("valid", Value::Bool(true));
            return out;
        };
        match mode {
            Some(OutputMode::Basic) => {
                out.insert("valid", Value::Bool(false));
                let errors =
                    self.format_flat(error, Some(&|e| Value::Array(self.format_output_error(e))));
                out.insert("errors", list(errors));
                out
            }
            Some(mode @ (OutputMode::Detailed | OutputMode::Verbose)) => {
                let verbose = mode == OutputMode::Verbose;
                let formatter = |error: &ValidationError, sub_errors: &[Value]| {
                    let mut info = self.format_output_error(error);
                    info.insert("valid", Value::Bool(false));
                    if verbose {
                        let schema_info = error.schema().info();
                        let id = schema_info
                            .root()
                            .or_else(|| schema_info.id())
                            .map_or_default(|id| id.to_string().trim_end_matches('#').to_owned());
                        let location = info
                            .get(&Key::from("keywordLocation"))
                            .map_or_default(string_value);
                        info.insert(
                            "absoluteKeywordLocation",
                            Value::from(format!("{id}{location}")),
                        );
                    }
                    if !sub_errors.is_empty() {
                        info.insert("errors", list(sub_errors.to_vec()));
                        if !verbose {
                            info.remove(&Key::from("error"));
                        }
                    }
                    Value::Array(info)
                };
                match Self::get_nested_errors(error, &formatter) {
                    Value::Array(array) => array,
                    _ => PhpArray::new(),
                }
            }
            Some(OutputMode::Flag) | None => {
                out.insert("valid", Value::Bool(false));
                out
            }
        }
    }

    /// `formatNested($error, $formatter)`.
    pub fn format_nested(
        self,
        error: &ValidationError,
        formatter: Option<NestedFormatter<'_>>,
    ) -> Value {
        let default = |error: &ValidationError, sub_errors: &[Value]| {
            let mut ret = PhpArray::new();
            ret.insert(
                "message",
                Value::from(self.format_error_message(error, None)),
            );
            ret.insert("keyword", Value::from(error.keyword()));
            ret.insert("path", Value::from(self.format_error_key(error)));
            if !sub_errors.is_empty() {
                ret.insert("errors", list(sub_errors.to_vec()));
            }
            Value::Array(ret)
        };
        Self::get_nested_errors(error, formatter.unwrap_or(&default))
    }

    /// `formatFlat($error, $formatter)`.
    pub fn format_flat(
        self,
        error: &ValidationError,
        formatter: Option<ErrorFormatterFn<'_>>,
    ) -> Vec<Value> {
        let mut flat = Vec::new();
        Self::get_flat_errors(error, &mut flat);
        flat.into_iter()
            .map(|error| {
                formatter.map_or_else(
                    || Value::from(self.format_error_message(error, None)),
                    |f| f(error),
                )
            })
            .collect()
    }

    /// `formatKeyed($error, $formatter, $key_formatter)`.
    pub fn format_keyed(
        self,
        error: &ValidationError,
        formatter: Option<ErrorFormatterFn<'_>>,
        key_formatter: Option<KeyFormatter<'_>>,
    ) -> PhpArray {
        let mut leaves = Vec::new();
        Self::get_leaf_errors(error, &mut leaves);
        let mut keys: Vec<(String, Vec<Value>)> = Vec::new();
        for error in leaves {
            let key = key_formatter.map_or_else(|| self.format_error_key(error), |f| f(error));
            let value = formatter.map_or_else(
                || Value::from(self.format_error_message(error, None)),
                |f| f(error),
            );
            match keys.iter_mut().find(|(k, _)| *k == key) {
                Some((_, values)) => values.push(value),
                None => keys.push((key, vec![value])),
            }
        }
        let mut out = PhpArray::new();
        for (key, values) in keys {
            out.insert(Key::from_bytes(key.as_bytes()), list(values));
        }
        out
    }

    /// `formatErrorMessage($error, $message)`: `{name}` placeholders
    /// replaced by the default arguments, then the error's arguments (an
    /// array argument is joined with `", "`).
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn format_error_message(self, error: &ValidationError, message: Option<&str>) -> String {
        let message = message.unwrap_or_else(|| error.message());
        let mut args = Self::get_default_args(error);
        args.union(error.args());

        if args.is_empty() {
            return message.to_owned();
        }

        // preg_replace_callback('~{([^}]+)}~imu', ...)
        let mut out = String::with_capacity(message.len());
        let mut rest = message;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('}').filter(|&end| end > 0) else {
                out.push_str(&rest[..=start]);
                rest = after;
                continue;
            };
            out.push_str(&rest[..start]);
            let name = &after[..end];
            match args.get(&Key::from_bytes(name.as_bytes())) {
                None => {
                    out.push('{');
                    out.push_str(name);
                    out.push('}');
                }
                Some(Value::Array(values)) => {
                    let parts: Vec<String> = values.values().map(string_value).collect();
                    out.push_str(&parts.join(", "));
                }
                Some(value) => out.push_str(&string_value(value)),
            }
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        out
    }

    /// `formatErrorKey($error)`.
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn format_error_key(self, error: &ValidationError) -> String {
        json_pointer::path_to_string(&error.data().full_path())
    }

    /// `getDefaultArgs($error)`.
    fn get_default_args(error: &ValidationError) -> PhpArray {
        let data = error.data();
        let info = error.schema().info();
        let mut path = info.path().to_vec();
        path.push(Key::from(error.keyword()));
        let uri = |uri: Option<&Uri>| uri.map_or(Value::Null, |u| Value::from(u.to_string()));

        let mut args = PhpArray::new();
        args.insert("data:type", data.type_().map_or(Value::Null, Value::from));
        args.insert("data:value", data.value().clone());
        args.insert(
            "data:path",
            Value::from(json_pointer::path_to_string(&data.full_path())),
        );
        args.insert("schema:id", uri(info.id()));
        args.insert("schema:root", uri(info.root()));
        args.insert("schema:base", uri(info.base()));
        args.insert(
            "schema:draft",
            info.draft().map_or(Value::Null, Value::from),
        );
        args.insert("schema:keyword", Value::from(error.keyword()));
        args.insert(
            "schema:path",
            Value::from(json_pointer::path_to_string(&path)),
        );
        args
    }

    /// `formatOutputError($error)`.
    fn format_output_error(self, error: &ValidationError) -> PhpArray {
        let mut path = error.schema().info().path().to_vec();
        path.push(Key::from(error.keyword()));
        let mut out = PhpArray::new();
        out.insert(
            "keywordLocation",
            Value::from(json_pointer::path_to_fragment(&path)),
        );
        out.insert(
            "instanceLocation",
            Value::from(json_pointer::path_to_fragment(&error.data().full_path())),
        );
        out.insert("error", Value::from(self.format_error_message(error, None)));
        out
    }

    /// `getNestedErrors($error, $formatter)`.
    fn get_nested_errors(error: &ValidationError, formatter: NestedFormatter<'_>) -> Value {
        let sub_errors: Vec<Value> = error
            .sub_errors()
            .iter()
            .map(|sub_error| Self::get_nested_errors(sub_error, formatter))
            .collect();
        formatter(error, &sub_errors)
    }

    /// `getFlatErrors($error)`.
    fn get_flat_errors<'e>(error: &'e ValidationError, out: &mut Vec<&'e ValidationError>) {
        out.push(error);
        for sub_error in error.sub_errors() {
            Self::get_flat_errors(sub_error, out);
        }
    }

    /// `getLeafErrors($error)`.
    fn get_leaf_errors<'e>(error: &'e ValidationError, out: &mut Vec<&'e ValidationError>) {
        if error.sub_errors().is_empty() {
            out.push(error);
        } else {
            for sub_error in error.sub_errors() {
                Self::get_leaf_errors(sub_error, out);
            }
        }
    }

    /// `getErrors($error)`: each error with the message to show for it.
    fn get_errors(error: &ValidationError) -> Vec<(&ValidationError, Value)> {
        let mut out = Vec::new();
        Self::collect_errors(error, &mut out);
        out
    }

    fn collect_errors<'e>(error: &'e ValidationError, out: &mut Vec<(&'e ValidationError, Value)>) {
        let data = error.schema().info().data();

        let mut map: Option<Value> = None;
        let mut p_map: Option<Value> = None;

        if php::is_object(data) {
            match error.keyword() {
                "required" => {
                    let required =
                        isset_str(data, "$error").and_then(|e| isset_str(&e, "required"));
                    if let Some(e) = required.filter(php::is_object) {
                        let mut found = false;
                        if let Some(Value::Array(missing)) = error.args().get(&Key::from("missing"))
                        {
                            for prop in missing.values() {
                                let Some(key) = Key::from_value(prop) else {
                                    continue;
                                };
                                if let Some(message) = isset(&e, &key) {
                                    out.push((error, message));
                                    found = true;
                                }
                            }
                        }
                        if found {
                            return;
                        }
                        if let Some(message) = isset_str(&e, "*") {
                            out.push((error, message));
                            return;
                        }
                    }
                }
                "$filters" => {
                    let message = match error.args().get(&Key::from("args")) {
                        Some(Value::Array(args)) => args
                            .get(&Key::from("$error"))
                            .filter(|v| !matches!(v, Value::Null)),
                        _ => None,
                    };
                    if let Some(message) = message {
                        out.push((error, message.clone()));
                        return;
                    }
                }
                _ => {}
            }

            if let Some(error_map) = isset_str(data, "$error") {
                if matches!(error_map, Value::String(_)) {
                    // We have an global error
                    out.push((error, error_map));
                    return;
                }
                if php::is_object(&error_map) {
                    if let Some(keyword_map) = isset_str(&error_map, error.keyword()) {
                        p_map = isset_str(&error_map, "*");
                        if matches!(keyword_map, Value::String(_)) {
                            out.push((error, keyword_map));
                            return;
                        }
                        map = Some(keyword_map);
                    } else if let Some(message) = isset_str(&error_map, "*") {
                        out.push((error, message));
                        return;
                    } else {
                        map = Some(error_map);
                    }
                } else {
                    map = Some(error_map);
                }
            }
        }

        let map = map.filter(php::is_object);

        let sub_errors = error.sub_errors();

        if sub_errors.is_empty() {
            out.push((error, p_map.unwrap_or_else(|| Value::from(error.message()))));
            return;
        }

        let Some(map) = map else {
            for sub_error in sub_errors {
                Self::collect_errors(sub_error, out);
            }
            return;
        };

        for sub_error in sub_errors {
            let path = sub_error.data().path();
            if let [key] = path {
                if let Some(message) = isset(&map, key) {
                    out.push((sub_error, message));
                } else if let Some(message) = isset_str(&map, "*") {
                    out.push((sub_error, message));
                } else {
                    Self::collect_errors(sub_error, out);
                }
            } else {
                Self::collect_errors(sub_error, out);
            }
        }
    }
}
