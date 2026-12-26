//! The keywords for any data type: `type`, `const`, `enum`, `format`
//! (with their `$data` forms), `default`, `$filters` and `$slots`.
//!
//! Upstream: opis/json-schema src/Keywords/TypeKeyword.php
//! Upstream: opis/json-schema src/Keywords/ConstKeyword.php
//! Upstream: opis/json-schema src/Keywords/ConstDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/EnumKeyword.php
//! Upstream: opis/json-schema src/Keywords/EnumDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/FormatKeyword.php
//! Upstream: opis/json-schema src/Keywords/FormatDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/DefaultKeyword.php
//! Upstream: opis/json-schema src/Keywords/FiltersKeyword.php
//! Upstream: opis/json-schema src/Keywords/SlotsKeyword.php

#![expect(
    clippy::literal_string_with_formatting_args,
    reason = "upstream's error messages are templates with {name} placeholders"
)]
#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;

use super::{args, error, invalid_data, simple_error};
use crate::errors::{self, CallableError, ValidationError};
use crate::exceptions::{Error, SchemaException, UnresolvedKind};
use crate::json_pointer::JsonPointer;
use crate::resolvers::{FilterHandler, FilterTypes, FormatHandler, FormatResolver, FormatTypes};
use crate::schema::{Keyword, SchemaRef, SchemaValidate, Validation, Variables};
use crate::validation_context::{ValidationContext, to_array};
use crate::{helper, php};

/// What a filter or format callable threw: a custom error becomes a
/// validation error (by `custom`), anything else is thrown on.
fn callable_result(
    result: Result<bool, CallableError>,
    custom: impl FnOnce(&errors::CustomError) -> ValidationError,
) -> Result<Result<bool, ValidationError>, Error> {
    match result {
        Ok(ok) => Ok(Ok(ok)),
        Err(CallableError::Custom(e)) => Ok(Err(custom(&e))),
        Err(CallableError::Thrown(t)) => Err(Error::Thrown(t)),
        Err(CallableError::Error(e)) => Err(*e),
    }
}

/// `$error->getArgs() + $extra`.
fn union(mut first: PhpArray, second: &PhpArray) -> PhpArray {
    first.union(second);
    first
}

/// The `type` keyword value: one type or a list.
#[derive(Debug, Clone)]
pub enum TypeValue {
    /// One type name.
    One(String),
    /// Type names.
    List(Vec<String>),
}

/// `TypeKeyword`.
#[derive(Debug)]
pub struct TypeKeyword {
    type_: TypeValue,
}

impl TypeKeyword {
    /// `new TypeKeyword($type)`.
    pub const fn new(type_: TypeValue) -> Self {
        Self { type_ }
    }
}

impl Keyword for TypeKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let type_ = context.current_data_type();
        let matches = type_.is_some_and(|t| match &self.type_ {
            TypeValue::One(allowed) => helper::json_type_matches(t, allowed),
            TypeValue::List(allowed) => helper::json_type_matches_any(t, allowed),
        });
        if matches {
            return Ok(None);
        }
        let expected = match &self.type_ {
            TypeValue::One(t) => Value::from(t.as_str()),
            TypeValue::List(list) => {
                Value::Array(PhpArray::list(list.iter().map(|t| Value::from(t.as_str()))))
            }
        };
        Ok(Some(error(
            schema,
            context,
            "type",
            "The data ({type}) must match the type: {expected}",
            args([
                ("expected", expected),
                ("type", type_.map_or(Value::Null, Value::from)),
            ]),
            Vec::new(),
        )))
    }
}

fn check_const(
    constant: &Value,
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    if helper::equals(constant, &context.current_data()) {
        return None;
    }
    Some(error(
        schema,
        context,
        "const",
        "The data must match the const value",
        args([("const", constant.clone())]),
        Vec::new(),
    ))
}

/// `ConstKeyword`.
#[derive(Debug)]
pub struct ConstKeyword {
    constant: Value,
}

impl ConstKeyword {
    /// `new ConstKeyword($const)`.
    pub const fn new(constant: Value) -> Self {
        Self { constant }
    }
}

impl Keyword for ConstKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(check_const(&self.constant, context, schema))
    }
}

/// `ConstDataKeyword`.
#[derive(Debug)]
pub struct ConstDataKeyword {
    value: JsonPointer,
}

impl ConstDataKeyword {
    /// `new ConstDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for ConstDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match self
            .value
            .data(context.root_data(), Some(context.current_data_path()))
        {
            Some(constant) => Ok(check_const(&constant, context, schema)),
            None => Ok(Some(invalid_data(schema, context, "const", &self.value))),
        }
    }
}

/// `EnumKeyword::listByType()`.
fn list_by_type<'a>(
    values: impl IntoIterator<Item = &'a Value>,
) -> Vec<(Option<&'static str>, Vec<Value>)> {
    let mut list: Vec<(Option<&'static str>, Vec<Value>)> = Vec::new();
    for value in values {
        let type_ = helper::get_json_type(value, true);
        if let Some(entry) = list.iter_mut().find(|(t, _)| *t == type_) {
            entry.1.push(value.clone());
        } else {
            list.push((type_, vec![value.clone()]));
        }
    }
    list
}

fn check_enum(
    list: &[(Option<&'static str>, Vec<Value>)],
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    let type_ = context.current_data_type();
    let data = context.current_data();
    // isset($this->enum[$type]): a null type is the "" key
    if let Some((_, values)) = list
        .iter()
        .find(|(t, _)| t.unwrap_or("") == type_.unwrap_or(""))
        && values.iter().any(|v| helper::equals(v, &data))
    {
        return None;
    }
    Some(simple_error(
        schema,
        context,
        "enum",
        "The data should match one item from enum",
    ))
}

/// `EnumKeyword`.
#[derive(Debug)]
pub struct EnumKeyword {
    list: Vec<(Option<&'static str>, Vec<Value>)>,
}

impl EnumKeyword {
    /// `new EnumKeyword($enum)`.
    pub fn new(values: &[Value]) -> Self {
        Self {
            list: list_by_type(values),
        }
    }
}

impl Keyword for EnumKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(check_enum(&self.list, context, schema))
    }
}

/// `EnumDataKeyword`.
#[derive(Debug)]
pub struct EnumDataKeyword {
    value: JsonPointer,
}

impl EnumDataKeyword {
    /// `new EnumDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for EnumDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match self
            .value
            .data(context.root_data(), Some(context.current_data_path()))
        {
            Some(Value::Array(values)) if !values.is_empty() => {
                let list = list_by_type(values.values());
                Ok(check_enum(&list, context, schema))
            }
            _ => Ok(Some(invalid_data(schema, context, "enum", &self.value))),
        }
    }
}

fn check_format(
    name: &str,
    types: &[(String, Option<FormatHandler>)],
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Validation {
    let data_type = context.current_data_type();
    let Some(format) = types
        .iter()
        .find(|(t, _)| Some(t.as_str()) == data_type)
        .and_then(|(_, f)| f.clone())
    else {
        return Ok(None);
    };
    let type_value = data_type.map_or(Value::Null, Value::from);
    let result = format.call(&context.current_data());
    let result = callable_result(result, |e| {
        let extra = args([("format", Value::from(name)), ("type", type_value.clone())]);
        error(
            schema,
            context,
            "format",
            e.message(),
            union(e.args().clone(), &extra),
            Vec::new(),
        )
    })?;
    match result {
        Err(e) => Ok(Some(e)),
        Ok(true) => Ok(None),
        Ok(false) => Ok(Some(error(
            schema,
            context,
            "format",
            "The data must match the '{format}' format",
            args([("format", Value::from(name)), ("type", type_value)]),
            Vec::new(),
        ))),
    }
}

/// `FormatKeyword`.
#[derive(Debug)]
pub struct FormatKeyword {
    name: String,
    types: Vec<(String, Option<FormatHandler>)>,
}

impl FormatKeyword {
    /// `new FormatKeyword($name, $types)`.
    pub fn new(name: impl Into<String>, types: FormatTypes) -> Self {
        Self {
            name: name.into(),
            types: types.into_iter().map(|(t, f)| (t, Some(f))).collect(),
        }
    }
}

impl Keyword for FormatKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        check_format(&self.name, &self.types, context, schema)
    }
}

/// `FormatDataKeyword`.
#[derive(Debug)]
pub struct FormatDataKeyword {
    value: JsonPointer,
    resolver: Arc<FormatResolver>,
}

impl FormatDataKeyword {
    /// `new FormatDataKeyword($value, $resolver)`.
    pub const fn new(value: JsonPointer, resolver: Arc<FormatResolver>) -> Self {
        Self { value, resolver }
    }
}

impl Keyword for FormatDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let Some(Value::String(name)) = self
            .value
            .data(context.root_data(), Some(context.current_data_path()))
        else {
            return Ok(Some(invalid_data(schema, context, "format", &self.value)));
        };
        let name = php::text(name.as_bytes());
        let type_ = context.current_data_type().unwrap_or("");
        let found = self.resolver.resolve(&name, type_);
        let mut by_type = vec![(type_.to_owned(), found.clone())];
        if found.is_none()
            && let Some(sup) = helper::get_json_super_type(type_)
        {
            by_type.push((sup.to_owned(), self.resolver.resolve(&name, sup)));
        }
        check_format(&name, &by_type, context, schema)
    }
}

/// `DefaultKeyword`: sets the missing properties of an object to their
/// defaults (a clone of each).
#[derive(Debug)]
pub struct DefaultKeyword {
    defaults: Vec<(Key, Value)>,
}

impl DefaultKeyword {
    /// `new DefaultKeyword($defaults)`.
    pub const fn new(defaults: Vec<(Key, Value)>) -> Self {
        Self { defaults }
    }
}

impl Keyword for DefaultKeyword {
    fn validate(&self, context: &mut ValidationContext, _schema: &SchemaRef) -> Validation {
        let data = context.current_data();
        if php::is_object(&data) {
            for (name, value) in &self.defaults {
                if !php::property_exists(&data, name) {
                    php::set_property(&data, name, helper::clone_value(value));
                }
            }
        }
        Ok(None)
    }
}

/// One `$filters` entry: its name, arguments and the filter by type.
#[derive(Debug)]
pub struct FilterEntry {
    /// The filter name.
    pub name: String,
    /// The `$vars` and other arguments.
    pub args: Option<Arc<dyn Variables>>,
    /// The filter by data type.
    pub types: FilterTypes,
}

/// `FiltersKeyword`.
#[derive(Debug)]
pub struct FiltersKeyword {
    filters: Vec<FilterEntry>,
}

impl FiltersKeyword {
    /// `new FiltersKeyword($filters)`.
    pub const fn new(filters: Vec<FilterEntry>) -> Self {
        Self { filters }
    }
}

impl Keyword for FiltersKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let type_ = context.current_data_type().unwrap_or("");
        for filter in &self.filters {
            let Some(func) = filter
                .types
                .iter()
                .find(|(t, _)| t == type_)
                .map(|(_, f)| f.clone())
            else {
                let data = context.data_info();
                return Err(SchemaException::unresolved(
                    UnresolvedKind::Filter {
                        filter: filter.name.clone(),
                        type_: type_.to_owned(),
                    },
                    Arc::clone(schema),
                    data,
                )
                .into());
            };
            let filter_args = filter.args.as_ref().map_or_else(
                || context.globals().clone(),
                |vars| {
                    let mut resolved =
                        to_array(vars.resolve(context.root_data(), context.current_data_path()));
                    resolved.union(context.globals());
                    resolved
                },
            );
            let result = match &func {
                FilterHandler::Filter(f) => f.validate(context, schema, &filter_args),
                FilterHandler::Callable(f) => f(&context.current_data(), &filter_args),
            };
            let details = args([
                ("filter", Value::from(filter.name.as_str())),
                ("type", Value::from(type_)),
                ("args", Value::Array(filter_args.clone())),
            ]);
            let result = callable_result(result, |e| {
                error(
                    schema,
                    context,
                    "$filters",
                    e.message(),
                    union(e.args().clone(), &details),
                    Vec::new(),
                )
            })?;
            match result {
                Err(e) => return Ok(Some(e)),
                Ok(true) => {}
                Ok(false) => {
                    return Ok(Some(error(
                        schema,
                        context,
                        "$filters",
                        "Filter '{filter}' ({type}) was not passed",
                        details,
                        Vec::new(),
                    )));
                }
            }
        }
        Ok(None)
    }
}

/// A `$slots` fallback: a boolean, another slot's name, or a schema
/// object (loaded on first use).
#[derive(Debug)]
pub enum SlotFallback {
    /// `true` (optional slot) or `false` (required slot).
    Bool(bool),
    /// The name of another slot.
    Name(String),
    /// A schema object.
    Object(Value, OnceLock<SchemaRef>),
}

impl SlotFallback {
    fn load(&self, context: &ValidationContext) -> Result<Option<SchemaRef>, Error> {
        match self {
            Self::Object(data, loaded) => {
                if let Some(schema) = loaded.get() {
                    return Ok(Some(Arc::clone(schema)));
                }
                let schema = context.loader().load_object_schema(data, None, None)?;
                Ok(Some(Arc::clone(loaded.get_or_init(|| schema))))
            }
            _ => Ok(None),
        }
    }
}

/// What a slot resolves to.
enum Resolved {
    Bool(bool),
    Schema(SchemaRef),
}

/// `SlotsKeyword`.
#[derive(Debug)]
pub struct SlotsKeyword {
    slots: Vec<(String, SlotFallback)>,
}

impl SlotsKeyword {
    /// `new SlotsKeyword($slots)`.
    pub const fn new(slots: Vec<(String, SlotFallback)>) -> Self {
        Self { slots }
    }

    /// `resolveSlotSchema($name, $context)`: the slot in this context or
    /// the nearest parent that has it.
    fn resolve_slot_schema(name: &str, context: &ValidationContext) -> Option<SchemaRef> {
        (0..context.depth()).find_map(|depth| context.slot_at(depth, name))
    }

    /// `resolveSlot($name, $context)`.
    fn resolve_slot(
        &self,
        name: &str,
        context: &ValidationContext,
        stack: &mut Vec<String>,
    ) -> Result<Resolved, Error> {
        if let Some(slot) = Self::resolve_slot_schema(name, context) {
            return Ok(Resolved::Schema(slot));
        }
        let Some((_, slot)) = self.slots.iter().find(|(n, _)| n == name) else {
            return Ok(Resolved::Bool(false));
        };
        match slot {
            SlotFallback::Bool(b) => Ok(Resolved::Bool(*b)),
            SlotFallback::Object(..) => Ok(slot
                .load(context)?
                .map_or(Resolved::Bool(false), Resolved::Schema)),
            SlotFallback::Name(other) => {
                if stack.contains(other) {
                    // Recursive
                    return Ok(Resolved::Bool(false));
                }
                stack.push(other.clone());
                let result = self.resolve_slot(other, context, stack);
                stack.pop();
                result
            }
        }
    }
}

impl Keyword for SlotsKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        for (name, fallback) in &self.slots {
            let slot = if let Some(slot) = Self::resolve_slot_schema(name, context) {
                slot
            } else {
                let resolved = match fallback {
                    SlotFallback::Name(other) => {
                        self.resolve_slot(other, context, &mut Vec::new())?
                    }
                    SlotFallback::Bool(b) => Resolved::Bool(*b),
                    SlotFallback::Object(..) => fallback
                        .load(context)?
                        .map_or(Resolved::Bool(false), Resolved::Schema),
                };
                match resolved {
                    Resolved::Bool(true) => continue,
                    Resolved::Bool(false) => {
                        return Ok(Some(error(
                            schema,
                            context,
                            "$slots",
                            "Required slot '{slot}' is missing",
                            args([("slot", Value::from(name.as_str()))]),
                            Vec::new(),
                        )));
                    }
                    Resolved::Schema(slot) => slot,
                }
            };
            let frame = context.new_instance(context.current_data(), Some(Arc::clone(schema)));
            if let Some(e) = context.with_frame(frame, |c| slot.validate(c))? {
                return Ok(Some(error(
                    schema,
                    context,
                    "$slots",
                    "Schema for slot '{slot}' was not matched",
                    args([("slot", Value::from(name.as_str()))]),
                    vec![e],
                )));
            }
        }
        Ok(None)
    }
}
