//! Upstream: opis/string tests/UnicodeStringTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use php2rs_opis_string::unicode_string::TRIM_MASK;
use php2rs_opis_string::{AccessError, Invalid, Mode, UnicodeError, UnicodeString as Wstr};
use rstest::rstest;

#[expect(clippy::unwrap_used, reason = "the test strings are valid UTF-8")]
fn from(text: &str) -> Wstr {
    Wstr::from(text, None, Mode::KeepCase).unwrap()
}

#[test]
fn testFrom() {
    assert_eq!(from("aBcDe"), "aBcDe");
    assert_eq!(Wstr::from("aBcDe", None, Mode::LowerCase).unwrap(), "abcde");
    assert_eq!(Wstr::from("aBcDe", None, Mode::UpperCase).unwrap(), "ABCDE");

    assert_eq!(from("ăĂâÂîÎșȘțȚ"), "ăĂâÂîÎșȘțȚ");
    assert_eq!(
        Wstr::from("ăĂâÂîÎșȘțȚ", None, Mode::LowerCase).unwrap(),
        "ăăââîîșșțț"
    );
    assert_eq!(
        Wstr::from("ăĂâÂîÎșȘțȚ", None, Mode::UpperCase).unwrap(),
        "ĂĂÂÂÎÎȘȘȚȚ"
    );
}

#[test]
fn testFromInvalidEncoding() {
    let error = Wstr::from("abcd", Some("error_encoding"), Mode::KeepCase).unwrap_err();
    assert_eq!(error.class(), "UnicodeException");
    assert_eq!(
        error.message(),
        "Could not convert string from 'error_encoding' encoding to UTF-8 encoding"
    );
}

#[rstest]
#[case(b"\x80", 0)]
#[case(b"\xC1", 0)]
#[case(b"\xF5", 0)]
#[case(b"\xC2\x7F", 1)]
#[case(b"\xC2\xC0", 1)]
#[case(b"\xE0\x9F\x80", 1)]
#[case(b"\xE0\xC0\x80", 1)]
#[case(b"\xE0\xA0\x7F", 2)]
#[case(b"\xE0\xA0\xC0", 2)]
#[case(b"\xE1\x80\xC0", 2)]
#[case(b"\xF4\x90\x80\x80", 1)]
#[case(b"\xF4\x80\x7F\x80", 2)]
#[case(b"\xF4\x80\x80\xC0", 3)]
fn testFromInvalidString(#[case] string: &[u8], #[case] offset: i64) {
    let error = Wstr::from(string, None, Mode::KeepCase).unwrap_err();
    assert!(matches!(error, UnicodeError::InvalidString { .. }));
    assert_eq!(
        error.message(),
        format!("Invalid UTF-8 string at offset {offset}")
    );
}

#[rstest]
#[case("\u{61}\u{41}\u{103}\u{102}", &[0x61, 0x41, 0x103, 0x102])]
#[case("ăĂâÂîÎșȘțȚ", &[0x103, 0x102, 0xE2, 0xC2, 0xEE, 0xCE, 0x219, 0x218, 0x21B, 0x21A])]
fn testCodePoints(#[case] string: &str, #[case] codes: &[i64]) {
    assert_eq!(from(string).code_points(), codes);
}

#[test]
fn testChars() {
    assert_eq!(
        from("ăĂâÂîÎșȘțȚ").chars(),
        ["ă", "Ă", "â", "Â", "î", "Î", "ș", "Ș", "ț", "Ț"]
    );
}

#[rstest]
#[case("", 0)]
#[case(" ", 1)]
#[case("\x00", 1)]
#[case("abcde", 5)]
#[case("ăĂâÂîÎșȘțȚ", 10)]
#[case("abcdeăĂâÂîÎșȘțȚ", 15)]
fn testLength(#[case] string: &str, #[case] length: i64) {
    assert_eq!(from(string).length(), length);
}

#[rstest]
#[case("", 0)]
#[case(" ", 1)]
#[case("\x00", 1)]
#[case("abcde", 5)]
#[case("ăĂâÂîÎșȘțȚ", 10)]
#[case("abcdeăĂâÂîÎșȘțȚ", 15)]
fn testStaticLength(#[case] string: &str, #[case] length: i64) {
    assert_eq!(Wstr::get_string_length(string.as_bytes()).unwrap(), length);
}

#[rstest]
#[case("", true)]
#[case(" ", false)]
#[case("0", false)]
#[case("\x00", false)]
fn testIsEmpty(#[case] string: &str, #[case] empty: bool) {
    assert_eq!(from(string).is_empty(), empty);
}

#[rstest]
#[case("abc", "abc", false, true)]
#[case("abc", "ABC", true, true)]
#[case("ăĂâÂîÎșȘțȚ", "ăĂâÂîÎșȘțȚ", false, true)]
#[case("ăâîșț", "ĂÂÎȘȚ", true, true)]
#[case("abc", "ABC", false, false)]
#[case("ăâîșț", "ĂÂÎȘȚ", false, false)]
fn testEquals(
    #[case] string: &str,
    #[case] other: &str,
    #[case] ignore_case: bool,
    #[case] result: bool,
) {
    assert_eq!(from(string).equals(other, ignore_case).unwrap(), result);
}

#[rstest]
#[case("abc", "abc", 0, false)]
#[case("abc", "ABC", 0, true)]
#[case("abc", "ABC", 1, false)]
#[case("ABC", "abc", -1, false)]
#[case("abc", "ab", 1, false)]
#[case("ab", "abc", -1, false)]
#[case("ĂÂÎȘȚ", "ĂÂÎȘȚ", 0, false)]
#[case("ăâîșț", "ĂÂÎȘȚ", 1, false)]
#[case("ĂÂÎȘȚ", "ăâîșț", -1, false)]
#[case("ĂÂÎȘȚ", "ăâîșț", 0, true)]
fn testCompareTo(
    #[case] string: &str,
    #[case] to: &str,
    #[case] result: i64,
    #[case] ignore_case: bool,
) {
    assert_eq!(from(string).compare_to(to, ignore_case).unwrap(), result);
}

#[rstest]
#[case("abcde", "bc", false, true)]
#[case("abcde", "bf", false, false)]
#[case("abcde", "Bc", false, false)]
#[case("abcde", "Bc", true, true)]
#[case("ĂÂÎȘȚ", "ăâîșț", false, false)]
#[case("ĂÂÎȘȚ", "ăâîșț", true, true)]
#[case("abc", "", false, false)]
fn testContains(
    #[case] string: &str,
    #[case] text: &str,
    #[case] ignore_case: bool,
    #[case] result: bool,
) {
    assert_eq!(from(string).contains(text, ignore_case).unwrap(), result);
}

#[rstest]
#[case("abc", "a", true, false)]
#[case("abc", "ab", true, false)]
#[case("abc", "abc", true, false)]
#[case("abc", "abcd", false, false)]
#[case("abc", "b", false, false)]
#[case("abc", "A", false, false)]
#[case("abc", "A", true, true)]
#[case("aBc", "Ab", true, true)]
#[case("abc", "", false, false)]
#[case("dabc", "abc", false, false)]
#[case("Abc", "ab", false, false)]
#[case("ĂÂÎȘȚ", "A", false, false)]
#[case("ĂÂÎȘȚ", "A", false, true)]
#[case("ĂÂÎȘȚ", "Ă", true, false)]
#[case("ĂÂÎȘȚ", "ă", false, false)]
#[case("ĂÂÎȘȚ", "ăâ", true, true)]
fn testStartsWith(
    #[case] string: &str,
    #[case] start: &str,
    #[case] result: bool,
    #[case] ignore_case: bool,
) {
    assert_eq!(
        from(string).starts_with(start, ignore_case).unwrap(),
        result
    );
}

#[rstest]
#[case("abc", "c", true, false)]
#[case("abc", "bc", true, false)]
#[case("abc", "abc", true, false)]
#[case("abc", "C", false, false)]
#[case("abc", "Bc", false, false)]
#[case("abC", "bc", false, false)]
#[case("abc", "", false, false)]
#[case("ĂÂÎȘȚ", "T", false, false)]
#[case("ĂÂÎȘȚ", "T", false, true)]
#[case("ĂÂÎȘȚ", "Ț", true, false)]
#[case("ĂÂÎȘȚ", "ț", false, false)]
#[case("ĂÂÎȘȚ", "șț", true, true)]
fn testEndsWith(
    #[case] string: &str,
    #[case] end: &str,
    #[case] result: bool,
    #[case] ignore_case: bool,
) {
    assert_eq!(from(string).ends_with(end, ignore_case).unwrap(), result);
}

#[rstest]
#[case("abc-abc", "a", 0, 0, false)]
#[case("abc-abc", "a", 4, 1, false)]
#[case("abc-abc", "a", -1, 5, false)]
#[case("abc-abc", "A", -1, 0, false)]
#[case("abc-abc", "A", 0, 0, true)]
#[case("abc-abc", "A", 4, 1, true)]
#[case("abc-abc", "A", -1, 5, true)]
#[case("Abc-Cba", "b", 5, -2, false)]
#[case("Abc-Cba", "b", 5, -5, false)]
#[case("Abc-Cba", "b", 1, -6, false)]
#[case("Abc-Cba", "b", -1, -100, false)]
#[case("abcAbcabCABC", "Ab", 3, 0, false)]
#[case("abcAbcabCABC", "Ab", 0, 0, true)]
#[case("abcAbcabCABC", "Ab", 3, 1, true)]
#[case("ĂÂÎȘȚ", "ÎȘ", 2, 0, false)]
#[case("ĂÂÎȘȚ", "îș", 2, 0, true)]
fn testIndexOf(
    #[case] string: &str,
    #[case] needle: &str,
    #[case] result: i64,
    #[case] offset: i64,
    #[case] ignore_case: bool,
) {
    assert_eq!(
        from(string).index_of(needle, offset, ignore_case).unwrap(),
        result
    );
}

#[rstest]
#[case("abacad", "a", 4, 0, false)]
#[case("abacad", "A", -1, 0, false)]
#[case("abc", "a", -1, 1, false)]
#[case("abAbabABaB", "Ab", 8, 0, true)]
#[case("0123456789a123456789b123456789c", "0", 0, 0, false)]
#[case("0123456789a123456789b123456789c", "0", -1, 1, false)]
#[case("0123456789a123456789b123456789c", "7", 27, 20, false)]
#[case("0123456789a123456789b123456789c", "7", -1, 28, false)]
#[case("0123456789a123456789b123456789c", "7", 17, -5, false)]
#[case("0123456789a123456789b123456789c", "c", -1, -2, false)]
#[case("0123456789a123456789b123456789c", "9c", 29, -2, false)]
fn testLastIndexOf(
    #[case] string: &str,
    #[case] needle: &str,
    #[case] result: i64,
    #[case] offset: i64,
    #[case] ignore_case: bool,
) {
    assert_eq!(
        from(string)
            .last_index_of(needle, offset, ignore_case)
            .unwrap(),
        result
    );
}

#[rstest]
#[case("abc", "id_", "id_abc", false, true)]
#[case("_abc", "id_", "id_abc", false, true)]
#[case("d_abc", "id_", "id_abc", false, true)]
#[case("id_abc", "id_", "id_abc", false, true)]
#[case("ID_abc", "id_", "id_ID_abc", false, true)]
#[case("D_abc", "id_", "iD_abc", true, true)]
#[case("i", "id_", "id_", false, true)]
#[case("id_", "id_", "id_", false, true)]
#[case("id_", "id_", "id_id_", false, false)]
#[case("id_abc", "id_", "id_abc", false, false)]
#[case("xxx", "xxxabc", "xxxabc", false, true)]
#[case("abcdef", "xyz_", "xyz_abcdef", false, true)]
fn testEnsurePrefix(
    #[case] string: &str,
    #[case] prefix: &str,
    #[case] result: &str,
    #[case] ignore_case: bool,
    #[case] allow: bool,
) {
    assert_eq!(
        from(string)
            .ensure_prefix(prefix, ignore_case, allow)
            .unwrap()
            .to_string(),
        result
    );
}

#[rstest]
#[case("abc", "_id", "abc_id", false, true)]
#[case("abc_", "_id", "abc_id", false, true)]
#[case("abc_i", "_id", "abc_id", false, true)]
#[case("abc_id", "_id", "abc_id", false, true)]
#[case("abc_ID", "_id", "abc_ID_id", false, true)]
#[case("abc_I", "_id", "abc_Id", true, true)]
#[case("d", "_id", "_id", false, true)]
#[case("_id", "_id", "_id", false, true)]
#[case("_id", "_id", "_id_id", false, false)]
#[case("abc_id", "_id", "abc_id", false, false)]
#[case("abc", "xxxabc", "xxxabc", false, true)]
#[case("abcdef", "_xyz", "abcdef_xyz", false, true)]
fn testEnsureSuffix(
    #[case] string: &str,
    #[case] suffix: &str,
    #[case] result: &str,
    #[case] ignore_case: bool,
    #[case] allow: bool,
) {
    assert_eq!(
        from(string)
            .ensure_suffix(suffix, ignore_case, allow)
            .unwrap()
            .to_string(),
        result
    );
}

#[rstest]
#[case("abc", "DEF", Mode::KeepCase, "abcDEF")]
#[case("AbC", "DeF", Mode::LowerCase, "AbCdef")]
#[case("AbC", "dEf", Mode::UpperCase, "AbCDEF")]
fn testAppend(#[case] string: &str, #[case] text: &str, #[case] mode: Mode, #[case] result: &str) {
    assert_eq!(from(string).append(text, mode).unwrap().to_string(), result);
}

#[rstest]
#[case("abc", "DEF", Mode::KeepCase, "DEFabc")]
#[case("abc", "DeF", Mode::LowerCase, "defabc")]
#[case("abc", "dEf", Mode::UpperCase, "DEFabc")]
fn testPrepend(#[case] string: &str, #[case] text: &str, #[case] mode: Mode, #[case] result: &str) {
    assert_eq!(
        from(string).prepend(text, mode).unwrap().to_string(),
        result
    );
}

#[rstest]
#[case("012345", "abc", 0, "abc012345", Mode::KeepCase)]
#[case("012345", "abc", 1, "0abc12345", Mode::KeepCase)]
#[case("012345", "abc", -2, "0123abc45", Mode::KeepCase)]
#[case("012345", "ABC", 0, "abc012345", Mode::LowerCase)]
#[case("012345", "abc", 0, "ABC012345", Mode::UpperCase)]
fn testInsert(
    #[case] string: &str,
    #[case] add: &str,
    #[case] offset: i64,
    #[case] result: &str,
    #[case] mode: Mode,
) {
    assert_eq!(
        from(string).insert(add, offset, mode).unwrap().to_string(),
        result
    );
}

#[rstest]
#[case("0123456789", 0, Some(3), "3456789")]
#[case("0123456789", 2, Some(1), "013456789")]
#[case("0123456789", 5, None, "01234")]
#[case("0123456789", -3, None, "0123456")]
#[case("0123456789", -3, Some(2), "01234569")]
fn testRemove(
    #[case] string: &str,
    #[case] offset: i64,
    #[case] length: Option<i64>,
    #[case] result: &str,
) {
    assert_eq!(from(string).remove(offset, length).to_string(), result);
}

// trimData(): ["str", "chars", "trim", "ltrim", "rtrim"]
#[rstest]
#[case("  abc  ", None, "abc")]
#[case("abcxd", Some("xy"), "abcxd")]
#[case("yyabcxdxyxyxy", Some("xy"), "abcxd")]
#[case("ĂAAAĂAAAĂ", Some("ĂA"), "")]
#[case("ĂAAAxĂyAAAĂ", Some("ĂA"), "xĂy")]
fn testTrim(#[case] string: &str, #[case] chars: Option<&str>, #[case] result: &str) {
    assert_eq!(
        from(string)
            .trim(chars.unwrap_or(TRIM_MASK))
            .unwrap()
            .to_string(),
        result
    );
}

#[rstest]
#[case("  abc  ", None, "abc  ")]
#[case("abcxd", Some("xy"), "abcxd")]
#[case("yyabcxdxyxyxy", Some("xy"), "abcxdxyxyxy")]
#[case("ĂAAAĂAAAĂ", Some("ĂA"), "")]
#[case("ĂAAAxĂyAAAĂ", Some("ĂA"), "xĂyAAAĂ")]
fn testTrimLeft(#[case] string: &str, #[case] chars: Option<&str>, #[case] result: &str) {
    assert_eq!(
        from(string)
            .trim_left(chars.unwrap_or(TRIM_MASK))
            .unwrap()
            .to_string(),
        result
    );
}

#[rstest]
#[case("  abc  ", None, "  abc")]
#[case("abcxd", Some("xy"), "abcxd")]
#[case("yyabcxdxyxyxy", Some("xy"), "yyabcxd")]
#[case("ĂAAAĂAAAĂ", Some("ĂA"), "")]
#[case("ĂAAAxĂyAAAĂ", Some("ĂA"), "ĂAAAxĂy")]
fn testTrimRight(#[case] string: &str, #[case] chars: Option<&str>, #[case] result: &str) {
    assert_eq!(
        from(string)
            .trim_right(chars.unwrap_or(TRIM_MASK))
            .unwrap()
            .to_string(),
        result
    );
}

#[test]
fn testReverse() {
    assert_eq!(from("ăĂâÂîÎșȘțȚzZ").reverse().to_string(), "ZzȚțȘșÎîÂâĂă");
}

#[test]
fn testRepeat() {
    assert_eq!(from("abc").repeat(3).to_string(), "abcabcabc");
}

#[rstest]
#[case("abcdabcd", "bc", "", "adabcd", 0, false)]
#[case("abcdabcd", "bc", "x", "axdabcd", 0, false)]
#[case("abcdabcd", "bc", "xy", "axydabcd", 0, false)]
#[case("abcdabcd", "bc", "xyz", "axyzdabcd", 0, false)]
#[case("abcdabcd", "bc", "XYZ", "abcdaXYZd", 3, false)]
#[case("abcdabcd", "bc", "XYZ", "abcdaXYZd", -4, false)]
#[case("abcdabcd", "bc", "XYZ", "abcdabcd", 6, false)]
#[case("aBcAbC", "bC", "XX", "aBcAXX", 0, false)]
#[case("aBcAbC", "bC", "XX", "aXXAbC", 0, true)]
#[case("aBcAbC", "bC", "XX", "aBcAXX", 2, true)]
#[case("aBcAbC", "bC", "XX", "aBcAXX", -2, true)]
#[case("aBcAbC", "bC", "XX", "aBcAbC", -1, true)]
#[case("ăĂâÂîÎșȘțȚzZ", "Î", "X", "ăĂâÂîXșȘțȚzZ", 0, false)]
#[case("ăĂâÂîÎșȘțȚzZ", "Î", "X", "ăĂâÂXÎșȘțȚzZ", 0, true)]
fn testReplace(
    #[case] string: &str,
    #[case] subject: &str,
    #[case] replace: &str,
    #[case] result: &str,
    #[case] offset: i64,
    #[case] ignore_case: bool,
) {
    assert_eq!(
        from(string)
            .replace(subject, replace, offset, ignore_case)
            .unwrap()
            .to_string(),
        result
    );
}

#[rstest]
#[case("AabcaAa", "a", "X", "AXbcXAX", false, 0)]
#[case("AabcaAa", "a", "X", "XXbcXXX", true, 0)]
#[case("aaa", "a", "X", "aXX", false, 1)]
#[case("aaa", "a", "X", "aaX", false, -1)]
#[case("Aaa", "a", "", "A", false, 0)]
#[case("ăĂâÂîÎșȘțȚzZ", "Î", "X", "ăĂâÂîXșȘțȚzZ", false, 0)]
#[case("ăĂâÂîÎșȘțȚzZ", "Î", "X", "ăĂâÂXXșȘțȚzZ", true, 0)]
#[case("aîÎb", "Îî", "X", "aîÎb", false, 0)]
#[case("aîÎb", "Îî", "X", "aXb", true, 0)]
#[case("aîÎb", "Îî", "X", "aîÎb", true, 2)]
fn testReplaceAll(
    #[case] string: &str,
    #[case] subject: &str,
    #[case] replace: &str,
    #[case] result: &str,
    #[case] ignore_case: bool,
    #[case] offset: i64,
) {
    assert_eq!(
        from(string)
            .replace_all(subject, replace, offset, ignore_case)
            .unwrap()
            .to_string(),
        result
    );
}

#[rstest]
#[case("ȚabcȘ", "", &["Ț", "a", "b", "c", "Ș"], false)]
#[case("a-b-c", "-", &["a", "b", "c"], false)]
#[case("aXbxcXd", "x", &["aXb", "cXd"], false)]
#[case("aXbxcXd", "x", &["a", "b", "c", "d"], true)]
#[case("a", "a", &["", ""], false)]
#[case("ab", "a", &["", "b"], false)]
#[case("ba", "a", &["b", ""], false)]
#[case("aba", "a", &["", "b", ""], false)]
#[case("aaa", "a", &["", "", "", ""], false)]
#[case("xîÎx", "Îî", &["xîÎx"], false)]
#[case("xîÎx", "Îî", &["x", "x"], true)]
fn testSplit(
    #[case] string: &str,
    #[case] delimiter: &str,
    #[case] result: &[&str],
    #[case] ignore_case: bool,
) {
    let parts: Vec<String> = from(string)
        .split(delimiter, ignore_case)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(parts, result);
}

#[rstest]
#[case("0123456789", 0, None, "0123456789")]
#[case("0123456789", 4, None, "456789")]
#[case("0123456789", 4, Some(3), "456")]
#[case("abcdef", -1, None, "f")]
#[case("abcdef", -2, None, "ef")]
#[case("abcdef", -3, Some(1), "d")]
#[case("abcdef", 0, Some(-1), "abcde")]
#[case("abcdef", 2, Some(-1), "cde")]
#[case("abcdef", 4, Some(-4), "")]
#[case("abcdef", -3, Some(-1), "de")]
#[case("ăĂâÂîÎșȘțȚ", 2, Some(4), "âÂîÎ")]
fn testSubstring(
    #[case] string: &str,
    #[case] offset: i64,
    #[case] length: Option<i64>,
    #[case] result: &str,
) {
    assert_eq!(from(string).substring(offset, length).to_string(), result);
}

#[rstest]
#[case("abc", 6, "x", "xxxabc", "abcxxx")]
#[case("abc", 3, "x", "abc", "abc")]
#[case("abc", 5, "xy", "xxabc", "abcxx")]
#[case("123", 5, "0", "00123", "12300")]
#[case("", 3, "Ț", "ȚȚȚ", "ȚȚȚ")]
fn testPad(
    #[case] string: &str,
    #[case] size: i64,
    #[case] char: &str,
    #[case] left: &str,
    #[case] right: &str,
) {
    let string = from(string);
    let pads = [
        string.pad(-size, char).unwrap().to_string(),
        string.pad(size, char).unwrap().to_string(),
        string.pad_left(size, char).unwrap().to_string(),
        string.pad_right(size, char).unwrap().to_string(),
    ];
    assert_eq!(pads, [left, right, left, right]);
}

#[rstest]
#[case("abcd", 1, 0x62, "b")]
#[case("abcd", -2, 0x63, "c")]
#[case("abcd", 5, -1, "")]
#[case("abcd", -6, -1, "")]
#[case("ăĂâÂîÎșȘțȚ", 0, 0x103, "ă")]
#[case("ăĂâÂîÎșȘțȚ", 4, 0xee, "î")]
#[case("ăĂâÂîÎșȘțȚ", -4, 0x219, "ș")]
#[case("ăĂâÂîÎșȘțȚ", -1, 0x21A, "Ț")]
fn testIndexAccess(
    #[case] string: &str,
    #[case] index: i64,
    #[case] code_point: i64,
    #[case] char: &str,
) {
    let string = from(string);
    let invoked = if code_point == -1 {
        string.invoke(index) == Err(AccessError::OutOfBounds(index))
    } else {
        string.invoke(index) == Ok(code_point)
    };
    let indexed = if char.is_empty() {
        !string.offset_exists(index)
            && string.offset_get(index) == Err(AccessError::OutOfBounds(index))
    } else {
        string.offset_exists(index) && string.offset_get(index).as_deref() == Ok(char)
    };
    assert_eq!(
        (
            string.code_point_at(index),
            string.char_at(index),
            invoked,
            indexed
        ),
        (code_point, char.to_owned(), true, true)
    );
}

#[test]
fn testArrayLike() {
    let mut string = from("abc");
    assert_eq!(string.count(), 3);

    assert!(string.is_lower_case()); // just build cache
    string.offset_set(1, "Ș").unwrap();

    assert_eq!(string.to_string(), "aȘc");
    assert!(!string.is_lower_case()); // check if cache is rebuild

    string.offset_set(-1, "Ț").unwrap();
    assert_eq!(string.to_string(), "aȘȚ");

    // only first char
    string.offset_set(0, "Îabc").unwrap();
    assert_eq!(string.to_string(), "ÎȘȚ");

    // no change
    string.offset_set(1, "").unwrap();
    assert_eq!(string.to_string(), "ÎȘȚ");

    // cannot unset
    let error = string.offset_unset(1).unwrap_err();
    assert_eq!(
        (error.class(), error.message().as_str()),
        ("RuntimeException", "Invalid operation")
    );
}

#[rstest]
#[case("abcd", Mode::LowerCase, true)]
#[case("abCd", Mode::LowerCase, false)]
#[case("ABCD", Mode::UpperCase, true)]
#[case("ABcD", Mode::UpperCase, false)]
#[case("țș@îâ#ă", Mode::LowerCase, true)]
#[case("ȚȘ@ÎÂ#Ă", Mode::UpperCase, true)]
#[case("Țș@îâ#ă", Mode::LowerCase, false)]
#[case("țȘ@ÎÂ#Ă", Mode::UpperCase, false)]
fn testIsCase(#[case] string: &str, #[case] mode: Mode, #[case] result: bool) {
    let string = from(string);
    let is_case = if mode == Mode::LowerCase {
        string.is_lower_case()
    } else {
        string.is_upper_case()
    };
    assert_eq!(is_case, result);
}

#[rstest]
#[case("abc", Mode::UpperCase, "ABC")]
#[case("aBc", Mode::UpperCase, "ABC")]
#[case("țș@îâ#ă", Mode::UpperCase, "ȚȘ@ÎÂ#Ă")]
#[case("ABC", Mode::LowerCase, "abc")]
#[case("AbC", Mode::LowerCase, "abc")]
#[case("ȚȘ@ÎÂ#Ă", Mode::LowerCase, "țș@îâ#ă")]
fn testToCase(#[case] string: &str, #[case] mode: Mode, #[case] result: &str) {
    let string = from(string);
    let converted = if mode == Mode::UpperCase {
        string.to_upper()
    } else {
        string.to_lower()
    };
    assert_eq!(converted.to_string(), result);
}

#[rstest]
#[case("abc", true)]
#[case("abcț", false)]
fn testIsAscii(#[case] string: &str, #[case] result: bool) {
    assert_eq!(from(string).is_ascii(), result);
}

#[rstest]
#[case("ăĂâÂîÎșȘțȚ", "aAaAiIsStT")]
fn testToAscii(#[case] string: &str, #[case] result: &str) {
    assert_eq!(from(string).to_ascii().to_string(), result);
}

const CP: [i64; 7] = [
    0x61,   // a
    0x74,   // t
    0x74,   // t
    0x61,   // a
    0xd800, // surrogate code point
    0x63,   // c
    0x6b,   // k
];

#[rstest]
#[case(Invalid::Ignore, Ok(b"attack".to_vec()))]
#[case(Invalid::Substitute, Ok("atta\u{FFFD}ck".as_bytes().to_vec()))]
#[case(Invalid::Throw, Err(UnicodeError::InvalidCodePoint(0xd800)))]
fn testInvalidOptions(#[case] invalid: Invalid, #[case] result: Result<Vec<u8>, UnicodeError>) {
    assert_eq!(
        Wstr::get_string_from_code_points(&CP, Mode::KeepCase, invalid),
        result
    );
}
