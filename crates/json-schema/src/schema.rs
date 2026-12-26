//! The interfaces: `Schema` (and `SchemaValidator`), `Keyword`,
//! `KeywordValidator`, `Filter`, `Format`, `ContentEncoding`,
//! `ContentMediaType`, `Pragma` and `Variables`.
//!
//! Upstream: opis/json-schema src/Schema.php
//! Upstream: opis/json-schema src/SchemaValidator.php
//! Upstream: opis/json-schema src/Keyword.php
//! Upstream: opis/json-schema src/KeywordValidator.php
//! Upstream: opis/json-schema src/Filter.php
//! Upstream: opis/json-schema src/Format.php
//! Upstream: opis/json-schema src/ContentEncoding.php
//! Upstream: opis/json-schema src/ContentMediaType.php
//! Upstream: opis/json-schema src/Pragma.php
//! Upstream: opis/json-schema src/Variables.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;

use crate::errors::{CallableError, ValidationError};
use crate::exceptions::Error;
use crate::info::SchemaInfo;
use crate::schemas::LazySchema;
use crate::validation_context::ValidationContext;

/// What `validate()` returns: `null` (valid) or a `ValidationError`, or
/// what it throws.
pub type Validation = Result<Option<ValidationError>, Error>;

/// A shared schema object.
pub type SchemaRef = Arc<dyn Schema>;

/// `Schema` (a `SchemaValidator` with an info).
pub trait Schema: Send + Sync + fmt::Debug {
    /// `info()`.
    fn info(&self) -> &SchemaInfo;

    /// `validate($context)`; `this` is the shared handle of `self` (errors
    /// and keywords name their schema). Call [`SchemaValidate::validate`]
    /// on a [`SchemaRef`] instead.
    fn validate_as(&self, this: &SchemaRef, context: &mut ValidationContext) -> Validation;

    /// `$schema instanceof LazySchema`.
    fn as_lazy(&self) -> Option<&LazySchema> {
        None
    }
}

/// `$schema->validate($context)` on a shared schema.
pub trait SchemaValidate {
    /// `validate($context)`.
    fn validate(&self, context: &mut ValidationContext) -> Validation;
}

impl SchemaValidate for SchemaRef {
    fn validate(&self, context: &mut ValidationContext) -> Validation {
        context.nested(|context| self.validate_as(self, context))
    }
}

/// `Keyword`.
pub trait Keyword: Send + Sync + fmt::Debug {
    /// `validate($context, $schema)`.
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation;
}

/// The rest of a keyword validator chain: the next validator (or the
/// schema's own keywords at the end of an object schema's chain).
pub type Next<'a> = &'a dyn Fn(&mut ValidationContext) -> Validation;

/// `KeywordValidator`: `next()` is the `next` argument here (`None`
/// where upstream's chain ends without a callback).
pub trait KeywordValidator: Send + Sync + fmt::Debug {
    /// `validate($context)`.
    fn validate(&self, context: &mut ValidationContext, next: Option<Next<'_>>) -> Validation;
}

/// `Filter`.
pub trait Filter: Send + Sync + fmt::Debug {
    /// `validate($context, $schema, $args)`.
    fn validate(
        &self,
        context: &mut ValidationContext,
        schema: &SchemaRef,
        args: &PhpArray,
    ) -> Result<bool, CallableError>;
}

/// `Format`.
pub trait Format: Send + Sync + fmt::Debug {
    /// `validate($data)`.
    fn validate(&self, data: &Value) -> Result<bool, CallableError>;
}

/// `ContentEncoding`.
pub trait ContentEncoding: Send + Sync + fmt::Debug {
    /// `decode($value, $type)`.
    fn decode(&self, value: &[u8], type_: &str) -> Option<Vec<u8>>;
}

/// `ContentMediaType`.
pub trait ContentMediaType: Send + Sync + fmt::Debug {
    /// `validate($content, $media_type)`.
    fn validate(&self, content: &[u8], media_type: &str) -> bool;
}

/// What `Pragma::enter()` returns, for `leave()`.
pub type PragmaState = Box<dyn Any + Send>;

/// `Pragma`.
pub trait Pragma: Send + Sync + fmt::Debug {
    /// `enter($context)`.
    fn enter(&self, context: &mut ValidationContext) -> Result<PragmaState, Error>;

    /// `leave($context, $data)`.
    fn leave(&self, context: &mut ValidationContext, data: PragmaState) -> Result<(), Error>;
}

/// `Variables`.
pub trait Variables: Send + Sync + fmt::Debug {
    /// `resolve($data, $path)`.
    fn resolve(&self, data: &Value, path: &[Key]) -> Value;
}
