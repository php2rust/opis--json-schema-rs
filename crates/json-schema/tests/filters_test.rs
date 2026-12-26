//! Upstream: opis/json-schema tests/FiltersTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the validator shares its parser, resolver and filters"
)]
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::ops::{to_float, to_int};
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_json_schema::errors::CallableError;

use crate::common;

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a filter callable"
)]
/// `function (string $value): bool { return strlen($value) % 2 === 1; }`.
fn odd_len(value: &Value, _args: &PhpArray) -> Result<bool, CallableError> {
    let Value::String(s) = value else {
        return Ok(false);
    };
    Ok(s.as_bytes().len() % 2 == 1)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a filter callable"
)]
/// `function (float $number, array $args): bool { return $number %
/// $args['divisor'] == $args['reminder']; }` (`%` works on integers).
fn modulo(value: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "PHP's % truncates its float operand"
    )]
    let number = to_float(value) as i64;
    let divisor = args.get(&"divisor".into()).map_or(0, to_int);
    let reminder = args.get(&"reminder".into()).map_or(0, to_int);
    if divisor == 0 {
        return Ok(false);
    }
    Ok(number % divisor == reminder)
}

#[test]
fn testValidations() {
    let validator = common::validator(common::no_options());
    // setUpBeforeClass()
    let filters = validator
        .parser()
        .filter_resolver()
        .expect("a filter resolver");
    filters.register_callable("string", "oddLen", Arc::new(odd_len));
    filters.register_callable("number", "modulo", Arc::new(modulo));
    common::validations("FiltersTest", &validator);
}
