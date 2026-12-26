//! `Validator` (validates data against a schema given as data, a URI or
//! a loaded schema), `CompliantValidator` (a validator with only the
//! standard keywords) and `ValidationResult`.
//!
//! Upstream: opis/json-schema src/Validator.php
//! Upstream: opis/json-schema src/CompliantValidator.php
//! Upstream: opis/json-schema src/ValidationResult.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;

use crate::errors::ValidationError;
use crate::exceptions::Error;
use crate::parsers::SchemaParser;
use crate::php;
use crate::resolvers::SchemaResolver;
use crate::schema::{SchemaRef, SchemaValidate};
use crate::schema_loader::SchemaLoader;
use crate::uri::{self, Uri};
use crate::validation_context::{SlotValue, ValidationContext};

/// A schema given to [`Validator::validate`]: data (a JSON string, a URI
/// string, a boolean or a `stdClass`), a URI or a loaded schema.
#[derive(Debug, Clone)]
pub enum SchemaSource {
    /// A PHP value.
    Value(Value),
    /// A `Uri`.
    Uri(Uri),
    /// A `Schema`.
    Schema(SchemaRef),
}

impl From<Value> for SchemaSource {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

impl From<&str> for SchemaSource {
    fn from(value: &str) -> Self {
        Self::Value(Value::from(value))
    }
}

impl From<bool> for SchemaSource {
    fn from(value: bool) -> Self {
        Self::Value(Value::Bool(value))
    }
}

impl From<Uri> for SchemaSource {
    fn from(value: Uri) -> Self {
        Self::Uri(value)
    }
}

impl From<SchemaRef> for SchemaSource {
    fn from(value: SchemaRef) -> Self {
        Self::Schema(value)
    }
}

/// The slots given to a validator: name => a URI string, a boolean, a
/// `stdClass`, a `Uri` or a `Schema` ([`SchemaSource`]).
pub type SlotsInput = Vec<(Key, SchemaSource)>;

/// `ValidationResult`.
#[derive(Debug, Clone)]
pub struct ValidationResult {
    error: Option<ValidationError>,
}

impl ValidationResult {
    /// `new ValidationResult($error)`.
    pub const fn new(error: Option<ValidationError>) -> Self {
        Self { error }
    }

    /// `error()`.
    pub const fn error(&self) -> Option<&ValidationError> {
        self.error.as_ref()
    }

    /// `isValid()`.
    pub const fn is_valid(&self) -> bool {
        self.error.is_none()
    }

    /// `hasError()`.
    pub const fn has_error(&self) -> bool {
        self.error.is_some()
    }
}

impl fmt::Display for ValidationResult {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error
            .as_ref()
            .map_or(Ok(()), |error| f.write_str(error.message()))
    }
}

/// `CompliantValidator::COMPLIANT_OPTIONS`.
const COMPLIANT_OPTIONS: [(&str, bool); 16] = [
    ("allowFilters", false),
    ("allowFormats", true),
    ("allowMappers", false),
    ("allowTemplates", false),
    ("allowGlobals", false),
    ("allowDefaults", false),
    ("allowSlots", false),
    ("allowKeywordValidators", false),
    ("allowPragmas", false),
    ("allowDataKeyword", false),
    ("allowKeywordsAlongsideRef", false),
    ("allowUnevaluated", true),
    ("allowRelativeJsonPointerInRef", false),
    ("allowExclusiveMinMaxAsBool", false),
    ("keepDependenciesKeyword", false),
    ("keepAdditionalItemsKeyword", false),
];

/// When to stop collecting errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopAt {
    /// `$stop_at_first_error = true`.
    FirstError,
    /// `$stop_at_first_error = false`.
    MaxErrors,
}

/// `Validator`.
#[derive(Debug, Clone)]
pub struct Validator {
    loader: Arc<SchemaLoader>,
    max_errors: i64,
    stop_at_first_error: bool,
}

impl Default for Validator {
    fn default() -> Self {
        Self::new(None, 1, StopAt::FirstError)
    }
}

impl Validator {
    /// `new Validator($loader, $max_errors, $stop_at_first_error)`.
    pub fn new(loader: Option<Arc<SchemaLoader>>, max_errors: i64, stop: StopAt) -> Self {
        let loader = loader.unwrap_or_else(|| {
            Arc::new(SchemaLoader::new(
                Some(Arc::new(SchemaParser::default())),
                Some(Arc::new(SchemaResolver::new())),
                true,
            ))
        });
        Self {
            loader,
            max_errors,
            stop_at_first_error: stop == StopAt::FirstError,
        }
    }

    /// `new CompliantValidator($loader, $max_errors,
    /// $stop_at_first_error)`: a validator whose parser has the
    /// compliant options.
    pub fn compliant(loader: Option<Arc<SchemaLoader>>, max_errors: i64, stop: StopAt) -> Self {
        let validator = Self::new(loader, max_errors, stop);
        // Set parser options
        let parser = validator.parser();
        for (name, value) in COMPLIANT_OPTIONS {
            parser.set_option(name, Value::Bool(value));
        }
        validator
    }

    /// `validate($data, $schema, $globals, $slots)`.
    ///
    /// # Errors
    ///
    /// `Invalid schema` for a schema that is not a boolean or an object,
    /// `Schema not found: ...` for a URI that does not resolve, and what
    /// validation throws.
    pub fn validate(
        &self,
        data: &Value,
        schema: impl Into<SchemaSource>,
        globals: Option<PhpArray>,
        slots: Option<SlotsInput>,
    ) -> Result<ValidationResult, Error> {
        let mut schema = schema.into();
        if let SchemaSource::Value(Value::String(s)) = &schema {
            let text = php::text(s.as_bytes());
            schema = uri::parse(&text, true).map_or_else(
                || SchemaSource::Value(php::json_decode(s.as_bytes()).unwrap_or_default()),
                SchemaSource::Uri,
            );
        }

        let error = match schema {
            SchemaSource::Value(value @ (Value::Bool(_) | Value::Object(_))) => {
                self.data_validation(data, &value, globals, slots, None, None)?
            }
            SchemaSource::Uri(uri) => self.uri_validation(data, &uri, globals, slots)?,
            SchemaSource::Schema(schema) => {
                self.schema_validation(data, &schema, globals, slots)?
            }
            SchemaSource::Value(_) => {
                return Err(Error::InvalidArgument("Invalid schema".to_owned()));
            }
        };

        Ok(ValidationResult::new(error))
    }

    /// `uriValidation($data, $uri, $globals, $slots)`.
    ///
    /// # Errors
    ///
    /// `Schema not found: ...` and what validation throws.
    pub fn uri_validation(
        &self,
        data: &Value,
        uri: &Uri,
        globals: Option<PhpArray>,
        slots: Option<SlotsInput>,
    ) -> Result<Option<ValidationError>, Error> {
        let uri = if uri.fragment().is_none() {
            uri::merge(uri, None::<&Uri>, true).unwrap_or_else(|| uri.clone())
        } else {
            uri.clone()
        };

        let Some(schema) = self.loader.load_schema_by_id(&uri)? else {
            return Err(Error::Runtime(format!("Schema not found: {uri}")));
        };

        self.schema_validation(data, &schema, globals, slots)
    }

    /// `uriValidation($data, $uri, ...)` with a URI string.
    ///
    /// # Errors
    ///
    /// `Invalid uri`, `Schema not found: ...` and what validation throws.
    pub fn uri_string_validation(
        &self,
        data: &Value,
        uri: &str,
        globals: Option<PhpArray>,
        slots: Option<SlotsInput>,
    ) -> Result<Option<ValidationError>, Error> {
        let Some(uri) = uri::parse(uri, true) else {
            return Err(Error::InvalidArgument("Invalid uri".to_owned()));
        };
        self.uri_validation(data, &uri, globals, slots)
    }

    /// `dataValidation($data, $schema, $globals, $slots, $id, $draft)`.
    ///
    /// # Errors
    ///
    /// `Invalid schema` and what loading and validation throw.
    pub fn data_validation(
        &self,
        data: &Value,
        schema: &Value,
        globals: Option<PhpArray>,
        slots: Option<SlotsInput>,
        id: Option<&str>,
        draft: Option<&str>,
    ) -> Result<Option<ValidationError>, Error> {
        let decoded;
        let schema = match schema {
            Value::String(json) => {
                decoded = php::json_decode(json.as_bytes()).unwrap_or_default();
                &decoded
            }
            other => other,
        };

        let schema = match schema {
            Value::Bool(true) => return Ok(None),
            Value::Bool(false) => self.loader.load_boolean_schema(false, id, draft)?,
            Value::Object(_) => self.loader.load_object_schema(schema, id, draft)?,
            _ => return Err(Error::InvalidArgument("Invalid schema".to_owned())),
        };

        self.schema_validation(data, &schema, globals, slots)
    }

    /// `schemaValidation($data, $schema, $globals, $slots)`.
    ///
    /// # Errors
    ///
    /// What validation throws.
    pub fn schema_validation(
        &self,
        data: &Value,
        schema: &SchemaRef,
        globals: Option<PhpArray>,
        slots: Option<SlotsInput>,
    ) -> Result<Option<ValidationError>, Error> {
        let mut context = self.create_context(data, globals, slots)?;
        schema.validate(&mut context)
    }

    /// `createContext($data, $globals, $slots)`.
    ///
    /// # Errors
    ///
    /// What loading the slots throws.
    pub fn create_context(
        &self,
        data: &Value,
        globals: Option<PhpArray>,
        slots: Option<SlotsInput>,
    ) -> Result<ValidationContext, Error> {
        let slots = match slots {
            Some(slots) if !slots.is_empty() => Some(self.parse_slots(slots)?),
            _ => None,
        };

        ValidationContext::new(
            data.clone(),
            Arc::clone(&self.loader),
            None,
            globals.unwrap_or_default(),
            slots,
            self.max_errors,
            self.stop_at_first_error,
        )
    }

    /// `parser()`.
    pub fn parser(&self) -> Arc<SchemaParser> {
        self.loader.parser()
    }

    /// `setParser($parser)`.
    pub fn set_parser(&mut self, parser: Arc<SchemaParser>) -> &mut Self {
        self.loader.set_parser(parser);
        self
    }

    /// `resolver()`.
    pub fn resolver(&self) -> Option<Arc<SchemaResolver>> {
        self.loader.resolver()
    }

    /// `setResolver($resolver)`.
    pub fn set_resolver(&mut self, resolver: Option<Arc<SchemaResolver>>) -> &mut Self {
        self.loader.set_resolver(resolver);
        self
    }

    /// `loader()`.
    pub const fn loader(&self) -> &Arc<SchemaLoader> {
        &self.loader
    }

    /// `setLoader($loader)`.
    pub fn set_loader(&mut self, loader: Arc<SchemaLoader>) -> &mut Self {
        self.loader = loader;
        self
    }

    /// `getMaxErrors()`.
    pub const fn max_errors(&self) -> i64 {
        self.max_errors
    }

    /// `setMaxErrors($max_errors)`.
    pub const fn set_max_errors(&mut self, max_errors: i64) -> &mut Self {
        self.max_errors = max_errors;
        self
    }

    /// `getStopAtFirstError()`.
    pub const fn stop_at_first_error(&self) -> bool {
        self.stop_at_first_error
    }

    /// `setStopAtFirstError($stop)`.
    pub const fn set_stop_at_first_error(&mut self, stop: StopAt) -> &mut Self {
        self.stop_at_first_error = matches!(stop, StopAt::FirstError);
        self
    }

    /// `parseSlots($slots)`: string names only; URI strings and URIs are
    /// loaded by id, booleans as boolean schemas; what is not an object
    /// then is dropped.
    fn parse_slots(&self, slots: SlotsInput) -> Result<Vec<(Key, SlotValue)>, Error> {
        let mut parsed = Vec::with_capacity(slots.len());
        for (name, value) in slots {
            if !matches!(name, Key::Str(_)) {
                continue;
            }
            let value = match value {
                SchemaSource::Value(Value::String(s)) => {
                    match uri::parse(&php::text(s.as_bytes()), true) {
                        Some(uri) => self.loader.load_schema_by_id(&uri)?.map(SlotValue::Schema),
                        None => None,
                    }
                }
                SchemaSource::Uri(uri) => {
                    self.loader.load_schema_by_id(&uri)?.map(SlotValue::Schema)
                }
                SchemaSource::Value(Value::Bool(b)) => Some(SlotValue::Schema(
                    self.loader.load_boolean_schema(b, None, None)?,
                )),
                SchemaSource::Value(object @ Value::Object(_)) => Some(SlotValue::Object(object)),
                SchemaSource::Schema(schema) => Some(SlotValue::Schema(schema)),
                SchemaSource::Value(_) => None,
            };
            if let Some(value) = value {
                parsed.push((name, value));
            }
        }
        Ok(parsed)
    }
}
