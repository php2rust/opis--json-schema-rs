//! What the tests share: the data directory, `json_decode()`, the
//! validator `AbstractTest::validator()` builds, and the recorded
//! `AbstractTest::testValidations()` cases.
//!
//! Upstream: opis/json-schema tests/AbstractTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the validator shares its parser, resolver and filters"
)]
#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test on bad test data"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::value::Value;
use php2rs_compatibility_tools::value::{json, ops};
use php2rs_opis_json_schema::parsers::schema_parser::Resolvers;
use php2rs_opis_json_schema::resolvers::SchemaResolver;
use php2rs_opis_json_schema::validator::{SchemaSource, SlotsInput};
use php2rs_opis_json_schema::{Error, SchemaLoader, SchemaParser, Validator};
use serde_json::Value as Json;

/// `tests/data/...`.
pub fn data_dir(sub: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(sub)
}

/// `json_decode($json, false)` of a test file.
pub fn decode_file(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    json::decode_object(&bytes, 512, false)
        .unwrap_or_else(|e| panic!("{}: {}", path.display(), e.message()))
}

/// `AbstractTest::validator()` with the class's parser options: a
/// resolver of `file:///` URIs to `tests/data/schemas`.
pub fn validator(options: PhpArray) -> Validator {
    let resolver = SchemaResolver::new();
    let dir = data_dir("schemas");
    resolver.register_protocol_dir("file", "", Some(&dir.to_string_lossy()));
    let parser = SchemaParser::new(Resolvers::default(), options, None);
    let loader = SchemaLoader::new(Some(Arc::new(parser)), Some(Arc::new(resolver)), true);
    Validator::new(
        Some(Arc::new(loader)),
        1,
        php2rs_opis_json_schema::StopAt::FirstError,
    )
}

/// One recorded case: the provider row and PHP's answer by draft.
struct Case {
    row: Vec<Value>,
    results: BTreeMap<String, String>,
}

fn recorded() -> &'static serde_json::Map<String, Json> {
    static RECORDED: OnceLock<serde_json::Map<String, Json>> = OnceLock::new();
    RECORDED.get_or_init(|| {
        let text =
            fs::read_to_string(data_dir("json_schema_validations.json")).expect("recorded vectors");
        match serde_json::from_str(&text).expect("valid JSON") {
            Json::Object(map) => map,
            _ => panic!("recorded vectors are not an object"),
        }
    })
}

fn cases(class: &str) -> Vec<Case> {
    let mut classes = Classes::new();
    classes.allow("stdClass");
    let constants = Registry::default();
    let Some(Json::Array(list)) = recorded().get(class) else {
        panic!("no recorded cases for {class}");
    };
    list.iter()
        .map(|case| {
            let args = case["args"].as_str().expect("args");
            let Some(Value::Array(row)) = unserialize(args.as_bytes(), &classes, &constants) else {
                panic!("{args} does not unserialize");
            };
            let results = case["results"]
                .as_object()
                .expect("results")
                .iter()
                .map(|(draft, answer)| {
                    (
                        draft.clone(),
                        answer.as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect();
            Case {
                row: row.values().cloned().collect(),
                results,
            }
        })
        .collect()
}

/// PHP's answer for a result, in the recorder's words (an exception is
/// only told apart as a `SchemaException` or not).
fn answer(result: &Result<Option<php2rs_opis_json_schema::ValidationError>, Error>) -> String {
    match result {
        Ok(None) => "valid".to_owned(),
        Ok(Some(_)) => "invalid".to_owned(),
        Err(Error::Schema(e)) => format!("throws {} (SchemaException)", e.class_name()),
        Err(e) => format!("throws {e:?}"),
    }
}

const fn recorded_answer(answer: &str) -> &str {
    answer
}

fn slots_of(value: &Value) -> Option<SlotsInput> {
    let Value::Array(slots) = value else {
        return None;
    };
    Some(
        slots
            .iter()
            .map(|(name, value)| (name.clone(), SchemaSource::Value(value.clone())))
            .collect(),
    )
}

/// `AbstractTest::testValidations()` for each case of the class's
/// provider, under each draft (`draftValidationsProvider()`), checked
/// against PHP's recorded answer and the provider's expectation.
pub fn validations(class: &str, validator: &Validator) {
    let cases = cases(class);
    let mut failures = Vec::new();
    for draft in validator.parser().supported_drafts() {
        validator.loader().clear_cache();
        validator.parser().set_default_draft_version(&draft);
        for (index, case) in cases.iter().enumerate() {
            let row = &case.row;
            let uri = String::from_utf8_lossy(ops::to_string(&row[0]).expect("uri").as_bytes())
                .into_owned();
            let data = &row[1];
            let valid = row[2].is_truthy();
            let expect_exception = row.get(3).is_some_and(Value::is_truthy);
            let globals = match row.get(4) {
                Some(Value::Array(globals)) => Some(globals.clone()),
                _ => Some(PhpArray::new()),
            };
            let slots = row.get(5).and_then(slots_of);
            let skip = match row.get(6) {
                Some(Value::Array(drafts)) => drafts
                    .values()
                    .any(|d| matches!(d, Value::String(s) if s.as_bytes() == draft.as_bytes())),
                _ => false,
            };

            let result = validator.uri_string_validation(data, &uri, globals, slots);
            let got = answer(&result);
            let expected = case.results.get(&draft).map_or("", |a| recorded_answer(a));
            if got != expected {
                let detail = match &result {
                    Err(e) => e.message(),
                    Ok(Some(e)) => format!("{}: {}", e.keyword(), e.message()),
                    Ok(None) => String::new(),
                };
                failures.push(format!(
                    "{class} #{index} {uri} draft {draft}: PHP {expected}, Rust {got} ({detail})"
                ));
                continue;
            }
            if skip {
                continue;
            }
            // The upstream assertions.
            let ok = match &result {
                Err(Error::Schema(_)) if expect_exception => true,
                Ok(None) => valid,
                Ok(Some(_)) => !valid,
                Err(_) => false,
            };
            if !ok {
                failures.push(format!(
                    "{class} #{index} {uri} draft {draft}: expected valid={valid}, got {got}"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The options of a class that sets none.
pub fn no_options() -> PhpArray {
    PhpArray::new()
}
