//! Port of opis/string 2.2.0: a string as an array of Unicode code points,
//! with case maps, search, replace and trim by code point.
//!
//! [`UnicodeString`] is `Opis\String\UnicodeString`; [`UnicodeError`]
//! stands for its three exception classes.
//!
//! Upstream: none

pub mod exception;
mod php;
pub mod unicode_string;

pub use exception::{AccessError, UnicodeError};
pub use unicode_string::{Invalid, Mode, Text, UnicodeString};
