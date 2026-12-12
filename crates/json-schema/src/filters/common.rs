//! `CommonFilters`: the `regex` and `equals` filters.
//!
//! Upstream: opis/json-schema src/Filters/CommonFilters.php

use php_value::array::PhpArray;
use php_value::value::Value;

use crate::errors::CallableError;
use crate::php;

/// `CommonFilters::Regex($value, $args)`: whether the string matches
/// `$args['pattern']` (false for a pattern that does not compile).
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a filter callable"
)]
pub fn regex(value: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let Some(Value::String(pattern)) = args.get(&"pattern".into()) else {
        return Ok(false);
    };
    Ok(php::preg_match(pattern.as_bytes(), php::string_of(value).as_bytes()).unwrap_or(false))
}

/// `CommonFilters::Equals($value, $args)`: `$value == $args['value']`, or
/// `===` with a truthy `$args['strict']`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a filter callable"
)]
pub fn equals(value: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let Some(expected) = args.get(&"value".into()) else {
        return Ok(false);
    };
    let strict = args.get(&"strict".into()).is_some_and(Value::is_truthy);
    Ok(if strict {
        value.identical(expected)
    } else {
        php::loose_equals(value, expected)
    })
}
