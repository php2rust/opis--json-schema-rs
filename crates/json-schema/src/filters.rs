//! The built-in filters (`$filters` keyword): `schema-exists`,
//! `data-exists`, `global-exists`, `slot-exists`, `filter-exists`,
//! `format-exists`, the date and time comparisons, `regex` and `equals`.
//!
//! Upstream: opis/json-schema src/Filters/DataExistsFilter.php
//! Upstream: opis/json-schema src/Filters/FilterExistsFilter.php
//! Upstream: opis/json-schema src/Filters/FormatExistsFilter.php
//! Upstream: opis/json-schema src/Filters/GlobalVarExistsFilter.php
//! Upstream: opis/json-schema src/Filters/SchemaExistsFilter.php
//! Upstream: opis/json-schema src/Filters/SlotExistsFilter.php

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::value::{Thrown, Value};
use php2rs_opis_uri::{TemplateError, UriTemplate};

use crate::errors::CallableError;
use crate::json_pointer::JsonPointer;
use crate::schema::{Filter, SchemaRef, Variables};
use crate::validation_context::{ValidationContext, to_array};
use crate::variables::VariablesContainer;
use crate::{php, uri};

pub mod common;
pub mod date_time;

/// `$args[$name] ?? $context->currentData()`.
fn arg_or_data(context: &ValidationContext, args: &PhpArray, name: &str) -> Value {
    match args.get(&name.into()) {
        Some(Value::Null) | None => context.current_data(),
        Some(value) => value.clone(),
    }
}

/// A string value as text, `None` for any other type.
fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(php::text(s.as_bytes())),
        _ => None,
    }
}

/// `SchemaExistsFilter`: whether `$args['ref']` (or the data) names a
/// schema the loader can load. A URI template is resolved with
/// `$args['vars']` and the globals first.
#[derive(Debug, Default)]
pub struct SchemaExistsFilter;

impl Filter for SchemaExistsFilter {
    fn validate(
        &self,
        context: &mut ValidationContext,
        schema: &SchemaRef,
        args: &PhpArray,
    ) -> Result<bool, CallableError> {
        let Some(mut reference) = as_text(&arg_or_data(context, args, "ref")) else {
            return Ok(false);
        };

        if UriTemplate::is_template(&reference) {
            let vars = match args.get(&"vars".into()) {
                Some(vars @ Value::Object(_)) => {
                    let container = VariablesContainer::with_default_keys(vars.clone());
                    let resolved =
                        container.resolve(context.root_data(), context.current_data_path());
                    let mut vars = to_array(resolved);
                    vars.union(context.globals());
                    vars
                }
                _ => context.globals().clone(),
            };
            reference = UriTemplate::new(&reference)
                .resolve(&vars)
                .map_err(|e| template_error(&e))?;
        }

        ref_exists(&reference, context, schema)
    }
}

/// What `UriTemplate::resolve()` throws, as the callable error.
fn template_error(error: &TemplateError) -> CallableError {
    let class = match error {
        TemplateError::Type(_) => "TypeError",
        TemplateError::Cast(_) => "Error",
        TemplateError::Unicode(e) => e.class(),
    };
    CallableError::Thrown(Thrown::new(class, error.message(), 0))
}

/// `SchemaExistsFilter::refExists()`.
fn ref_exists(
    reference: &str,
    context: &ValidationContext,
    schema: &SchemaRef,
) -> Result<bool, CallableError> {
    if reference.is_empty() {
        return Ok(false);
    }
    if reference == "#" {
        return Ok(true);
    }
    let Some(id) = uri::merge(reference, schema.info().id_base_root(), true) else {
        return Ok(false);
    };
    let loaded = context
        .loader()
        .load_schema_by_id(&id)
        .map_err(|e| CallableError::Error(Box::new(e)))?;
    Ok(loaded.is_some())
}

/// `DataExistsFilter`: whether the JSON pointer `$args['ref']` (or the
/// data) points at a value.
#[derive(Debug, Default)]
pub struct DataExistsFilter;

impl Filter for DataExistsFilter {
    fn validate(
        &self,
        context: &mut ValidationContext,
        _schema: &SchemaRef,
        args: &PhpArray,
    ) -> Result<bool, CallableError> {
        let Some(reference) = as_text(&arg_or_data(context, args, "ref")) else {
            return Ok(false);
        };
        let Some(pointer) = JsonPointer::parse(&reference, true) else {
            return Ok(false);
        };
        Ok(pointer
            .data(context.root_data(), Some(context.current_data_path()))
            .is_some())
    }
}

/// `GlobalVarExistsFilter`: whether the global `$args['var']` (or the
/// data) is set, and equals (`==`) `$args['value']` when given.
#[derive(Debug, Default)]
pub struct GlobalVarExistsFilter;

impl Filter for GlobalVarExistsFilter {
    fn validate(
        &self,
        context: &mut ValidationContext,
        _schema: &SchemaRef,
        args: &PhpArray,
    ) -> Result<bool, CallableError> {
        let Some(var) = as_text(&arg_or_data(context, args, "var")) else {
            return Ok(false);
        };
        let Some(global) = context.globals().get(&var.as_str().into()) else {
            return Ok(false);
        };
        Ok(args
            .get(&"value".into())
            .is_none_or(|value| php::loose_equals(global, value)))
    }
}

/// `SlotExistsFilter`: whether the slot `$args['slot']` (or the data)
/// is set.
#[derive(Debug, Default)]
pub struct SlotExistsFilter;

impl Filter for SlotExistsFilter {
    fn validate(
        &self,
        context: &mut ValidationContext,
        _schema: &SchemaRef,
        args: &PhpArray,
    ) -> Result<bool, CallableError> {
        let Some(slot) = as_text(&arg_or_data(context, args, "slot")) else {
            return Ok(false);
        };
        Ok(context.slot(&slot).is_some())
    }
}

/// `$args['type']`: `Ok(None)` when not set, `Err(())` when not a string.
fn type_arg(args: &PhpArray) -> Result<Option<String>, ()> {
    match args.get(&"type".into()) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(php::text(s.as_bytes()))),
        Some(_) => Err(()),
    }
}

/// `FilterExistsFilter`: whether the filter `$args['filter']` (or the
/// data) is registered (for `$args['type']`, when given).
#[derive(Debug, Default)]
pub struct FilterExistsFilter;

impl Filter for FilterExistsFilter {
    fn validate(
        &self,
        context: &mut ValidationContext,
        _schema: &SchemaRef,
        args: &PhpArray,
    ) -> Result<bool, CallableError> {
        let Some(filter) = as_text(&arg_or_data(context, args, "filter")) else {
            return Ok(false);
        };
        let Ok(type_) = type_arg(args) else {
            return Ok(false);
        };
        let parser = context.loader().parser();
        let Some(resolver) = parser.filter_resolver() else {
            return Ok(false);
        };
        Ok(type_.map_or_else(
            || {
                resolver
                    .resolve_all(&filter)
                    .is_some_and(|all| !all.is_empty())
            },
            |type_| resolver.resolve(&filter, &type_).is_some(),
        ))
    }
}

/// `FormatExistsFilter`: whether the format `$args['format']` (or the
/// data) is registered (for `$args['type']`, when given).
#[derive(Debug, Default)]
pub struct FormatExistsFilter;

impl Filter for FormatExistsFilter {
    fn validate(
        &self,
        context: &mut ValidationContext,
        _schema: &SchemaRef,
        args: &PhpArray,
    ) -> Result<bool, CallableError> {
        let Some(format) = as_text(&arg_or_data(context, args, "format")) else {
            return Ok(false);
        };
        let Ok(type_) = type_arg(args) else {
            return Ok(false);
        };
        let parser = context.loader().parser();
        let Some(resolver) = parser.format_resolver() else {
            return Ok(false);
        };
        Ok(type_.map_or_else(
            || {
                resolver
                    .resolve_all(&format)
                    .is_some_and(|all| !all.is_empty())
            },
            |type_| resolver.resolve(&format, &type_).is_some(),
        ))
    }
}
