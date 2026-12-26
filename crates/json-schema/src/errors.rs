//! `ValidationError` (a failed keyword, its data, arguments and sub
//! errors), `ErrorContainer` (errors up to a maximum) and `CustomError`
//! (thrown by filters and formats for their own message).
//!
//! Upstream: opis/json-schema src/Errors/ValidationError.php
//! Upstream: opis/json-schema src/Errors/ErrorContainer.php
//! Upstream: opis/json-schema src/Errors/CustomError.php

use std::{error, fmt};

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::value::Thrown;

use crate::exceptions;
use crate::info::DataInfo;
use crate::schema::SchemaRef;

/// `ValidationError`.
#[derive(Debug, Clone)]
pub struct ValidationError {
    keyword: String,
    schema: SchemaRef,
    data: DataInfo,
    message: String,
    args: PhpArray,
    sub_errors: Vec<Self>,
}

impl ValidationError {
    /// `new ValidationError($keyword, $schema, $data, $message, $args,
    /// $subErrors)`.
    pub fn new(
        keyword: impl Into<String>,
        schema: SchemaRef,
        data: DataInfo,
        message: impl Into<String>,
        args: PhpArray,
        sub_errors: Vec<Self>,
    ) -> Self {
        Self {
            keyword: keyword.into(),
            schema,
            data,
            message: message.into(),
            args,
            sub_errors,
        }
    }

    /// `keyword()`.
    pub fn keyword(&self) -> &str {
        &self.keyword
    }

    /// `schema()`.
    pub const fn schema(&self) -> &SchemaRef {
        &self.schema
    }

    /// `data()`.
    pub const fn data(&self) -> &DataInfo {
        &self.data
    }

    /// `args()`.
    pub const fn args(&self) -> &PhpArray {
        &self.args
    }

    /// `message()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `subErrors()`.
    pub fn sub_errors(&self) -> &[Self] {
        &self.sub_errors
    }
}

impl fmt::Display for ValidationError {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// `ErrorContainer`.
#[derive(Debug, Clone)]
pub struct ErrorContainer {
    max_errors: i64,
    errors: Vec<ValidationError>,
}

impl ErrorContainer {
    /// `new ErrorContainer($max_errors)`: a negative maximum is unlimited,
    /// 0 is 1.
    pub const fn new(max_errors: i64) -> Self {
        let max_errors = if max_errors < 0 {
            i64::MAX
        } else if max_errors == 0 {
            1
        } else {
            max_errors
        };
        Self {
            max_errors,
            errors: Vec::new(),
        }
    }

    /// `maxErrors()`.
    pub const fn max_errors(&self) -> i64 {
        self.max_errors
    }

    /// `add($error)`.
    pub fn add(&mut self, error: ValidationError) -> &mut Self {
        self.errors.push(error);
        self
    }

    /// `all()`.
    pub fn all(&self) -> &[ValidationError] {
        &self.errors
    }

    /// The errors, consumed.
    pub fn into_all(self) -> Vec<ValidationError> {
        self.errors
    }

    /// `first()`.
    pub fn first(&self) -> Option<&ValidationError> {
        self.errors.first()
    }

    /// `isFull()`.
    pub fn is_full(&self) -> bool {
        i64::try_from(self.errors.len()).unwrap_or(i64::MAX) >= self.max_errors
    }

    /// `isEmpty()`.
    pub const fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    /// `count()`.
    pub const fn count(&self) -> usize {
        self.errors.len()
    }
}

/// `CustomError`: a filter or format failure with its own message and
/// arguments.
#[derive(Debug, Clone)]
pub struct CustomError {
    message: String,
    args: PhpArray,
}

impl CustomError {
    /// `new CustomError($message, $args)`.
    pub fn new(message: impl Into<String>, args: PhpArray) -> Self {
        Self {
            message: message.into(),
            args,
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getArgs()`.
    pub const fn args(&self) -> &PhpArray {
        &self.args
    }
}

impl fmt::Display for CustomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl error::Error for CustomError {}

/// What a filter or format callable throws: a [`CustomError`] (a failed
/// check with its message) or any other exception.
#[derive(Debug, Clone)]
pub enum CallableError {
    /// `CustomError`.
    Custom(CustomError),
    /// Any other exception: it reaches the caller of the validator.
    Thrown(Thrown),
    /// An exception of this library (a built-in filter loading a schema).
    Error(Box<exceptions::Error>),
}

impl From<CustomError> for CallableError {
    fn from(e: CustomError) -> Self {
        Self::Custom(e)
    }
}
