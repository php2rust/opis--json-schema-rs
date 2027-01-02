//! A Rust port of [opis/string](https://github.com/opis/string) 2.2.0: a
//! string as a list of Unicode code points, with the case maps, search,
//! replace and trim of the PHP package.
//!
//! ```
//! use php2rs_opis_string::{Mode, UnicodeError, UnicodeString};
//!
//! # fn main() -> Result<(), UnicodeError> {
//! let text = UnicodeString::from("Crème Brûlée", None, Mode::KeepCase)?;
//!
//! assert_eq!(text.length(), 12);
//! assert_eq!(text.to_upper(), "CRÈME BRÛLÉE");
//! assert_eq!(text.to_ascii(), "Creme Brulee");
//! assert_eq!(text.substring(0, Some(5)), "Crème");
//! assert!(text.starts_with("crème", true)?);
//! # Ok(())
//! # }
//! ```
//!
//! [`UnicodeString`] is PHP's `Opis\String\UnicodeString`. Its methods have
//! the names of the PHP class in Rust's spelling: `toUpper()` is
//! `to_upper()`. An argument that PHP takes as a string, a `UnicodeString` or
//! an array is a [`Text`]. [`UnicodeError`] is one enum for the exceptions of
//! the package.
//!
//! Offsets and lengths count code points, not bytes and not the characters a
//! reader sees: an `e` with a combining accent has length 2.
//!
//! The [list of differences from PHP][differences] is in the repository.
//!
//! [differences]: https://github.com/php2rust/opis--json-schema-rs/blob/main/docs/differences.md
//!
//! Upstream: none

pub mod exception;
mod php;
pub mod unicode_string;

pub use exception::{AccessError, UnicodeError};
pub use unicode_string::{Invalid, Mode, Text, UnicodeString};
