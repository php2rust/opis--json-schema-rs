//! Upstream: opis/json-schema tests/TrailingNewlineTest.php
#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test on bad test data"
)]
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_json_schema::{JsonPointer, SchemaParser, Validator, formats};
use rstest::rstest;

fn schema(format: &str) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("type", Value::from("string"));
    properties.insert("format", Value::from(format));
    StdClass::object(properties)
}

fn is_valid(value: &str, schema: &Value) -> bool {
    Validator::default()
        .validate(&Value::from(value), schema.clone(), None, None)
        .expect("no exception")
        .is_valid()
}

// formatsProvider()
#[rstest]
#[case("date", "2016-01-01")]
#[case("date", "2016-02-29")]
#[case("date", "1963-06-19")]
#[case("time", "10:00:00Z")]
#[case("time", "10:00:00z")]
#[case("time", "23:59:59.123456Z")]
#[case("time", "08:30:06+01:00")]
#[case("time", "08:30:06-05:30")]
#[case("time", "10:00:00")]
#[case("date-time", "2016-01-01T10:00:00Z")]
#[case("date-time", "2016-01-01t10:00:00z")]
#[case("date-time", "1963-06-19T08:30:06.283185Z")]
#[case("date-time", "1963-06-19T08:30:06+01:00")]
#[case("date-time", "2016-01-01T10:00:00")]
#[case("duration", "P1D")]
#[case("duration", "P4Y")]
#[case("duration", "P1Y2M3D")]
#[case("duration", "PT1H")]
#[case("duration", "PT30M")]
#[case("duration", "PT0S")]
#[case("duration", "P1DT12H")]
#[case("duration", "P2W")]
#[case("uuid", "123e4567-e89b-12d3-a456-426614174000")]
#[case("uuid", "123E4567-E89B-12D3-A456-426614174000")]
#[case("uuid", "00000000-0000-0000-0000-000000000000")]
fn testFormatRefusesTrailingNewline(#[case] format: &str, #[case] value: &str) {
    let schema = schema(format);
    assert!(is_valid(value, &schema));
    assert!(!is_valid(&format!("{value}\n"), &schema));
}

#[test]
fn testFormatFunctionsRefuseTrailingNewline() {
    assert!(formats::date(b"2016-01-01"));
    assert!(!formats::date(b"2016-01-01\n"));

    assert!(formats::time(b"10:00:00Z"));
    assert!(!formats::time(b"10:00:00Z\n"));

    assert!(formats::date_time(b"2016-01-01T10:00:00Z"));
    assert!(!formats::date_time(b"2016-01-01T10:00:00Z\n"));

    assert!(formats::duration(b"P1D"));
    assert!(!formats::duration(b"P1D\n"));

    assert!(formats::uuid(b"123e4567-e89b-12d3-a456-426614174000"));
    assert!(!formats::uuid(b"123e4567-e89b-12d3-a456-426614174000\n"));
}

// idnEmailProvider()
#[rstest]
#[case("name@example.com")]
#[case("first.last@example.org")]
#[case("a+tag@sub.example.co")]
fn testIdnEmailRefusesTrailingNewline(#[case] value: &str) {
    // The name and domain are matched before the IDN conversion, so any conversion reaches the regex.
    let idn = |part: &[u8]| Some(String::from_utf8_lossy(part).into_owned());

    assert!(formats::idn_email_with(value.as_bytes(), &idn));
    assert!(!formats::idn_email_with(
        format!("{value}\n").as_bytes(),
        &idn
    ));
}

// relativePointerProvider(): a reference token may hold a newline, so
// only pointers ending in the level, the shift or `#` apply.
#[rstest]
#[case("0")]
#[case("1")]
#[case("1#")]
#[case("2/foo/bar#")]
#[case("0+1")]
#[case("1-2#")]
fn testRelativePointerRefusesTrailingNewline(#[case] pointer: &str) {
    assert!(JsonPointer::is_relative_pointer(pointer));
    assert!(!JsonPointer::is_relative_pointer(&format!("{pointer}\n")));
}

#[test]
fn testRelativePointerFormatRefusesTrailingNewline() {
    let schema = schema("relative-json-pointer");
    assert!(is_valid("1#", &schema));
    assert!(!is_valid("1#\n", &schema));
}

#[test]
fn testParseRefusesTrailingNewlineAfterFragment() {
    assert!(JsonPointer::parse("1#", true).is_some());
    assert!(JsonPointer::parse("1#\n", true).is_none());

    assert!(JsonPointer::parse("2/foo#", true).is_some());
    assert!(JsonPointer::parse("2/foo#\n", true).is_none());

    assert!(JsonPointer::parse("1-2#", true).is_some());
    assert!(JsonPointer::parse("1-2#\n", true).is_none());
}

#[test]
fn testShiftRefusesIndexWithTrailingNewline() {
    let pointer = JsonPointer::parse("0+1", true).expect("a pointer");

    assert_eq!(
        Some(vec![Key::from("a"), Key::Int(6)]),
        pointer.absolute_path(&[Key::from("a"), Key::from("5")])
    );
    assert_eq!(
        None,
        pointer.absolute_path(&[Key::from("a"), Key::from("5\n")])
    );
}

// draftProvider()
#[rstest]
#[case("https://json-schema.org/draft/2020-12/schema", "2020-12")]
#[case("https://json-schema.org/draft/2020-12/schema#", "2020-12")]
#[case("https://json-schema.org/draft/2019-09/schema", "2019-09")]
#[case("http://json-schema.org/draft-07/schema#", "07")]
#[case("http://json-schema.org/draft-06/schema#", "06")]
fn testDraftRefusesTrailingNewline(#[case] uri: &str, #[case] draft: &str) {
    assert_eq!(
        Some(draft.to_owned()),
        SchemaParser::parse_draft_version(uri)
    );
    assert_eq!(None, SchemaParser::parse_draft_version(&format!("{uri}\n")));
}
