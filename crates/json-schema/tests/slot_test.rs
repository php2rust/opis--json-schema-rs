//! Upstream: opis/json-schema tests/SlotTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use crate::common;

#[test]
fn testValidations() {
    common::validations("SlotTest", &common::validator(common::no_options()));
}
