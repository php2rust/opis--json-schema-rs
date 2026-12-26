//! Upstream: opis/json-schema tests/DataTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::value::Value;

use crate::common;

/// `DataTest::parserOptions()`.
fn data_options() -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("allowDataKeyword", Value::Bool(true));
    options
}

#[test]
fn testValidations() {
    common::validations("DataTest", &common::validator(data_options()));
}
