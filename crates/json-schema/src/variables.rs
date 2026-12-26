//! `VariablesContainer` (a value whose `{"$ref": pointer}` objects are
//! replaced by data when resolved) and `RefVariablesContainer` (one such
//! reference, with `$each` and `default`).
//!
//! Upstream: opis/json-schema src/Variables/VariablesContainer.php
//! Upstream: opis/json-schema src/Variables/RefVariablesContainer.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;

use crate::json_pointer::JsonPointer;
use crate::php;
use crate::schema::Variables;

/// `RefVariablesContainer`.
#[derive(Debug)]
pub struct RefVariablesContainer {
    pointer: JsonPointer,
    each: Option<Arc<dyn Variables>>,
    default: Option<Value>,
}

impl RefVariablesContainer {
    /// `new RefVariablesContainer($pointer, $each[, $default])`.
    pub fn new(
        pointer: JsonPointer,
        each: Option<Arc<dyn Variables>>,
        default: Option<Value>,
    ) -> Self {
        Self {
            pointer,
            each,
            default,
        }
    }

    /// `pointer()`.
    pub const fn pointer(&self) -> &JsonPointer {
        &self.pointer
    }

    /// `each()`.
    pub fn each(&self) -> Option<&Arc<dyn Variables>> {
        self.each.as_ref()
    }

    /// `hasDefaultValue()`.
    pub const fn has_default_value(&self) -> bool {
        self.default.is_some()
    }

    /// `defaultValue()`.
    pub fn default_value(&self) -> Value {
        self.default.clone().unwrap_or_default()
    }
}

impl Variables for RefVariablesContainer {
    fn resolve(&self, data: &Value, path: &[Key]) -> Value {
        let Some(resolved) = self.pointer.data(data, Some(path)) else {
            return self.default_value();
        };
        let Some(each) = &self.each else {
            return resolved;
        };
        let base = self.pointer.absolute_path(path).unwrap_or_default();
        let item_path = |key: &Key| {
            let mut p = base.clone();
            p.push(key.clone());
            p
        };
        match resolved {
            Value::Array(array) => {
                let mut out = PhpArray::new();
                for (key, _) in array.iter() {
                    out.insert(key.clone(), each.resolve(data, &item_path(key)));
                }
                Value::Array(out)
            }
            // foreach by reference over an object writes its properties
            object @ Value::Object(_) => {
                for (key, _) in php::object_vars(&object).iter() {
                    let value = each.resolve(data, &item_path(key));
                    php::set_property(&object, key, value);
                }
                object
            }
            other => other,
        }
    }
}

/// A parsed variables value.
#[derive(Debug)]
enum Var {
    Scalar(Value),
    Array(Vec<(Key, Self)>),
    Object(Vec<(Key, Self)>),
    Ref(Arc<dyn Variables>),
}

/// The parse of a container: the tree, whether it has references, and
/// the value `resolve()` returns when it has none.
#[derive(Debug)]
struct Parsed {
    vars: Var,
    has_refs: bool,
    plain: Value,
}

/// `VariablesContainer`.
#[derive(Debug)]
pub struct VariablesContainer {
    data: Value,
    ref_key: String,
    each_key: String,
    default_key: String,
    parsed: OnceLock<Parsed>,
}

impl VariablesContainer {
    /// `new VariablesContainer($data, $lazy, $ref_key, $each_key,
    /// $default_key)`. The value is parsed when it is first resolved.
    pub fn new(
        data: Value,
        ref_key: impl Into<String>,
        each_key: impl Into<String>,
        default_key: impl Into<String>,
    ) -> Self {
        Self {
            data,
            ref_key: ref_key.into(),
            each_key: each_key.into(),
            default_key: default_key.into(),
            parsed: OnceLock::new(),
        }
    }

    /// `new VariablesContainer($data)` with the default keys.
    pub fn with_default_keys(data: Value) -> Self {
        Self::new(data, "$ref", "$each", "default")
    }

    fn parsed(&self) -> &Parsed {
        self.parsed.get_or_init(|| {
            let mut has_refs = false;
            let vars = self.parse(&self.data, &mut has_refs);
            let plain = plain(&vars);
            Parsed {
                vars,
                has_refs,
                plain,
            }
        })
    }

    fn parse(&self, data: &Value, has_refs: &mut bool) -> Var {
        match data {
            Value::Array(array) => Var::Array(
                array
                    .iter()
                    .map(|(k, v)| (k.clone(), self.parse(v, has_refs)))
                    .collect(),
            ),
            Value::Object(_) => {
                if let Some(vars) = self.parse_ref(data) {
                    *has_refs = true;
                    return Var::Ref(vars);
                }
                Var::Object(
                    php::object_vars(data)
                        .iter()
                        .map(|(k, v)| (k.clone(), self.parse(v, has_refs)))
                        .collect(),
                )
            }
            other => Var::Scalar(other.clone()),
        }
    }

    fn parse_ref(&self, data: &Value) -> Option<Arc<dyn Variables>> {
        if !php::has_property(data, &self.ref_key) {
            return None;
        }
        let Value::String(reference) = php::get(data, &self.ref_key) else {
            return None;
        };
        let pointer = JsonPointer::parse(&php::text(reference.as_bytes()), true)?;
        let mut each: Option<Arc<dyn Variables>> = None;
        if php::has_property(data, &self.each_key) {
            let value = php::get(data, &self.each_key);
            if php::is_object(&value) {
                each = Some(Arc::new(Self::new(
                    value,
                    self.ref_key.clone(),
                    self.each_key.clone(),
                    self.default_key.clone(),
                )));
            }
        }
        let default =
            php::has_property(data, &self.default_key).then(|| php::get(data, &self.default_key));
        Some(Arc::new(RefVariablesContainer::new(pointer, each, default)))
    }
}

/// The value of a tree without references.
fn plain(vars: &Var) -> Value {
    match vars {
        Var::Scalar(v) => v.clone(),
        Var::Array(items) => Value::Array(items.iter().map(|(k, v)| (k.clone(), plain(v))).fold(
            PhpArray::new(),
            |mut a, (k, v)| {
                a.insert(k, v);
                a
            },
        )),
        Var::Object(items) => {
            let mut a = PhpArray::new();
            for (k, v) in items {
                a.insert(k.clone(), plain(v));
            }
            php::to_object(a)
        }
        Var::Ref(_) => Value::Null,
    }
}

/// `deepClone($vars, $data, $path)`.
fn deep_clone(vars: &Var, data: &Value, path: &[Key]) -> Value {
    match vars {
        Var::Scalar(v) => v.clone(),
        Var::Ref(r) => r.resolve(data, path),
        Var::Array(items) => {
            let mut a = PhpArray::new();
            for (k, v) in items {
                a.insert(k.clone(), deep_clone(v, data, path));
            }
            Value::Array(a)
        }
        Var::Object(items) => {
            let mut a = PhpArray::new();
            for (k, v) in items {
                a.insert(k.clone(), deep_clone(v, data, path));
            }
            php::to_object(a)
        }
    }
}

impl Variables for VariablesContainer {
    fn resolve(&self, data: &Value, path: &[Key]) -> Value {
        let parsed = self.parsed();
        if !parsed.has_refs {
            return parsed.plain.clone();
        }
        deep_clone(&parsed.vars, data, path)
    }
}
