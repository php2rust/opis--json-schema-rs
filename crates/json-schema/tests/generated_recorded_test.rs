//! Generated schemas and values checked against PHP's answers
//! (`scripts/record.sh json-schema json_schema_generated`): the result,
//! the formatted errors, the exceptions and the value after the
//! validation. Generated host names against `idn_to_ascii()`
//! (`idn_generated`).
//!
//! Upstream: none
#![expect(
    clippy::disallowed_types,
    reason = "the validator shares its parser and resolver"
)]
#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test on bad test data"
)]

use std::fs;
use std::sync::Arc;

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::json;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_json_schema::error_formatter::{ErrorFormatter, Multiple, OutputMode};
use php2rs_opis_json_schema::parsers::schema_parser::Resolvers;
use php2rs_opis_json_schema::resolvers::SchemaResolver;
use php2rs_opis_json_schema::{Error, SchemaLoader, SchemaParser, StopAt, Validator, formats};
use serde_json::{Value as Json, json};

use crate::common;

/// The second document that the generated schemas refer to.
const OTHER: &str = r#"{"$id":"http://e.x/other","type":["object","array"],"$defs":{"z":{"type":"string","minLength":2}}}"#;

/// `JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE`.
const FLAGS: i64 = 64 | 256;

fn decode(json: &str) -> Value {
    json::decode_object(json.as_bytes(), 512, false).expect("valid JSON")
}

fn encode(value: &Value) -> String {
    let encoded = json::encode(value, FLAGS, 512).ok();
    encoded
        .and_then(|e| e.json)
        .unwrap_or_else(|| "not encodable".to_owned())
}

/// The recorder's `result` and the value after the validation.
fn answer(case: &Json) -> (Json, String) {
    let text = |name: &str| case[name].as_str().expect("a text");
    let resolver = SchemaResolver::new();
    resolver.register_raw(Value::from(OTHER), None);
    let mut options = PhpArray::new();
    options.insert("defaultDraft", Value::from(text("draft")));
    let parser = SchemaParser::new(Resolvers::default(), options, None);
    let loader = SchemaLoader::new(Some(Arc::new(parser)), Some(Arc::new(resolver)), true);
    let stop = if case["stop"] == json!(true) {
        StopAt::FirstError
    } else {
        StopAt::MaxErrors
    };
    let max = case["max"].as_i64().expect("max");
    let validator = Validator::new(Some(Arc::new(loader)), max, stop);
    let data = decode(text("value"));
    let result = validator.data_validation(&data, &decode(text("schema")), None, None, None, None);
    let result = match result {
        Ok(None) => json!({"valid": true}),
        Ok(Some(error)) => {
            let formatter = ErrorFormatter::new();
            let format = formatter.format(&error, Multiple::List, None, None);
            let verbose = formatter.format_output(Some(&error), Some(OutputMode::Verbose));
            json!({"errors": {
                "format": encode(&Value::Array(format)),
                "verbose": encode(&Value::Array(verbose)),
            }})
        }
        Err(error) => {
            let class = match &error {
                Error::Schema(e) => e.class_name().to_owned(),
                Error::InvalidArgument(_) => "InvalidArgumentException".to_owned(),
                Error::Runtime(_) => "RuntimeException".to_owned(),
                Error::Thrown(t) => String::from_utf8_lossy(t.class.as_bytes()).into_owned(),
            };
            // The date module has its own error for a text that it cannot read.
            if class == "Unsupported" {
                return (
                    json!({"throws": "DateMalformedStringException"}),
                    encode(&data),
                );
            }
            json!({"throws": class, "message": error.message()})
        }
    };
    (result, encode(&data))
}

#[test]
fn generated_schemas_match_php() {
    let text = fs::read_to_string(common::data_dir("json_schema_generated.json"))
        .expect("recorded vectors");
    let cases: Vec<Json> = serde_json::from_str(&text).expect("valid JSON");
    let mut failures = Vec::new();
    for case in &cases {
        let (result, after) = answer(case);
        let mut expected = case["result"].clone();
        if expected["throws"] == json!("DateMalformedStringException") {
            expected = json!({"throws": "DateMalformedStringException"});
        }
        // PHP adds the place of the call to the message of a TypeError.
        if let Some((message, _)) = expected["message"]
            .as_str()
            .and_then(|m| m.split_once(", called in "))
        {
            expected["message"] = json!(message);
        }
        let expected_after = case.get("after").unwrap_or_else(|| &case["value"]);
        if result != expected || expected_after.as_str() != Some(after.as_str()) {
            failures.push(format!("{case}\n  Rust: {result}\n  after: {after}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

#[test]
fn generated_host_names_match_php() {
    let text = fs::read_to_string(common::data_dir("idn_generated.json")).expect("vectors");
    let cases: Vec<(String, Option<String>)> = serde_json::from_str(&text).expect("valid JSON");
    let mut failures = Vec::new();
    for (host, expected) in &cases {
        let result = formats::idn_to_ascii(host.as_bytes());
        if result != *expected {
            failures.push(format!("{host:?}: PHP {expected:?}, Rust {result:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// PHP takes these: `finfo` finds the type, the pattern has a recursion,
/// `new DateTime()` reads the text, and the class has no `toNull()`.
#[test]
fn differences_from_php() {
    let validate = |data: &str, schema: &str| {
        let validator = Validator::default();
        match validator.data_validation(&decode(data), &decode(schema), None, None, None, None) {
            Ok(error) => error.is_none().to_string(),
            Err(error) => error.message(),
        }
    };
    let media =
        r#"{"$schema":"http://json-schema.org/draft-07/schema#","contentMediaType":"text/plain"}"#;
    assert_eq!(validate(r#""Hello world""#, media), "false");
    assert_eq!(validate(r#""""#, media), "true");

    assert_eq!(validate(r#""(?R)?a""#, r#"{"format":"regex"}"#), "true");
    assert_eq!(validate(r#""(?(/""#, r#"{"format":"regex"}"#), "true");
    for schema in [
        r#"{"pattern":"^(?:a|b(?R))$"}"#,
        r#"{"$filters":{"$func":"regex","$vars":{"pattern":"/^(?:a|b(?R))$/"}}}"#,
    ] {
        let error = validate(r#""a""#, schema);
        assert!(error.starts_with("PCRE feature not supported"), "{error}");
    }
    let error = validate(
        r#"{"a":1}"#,
        r#"{"patternProperties":{"^(?:a|b(?R))$":true}}"#,
    );
    assert!(error.starts_with("PCRE feature not supported"), "{error}");

    let date = r#"{"$filters":{"$func":"min-date","$vars":{"value":"1.2.3.4"}}}"#;
    let error = validate(r#""2020-01-01""#, date);
    assert_eq!(error, "date text not supported by this port: 1.2.3.4");

    let cast = r#"{"$pragma":{"cast":"null"},"type":"null"}"#;
    assert_eq!(validate(r#""1""#, cast), "true");
}

#[test]
fn deep_data_and_loops() {
    let validator = Validator::default();
    let schema = decode(
        r##"{"properties":{"a":{"$ref":"#"}},"items":{"allOf":[{"$ref":"#"}]},"additionalProperties":false}"##,
    );
    for (open, close) in [("[", "]"), (r#"{"a":"#, "}")] {
        let text = format!("{}1{}", open.repeat(511), close.repeat(511));
        let result = validator.data_validation(&decode(&text), &schema, None, None, None, None);
        assert!(matches!(result, Ok(None)));
    }
    let text = format!("{}true{}", r#"{"not":"#.repeat(500), "}".repeat(500));
    let result = validator.data_validation(&Value::Int(1), &decode(&text), None, None, None, None);
    assert!(matches!(result, Ok(None)));

    // PHP stops with "Allowed memory size exhausted" here.
    for schema in [
        r##"{"$ref":"#"}"##,
        r##"{"allOf":[{"$ref":"#"}]}"##,
        r##"{"not":{"anyOf":[{"$ref":"#"}]}}"##,
    ] {
        let result =
            validator.data_validation(&Value::Int(1), &decode(schema), None, None, None, None);
        assert!(matches!(result, Err(Error::Runtime(_))));
    }
}
