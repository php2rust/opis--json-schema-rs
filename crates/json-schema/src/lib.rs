//! Port of opis/json-schema 2.6.3: JSON Schema validation (drafts 06,
//! 07, 2019-09 and 2020-12) with opis's extensions (`$filters`, `$data`,
//! `$slots`, `$map`, `$pragma`, URI templates in `$ref`) and its error
//! formatter.
//!
//! Upstream: none

pub mod error_formatter;
pub mod errors;
pub mod exceptions;
pub mod filters;
pub mod formats;
pub mod helper;
pub mod info;
pub mod json_pointer;
pub mod keyword_validators;
pub mod keywords;
pub mod parsers;
mod php;
pub mod pragmas;
pub mod resolvers;
pub mod schema;
pub mod schema_loader;
pub mod schemas;
pub mod uri;
pub mod validation_context;
pub mod validator;
pub mod variables;

pub use error_formatter::ErrorFormatter;
pub use errors::ValidationError;
pub use exceptions::{Error, SchemaException};
pub use json_pointer::JsonPointer;
pub use parsers::SchemaParser;
pub use schema::{Schema, SchemaRef};
pub use schema_loader::SchemaLoader;
pub use validation_context::ValidationContext;
pub use validator::{SchemaSource, StopAt, ValidationResult, Validator};
