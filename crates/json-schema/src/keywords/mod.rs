//! The keywords, and the traits they share.
//!
//! The traits are `ErrorTrait` (an error for
//! the current data), `OfTrait` (evaluated properties and items of sub
//! schemas) and `IterableDataValidationTrait` (one schema for many
//! items).
//!
//! A sub schema is loaded the first time a keyword needs it and kept
//! ([`SubSchema`]), as upstream replaces the object with the schema.
//!
//! Upstream: opis/json-schema src/Keywords/ErrorTrait.php
//! Upstream: opis/json-schema src/Keywords/OfTrait.php
//! Upstream: opis/json-schema src/Keywords/IterableDataValidationTrait.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;

use crate::errors::{ErrorContainer, ValidationError};
use crate::exceptions::Error;
use crate::json_pointer;
use crate::schema::{SchemaRef, SchemaValidate};
use crate::validation_context::{EvaluatedDelta, ValidationContext};

pub mod array;
pub mod conditional;
pub mod generic;
pub mod number;
pub mod object;
pub mod refs;
pub mod string;

/// A keyword value that is a schema: `true`, `false` or an object that
/// is loaded on first use.
#[derive(Debug)]
pub enum SubSchema {
    /// A boolean schema.
    Bool(bool),
    /// A schema object and the schema loaded from it.
    Object(Value, OnceLock<SchemaRef>),
}

impl SubSchema {
    /// The keyword value (a boolean or an object).
    pub fn new(value: &Value) -> Self {
        match value {
            Value::Bool(b) => Self::Bool(*b),
            other => Self::Object(other.clone(), OnceLock::new()),
        }
    }

    /// `$value === true`.
    pub const fn is_true(&self) -> bool {
        matches!(self, Self::Bool(true))
    }

    /// `$value === false`.
    pub const fn is_false(&self) -> bool {
        matches!(self, Self::Bool(false))
    }

    /// The loaded schema of an object (`$context->loader()
    /// ->loadObjectSchema($value)`), `None` for a boolean.
    pub fn load(&self, context: &ValidationContext) -> Result<Option<SchemaRef>, Error> {
        match self {
            Self::Bool(_) => Ok(None),
            Self::Object(data, loaded) => {
                if let Some(schema) = loaded.get() {
                    return Ok(Some(Arc::clone(schema)));
                }
                let schema = context.loader().load_object_schema(data, None, None)?;
                Ok(Some(Arc::clone(loaded.get_or_init(|| schema))))
            }
        }
    }
}

/// `ErrorTrait::error()`.
pub fn error(
    schema: &SchemaRef,
    context: &mut ValidationContext,
    keyword: &str,
    message: &str,
    args: PhpArray,
    errors: Vec<ValidationError>,
) -> ValidationError {
    ValidationError::new(
        keyword,
        Arc::clone(schema),
        context.data_info(),
        message,
        args,
        errors,
    )
}

/// An error without arguments or sub errors.
pub fn simple_error(
    schema: &SchemaRef,
    context: &mut ValidationContext,
    keyword: &str,
    message: &str,
) -> ValidationError {
    error(
        schema,
        context,
        keyword,
        message,
        PhpArray::new(),
        Vec::new(),
    )
}

/// The error arguments `[$name => $value, ...]`.
pub fn args<const N: usize>(pairs: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in pairs {
        array.insert(name, value);
    }
    array
}

/// A list of keys as a PHP list.
pub fn key_list(keys: &[Key]) -> Value {
    Value::Array(PhpArray::list(keys.iter().map(Key::to_value)))
}

/// A list of integers as a PHP list.
pub fn int_list(items: &[i64]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|i| Value::Int(*i))))
}

/// The `Invalid $data` error of a `$data` keyword.
pub fn invalid_data(
    schema: &SchemaRef,
    context: &mut ValidationContext,
    keyword: &str,
    pointer: &json_pointer::JsonPointer,
) -> ValidationError {
    error(
        schema,
        context,
        keyword,
        "Invalid $data",
        args([("pointer", Value::from(pointer.to_string()))]),
        Vec::new(),
    )
}

/// `OfTrait::createArrayObject()`: a list for the evaluated keys of each
/// sub schema when unevaluated keywords are tracked.
pub fn create_array_object(context: &ValidationContext) -> Option<Vec<EvaluatedDelta>> {
    context.track_unevaluated().then(Vec::new)
}

/// `OfTrait::addEvaluatedFromArrayObject()`.
pub fn add_evaluated_from_array_object(
    object: Option<Vec<EvaluatedDelta>>,
    context: &mut ValidationContext,
) {
    for value in object.into_iter().flatten() {
        if value.properties.is_some() {
            context.add_evaluated_properties(value.properties);
        }
        if value.items.is_some() {
            context.add_evaluated_items(value.items);
        }
    }
}

/// `IterableDataValidationTrait::iterateAndValidate()`: `keys` gets the
/// keys that matched.
pub fn iterate_and_validate(
    schema: &SchemaRef,
    context: &mut ValidationContext,
    iterator: impl IntoIterator<Item = Key>,
    keys: Option<&mut Vec<Key>>,
) -> Result<ErrorContainer, Error> {
    let mut container = ErrorContainer::new(context.max_errors());
    if let Some(keys) = keys {
        for key in iterator {
            context.push_data_path(key.clone());
            let error = schema.validate(context);
            context.pop_data_path();
            match error? {
                Some(error) => {
                    if !container.is_full() {
                        container.add(error);
                    }
                }
                None => keys.push(key),
            }
        }
    } else {
        for key in iterator {
            context.push_data_path(key);
            let error = schema.validate(context);
            context.pop_data_path();
            if let Some(error) = error? {
                container.add(error);
                if container.is_full() {
                    break;
                }
            }
        }
    }
    Ok(container)
}

/// `IterableDataValidationTrait::validateIterableData()`.
#[expect(clippy::too_many_arguments, reason = "upstream's signature")]
pub fn validate_iterable_data(
    parent: &SchemaRef,
    schema: &SchemaRef,
    context: &mut ValidationContext,
    iterator: impl IntoIterator<Item = Key>,
    keyword: &str,
    message: &str,
    error_args: PhpArray,
    visited_keys: Option<&mut Vec<Key>>,
) -> Result<Option<ValidationError>, Error> {
    let errors = iterate_and_validate(schema, context, iterator, visited_keys)?;
    if errors.is_empty() {
        return Ok(None);
    }
    Ok(Some(error(
        parent,
        context,
        keyword,
        message,
        error_args,
        errors.into_all(),
    )))
}
