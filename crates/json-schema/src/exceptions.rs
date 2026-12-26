//! The exceptions: `SchemaException` (parse, keyword, pragma, duplicate
//! id and unresolved errors) and the errors the validator throws outside
//! that interface.
//!
//! Upstream: opis/json-schema src/Exceptions/SchemaException.php
//! Upstream: opis/json-schema src/Exceptions/ParseException.php
//! Upstream: opis/json-schema src/Exceptions/InvalidKeywordException.php
//! Upstream: opis/json-schema src/Exceptions/InvalidPragmaException.php
//! Upstream: opis/json-schema src/Exceptions/DuplicateSchemaIdException.php
//! Upstream: opis/json-schema src/Exceptions/UnresolvedException.php
//! Upstream: opis/json-schema src/Exceptions/UnresolvedReferenceException.php
//! Upstream: opis/json-schema src/Exceptions/UnresolvedFilterException.php
//! Upstream: opis/json-schema src/Exceptions/UnresolvedContentEncodingException.php
//! Upstream: opis/json-schema src/Exceptions/UnresolvedContentMediaTypeException.php

use std::{error, fmt};

use php2rs_compatibility_tools::value::value::{Thrown, Value};

use crate::info::{DataInfo, SchemaInfo};
use crate::schema::SchemaRef;
use crate::uri::Uri;

/// What a `ParseException` names besides its message.
#[derive(Debug, Clone)]
pub enum ParseKind {
    /// `ParseException`.
    Parse,
    /// `InvalidKeywordException`: the keyword.
    InvalidKeyword(String),
    /// `InvalidPragmaException`: the pragma (its keyword is `$pragma`).
    InvalidPragma(String),
}

/// What an `UnresolvedException` could not resolve.
#[derive(Debug, Clone)]
pub enum UnresolvedKind {
    /// `UnresolvedReferenceException`: the reference.
    Reference(String),
    /// `UnresolvedFilterException`: the filter and the data type.
    Filter {
        /// `getFilter()`.
        filter: String,
        /// `getType()`.
        type_: String,
    },
    /// `UnresolvedContentEncodingException`: the encoding.
    ContentEncoding(String),
    /// `UnresolvedContentMediaTypeException`: the media type.
    ContentMediaType(String),
}

/// A `SchemaException`.
#[derive(Debug, Clone)]
pub enum SchemaException {
    /// `ParseException` and its subclasses.
    Parse {
        /// The message.
        message: String,
        /// The class.
        kind: ParseKind,
        /// `schemaInfo()`.
        info: Option<Box<SchemaInfo>>,
    },
    /// `DuplicateSchemaIdException`.
    DuplicateSchemaId {
        /// `getId()`.
        id: Box<Uri>,
        /// `getData()`.
        data: Option<Value>,
    },
    /// `UnresolvedException` and its subclasses. The context is kept as
    /// the data it was at ([`DataInfo`]).
    Unresolved {
        /// The message.
        message: String,
        /// The class.
        kind: UnresolvedKind,
        /// `getSchema()`.
        schema: SchemaRef,
        /// The data of `getContext()`.
        data: Box<DataInfo>,
    },
}

impl SchemaException {
    /// `new ParseException($message, $info)`.
    pub fn parse(message: impl Into<String>, info: Option<SchemaInfo>) -> Self {
        Self::Parse {
            message: message.into(),
            kind: ParseKind::Parse,
            info: info.map(Box::new),
        }
    }

    /// `new InvalidKeywordException($message, $keyword, $info)`.
    pub fn invalid_keyword(
        message: impl Into<String>,
        keyword: impl Into<String>,
        info: Option<SchemaInfo>,
    ) -> Self {
        Self::Parse {
            message: message.into(),
            kind: ParseKind::InvalidKeyword(keyword.into()),
            info: info.map(Box::new),
        }
    }

    /// `new InvalidPragmaException($message, $pragma, $info)`.
    pub fn invalid_pragma(
        message: impl Into<String>,
        pragma: impl Into<String>,
        info: Option<SchemaInfo>,
    ) -> Self {
        Self::Parse {
            message: message.into(),
            kind: ParseKind::InvalidPragma(pragma.into()),
            info: info.map(Box::new),
        }
    }

    /// `new DuplicateSchemaIdException($id, $data)`.
    pub fn duplicate_schema_id(id: Uri, data: Option<Value>) -> Self {
        Self::DuplicateSchemaId {
            id: Box::new(id),
            data,
        }
    }

    /// An `UnresolvedException` subclass for `kind`.
    pub fn unresolved(kind: UnresolvedKind, schema: SchemaRef, data: DataInfo) -> Self {
        let message = match &kind {
            UnresolvedKind::Reference(r) => format!("Unresolved reference: {r}"),
            UnresolvedKind::Filter { filter, type_ } => {
                format!("Cannot resolve filter '{filter}' for type '{type_}'")
            }
            UnresolvedKind::ContentEncoding(e) => format!("Cannot resolve '{e}' content encoding"),
            UnresolvedKind::ContentMediaType(m) => {
                format!("Cannot resolve '{m}' content media type")
            }
        };
        Self::Unresolved {
            message,
            kind,
            schema,
            data: Box::new(data),
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::Parse { message, .. } | Self::Unresolved { message, .. } => message.clone(),
            Self::DuplicateSchemaId { id, .. } => format!("Duplicate schema id: {id}"),
        }
    }

    /// The short class name (`ParseException`, ...).
    pub const fn class_name(&self) -> &'static str {
        match self {
            Self::Parse { kind, .. } => match kind {
                ParseKind::Parse => "ParseException",
                ParseKind::InvalidKeyword(_) => "InvalidKeywordException",
                ParseKind::InvalidPragma(_) => "InvalidPragmaException",
            },
            Self::DuplicateSchemaId { .. } => "DuplicateSchemaIdException",
            Self::Unresolved { kind, .. } => match kind {
                UnresolvedKind::Reference(_) => "UnresolvedReferenceException",
                UnresolvedKind::Filter { .. } => "UnresolvedFilterException",
                UnresolvedKind::ContentEncoding(_) => "UnresolvedContentEncodingException",
                UnresolvedKind::ContentMediaType(_) => "UnresolvedContentMediaTypeException",
            },
        }
    }

    /// `keyword()` of an `InvalidKeywordException` (`$pragma` for an
    /// `InvalidPragmaException`).
    pub fn keyword(&self) -> Option<&str> {
        match self {
            Self::Parse {
                kind: ParseKind::InvalidKeyword(keyword),
                ..
            } => Some(keyword),
            Self::Parse {
                kind: ParseKind::InvalidPragma(_),
                ..
            } => Some("$pragma"),
            _ => None,
        }
    }

    /// `schemaInfo()` of a `ParseException`.
    pub fn schema_info(&self) -> Option<&SchemaInfo> {
        match self {
            Self::Parse { info, .. } => info.as_deref(),
            _ => None,
        }
    }
}

impl fmt::Display for SchemaException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl error::Error for SchemaException {}

/// Anything the validator throws.
#[derive(Debug, Clone)]
pub enum Error {
    /// A `SchemaException`.
    Schema(SchemaException),
    /// `\InvalidArgumentException` (`Invalid schema`, `Invalid uri`).
    InvalidArgument(String),
    /// `\RuntimeException` (`Schema not found: ...`).
    Runtime(String),
    /// An exception from a filter, format or other user callable.
    Thrown(Thrown),
}

impl Error {
    /// `getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::Schema(e) => e.message(),
            Self::InvalidArgument(m) | Self::Runtime(m) => m.clone(),
            Self::Thrown(t) => String::from_utf8_lossy(t.message.as_bytes()).into_owned(),
        }
    }

    /// `$e instanceof SchemaException`.
    pub const fn is_schema_exception(&self) -> bool {
        matches!(self, Self::Schema(_))
    }
}

impl From<SchemaException> for Error {
    fn from(e: SchemaException) -> Self {
        Self::Schema(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl error::Error for Error {}
