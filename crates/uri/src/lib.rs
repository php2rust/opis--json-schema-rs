//! Port of opis/uri 1.2.0: RFC 3986 URIs (parse, validate, resolve,
//! normalize), RFC 6570 URI templates and RFC 3492 Punycode.
//!
//! Upstream: none

mod php;
pub mod punycode;
pub mod uri;
pub mod uri_template;

pub use punycode::{Punycode, PunycodeError};
pub use uri::{Components, Uri, UriRef};
pub use uri_template::{TemplateError, UriTemplate};
