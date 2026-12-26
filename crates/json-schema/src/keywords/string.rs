//! The string keywords: `minLength`, `maxLength`, `pattern` (with their
//! `$data` forms), `contentEncoding`, `contentMediaType` and
//! `contentSchema`.
//!
//! Upstream: opis/json-schema src/Keywords/MinLengthKeyword.php
//! Upstream: opis/json-schema src/Keywords/MinLengthDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/MaxLengthKeyword.php
//! Upstream: opis/json-schema src/Keywords/MaxLengthDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/PatternKeyword.php
//! Upstream: opis/json-schema src/Keywords/PatternDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/ContentEncodingKeyword.php
//! Upstream: opis/json-schema src/Keywords/ContentMediaTypeKeyword.php
//! Upstream: opis/json-schema src/Keywords/ContentSchemaKeyword.php

#![expect(
    clippy::literal_string_with_formatting_args,
    reason = "upstream's error messages are templates with {name} placeholders"
)]
#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::json;
use php2rs_compatibility_tools::value::string::PhpString;
use php2rs_compatibility_tools::value::value::Value;

use super::{SubSchema, args, error, invalid_data};
use crate::exceptions::{SchemaException, UnresolvedKind};
use crate::json_pointer::JsonPointer;
use crate::resolvers::{
    ContentEncodingHandler, ContentEncodingResolver, ContentMediaTypeHandler,
    ContentMediaTypeResolver,
};
use crate::schema::{Keyword, SchemaRef, SchemaValidate, Validation};
use crate::validation_context::ValidationContext;
use crate::{helper, php};

/// `$data` of a length keyword: a non-negative integer.
fn data_length(context: &ValidationContext, pointer: &JsonPointer) -> Option<i64> {
    match pointer.data(context.root_data(), Some(context.current_data_path())) {
        Some(Value::Int(n)) if n >= 0 => Some(n),
        _ => None,
    }
}

fn min_length(minimum: i64, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
    if minimum == 0 {
        return Ok(None);
    }
    let length = context.get_string_length()?;
    // null >= int is false unless the int is 0
    if length.is_some_and(|l| l >= minimum) {
        return Ok(None);
    }
    Ok(Some(error(
        schema,
        context,
        "minLength",
        "Minimum string length is {min}, found {length}",
        args([
            ("min", Value::Int(minimum)),
            ("length", length.map_or(Value::Null, Value::Int)),
        ]),
        Vec::new(),
    )))
}

fn max_length(maximum: i64, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
    let length = context.get_string_length()?;
    // null <= int is true for a non-negative int
    if length.is_none_or(|l| l <= maximum) {
        return Ok(None);
    }
    Ok(Some(error(
        schema,
        context,
        "maxLength",
        "Maximum string length is {max}, found {length}",
        args([
            ("max", Value::Int(maximum)),
            ("length", length.map_or(Value::Null, Value::Int)),
        ]),
        Vec::new(),
    )))
}

/// `MinLengthKeyword`.
#[derive(Debug)]
pub struct MinLengthKeyword {
    length: i64,
}

impl MinLengthKeyword {
    /// `new MinLengthKeyword($length)`.
    pub const fn new(length: i64) -> Self {
        Self { length }
    }
}

impl Keyword for MinLengthKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        min_length(self.length, context, schema)
    }
}

/// `MinLengthDataKeyword`.
#[derive(Debug)]
pub struct MinLengthDataKeyword {
    value: JsonPointer,
}

impl MinLengthDataKeyword {
    /// `new MinLengthDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for MinLengthDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match data_length(context, &self.value) {
            Some(length) => min_length(length, context, schema),
            None => Ok(Some(invalid_data(
                schema,
                context,
                "minLength",
                &self.value,
            ))),
        }
    }
}

/// `MaxLengthKeyword`.
#[derive(Debug)]
pub struct MaxLengthKeyword {
    length: i64,
}

impl MaxLengthKeyword {
    /// `new MaxLengthKeyword($length)`.
    pub const fn new(length: i64) -> Self {
        Self { length }
    }
}

impl Keyword for MaxLengthKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        max_length(self.length, context, schema)
    }
}

/// `MaxLengthDataKeyword`.
#[derive(Debug)]
pub struct MaxLengthDataKeyword {
    value: JsonPointer,
}

impl MaxLengthDataKeyword {
    /// `new MaxLengthDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for MaxLengthDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match data_length(context, &self.value) {
            Some(length) => max_length(length, context, schema),
            None => Ok(Some(invalid_data(
                schema,
                context,
                "maxLength",
                &self.value,
            ))),
        }
    }
}

fn pattern(
    pattern: &[u8],
    regex: &[u8],
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Validation {
    let data = php::string_of(&context.current_data());
    if php::preg_match(regex, data.as_bytes())? {
        return Ok(None);
    }
    Ok(Some(error(
        schema,
        context,
        "pattern",
        "The string should match pattern: {pattern}",
        args([("pattern", Value::String(PhpString::from(pattern)))]),
        Vec::new(),
    )))
}

/// `PatternKeyword`.
#[derive(Debug)]
pub struct PatternKeyword {
    pattern: Vec<u8>,
    regex: Vec<u8>,
}

impl PatternKeyword {
    /// `new PatternKeyword($pattern)`.
    pub fn new(pattern: &[u8]) -> Self {
        Self {
            pattern: pattern.to_vec(),
            regex: helper::pattern_to_regex(pattern),
        }
    }
}

impl Keyword for PatternKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        pattern(&self.pattern, &self.regex, context, schema)
    }
}

/// `PatternDataKeyword`.
#[derive(Debug)]
pub struct PatternDataKeyword {
    value: JsonPointer,
}

impl PatternDataKeyword {
    /// `new PatternDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for PatternDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match self
            .value
            .data(context.root_data(), Some(context.current_data_path()))
        {
            Some(Value::String(p)) if helper::is_valid_pattern(p.as_bytes()) => {
                let regex = helper::pattern_to_regex(p.as_bytes());
                pattern(p.as_bytes(), &regex, context, schema)
            }
            _ => Ok(Some(invalid_data(schema, context, "pattern", &self.value))),
        }
    }
}

/// `ContentEncodingKeyword`.
#[derive(Debug)]
pub struct ContentEncodingKeyword {
    name: String,
    resolver: Option<Arc<ContentEncodingResolver>>,
    encoding: OnceLock<Option<ContentEncodingHandler>>,
}

impl ContentEncodingKeyword {
    /// `new ContentEncodingKeyword($name, $resolver)`.
    pub fn new(name: impl Into<String>, resolver: Option<Arc<ContentEncodingResolver>>) -> Self {
        Self {
            name: name.into(),
            resolver,
            encoding: OnceLock::new(),
        }
    }
}

impl Keyword for ContentEncodingKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let Some(resolver) = &self.resolver else {
            return Ok(None);
        };
        let encoding = self.encoding.get_or_init(|| resolver.resolve(&self.name));
        let Some(encoding) = encoding else {
            let data = context.data_info();
            return Err(SchemaException::unresolved(
                UnresolvedKind::ContentEncoding(self.name.clone()),
                Arc::clone(schema),
                data,
            )
            .into());
        };
        let data = php::string_of(&context.current_data());
        match encoding.decode(data.as_bytes(), &self.name) {
            None => Ok(Some(error(
                schema,
                context,
                "contentEncoding",
                "The value must be encoded as '{encoding}'",
                args([("encoding", Value::from(self.name.as_str()))]),
                Vec::new(),
            ))),
            Some(result) => {
                context.set_decoded_content(result);
                Ok(None)
            }
        }
    }
}

/// `ContentMediaTypeKeyword`.
#[derive(Debug)]
pub struct ContentMediaTypeKeyword {
    name: String,
    resolver: Option<Arc<ContentMediaTypeResolver>>,
    media: OnceLock<Option<ContentMediaTypeHandler>>,
}

impl ContentMediaTypeKeyword {
    /// `new ContentMediaTypeKeyword($name, $resolver)`.
    pub fn new(name: impl Into<String>, resolver: Option<Arc<ContentMediaTypeResolver>>) -> Self {
        Self {
            name: name.into(),
            resolver,
            media: OnceLock::new(),
        }
    }
}

impl Keyword for ContentMediaTypeKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let Some(resolver) = &self.resolver else {
            return Ok(None);
        };
        let media = self.media.get_or_init(|| resolver.resolve(&self.name));
        let Some(media) = media else {
            let data = context.data_info();
            return Err(SchemaException::unresolved(
                UnresolvedKind::ContentMediaType(self.name.clone()),
                Arc::clone(schema),
                data,
            )
            .into());
        };
        let data = context.get_decoded_content().unwrap_or_default();
        if media.validate(&data, &self.name) {
            return Ok(None);
        }
        Ok(Some(error(
            schema,
            context,
            "contentMediaType",
            "The media type of the data must be '{media}'",
            args([("media", Value::from(self.name.as_str()))]),
            Vec::new(),
        )))
    }
}

/// `ContentSchemaKeyword`.
#[derive(Debug)]
pub struct ContentSchemaKeyword {
    value: SubSchema,
}

impl ContentSchemaKeyword {
    /// `new ContentSchemaKeyword($value)`.
    pub fn new(value: &Value) -> Self {
        Self {
            value: SubSchema::new(value),
        }
    }
}

impl Keyword for ContentSchemaKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let decoded = context.get_decoded_content().unwrap_or_default();
        let data = match json::decode_object(&decoded, 512, false) {
            Ok(data) => data,
            Err(e) => {
                return Ok(Some(error(
                    schema,
                    context,
                    "contentSchema",
                    "Invalid JSON content: {message}",
                    args([
                        ("error", Value::Bool(true)),
                        ("message", Value::from(e.message())),
                    ]),
                    Vec::new(),
                )));
            }
        };
        let Some(sub) = self.value.load(context)? else {
            return Ok(None);
        };
        let frame = context.new_instance(data, Some(Arc::clone(schema)));
        if let Some(e) = context.with_frame(frame, |c| sub.validate(c))? {
            return Ok(Some(error(
                schema,
                context,
                "contentSchema",
                "The JSON content must match schema",
                PhpArray::new(),
                vec![e],
            )));
        }
        Ok(None)
    }
}
