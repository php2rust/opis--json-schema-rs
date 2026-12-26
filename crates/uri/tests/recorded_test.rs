//! Generated inputs checked against PHP's answers
//! (`scripts/record.sh uri uri`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_uri::uri::patterns_compile;
use php2rs_opis_uri::{Components, Punycode, Uri, UriTemplate};
use serde_json::{Map, Value as Json, json};

fn bytes_json(bytes: &[u8]) -> Json {
    json!(String::from_utf8_lossy(bytes))
}

fn components_json(components: &Components, all_keys: bool) -> Json {
    let mut map = Map::new();
    let mut put = |key: &str, value: Option<Json>| {
        if let Some(value) = value {
            map.insert(key.to_owned(), value);
        } else if all_keys {
            map.insert(key.to_owned(), Json::Null);
        }
    };
    put("scheme", components.scheme.clone().map(Json::from));
    put("user", components.user.clone().map(Json::from));
    put("pass", components.pass.clone().map(Json::from));
    put("host", components.host.clone().map(Json::from));
    put("port", components.port.map(Json::from));
    put("path", components.path.clone().map(Json::from));
    put("query", components.query.clone().map(Json::from));
    put("fragment", components.fragment.clone().map(Json::from));
    if let Some(authority) = &components.authority {
        map.insert("authority".to_owned(), json!(authority));
    }
    Json::Object(map)
}

fn uri_json(uri: Option<&Uri>) -> Json {
    uri.map_or(Json::Null, |uri| {
        json!({"uri": uri.to_string(), "components": components_json(uri.components(), true)})
    })
}

/// `json_encode()` of a PHP value: a list is an array, other arrays
/// objects.
fn php_json(value: &Value) -> Json {
    match value {
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => bytes_json(s.as_bytes()),
        Value::Array(array) => array_json(array),
        // `Null` and values `json_encode()` gives no answer for here
        _ => Json::Null,
    }
}

fn array_json(array: &PhpArray) -> Json {
    if array.is_list() {
        Json::Array(array.iter().map(|(_, value)| php_json(value)).collect())
    } else {
        Json::Object(
            array
                .iter()
                .map(|(key, value)| {
                    let key = match key {
                        Key::Int(i) => i.to_string(),
                        Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                    };
                    (key, php_json(value))
                })
                .collect(),
        )
    }
}

/// `json_decode($json, true)` of the recorded arguments.
fn php_value(json: &Json) -> Value {
    decode_assoc(json.to_string().as_bytes(), 512, false).unwrap_or(Value::Null)
}

fn php_array(json: &Json) -> PhpArray {
    match php_value(json) {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// The variables of the recorder's template cases.
fn template_vars() -> PhpArray {
    // A string, not `json!`: the key order matters.
    let json = r#"{
        "var": "value", "list": ["red", "green", "blue"], "keys": {"semi": ";", "dot": ".", "comma": ","},
        "empty": "", "nulls": [null, "a", null], "mixed": {"0": 1, "b": 2.5, "1": true, "2": false},
        "pct": "%41%zz%4a a", "pct2": "a b%41c d", "uni": "ăĂâ", "num": 42, "bool": true, "f": 1.0,
        "a.b": "dot", "%41": "pa", "deep": {"x": {"y": "z"}, "w": "v"}, "undefined": null
    }"#;
    match decode_assoc(json.as_bytes(), 512, false) {
        Ok(Value::Array(array)) => array,
        _ => PhpArray::new(),
    }
}

fn error(class: &str, message: &str) -> Json {
    json!({ "error": [class, message] })
}

fn answer(function: &str, args: &[Json]) -> Json {
    let text = |i: usize| args[i].as_str().unwrap_or_default().to_owned();
    let flag = |i: usize| args[i].as_bool().unwrap_or_default();
    let ok = |value: Json| json!({ "ok": value });
    match function {
        "parseComponents" => ok(Uri::parse_components(&text(0), flag(1), flag(2))
            .map_or(Json::Null, |components| components_json(&components, false))),
        "create" => ok(uri_json(Uri::create(&text(0), flag(1)).as_ref())),
        "removeDotSegmentsFromPath" => ok(json!(Uri::remove_dot_segments_from_path(&text(0)))),
        "isValidAuthority" => ok(json!(Uri::is_valid_authority(&text(0)))),
        "isValidHost" => ok(json!(Uri::is_valid_host(&text(0)))),
        "isValidPath" => ok(json!(Uri::is_valid_path(&text(0)))),
        "isValidQuery" => ok(json!(Uri::is_valid_query(&text(0)))),
        "isValidUserInfo" => ok(json!(Uri::is_valid_user_info(&text(0)))),
        "parseQueryString" => ok(array_json(&Uri::parse_query_string(Some(&text(0))))),
        "normalizeQueryString" => ok(json!(Uri::normalize_query_string(&text(0)))),
        "encodeComponent" => {
            let skip: Option<Vec<i64>> = args[1]
                .as_array()
                .map(|skip| skip.iter().filter_map(Json::as_i64).collect());
            match Uri::encode_component(text(0).as_bytes(), skip.as_deref()) {
                Ok(encoded) => ok(json!(encoded)),
                Err(e) => error(e.class(), &e.message()),
            }
        }
        "resolveRef" => ok(uri_json(
            Uri::create(&text(0), false)
                .map(|base| base.resolve_ref(text(1).as_str(), flag(2)))
                .as_ref(),
        )),
        "resolve" => ok(uri_json(
            Uri::create(&text(0), false)
                .map(|reference| reference.resolve(text(1).as_str(), flag(2)))
                .as_ref(),
        )),
        "buildQueryString" => {
            let prefix = args[1].as_str().map(str::as_bytes);
            ok(json!(Uri::build_query_string(
                &php_array(&args[0]),
                prefix,
                &text(2),
                flag(3)
            )))
        }
        "Punycode::encode" | "Punycode::decode" | "Punycode::normalize" => {
            let input = text(0);
            let result = match function {
                "Punycode::encode" => Punycode::encode(input.as_bytes()),
                "Punycode::decode" => Punycode::decode(input.as_bytes()),
                _ => Punycode::normalize(input.as_bytes()),
            };
            match result {
                Ok(bytes) => ok(bytes_json(&bytes)),
                Err(e) => error(e.class(), &e.message()),
            }
        }
        "UriTemplate::isTemplate" => ok(json!(UriTemplate::is_template(&text(0)))),
        "UriTemplate::resolve" => match UriTemplate::new(&text(0)).resolve(&template_vars()) {
            Ok(resolved) => ok(json!(resolved)),
            Err(e) => error("TypeError", &e.message()),
        },
        _ => json!({ "unknown": function }),
    }
}

/// PHP's `TypeError` message ends with ", called in <file> on line <n>",
/// which the port does not have.
fn without_location(result: &Json) -> Json {
    let mut result = result.clone();
    if let Some(message) = result.pointer_mut("/error/1")
        && let Some(text) = message.as_str()
        && let Some((head, _)) = text.split_once(", called in ")
    {
        *message = json!(head);
    }
    result
}

#[test]
fn uri_matches_php() {
    let cases: Vec<Json> = serde_json::from_str(include_str!("data/uri.json")).unwrap();
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let function = case["fn"].as_str().unwrap_or_default();
            let args = case["args"].as_array().map_or(&[][..], Vec::as_slice);
            let got = answer(function, args);
            let expected = without_location(&case["result"]);
            (got != expected).then(|| format!("{case}\n   got {got}"))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

#[test]
fn every_upstream_pattern_compiles() {
    assert!(patterns_compile());
}
