//! The exceptions of opis/string: one enum, one variant per class.
//!
//! Upstream: opis/string src/Exception/UnicodeException.php
//! Upstream: opis/string src/Exception/InvalidStringException.php
//! Upstream: opis/string src/Exception/InvalidCodePointException.php

use std::error::Error;
use std::fmt;

/// `UnicodeException` and its subclasses. Each is a `RuntimeException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnicodeError {
    /// `new UnicodeException($message)`.
    Unicode(String),
    /// `InvalidStringException`: the string is not valid UTF-8 at
    /// `offset` (a byte offset).
    InvalidString {
        /// `string()`: the whole string.
        string: Vec<u8>,
        /// `offset()`.
        offset: i64,
    },
    /// `InvalidCodePointException`: `codePoint()`.
    InvalidCodePoint(i64),
}

impl UnicodeError {
    /// The PHP class name (without namespace).
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Unicode(_) => "UnicodeException",
            Self::InvalidString { .. } => "InvalidStringException",
            Self::InvalidCodePoint(_) => "InvalidCodePointException",
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Unicode(message) => message.clone(),
            Self::InvalidString { offset, .. } => {
                format!("Invalid UTF-8 string at offset {offset}")
            }
            Self::InvalidCodePoint(_) => "Invalid code point".to_owned(),
        }
    }
}

impl fmt::Display for UnicodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl Error for UnicodeError {}

/// The errors of `UnicodeString`'s array access (`$str($i)`,
/// `$str[$i]`, `unset($str[$i])`), which are not `UnicodeException`s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessError {
    /// `OutOfBoundsException("Undefined offset: {$offset}")`.
    OutOfBounds(i64),
    /// `RuntimeException("Invalid operation")` from `offsetUnset()`.
    InvalidOperation,
}

impl AccessError {
    /// The PHP class name.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::OutOfBounds(_) => "OutOfBoundsException",
            Self::InvalidOperation => "RuntimeException",
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::OutOfBounds(offset) => format!("Undefined offset: {offset}"),
            Self::InvalidOperation => "Invalid operation".to_owned(),
        }
    }
}

impl fmt::Display for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl Error for AccessError {}
