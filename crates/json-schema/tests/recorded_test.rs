//! Generated inputs checked against PHP's answers
//! (`scripts/record.sh json-schema json_schema_functions`): the string
//! formats, `idn_to_ascii()`, `Helper::isMultipleOf()`,
//! `quoted_printable_decode()` and the date filters.
//!
//! Upstream: none
#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test on bad test data"
)]

use std::fs;

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::base64;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_json_schema::errors::CallableError;
use php2rs_opis_json_schema::filters::date_time;
use php2rs_opis_json_schema::formats;
use php2rs_opis_json_schema::helper::{self, Math};
use php2rs_opis_json_schema::resolvers::{
    ContentEncodingResolver, ContentMediaTypeResolver, FormatResolver,
};
use serde_json::{Value as Json, json};

use crate::common;

/// A JSON value as PHP's (`json_decode($json, true)`).
fn php(value: &Json) -> Value {
    match value {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap_or_default()), Value::Int),
        Json::String(s) => Value::from(s.as_str()),
        Json::Array(list) => Value::Array(PhpArray::list(list.iter().map(php))),
        Json::Object(map) => {
            let mut array = PhpArray::new();
            for (key, value) in map {
                array.insert(key.as_str(), php(value));
            }
            Value::Array(array)
        }
    }
}

fn result(r: Result<bool, CallableError>) -> Json {
    match r {
        Ok(b) => json!({"ok": b}),
        Err(CallableError::Thrown(t)) => {
            let class = String::from_utf8_lossy(t.class.as_bytes()).into_owned();
            json!({"error": class.rsplit('\\').next().unwrap_or_default()})
        }
        Err(e) => json!({"error": format!("{e:?}")}),
    }
}

fn answer(function: &str, args: &[Json]) -> Json {
    let text = |i: usize| args[i].as_str().unwrap_or_default().as_bytes().to_vec();
    if let Some(name) = function.strip_prefix("format:") {
        let format = FormatResolver::new()
            .resolve(name, "string")
            .expect("a string format");
        return result(format.call(&php(&args[0])));
    }
    if let Some(filter) = function.strip_prefix("filter:") {
        let Value::Array(filter_args) = php(&args[1]) else {
            panic!("filter arguments");
        };
        let date = php(&args[0]);
        let f = match filter {
            "MinDate" => date_time::min_date,
            "MaxDate" => date_time::max_date,
            "NotDate" => date_time::not_date,
            "MinDateTime" => date_time::min_date_time,
            "MaxDateTime" => date_time::max_date_time,
            "MinTime" => date_time::min_time,
            "MaxTime" => date_time::max_time,
            _ => panic!("unknown filter {filter}"),
        };
        return result(f(&date, &filter_args));
    }
    match function {
        "idn" => {
            let host = text(0);
            if host.is_empty() {
                return json!({"error": "ValueError"});
            }
            json!({"ok": formats::idn_to_ascii(&host)})
        }
        "isMultipleOf" | "isMultipleOf:bc" => {
            let math = if function == "isMultipleOf" {
                Math::Float
            } else {
                Math::BcMath
            };
            json!({"ok": helper::is_multiple_of_with(&php(&args[0]), &php(&args[1]), None, math)})
        }
        "quoted_printable_decode" => {
            let decoded =
                ContentEncodingResolver::decode_quoted_printable(&text(0)).unwrap_or_default();
            json!({"ok": base64::encode(&decoded)})
        }
        "IsEncodedAsType" => {
            let content = base64::decode(&text(0));
            let media_type = String::from_utf8(text(1)).expect("UTF-8");
            json!({"ok": ContentMediaTypeResolver::is_encoded_as_type(&content, &media_type)})
        }
        _ => panic!("unknown function {function}"),
    }
}

#[test]
fn json_schema_functions_match_php() {
    let text = fs::read_to_string(common::data_dir("json_schema_functions.json"))
        .expect("recorded vectors");
    let cases: Vec<Json> = serde_json::from_str(&text).expect("valid JSON");
    let mut failures = Vec::new();
    for case in &cases {
        let function = case["fn"].as_str().expect("fn");
        let args = case["args"].as_array().expect("args");
        let got = answer(function, args);
        if got != case["result"] {
            failures.push(format!(
                "{function}({args:?}): PHP {}, Rust {got}",
                case["result"]
            ));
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
