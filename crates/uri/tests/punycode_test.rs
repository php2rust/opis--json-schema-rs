//! Upstream: opis/uri tests/PunycodeTest.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use php2rs_opis_uri::{Punycode, PunycodeError};
use rstest::rstest;

#[rstest]
#[case("opis.io", "opis.io")]
#[case("șăîț.example.com", "xn--fda5bx8cka.example.com")]
// https://en.wikipedia.org/wiki/IDN_Test_TLDs
#[case("إختبار", "xn--kgbechtv")]
#[case("آزمایشی", "xn--hgbk6aj7f53bba")]
#[case("测试", "xn--0zwm56d")]
#[case("測試", "xn--g6w251d")]
#[case("испытание", "xn--80akhbyknj4f")]
#[case("परीक्षा", "xn--11b5bs3a9aj6g")]
#[case("δοκιμή", "xn--jxalpdlp")]
#[case("테스트", "xn--9t4b11yi5a")]
#[case("טעסט", "xn--deba0ad")]
#[case("テスト", "xn--zckzah")]
#[case("பரிட்சை", "xn--hlcj6aya9esc7a")]
fn testValidData(#[case] decoded: &str, #[case] encoded: &str) {
    let p_encoded = Punycode::encode(decoded.as_bytes()).unwrap();
    let p_decoded = Punycode::decode(encoded.as_bytes()).unwrap();

    assert_eq!(
        (p_decoded.as_slice(), p_encoded.as_slice()),
        (decoded.as_bytes(), encoded.as_bytes())
    );
}

#[rstest]
#[case("xn--xn", false)]
#[case("xn--șțăî", false)]
fn testInvalidData(#[case] data: &str, #[case] encode: bool) {
    let result = if encode {
        Punycode::encode(data.as_bytes())
    } else {
        Punycode::decode(data.as_bytes())
    };
    assert!(matches!(result, Err(PunycodeError::Punycode(_))));
}
