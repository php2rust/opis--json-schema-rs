//! Upstream: opis/json-schema tests/MapperTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use crate::common;

#[test]
fn testValidations() {
    common::validations("MapperTest", &common::validator(common::no_options()));
}
