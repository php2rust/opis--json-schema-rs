//! An unofficial Rust port of [opis/uri](https://github.com/opis/uri) 1.2.0: RFC
//! 3986 URIs (parse, validate, resolve, normalize), RFC 6570 URI templates and
//! RFC 3492 Punycode.
//!
//! ```
//! use php2rs_compatibility_tools::value::{PhpArray, Value};
//! use php2rs_opis_uri::{Uri, UriTemplate};
//!
//! let base = Uri::create("https://example.com/docs/a/b.html", true).expect("a valid URI");
//! assert_eq!(base.host(), Some("example.com"));
//! assert_eq!(
//!     base.resolve_ref("../c.html?x=1", true).to_string(),
//!     "https://example.com/docs/c.html?x=1"
//! );
//!
//! let mut variables = PhpArray::new();
//! variables.insert("id", Value::from("a b"));
//! let template = UriTemplate::new("https://example.com/users/{id}");
//! assert_eq!(template.resolve(&variables)?, "https://example.com/users/a%20b");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The [list of differences from PHP][differences] is in the repository.
//!
//! [differences]: https://github.com/php2rust/opis--json-schema-rs/blob/main/docs/differences.md
//!
//! Upstream: none

mod php;
pub mod punycode;
pub mod uri;
pub mod uri_template;

pub use punycode::{Punycode, PunycodeError};
pub use uri::{Components, Uri, UriRef};
pub use uri_template::{TemplateError, UriTemplate};
