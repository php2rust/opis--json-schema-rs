//! The schema classes: `BooleanSchema`, `EmptySchema` (no keywords),
//! `ExceptionSchema` (throws its parse error), `LazySchema` (parsed on
//! first use) and `ObjectSchema` (keywords run before, by data type and
//! after).
//!
//! Upstream: opis/json-schema src/Schemas/AbstractSchema.php
//! Upstream: opis/json-schema src/Schemas/BooleanSchema.php
//! Upstream: opis/json-schema src/Schemas/EmptySchema.php
//! Upstream: opis/json-schema src/Schemas/ExceptionSchema.php
//! Upstream: opis/json-schema src/Schemas/LazySchema.php
//! Upstream: opis/json-schema src/Schemas/ObjectSchema.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::value::Value;

use crate::errors::ValidationError;
use crate::exceptions::{Error, SchemaException};
use crate::helper;
use crate::info::SchemaInfo;
use crate::keyword_validators::run_chain;
use crate::parsers::schema_parser::SchemaParser;
use crate::schema::{Keyword, KeywordValidator, Schema, SchemaRef, SchemaValidate, Validation};
use crate::validation_context::ValidationContext;

/// A keyword shared between schemas.
pub type KeywordRef = Arc<dyn Keyword>;

/// A keyword validator shared between schemas.
pub type KeywordValidatorRef = Arc<dyn KeywordValidator>;

/// `BooleanSchema`.
#[derive(Debug)]
pub struct BooleanSchema {
    info: SchemaInfo,
    data: bool,
}

impl BooleanSchema {
    /// `new BooleanSchema($info)`.
    pub const fn new(info: SchemaInfo) -> Self {
        let data = matches!(info.data(), Value::Bool(true));
        Self { info, data }
    }
}

impl Schema for BooleanSchema {
    fn info(&self) -> &SchemaInfo {
        &self.info
    }

    fn validate_as(&self, this: &SchemaRef, context: &mut ValidationContext) -> Validation {
        if self.data {
            return Ok(None);
        }
        Ok(Some(ValidationError::new(
            "",
            Arc::clone(this),
            context.data_info(),
            "Data not allowed",
            PhpArray::new(),
            Vec::new(),
        )))
    }
}

/// `EmptySchema`.
#[derive(Debug)]
pub struct EmptySchema {
    info: SchemaInfo,
    keyword_validators: Vec<KeywordValidatorRef>,
}

impl EmptySchema {
    /// `new EmptySchema($info, $keywordValidator)`: the validator chain as
    /// a list (empty for none).
    pub const fn new(info: SchemaInfo, keyword_validators: Vec<KeywordValidatorRef>) -> Self {
        Self {
            info,
            keyword_validators,
        }
    }
}

impl Schema for EmptySchema {
    fn info(&self) -> &SchemaInfo {
        &self.info
    }

    fn validate_as(&self, this: &SchemaRef, context: &mut ValidationContext) -> Validation {
        if self.keyword_validators.is_empty() {
            return Ok(None);
        }
        context.push_shared_object(Arc::clone(this));
        let result = run_chain(&self.keyword_validators, context, None);
        context.pop_shared_object();
        result
    }
}

/// `ExceptionSchema`.
#[derive(Debug)]
pub struct ExceptionSchema {
    info: SchemaInfo,
    exception: SchemaException,
}

impl ExceptionSchema {
    /// `new ExceptionSchema($info, $exception)`.
    pub const fn new(info: SchemaInfo, exception: SchemaException) -> Self {
        Self { info, exception }
    }
}

impl Schema for ExceptionSchema {
    fn info(&self) -> &SchemaInfo {
        &self.info
    }

    fn validate_as(&self, _this: &SchemaRef, _context: &mut ValidationContext) -> Validation {
        Err(Error::Schema(self.exception.clone()))
    }
}

/// `LazySchema`.
#[derive(Debug)]
pub struct LazySchema {
    info: SchemaInfo,
    parser: Arc<SchemaParser>,
    schema: OnceLock<SchemaRef>,
}

impl LazySchema {
    /// `new LazySchema($info, $parser)`.
    pub const fn new(info: SchemaInfo, parser: Arc<SchemaParser>) -> Self {
        Self {
            info,
            parser,
            schema: OnceLock::new(),
        }
    }

    /// `schema()`: the parsed schema.
    pub fn schema(&self) -> SchemaRef {
        Arc::clone(
            self.schema
                .get_or_init(|| self.parser.parse_schema(self.info.clone())),
        )
    }
}

impl Schema for LazySchema {
    fn info(&self) -> &SchemaInfo {
        &self.info
    }

    fn validate_as(&self, _this: &SchemaRef, context: &mut ValidationContext) -> Validation {
        self.schema().validate(context)
    }

    fn as_lazy(&self) -> Option<&LazySchema> {
        Some(self)
    }
}

/// `ObjectSchema`.
#[derive(Debug)]
pub struct ObjectSchema {
    info: SchemaInfo,
    keyword_validators: Vec<KeywordValidatorRef>,
    types: Option<Vec<(String, Vec<KeywordRef>)>>,
    before: Option<Vec<KeywordRef>>,
    after: Option<Vec<KeywordRef>>,
}

impl ObjectSchema {
    /// `new ObjectSchema($info, $keywordValidator, $types, $before,
    /// $after)`. The keyword validator chain ends with the schema's own
    /// keywords (`doValidate()`).
    pub const fn new(
        info: SchemaInfo,
        keyword_validators: Vec<KeywordValidatorRef>,
        types: Option<Vec<(String, Vec<KeywordRef>)>>,
        before: Option<Vec<KeywordRef>>,
        after: Option<Vec<KeywordRef>>,
    ) -> Self {
        Self {
            info,
            keyword_validators,
            types,
            before,
            after,
        }
    }

    fn type_keywords(&self, type_: &str) -> Option<&[KeywordRef]> {
        self.types
            .as_ref()?
            .iter()
            .find(|(t, _)| t == type_)
            .map(|(_, k)| k.as_slice())
    }

    /// `doValidate($context)`.
    pub fn do_validate(&self, this: &SchemaRef, context: &mut ValidationContext) -> Validation {
        if let Some(before) = self.before.as_deref()
            && let Some(error) = Self::apply_keywords(this, before, context)?
        {
            return Ok(Some(error));
        }
        if self.types.is_some()
            && let Some(type_) = context.current_data_type()
        {
            if let Some(keywords) = self.type_keywords(type_)
                && let Some(error) = Self::apply_keywords(this, keywords, context)?
            {
                return Ok(Some(error));
            }
            if let Some(sup) = helper::get_json_super_type(type_)
                && let Some(keywords) = self.type_keywords(sup)
                && let Some(error) = Self::apply_keywords(this, keywords, context)?
            {
                return Ok(Some(error));
            }
        }
        if let Some(after) = self.after.as_deref()
            && let Some(error) = Self::apply_keywords(this, after, context)?
        {
            return Ok(Some(error));
        }
        Ok(None)
    }

    fn apply_keywords(
        this: &SchemaRef,
        keywords: &[KeywordRef],
        context: &mut ValidationContext,
    ) -> Validation {
        if context.stop_at_first_error() {
            for keyword in keywords {
                if let Some(error) = keyword.validate(context, this)? {
                    return Ok(Some(error));
                }
            }
            return Ok(None);
        }
        let mut error_list = Vec::new();
        for keyword in keywords {
            if let Some(error) = keyword.validate(context, this)? {
                error_list.push(error);
            }
        }
        if error_list.len() <= 1 {
            return Ok(error_list.pop());
        }
        Ok(Some(ValidationError::new(
            "",
            Arc::clone(this),
            context.data_info(),
            "Data must match schema",
            PhpArray::new(),
            error_list,
        )))
    }
}

impl Schema for ObjectSchema {
    fn info(&self) -> &SchemaInfo {
        &self.info
    }

    fn validate_as(&self, this: &SchemaRef, context: &mut ValidationContext) -> Validation {
        context.push_shared_object(Arc::clone(this));
        let result = if self.keyword_validators.is_empty() {
            self.do_validate(this, context)
        } else {
            let last = |c: &mut ValidationContext| self.do_validate(this, c);
            run_chain(&self.keyword_validators, context, Some(&last))
        };
        context.pop_shared_object();
        result
    }
}
