//! The official JSON Schema test suite (`tests/data/official`) with a
//! compliant validator.
//!
//! Upstream: opis/json-schema tests/AbstractOfficialDraftTest.php
#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test on bad test data"
)]

use std::fs;

use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_json_schema::{Error, StopAt, Validator, uri};

use crate::common;

/// `setUpBeforeClass()`: a `CompliantValidator` whose resolver maps the
/// draft and remote URIs to the suite's files.
fn validator() -> Validator {
    let validator = Validator::compliant(None, 1, StopAt::FirstError);
    let resolver = validator.resolver().expect("a resolver");
    let drafts = common::data_dir("official/drafts");
    let remotes = common::data_dir("official/remotes");
    resolver
        .register_prefix("http://json-schema.org/", &drafts.to_string_lossy())
        .register_prefix("https://json-schema.org/", &drafts.to_string_lossy())
        .register_prefix("http://localhost:1234/", &remotes.to_string_lossy());
    validator
}

fn get(object: &Value, name: &str) -> Option<Value> {
    match object {
        Value::Object(o) => o.properties().get(&name.into()).cloned(),
        _ => None,
    }
}

fn text(value: Option<Value>) -> String {
    match value {
        Some(Value::String(s)) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        _ => String::new(),
    }
}

/// `doValidation()` for each case of `getData($dir)`; the failures.
fn run(validator: &Validator, draft: &str, dir: &str, failures: &mut Vec<String>) {
    let dir = common::data_dir(&format!("official/tests/draft{draft}/{dir}"));
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("the suite directory")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for file in files {
        let name = file
            .file_name()
            .map_or_default(|n| n.to_string_lossy().into_owned());
        let Value::Array(groups) = common::decode_file(&file) else {
            continue;
        };
        for group in groups.values() {
            let Some(Value::Array(tests)) = get(group, "tests") else {
                continue;
            };
            if get(group, "skip").is_some_and(|s| s.is_truthy()) {
                continue;
            }
            let schema = get(group, "schema").unwrap_or_default();
            let description = text(get(group, "description"));
            let mut clean = true;
            for test in tests.values() {
                if get(test, "skip").is_some_and(|s| s.is_truthy()) {
                    continue;
                }
                let data = get(test, "data").unwrap_or_default();
                let valid = get(test, "valid").is_some_and(|v| v.is_truthy());
                let comment = text(get(test, "description"));
                if clean {
                    validator.loader().clear_cache();
                }
                clean = false;
                let label = format!("{name} -> {description}: {comment}");
                match validator.data_validation(&data, &schema, None, None, None, Some(draft)) {
                    Err(Error::Schema(e)) => {
                        if valid {
                            failures.push(format!("{label} (SchemaException: {})", e.message()));
                        }
                    }
                    Err(e) => failures.push(format!("{label} (throws {})", e.message())),
                    Ok(None) if !valid => {
                        failures.push(format!("{label} (valid, expected invalid)"));
                    }
                    Ok(Some(e)) if valid => {
                        failures.push(format!(
                            "{label} (invalid: {}, expected valid)",
                            e.message()
                        ));
                    }
                    Ok(_) => {}
                }
            }
        }
    }
}

fn assert_none(failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `testSelf()`: the draft's meta schema validates itself.
pub fn test_self(draft: &str) {
    let validator = validator();
    let uri = if matches!(draft, "06" | "07") {
        format!("http://json-schema.org/draft-{draft}/schema#")
    } else {
        format!("https://json-schema.org/draft/{draft}/schema#")
    };
    let uri = uri::parse(&uri, false).expect("a URI");
    let schema = validator
        .loader()
        .load_schema_by_id(&uri)
        .expect("no exception")
        .expect("the meta schema");
    let data = schema.info().data().clone();
    let result = validator
        .schema_validation(&data, &schema, None, None)
        .expect("no exception");
    assert!(
        result.is_none(),
        "{:?}",
        result.map(|e| e.message().to_owned())
    );
}

/// `testBasic()` for every case of `basicDataProvider()`.
pub fn test_basic(draft: &str) {
    let validator = validator();
    let mut failures = Vec::new();
    run(&validator, draft, "", &mut failures);
    assert_none(&failures);
}

/// `testOptional()` for every case of `optionalDataProvider()`.
pub fn test_optional(draft: &str) {
    let validator = validator();
    let mut failures = Vec::new();
    run(&validator, draft, "optional/", &mut failures);
    run(&validator, draft, "optional/format/", &mut failures);
    assert_none(&failures);
}
