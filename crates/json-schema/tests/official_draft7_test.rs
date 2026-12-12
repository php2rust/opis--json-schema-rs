//! Upstream: opis/json-schema tests/OfficialDraft7Test.php
#![expect(
    non_snake_case,
    reason = "test names follow the upstream PHPUnit methods"
)]

use crate::abstract_official_draft_test as official;

/// `getDraft()`.
const DRAFT: &str = "07";

#[test]
fn testSelf() {
    official::test_self(DRAFT);
}

#[test]
fn testBasic() {
    official::test_basic(DRAFT);
}

#[test]
fn testOptional() {
    official::test_optional(DRAFT);
}
