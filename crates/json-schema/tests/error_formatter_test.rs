//! Upstream: opis/json-schema tests/ErrorFormatterTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]
#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test on bad test data"
)]

use std::fs;

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::compare;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_json_schema::error_formatter::{ErrorFormatter, Multiple, OutputMode};
use php2rs_opis_json_schema::{ValidationError, Validator, helper};

use crate::common;

fn get(object: &Value, name: &str) -> Option<Value> {
    match object {
        Value::Object(o) => o.properties().get(&name.into()).cloned(),
        _ => None,
    }
}

fn path(error: &ValidationError) -> Value {
    Value::Array(PhpArray::list(
        error.data().full_path().iter().map(Key::to_value),
    ))
}

fn callback_object(
    formatter: ErrorFormatter,
    error: &ValidationError,
    sub: Option<&[Value]>,
) -> Value {
    let mut object = PhpArray::new();
    object.insert("kwd", Value::from(error.keyword()));
    object.insert(
        "msg",
        Value::from(formatter.format_error_message(error, None)),
    );
    object.insert("path", path(error));
    object.insert("args", StdClass::object(error.args().clone()));
    if let Some(sub) = sub {
        object.insert("sub", Value::Array(PhpArray::list(sub.iter().cloned())));
    }
    StdClass::object(object)
}

/// `assertEquals()`: arrays and objects by key (in any order) and
/// value, scalars with `==`.
fn equals(expected: &Value, actual: &Value) -> bool {
    let entries = |value: &Value| match value {
        Value::Array(array) => Some((true, array.clone())),
        Value::Object(o) => Some((false, o.properties())),
        _ => None,
    };
    match (entries(expected), entries(actual)) {
        (Some((a_array, a)), Some((b_array, b))) => {
            a_array == b_array
                && a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|w| equals(v, w)))
        }
        (None, None) => compare::loose_equals(expected, actual),
        _ => false,
    }
}

/// `validationsProvider()`: (schema, data, errors, maxErrors, name) of
/// every test of `tests/data/errors/*.json`.
fn cases() -> Vec<(Value, Value, Value, i64, String, Value)> {
    let dir = common::data_dir("errors");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("the errors directory")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let mut list = Vec::new();
    for file in files {
        let Value::Array(groups) = common::decode_file(&file) else {
            continue;
        };
        for group in groups.values() {
            let max_errors = get(group, "maxErrors").map_or(1, |v| to_int(&v));
            let schema = get(group, "schema").unwrap_or_default();
            let skip_draft = get(group, "skipDraft").unwrap_or_default();
            let Some(Value::Array(tests)) = get(group, "tests") else {
                continue;
            };
            for test in tests.values() {
                let name = match get(test, "name") {
                    Some(Value::String(s)) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                    _ => String::new(),
                };
                list.push((
                    schema.clone(),
                    get(test, "data").unwrap_or_default(),
                    get(test, "errors").unwrap_or_default(),
                    get(test, "maxErrors").map_or(max_errors, |v| to_int(&v)),
                    name,
                    skip_draft.clone(),
                ));
            }
        }
    }
    list
}

#[test]
fn testFormatter() {
    let mut failures = Vec::new();
    let cases = cases();
    assert_ne!(cases.len(), 0);
    for (index, (schema, data, errors, max_errors, name, skip_draft)) in cases.iter().enumerate() {
        // setUp()
        let mut validator = Validator::default();
        let formatter = ErrorFormatter::new();
        let draft = Value::from(validator.parser().default_draft_version());
        let skip = match skip_draft {
            Value::String(_) => skip_draft.identical(&draft),
            Value::Array(list) => list.values().any(|d| compare::loose_equals(d, &draft)),
            _ => false,
        };
        if skip {
            continue;
        }
        validator.set_max_errors(*max_errors);
        let label = format!("#{index} {name}");

        let result = match validator.data_validation(data, schema, None, None, None, None) {
            Ok(result) => result,
            Err(e) => {
                failures.push(format!("{label}: throws {}", e.message()));
                continue;
            }
        };
        let Some(result) = result else {
            if !matches!(errors, Value::Null) {
                failures.push(format!("{label}: valid, errors expected"));
            }
            continue;
        };
        if !matches!(errors, Value::Object(_)) {
            failures.push(format!(
                "{label}: invalid ({}), no errors expected",
                result.message()
            ));
            continue;
        }

        let mut check = |what: &str, expected: Option<Value>, actual: Value| {
            if let Some(expected) = expected
                && !equals(&expected, &actual)
            {
                failures.push(format!("{what} format - {label}"));
            }
        };

        let nested =
            |error: &ValidationError, sub: &[Value]| callback_object(formatter, error, Some(sub));
        check(
            "Nested",
            get(errors, "nested"),
            formatter.format_nested(&result, Some(&nested)),
        );

        let flat = |error: &ValidationError| callback_object(formatter, error, None);
        check(
            "Flat",
            get(errors, "flat"),
            Value::Array(PhpArray::list(formatter.format_flat(&result, Some(&flat)))),
        );
        check(
            "Keyed",
            get(errors, "keyed"),
            StdClass::object(formatter.format_keyed(&result, Some(&flat), None)),
        );
        check(
            "Output",
            get(errors, "output"),
            helper::convert_assoc_array_to_object(&Value::Array(
                formatter.format_output(Some(&result), Some(OutputMode::Detailed)),
            )),
        );
        check(
            "Custom",
            get(errors, "custom"),
            StdClass::object(formatter.format(&result, Multiple::List, None, None)),
        );
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
