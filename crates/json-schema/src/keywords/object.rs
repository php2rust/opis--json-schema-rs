//! The object keywords.
//!
//! They are `minProperties`, `maxProperties`, `required`,
//! `dependencies`, `dependentRequired`, `dependentSchemas`,
//! `propertyNames`, `properties`, `patternProperties`,
//! `additionalProperties` and `unevaluatedProperties`.
//!
//! Upstream: opis/json-schema src/Keywords/MinPropertiesKeyword.php
//! Upstream: opis/json-schema src/Keywords/MinPropertiesDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/MaxPropertiesKeywords.php
//! Upstream: opis/json-schema src/Keywords/MaxPropertiesDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/RequiredKeyword.php
//! Upstream: opis/json-schema src/Keywords/RequiredDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/DependenciesKeyword.php
//! Upstream: opis/json-schema src/Keywords/DependentRequiredKeyword.php
//! Upstream: opis/json-schema src/Keywords/DependentSchemasKeyword.php
//! Upstream: opis/json-schema src/Keywords/PropertyNamesKeyword.php
//! Upstream: opis/json-schema src/Keywords/PropertiesKeyword.php
//! Upstream: opis/json-schema src/Keywords/PatternPropertiesKeyword.php
//! Upstream: opis/json-schema src/Keywords/AdditionalPropertiesKeyword.php
//! Upstream: opis/json-schema src/Keywords/UnevaluatedPropertiesKeyword.php

#![expect(
    clippy::literal_string_with_formatting_args,
    reason = "upstream's error messages are templates with {name} placeholders"
)]
#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Value;

use super::{
    SubSchema, add_evaluated_from_array_object, args, create_array_object, error, invalid_data,
    iterate_and_validate, key_list, simple_error, validate_iterable_data,
};
use crate::errors::{ErrorContainer, ValidationError};
use crate::json_pointer::JsonPointer;
use crate::schema::{Keyword, SchemaRef, SchemaValidate, Validation};
use crate::validation_context::ValidationContext;
use crate::{helper, php};

/// The number of properties of the current data.
fn property_count(context: &mut ValidationContext) -> i64 {
    i64::try_from(context.get_object_properties().map_or(0, |p| p.len())).unwrap_or(i64::MAX)
}

/// The `$data` count of a data keyword: a non-negative integer.
fn data_count_arg(context: &ValidationContext, pointer: &JsonPointer) -> Option<i64> {
    match pointer.data(context.root_data(), Some(context.current_data_path())) {
        Some(Value::Int(n)) if n >= 0 => Some(n),
        _ => None,
    }
}

fn min_properties(
    minimum: i64,
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    let count = property_count(context);
    if minimum <= count {
        return None;
    }
    Some(error(
        schema,
        context,
        "minProperties",
        "Object must have at least {min} properties, {count} found",
        args([("min", Value::Int(minimum)), ("count", Value::Int(count))]),
        Vec::new(),
    ))
}

fn max_properties(
    maximum: i64,
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    let count = property_count(context);
    if count <= maximum {
        return None;
    }
    Some(error(
        schema,
        context,
        "maxProperties",
        "Object must have at most {max} properties, {count} found",
        args([("max", Value::Int(maximum)), ("count", Value::Int(count))]),
        Vec::new(),
    ))
}

/// `MinPropertiesKeyword`.
#[derive(Debug)]
pub struct MinPropertiesKeyword {
    count: i64,
}

impl MinPropertiesKeyword {
    /// `new MinPropertiesKeyword($count)`.
    pub const fn new(count: i64) -> Self {
        Self { count }
    }
}

impl Keyword for MinPropertiesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(min_properties(self.count, context, schema))
    }
}

/// `MinPropertiesDataKeyword`.
#[derive(Debug)]
pub struct MinPropertiesDataKeyword {
    value: JsonPointer,
}

impl MinPropertiesDataKeyword {
    /// `new MinPropertiesDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for MinPropertiesDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match data_count_arg(context, &self.value) {
            Some(count) => Ok(min_properties(count, context, schema)),
            None => Ok(Some(invalid_data(
                schema,
                context,
                "minProperties",
                &self.value,
            ))),
        }
    }
}

/// `MaxPropertiesKeywords`.
#[derive(Debug)]
pub struct MaxPropertiesKeyword {
    count: i64,
}

impl MaxPropertiesKeyword {
    /// `new MaxPropertiesKeywords($count)`.
    pub const fn new(count: i64) -> Self {
        Self { count }
    }
}

impl Keyword for MaxPropertiesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(max_properties(self.count, context, schema))
    }
}

/// `MaxPropertiesDataKeyword`.
#[derive(Debug)]
pub struct MaxPropertiesDataKeyword {
    value: JsonPointer,
}

impl MaxPropertiesDataKeyword {
    /// `new MaxPropertiesDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for MaxPropertiesDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match data_count_arg(context, &self.value) {
            Some(count) => Ok(max_properties(count, context, schema)),
            None => Ok(Some(invalid_data(
                schema,
                context,
                "maxProperties",
                &self.value,
            ))),
        }
    }
}

fn required(
    names: &[Key],
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    let data = context.current_data();
    let mut max = context.max_errors();
    let mut list = Vec::new();
    for name in names {
        if !php::property_exists(&data, name) {
            list.push(name.clone());
            max -= 1;
            if max <= 0 {
                break;
            }
        }
    }
    if list.is_empty() {
        return None;
    }
    Some(error(
        schema,
        context,
        "required",
        "The required properties ({missing}) are missing",
        args([("missing", key_list(&list))]),
        Vec::new(),
    ))
}

/// `array_unique()` of property names.
pub fn unique(names: Vec<Key>) -> Vec<Key> {
    let mut out: Vec<Key> = Vec::with_capacity(names.len());
    for name in names {
        if !out.iter().any(|k| k.bytes() == name.bytes()) {
            out.push(name);
        }
    }
    out
}

/// `RequiredKeyword`.
#[derive(Debug)]
pub struct RequiredKeyword {
    required: Vec<Key>,
}

impl RequiredKeyword {
    /// `new RequiredKeyword($required)`.
    pub const fn new(required: Vec<Key>) -> Self {
        Self { required }
    }
}

impl Keyword for RequiredKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(required(&self.required, context, schema))
    }
}

/// The filter `RequiredKeywordParser::propertiesFilter()` makes: a name
/// is kept unless its property schema has a default.
pub type RequiredFilter = Arc<dyn Fn(&Key) -> bool + Send + Sync>;

/// `RequiredDataKeyword`.
pub struct RequiredDataKeyword {
    value: JsonPointer,
    filter: Option<RequiredFilter>,
}

impl fmt::Debug for RequiredDataKeyword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequiredDataKeyword")
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

impl RequiredDataKeyword {
    /// `new RequiredDataKeyword($value, $filter)`.
    pub fn new(value: JsonPointer, filter: Option<RequiredFilter>) -> Self {
        Self { value, filter }
    }
}

impl Keyword for RequiredDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let names = match self
            .value
            .data(context.root_data(), Some(context.current_data_path()))
        {
            Some(Value::Array(list)) if list.values().all(|v| matches!(v, Value::String(_))) => {
                list.values()
                    .map(|v| Key::from_bytes(php::string_of(v).as_bytes()))
                    .collect::<Vec<_>>()
            }
            _ => return Ok(Some(invalid_data(schema, context, "required", &self.value))),
        };
        let mut names = unique(names);
        if let Some(filter) = &self.filter {
            names.retain(|name| filter(name));
        }
        if names.is_empty() {
            return Ok(None);
        }
        Ok(required(&names, context, schema))
    }
}

/// A `dependencies` value: a schema or the names of required properties.
#[derive(Debug)]
pub enum Dependency {
    /// A schema.
    Schema(SubSchema),
    /// Property names.
    Names(Vec<Key>),
}

/// `DependenciesKeyword`.
#[derive(Debug)]
pub struct DependenciesKeyword {
    value: Vec<(Key, Dependency)>,
}

impl DependenciesKeyword {
    /// `new DependenciesKeyword($value)`.
    pub const fn new(value: Vec<(Key, Dependency)>) -> Self {
        Self { value }
    }
}

impl Keyword for DependenciesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let data = context.current_data();
        let mut object = create_array_object(context);
        for (name, value) in &self.value {
            if matches!(value, Dependency::Schema(s) if s.is_true())
                || !php::property_exists(&data, name)
            {
                continue;
            }
            match value {
                Dependency::Names(names) => {
                    for prop in names {
                        if !php::property_exists(&data, prop) {
                            add_evaluated_from_array_object(object, context);
                            return Ok(Some(error(
                                schema,
                                context,
                                "dependencies",
                                "Property '{missing}' property is required by property '{property}'",
                                args([("property", name.to_value()), ("missing", prop.to_value())]),
                                Vec::new(),
                            )));
                        }
                    }
                }
                Dependency::Schema(sub) => {
                    let Some(sub) = sub.load(context)? else {
                        add_evaluated_from_array_object(object, context);
                        return Ok(Some(error(
                            schema,
                            context,
                            "dependencies",
                            "Property '{property}' is not allowed",
                            args([("property", name.to_value())]),
                            Vec::new(),
                        )));
                    };
                    if let Some(e) = context.validate_schema_without_evaluated(
                        &sub,
                        None,
                        false,
                        object.as_mut(),
                    )? {
                        add_evaluated_from_array_object(object, context);
                        return Ok(Some(error(
                            schema,
                            context,
                            "dependencies",
                            "The object must match dependency schema defined on property '{property}'",
                            args([("property", name.to_value())]),
                            vec![e],
                        )));
                    }
                }
            }
        }
        add_evaluated_from_array_object(object, context);
        Ok(None)
    }
}

/// `DependentRequiredKeyword`.
#[derive(Debug)]
pub struct DependentRequiredKeyword {
    value: Vec<(Key, Vec<Key>)>,
}

impl DependentRequiredKeyword {
    /// `new DependentRequiredKeyword($value)`.
    pub const fn new(value: Vec<(Key, Vec<Key>)>) -> Self {
        Self { value }
    }
}

impl Keyword for DependentRequiredKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let data = context.current_data();
        for (name, value) in &self.value {
            if !php::property_exists(&data, name) {
                continue;
            }
            for prop in value {
                if !php::property_exists(&data, prop) {
                    let message = format!(
                        "'{}' property is required by '{}' property",
                        php::text(&prop.bytes()),
                        php::text(&name.bytes())
                    );
                    return Ok(Some(error(
                        schema,
                        context,
                        "dependentRequired",
                        &message,
                        args([("property", name.to_value()), ("missing", prop.to_value())]),
                        Vec::new(),
                    )));
                }
            }
        }
        Ok(None)
    }
}

/// `DependentSchemasKeyword`.
#[derive(Debug)]
pub struct DependentSchemasKeyword {
    value: Vec<(Key, SubSchema)>,
}

impl DependentSchemasKeyword {
    /// `new DependentSchemasKeyword($value)`.
    pub fn new(value: &Value) -> Self {
        Self {
            value: php::object_vars(value)
                .iter()
                .map(|(k, v)| (k.clone(), SubSchema::new(v)))
                .collect(),
        }
    }
}

impl Keyword for DependentSchemasKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let data = context.current_data();
        let mut object = create_array_object(context);
        for (name, value) in &self.value {
            if value.is_true() || !php::property_exists(&data, name) {
                continue;
            }
            let name_text = php::text(&name.bytes());
            let Some(sub) = value.load(context)? else {
                add_evaluated_from_array_object(object, context);
                return Ok(Some(error(
                    schema,
                    context,
                    "dependentSchemas",
                    &format!("'{name_text}' property is not allowed"),
                    args([("property", name.to_value())]),
                    Vec::new(),
                )));
            };
            if let Some(e) =
                context.validate_schema_without_evaluated(&sub, None, false, object.as_mut())?
            {
                add_evaluated_from_array_object(object, context);
                return Ok(Some(error(
                    schema,
                    context,
                    "dependentSchemas",
                    &format!(
                        "The object must match dependency schema defined on property '{name_text}'"
                    ),
                    args([("property", name.to_value())]),
                    vec![e],
                )));
            }
        }
        add_evaluated_from_array_object(object, context);
        Ok(None)
    }
}

/// `PropertyNamesKeyword`.
#[derive(Debug)]
pub struct PropertyNamesKeyword {
    value: SubSchema,
}

impl PropertyNamesKeyword {
    /// `new PropertyNamesKeyword($value)`.
    pub fn new(value: &Value) -> Self {
        Self {
            value: SubSchema::new(value),
        }
    }
}

impl Keyword for PropertyNamesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        if self.value.is_true() {
            return Ok(None);
        }
        let Some(props) = context.get_object_properties().filter(|p| !p.is_empty()) else {
            return Ok(None);
        };
        let Some(sub) = self.value.load(context)? else {
            return Ok(Some(simple_error(
                schema,
                context,
                "propertyNames",
                "No properties are allowed",
            )));
        };
        for prop in props {
            let frame = context.new_instance(prop.to_value(), Some(Arc::clone(schema)));
            if let Some(e) = context.with_frame(frame, |c| sub.validate(c))? {
                return Ok(Some(error(
                    schema,
                    context,
                    "propertyNames",
                    "Property '{property}' must match schema",
                    args([("property", prop.to_value())]),
                    vec![e],
                )));
            }
        }
        Ok(None)
    }
}

/// `PropertiesKeyword`.
#[derive(Debug)]
pub struct PropertiesKeyword {
    properties: Vec<(Key, SubSchema)>,
    property_keys: Vec<Key>,
}

impl PropertiesKeyword {
    /// `new PropertiesKeyword($properties)`.
    pub fn new(properties: Vec<(Key, Value)>) -> Self {
        let property_keys = properties.iter().map(|(k, _)| k.clone()).collect();
        Self {
            properties: properties
                .into_iter()
                .map(|(k, v)| (k, SubSchema::new(&v)))
                .collect(),
            property_keys,
        }
    }
}

impl Keyword for PropertiesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        if self.properties.is_empty() {
            return Ok(None);
        }
        let mut errored = Vec::new();
        let mut evaluated = Vec::new();
        let data = context.current_data();
        let mut errors = ErrorContainer::new(context.max_errors());
        // mark all as checked
        context.add_checked_properties(Some(self.property_keys.clone()));
        for (name, prop) in &self.properties {
            if !php::property_exists(&data, name) {
                continue;
            }
            if prop.is_true() {
                evaluated.push(name.clone());
                continue;
            }
            let Some(sub) = prop.load(context)? else {
                context.add_evaluated_properties(Some(evaluated));
                return Ok(Some(error(
                    schema,
                    context,
                    "properties",
                    "Property '{property}' is not allowed",
                    args([("property", name.to_value())]),
                    Vec::new(),
                )));
            };
            context.push_data_path(name.clone());
            let result = sub.validate(context);
            context.pop_data_path();
            if let Some(e) = result? {
                errored.push(name.clone());
                errors.add(e);
                if errors.is_full() {
                    break;
                }
            } else {
                evaluated.push(name.clone());
            }
        }
        context.add_evaluated_properties(Some(evaluated));
        if !errors.is_empty() {
            return Ok(Some(error(
                schema,
                context,
                "properties",
                "The properties must match schema: {properties}",
                args([("properties", key_list(&errored))]),
                errors.into_all(),
            )));
        }
        Ok(None)
    }
}

/// `PatternPropertiesKeyword`.
#[derive(Debug)]
pub struct PatternPropertiesKeyword {
    value: Vec<(Key, SubSchema)>,
}

impl PatternPropertiesKeyword {
    /// `new PatternPropertiesKeyword($value)`.
    pub fn new(value: Vec<(Key, Value)>) -> Self {
        Self {
            value: value
                .into_iter()
                .map(|(k, v)| (k, SubSchema::new(&v)))
                .collect(),
        }
    }

    /// `matchedProperties($pattern, $props, $checked)`.
    fn matched_properties(pattern: &Key, props: &[Key], checked: &mut Vec<Key>) -> Vec<Key> {
        let regex = helper::pattern_to_regex(&pattern.bytes());
        let mut list = Vec::new();
        for prop in props {
            if php::preg_match(&regex, &prop.bytes()).unwrap_or(false) {
                if !checked.iter().any(|c| c.bytes() == prop.bytes()) {
                    checked.push(prop.clone());
                }
                list.push(prop.clone());
            }
        }
        list
    }

    /// The `finally` of `walk()`: mark the checked properties.
    fn finish(
        &self,
        context: &mut ValidationContext,
        props: &[Key],
        from: usize,
        mut checked: Vec<Key>,
    ) {
        if !checked.is_empty() {
            context.add_evaluated_properties(Some(checked.clone()));
        }
        for (pattern, _) in self.value.iter().skip(from) {
            Self::matched_properties(pattern, props, &mut checked);
        }
        if !checked.is_empty() {
            context.add_checked_properties(Some(checked));
        }
    }
}

impl Keyword for PatternPropertiesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let Some(props) = context.get_object_properties().filter(|p| !p.is_empty()) else {
            return Ok(None);
        };
        for (pattern, _) in &self.value {
            // An error here, because matched_properties() cannot give one.
            php::preg_match(&helper::pattern_to_regex(&pattern.bytes()), b"")?;
        }
        let mut checked = Vec::new();
        for (index, (pattern, sub)) in self.value.iter().enumerate() {
            let list = Self::matched_properties(pattern, &props, &mut checked);
            if list.is_empty() || sub.is_true() {
                continue;
            }
            let loaded = match sub.load(context) {
                Ok(loaded) => loaded,
                Err(e) => {
                    self.finish(context, &props, index + 1, checked);
                    return Err(e);
                }
            };
            let Some(loaded) = loaded else {
                self.finish(context, &props, index + 1, checked);
                return Ok(Some(error(
                    schema,
                    context,
                    "patternProperties",
                    "Object properties that match pattern '{pattern}' are not allowed",
                    args([
                        ("pattern", pattern.to_value()),
                        ("forbidden", key_list(&list)),
                    ]),
                    Vec::new(),
                )));
            };
            let sub_errors = match iterate_and_validate(&loaded, context, list, None) {
                Ok(errors) => errors,
                Err(e) => {
                    self.finish(context, &props, index + 1, checked);
                    return Err(e);
                }
            };
            if !sub_errors.is_empty() {
                self.finish(context, &props, index + 1, checked);
                return Ok(Some(error(
                    schema,
                    context,
                    "patternProperties",
                    "Object properties that match pattern '{pattern}' must also match pattern's schema",
                    args([("pattern", pattern.to_value())]),
                    sub_errors.into_all(),
                )));
            }
        }
        self.finish(context, &props, self.value.len(), checked);
        Ok(None)
    }
}

/// `AdditionalPropertiesKeyword`.
#[derive(Debug)]
pub struct AdditionalPropertiesKeyword {
    value: SubSchema,
}

impl AdditionalPropertiesKeyword {
    /// `new AdditionalPropertiesKeyword($value)`.
    pub fn new(value: &Value) -> Self {
        Self {
            value: SubSchema::new(value),
        }
    }
}

impl Keyword for AdditionalPropertiesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        if self.value.is_true() {
            context.mark_all_as_evaluated_properties();
            return Ok(None);
        }
        let Some(props) = context.get_unchecked_properties().filter(|p| !p.is_empty()) else {
            return Ok(None);
        };
        let Some(sub) = self.value.load(context)? else {
            return Ok(Some(error(
                schema,
                context,
                "additionalProperties",
                "Additional object properties are not allowed: {properties}",
                args([("properties", key_list(&props))]),
                Vec::new(),
            )));
        };
        let mut object = create_array_object(context).map(|_| Vec::new());
        let result = validate_iterable_data(
            schema,
            &sub,
            context,
            props.clone(),
            "additionalProperties",
            "All additional object properties must match schema: {properties}",
            args([("properties", key_list(&props))]),
            object.as_mut(),
        )?;
        if let Some(object) = object.filter(|o| !o.is_empty()) {
            context.add_evaluated_properties(Some(object));
        }
        Ok(result)
    }
}

/// `UnevaluatedPropertiesKeyword`.
#[derive(Debug)]
pub struct UnevaluatedPropertiesKeyword {
    value: SubSchema,
}

impl UnevaluatedPropertiesKeyword {
    /// `new UnevaluatedPropertiesKeyword($value)`.
    pub fn new(value: &Value) -> Self {
        Self {
            value: SubSchema::new(value),
        }
    }
}

impl Keyword for UnevaluatedPropertiesKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let Some(unevaluated) = context
            .get_unevaluated_properties()
            .filter(|u| !u.is_empty())
        else {
            return Ok(None);
        };
        if self.value.is_true() {
            context.add_evaluated_properties(Some(unevaluated));
            return Ok(None);
        }
        let Some(sub) = self.value.load(context)? else {
            return Ok(Some(error(
                schema,
                context,
                "unevaluatedProperties",
                "Unevaluated object properties not allowed: {properties}",
                args([("properties", key_list(&unevaluated))]),
                Vec::new(),
            )));
        };
        let mut object = create_array_object(context).map(|_| Vec::new());
        let result = validate_iterable_data(
            schema,
            &sub,
            context,
            unevaluated.clone(),
            "unevaluatedProperties",
            "All unevaluated object properties must match schema: {properties}",
            args([("properties", key_list(&unevaluated))]),
            object.as_mut(),
        )?;
        if let Some(object) = object.filter(|o| !o.is_empty()) {
            context.add_evaluated_properties(Some(object));
        }
        Ok(result)
    }
}
