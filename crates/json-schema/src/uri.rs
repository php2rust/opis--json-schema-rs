//! `Opis\JsonSchema\Uri`: opis/uri's `Uri` with `parse()` (optional
//! empty fragment), `merge()` and an optional normalization of every new
//! URI. `jsonSerialize()` is the string form ([`std::fmt::Display`]).
//!
//! Upstream: opis/json-schema src/Uri.php

use std::sync::atomic::{AtomicBool, Ordering};

pub use php2rs_opis_uri::{Components, Uri, UriRef};

/// `Uri::$useNormalizedComponents`.
static USE_NORMALIZED_COMPONENTS: AtomicBool = AtomicBool::new(false);

/// `Uri::useNormalizedComponents($value)`.
pub fn use_normalized_components(value: bool) {
    USE_NORMALIZED_COMPONENTS.store(value, Ordering::Relaxed);
}

/// `new Uri($components)`.
pub fn new(components: Components) -> Uri {
    if USE_NORMALIZED_COMPONENTS.load(Ordering::Relaxed) {
        Uri::new(Uri::normalize_components(components))
    } else {
        Uri::new(components)
    }
}

/// `Uri::parse($uri, $ensure_fragment)`.
pub fn parse(uri: &str, ensure_fragment: bool) -> Option<Uri> {
    let parsed = if ensure_fragment && !uri.contains('#') {
        Uri::create(&format!("{uri}#"), false)
    } else {
        Uri::create(uri, false)
    }?;
    Some(new(parsed.components().clone()))
}

/// `Uri::merge($uri, $base, $ensure_fragment)`.
pub fn merge<'a, 'b>(
    uri: impl Into<UriRef<'a>>,
    base: impl Into<UriRef<'b>>,
    ensure_fragment: bool,
) -> Option<Uri> {
    let mut uri = Uri::resolve_components(uri)?;
    if ensure_fragment && uri.fragment.is_none() {
        uri.fragment = Some(String::new());
    }
    match Uri::resolve_components(base) {
        Some(base) if !base.is_empty() => Some(new(Uri::merge_components(uri, base, false))),
        _ => Some(new(uri)),
    }
}

/// `$uri->resolveRef($ref)` on a json-schema `Uri`.
pub fn resolve_ref<'a>(base: &Uri, reference: impl Into<UriRef<'a>>) -> Uri {
    new(base.resolve_ref(reference, false).components().clone())
}
