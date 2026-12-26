//! Generated inputs checked against PHP's answers
//! (`scripts/record.sh string unicode_string`).
//!
//! Upstream: none

use php2rs_opis_string::{Mode, UnicodeString};
use serde_json::{Value, json};

fn mode(value: &Value) -> Mode {
    match value.as_i64() {
        Some(1) => Mode::LowerCase,
        Some(2) => Mode::UpperCase,
        Some(3) => Mode::FoldCase,
        Some(4) => Mode::AsciiConv,
        _ => Mode::KeepCase,
    }
}

fn answer(method: &str, string: &str, args: &[Value]) -> Value {
    let w = match UnicodeString::from(string, None, Mode::KeepCase) {
        Ok(w) => w,
        Err(e) => return json!({"error": [e.class(), e.message()]}),
    };
    let text = |i: usize| args[i].as_str().unwrap_or_default().to_owned();
    let int = |i: usize| args[i].as_i64().unwrap_or_default();
    let flag = |i: usize| args[i].as_bool().unwrap_or_default();
    let s = |r: Result<UnicodeString, php2rs_opis_string::UnicodeError>| {
        r.map(|w| json!(w.to_string()))
    };
    let result = match method {
        "compareTo" => w.compare_to(&text(0), flag(1)).map(|v| json!(v)),
        "startsWith" => w.starts_with(&text(0), flag(1)).map(|v| json!(v)),
        "endsWith" => w.ends_with(&text(0), flag(1)).map(|v| json!(v)),
        "split" => w
            .split(&text(0), flag(1))
            .map(|parts| json!(parts.iter().map(ToString::to_string).collect::<Vec<_>>())),
        "ensurePrefix" => s(w.ensure_prefix(&text(0), flag(1), flag(2))),
        "ensureSuffix" => s(w.ensure_suffix(&text(0), flag(1), flag(2))),
        "indexOf" => w.index_of(&text(0), int(1), flag(2)).map(|v| json!(v)),
        "lastIndexOf" => w.last_index_of(&text(0), int(1), flag(2)).map(|v| json!(v)),
        "replace" => s(w.replace(&text(0), &text(1), int(2), flag(3))),
        "replaceAll" => s(w.replace_all(&text(0), &text(1), int(2), flag(3))),
        "insert" => s(w.insert(&text(0), int(1), Mode::KeepCase)),
        "trim" => s(w.trim(&text(0))),
        "trimLeft" => s(w.trim_left(&text(0))),
        "trimRight" => s(w.trim_right(&text(0))),
        "pad" => s(w.pad(int(0), &text(1))),
        "substring" => Ok(json!(w.substring(int(0), args[1].as_i64()).to_string())),
        "remove" => Ok(json!(w.remove(int(0), args[1].as_i64()).to_string())),
        "charAt" => Ok(json!(w.char_at(int(0)))),
        "codePointAt" => Ok(json!(w.code_point_at(int(0)))),
        "repeat" => Ok(json!(w.repeat(int(0)).to_string())),
        "append" => s(w.append("ÂăZz", mode(&args[1]))),
        "toLower" => Ok(json!(w.to_lower().to_string())),
        "toUpper" => Ok(json!(w.to_upper().to_string())),
        "toAscii" => Ok(json!(w.to_ascii().to_string())),
        "isLowerCase" => Ok(json!(w.is_lower_case())),
        "isUpperCase" => Ok(json!(w.is_upper_case())),
        "from" => s(UnicodeString::from(string, None, mode(&args[1]))),
        _ => return json!({"unknown method": method}),
    };
    match result {
        Ok(value) => json!({ "ok": value }),
        Err(e) => json!({"error": [e.class(), e.message()]}),
    }
}

#[test]
fn unicode_string_matches_php() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("data/unicode_string.json")).unwrap();
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let method = case["method"].as_str().unwrap_or_default();
            let string = case["string"].as_str().unwrap_or_default();
            let args = case["args"].as_array().map_or(&[][..], Vec::as_slice);
            let got = answer(method, string, args);
            (got != case["result"]).then(|| format!("{case}: got {got}"))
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
