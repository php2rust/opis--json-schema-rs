//! The built-in string formats.
//!
//! `filter_var()`'s `FILTER_VALIDATE_EMAIL` is written here by hand from
//! its observed answers (`oracle/recorders/json_schema_formats.php`);
//! `idn_to_ascii()` (UTS #46) is the `idna` crate, with the transitional
//! mapping PHP's default option applies.
//!
//! Upstream: opis/json-schema src/Formats/DateTimeFormats.php
//! Upstream: opis/json-schema src/Formats/IriFormats.php
//! Upstream: opis/json-schema src/Formats/MiscFormats.php
//! Upstream: opis/json-schema src/Formats/UriFormats.php

use std::borrow::Cow;
use std::sync::LazyLock;

use idna::punycode;
use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46, verify_dns_length};
use idna_adapter::{Adapter, RTL_MASK};
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::net::validate_ip;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_opis_uri::UriTemplate;

use crate::php;
use crate::uri::{self, Uri};

/// A pattern compiled once (`None` if it does not compile).
type Pattern = LazyLock<Option<Pcre>>;

/// `DateTimeFormats::DATE_REGEX`.
static DATE_REGEX: Pattern =
    LazyLock::new(|| Pcre::new(br"/^(\d{4})-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])\z/i").ok());

/// `DateTimeFormats::TIME_REGEX`.
static TIME_REGEX: Pattern = LazyLock::new(|| {
    Pcre::new(
        br"/^([01][0-9]|2[0-3]):([0-5][0-9]):([0-5][0-9]|60)(\.[0-9]+)?(Z|([+\-])([01][0-9]|2[0-3]):([0-5][0-9]))?\z/i",
    )
    .ok()
});

/// `DateTimeFormats::DATE_TIME_REGEX`.
static DATE_TIME_REGEX: Pattern = LazyLock::new(|| {
    Pcre::new(
        br"/^(\d{4})-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):([0-5][0-9]):([0-5][0-9]|60)(\.[0-9]+)?(Z|([+\-])([01][0-9]|2[0-3]):([0-5][0-9]))?\z/i",
    )
    .ok()
});

/// `DateTimeFormats::DURATION_REGEX`.
static DURATION_REGEX: Pattern = LazyLock::new(|| {
    Pcre::new(
        br"/^P?((((\d+D)|((\d+M(\d+D)?)|(\d+Y(\d+M(\d+D)?)?)))(T((\d+S)|(\d+M(\d+S)?)|(\d+H(\d+M(\d+S)?)?)))?)|(T((\d+S)|(\d+M(\d+S)?)|(\d+H(\d+M(\d+S)?)?)))|(\d+W))\z/i",
    )
    .ok()
});

/// `MiscFormats::UUID_REGEX`.
static UUID_REGEX: Pattern = LazyLock::new(|| {
    Pcre::new(br"/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\z/i").ok()
});

/// `(bool) preg_match($pattern, $value)`.
fn matches(pattern: &Pattern, value: &[u8]) -> bool {
    pattern
        .as_ref()
        .is_some_and(|p| p.is_match(value).unwrap_or(false))
}

/// `checkdate($month, $day, $year)` on the first three groups of a date
/// match (year, month, day).
fn check_date_groups(pattern: &Pattern, value: &[u8]) -> bool {
    let Some(groups) = pattern
        .as_ref()
        .and_then(|p| php::preg_match_groups(p, value))
    else {
        return false;
    };
    let number = |i: usize| -> i64 {
        groups
            .get(i)
            .and_then(|g| str::from_utf8(g).ok())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    };
    checkdate(number(2), number(3), number(1))
}

/// `checkdate($month, $day, $year)`.
const fn checkdate(month: i64, day: i64, year: i64) -> bool {
    if month < 1 || month > 12 || day < 1 || year < 1 || year > 32767 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day <= days
}

/// `DateTimeFormats::date($value)`.
pub fn date(value: &[u8]) -> bool {
    check_date_groups(&DATE_REGEX, value)
}

/// `DateTimeFormats::time($value)`.
pub fn time(value: &[u8]) -> bool {
    matches(&TIME_REGEX, value)
}

/// `DateTimeFormats::dateTime($value)`.
pub fn date_time(value: &[u8]) -> bool {
    check_date_groups(&DATE_TIME_REGEX, value)
}

/// `DateTimeFormats::duration($value)`.
pub fn duration(value: &[u8]) -> bool {
    matches(&DURATION_REGEX, value)
}

/// `UriFormats::uri($value)`: an absolute URI.
pub fn uri(value: &[u8]) -> bool {
    let Ok(value) = str::from_utf8(value) else {
        return false;
    };
    !value.is_empty() && uri::parse(value, false).is_some_and(|u| u.is_absolute())
}

/// `UriFormats::uriReference($value)`.
pub fn uri_reference(value: &[u8]) -> bool {
    let Ok(value) = str::from_utf8(value) else {
        return false;
    };
    value.is_empty() || uri::parse(value, false).is_some()
}

/// `UriFormats::uriTemplate($value)`.
pub fn uri_template(value: &[u8]) -> bool {
    let Ok(value) = str::from_utf8(value) else {
        return false;
    };
    value.is_empty() || UriTemplate::is_template(value) || uri::parse(value, false).is_some()
}

/// `IriFormats::SKIP`.
const SKIP: [i64; 10] = [0x23, 0x26, 0x2f, 0x3a, 0x3d, 0x3f, 0x40, 0x5b, 0x5c, 0x5d];

/// `Uri::parseComponents(Uri::encodeComponent($value, SKIP), true, true)`.
fn iri_components(value: &[u8]) -> Option<uri::Components> {
    let encoded = Uri::encode_component(value, Some(&SKIP)).ok()?;
    Uri::parse_components(&encoded, true, true)
}

/// `IriFormats::iri($value)`.
pub fn iri(value: &[u8]) -> bool {
    !value.is_empty()
        && iri_components(value).is_some_and(|c| c.scheme.as_deref().is_some_and(|s| !s.is_empty()))
}

/// `IriFormats::iriReference($value)`.
pub fn iri_reference(value: &[u8]) -> bool {
    value.is_empty() || iri_components(value).is_some()
}

/// `idn_to_ascii($value, 0, INTL_IDNA_VARIANT_UTS46)`: `None` for
/// `false`.
///
/// PHP's default option is transitional processing, which maps
/// the deviation characters (ß, ς, ZWJ, ZWNJ) before the UTS #46 steps.
/// It does not check the bidi rule (no `IDNA_CHECK_BIDI`), which the
/// `idna` crate always checks: a domain that fails there and has
/// right-to-left characters is converted again by [`to_ascii_without_bidi`].
pub fn idn_to_ascii(value: &[u8]) -> Option<String> {
    let text = str::from_utf8(value).ok()?;
    let mut mapped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{DF}' | '\u{1E9E}' => mapped.push_str("ss"),
            '\u{3C2}' | '\u{3A3}' => mapped.push('\u{3C3}'),
            '\u{200C}' | '\u{200D}' => {}
            _ => mapped.push(c),
        }
    }
    Uts46::new()
        .to_ascii(
            mapped.as_bytes(),
            AsciiDenyList::EMPTY,
            Hyphens::CheckFirstLast,
            DnsLength::VerifyAllowRootDot,
        )
        .ok()
        .map(Cow::into_owned)
        .or_else(|| to_ascii_without_bidi(&mapped))
        .filter(|domain| {
            // ICU reads the ASCII labels at the start first. It removes the
            // joiners and the ignored characters after that, so a last label
            // that has only these is empty.
            let rest = text.trim_start_matches(|c: char| c.is_ascii());
            let start = text.strip_suffix(rest).unwrap_or_default();
            rest.is_empty()
                || !domain.ends_with('.')
                || !start.ends_with('.')
                || start
                    .to_ascii_lowercase()
                    .split('.')
                    .any(|l| l.starts_with("xn--"))
                || rest.contains(['.', '\u{3002}', '\u{FF0E}', '\u{FF61}'])
        })
        .filter(|domain| !domain.split('.').any(has_hyphens_3_4))
}

/// `UIDNA_ERROR_HYPHEN_3_4`: hyphens as the third and the fourth UTF-16
/// unit of a label, as ICU counts them.
fn has_hyphens_3_4(label: &str) -> bool {
    let decoded = label
        .strip_prefix("xn--")
        .and_then(punycode::decode_to_string);
    let mut units = decoded.as_deref().unwrap_or(label).encode_utf16().skip(2);
    let hyphen = Some(u16::from(b'-'));
    units.next() == hyphen && units.next() == hyphen
}

/// UTS #46 `ToASCII` (nontransitional, no hyphen at the start or the end
/// of a label, no STD3 rules, `VerifyDnsLength` with a root dot) without
/// the bidi rule, for a domain with right-to-left characters (`None` for
/// any other domain: the `idna` crate's answer stands).
fn to_ascii_without_bidi(text: &str) -> Option<String> {
    let adapter = Adapter::new();
    let mapped: String = adapter.map_normalize(text.chars()).collect();
    let right_to_left = |text: &str| {
        text.chars()
            .any(|c| RTL_MASK.intersects(adapter.bidi_class(c).to_mask()))
    };
    let mut is_bidi = right_to_left(&mapped);
    let mut labels = Vec::new();
    for label in mapped.split('.') {
        if label.contains('\u{FFFD}') {
            return None;
        }
        let (unicode, ascii) = match label.strip_prefix("xn--") {
            Some(encoded) => {
                let decoded = punycode::decode_to_string(encoded)?;
                let valid: String = adapter.normalize_validate(decoded.chars()).collect();
                if decoded.is_empty() || decoded.is_ascii() || valid != decoded {
                    return None;
                }
                (decoded, label.to_owned())
            }
            None if label.is_ascii() => (label.to_owned(), label.to_owned()),
            None => (
                label.to_owned(),
                format!("xn--{}", punycode::encode_str(label)?),
            ),
        };
        if unicode.starts_with('-') || unicode.ends_with('-') {
            return None;
        }
        if unicode.chars().next().is_some_and(|c| adapter.is_mark(c)) {
            return None;
        }
        is_bidi |= right_to_left(&unicode);
        labels.push(ascii);
    }
    let domain = labels.join(".");
    (is_bidi && verify_dns_length(&domain, true)).then_some(domain)
}

/// `IriFormats::idnHostname($value)`: an empty value throws, as
/// `idn_to_ascii('')` does.
///
/// # Errors
///
/// `ValueError` for an empty value.
pub fn idn_hostname(value: &[u8]) -> Result<bool, Thrown> {
    if value.is_empty() {
        return Err(Thrown::new(
            "ValueError",
            "idn_to_ascii(): Argument #1 ($domain) cannot be empty",
            0,
        ));
    }
    Ok(idn_to_ascii(value).is_some_and(|host| Uri::is_valid_host(&host)))
}

/// `IriFormats::idnEmail($value)`: the name and the domain (split at the
/// last `@`) each through `idn_to_ascii()`, then `FILTER_VALIDATE_EMAIL`.
pub fn idn_email(value: &[u8]) -> bool {
    idn_email_with(value, &idn_to_ascii)
}

/// `IriFormats::idnEmail($value, $idn)` with an IDN conversion (`None`
/// where it gives `null`).
pub fn idn_email_with(value: &[u8], idn: &dyn Fn(&[u8]) -> Option<String>) -> bool {
    // preg_match('/^(?<name>.+)@(?<domain>.+)\z/u', $value, $m)
    if str::from_utf8(value).is_err() || value.contains(&b'\n') {
        return false;
    }
    let Some(at) = value.iter().rposition(|&b| b == b'@') else {
        return false;
    };
    let (name, domain) = (&value[..at], &value[at + 1..]);
    if name.is_empty() || domain.is_empty() {
        return false;
    }
    let (Some(name), Some(domain)) = (idn(name), idn(domain)) else {
        return false;
    };
    email(format!("{name}@{domain}").as_bytes())
}

/// `MiscFormats::ipv4($value)`.
pub fn ipv4(value: &[u8]) -> bool {
    validate_ip(value, true, false)
}

/// `MiscFormats::ipv6($value)`.
pub fn ipv6(value: &[u8]) -> bool {
    validate_ip(value, false, true)
}

/// `MiscFormats::uuid($value)`.
pub fn uuid(value: &[u8]) -> bool {
    matches(&UUID_REGEX, value)
}

/// The `hostname` format: `Uri::isValidHost($value)`.
pub fn hostname(value: &[u8]) -> bool {
    str::from_utf8(value).is_ok_and(Uri::is_valid_host)
}

/// `MiscFormats::email($value)`: `filter_var($value,
/// FILTER_VALIDATE_EMAIL) !== false`.
pub fn email(value: &[u8]) -> bool {
    if value.len() > 320 || units(value) >= 255 {
        return false;
    }
    let Some(at) = local_part_end(value) else {
        return false;
    };
    if units(&value[..at]) >= 65 {
        return false;
    }
    let domain = &value[at + 1..];
    domain_name(domain) || address_literal(domain)
}

/// The length of the address in the units the 255 and 64 limits count:
/// a quoted pair is one unit, quotes around a unit are not counted.
fn units(value: &[u8]) -> usize {
    let mut count = 0;
    let mut i = 0;
    while i < value.len() {
        if value[i] == b'"' {
            i += 1;
            if value.get(i) == Some(&b'"') {
                break;
            }
            continue;
        }
        if value[i] == b'\\' {
            match value.get(i + 1) {
                Some(&c) if c <= 0x7e => i += 2,
                _ => break,
            }
        } else {
            i += 1;
        }
        count += 1;
        // A quote after the unit belongs to it when another quote follows.
        if value.get(i) == Some(&b'"') && value.get(i + 1) == Some(&b'"') {
            i += 1;
        }
    }
    count
}

/// An `atext` character of a dot-atom local part.
const fn is_atext(c: u8) -> bool {
    matches!(c, 0x21 | 0x23..=0x27 | 0x2A | 0x2B | 0x2D | 0x2F..=0x39 | 0x3D | 0x3F | 0x5E..=0x7E)
        || c.is_ascii_alphabetic()
}

/// A character of a quoted local part (other than a quoted pair).
const fn is_qtext(c: u8) -> bool {
    matches!(c, 0x01..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F | 0x21 | 0x23..=0x5B | 0x5D..=0x7F)
}

/// The index of the `@` after a valid local part: words (atoms or quoted
/// strings) joined by single dots.
fn local_part_end(value: &[u8]) -> Option<usize> {
    let mut i = 0;
    loop {
        if value.get(i) == Some(&b'"') {
            i += 1;
            loop {
                match value.get(i)? {
                    b'"' => break,
                    b'\\' if value.get(i + 1).is_some_and(|&c| c <= 0x7f) => i += 2,
                    &c if is_qtext(c) => i += 1,
                    _ => return None,
                }
            }
            i += 1;
        } else {
            let start = i;
            while value.get(i).copied().is_some_and(is_atext) {
                i += 1;
            }
            if i == start {
                return None;
            }
        }
        match value.get(i)? {
            b'.' => i += 1,
            b'@' => return Some(i),
            _ => return None,
        }
    }
}

/// `[a-z0-9]+(?:-+[a-z0-9]+)*`: alphanumerics with inner hyphens.
fn is_ldh(label: &[u8]) -> bool {
    !label.is_empty()
        && label
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'-')
        && label.first().is_some_and(u8::is_ascii_alphanumeric)
        && label.last().is_some_and(u8::is_ascii_alphanumeric)
}

/// A domain name: two or more labels of at most 63 characters, the last
/// one starting with a letter (or an `xn--` label).
fn domain_name(domain: &[u8]) -> bool {
    let labels: Vec<&[u8]> = domain.split(|&c| c == b'.').collect();
    let Some((tld, rest)) = labels.split_last() else {
        return false;
    };
    if rest.is_empty() || labels.iter().any(|l| l.len() > 63) {
        return false;
    }
    let label_ok = |label: &[u8]| {
        is_ldh(label)
            || (label.len() > 4 && label[..4].eq_ignore_ascii_case(b"xn--") && is_ldh(&label[4..]))
    };
    if !rest.iter().all(|l| label_ok(l)) {
        return false;
    }
    let tld_ok = tld.first().is_some_and(u8::is_ascii_alphabetic) && is_ldh(tld);
    tld_ok
        || (tld.len() > 4
            && tld[..4].eq_ignore_ascii_case(b"xn--")
            && tld[4].is_ascii_alphanumeric()
            && is_ldh(&tld[4..]))
}

/// An IPv4 octet without leading zeros.
fn octet(part: &[u8]) -> bool {
    !part.is_empty()
        && part.len() <= 3
        && part.iter().all(u8::is_ascii_digit)
        && (part.len() == 1 || part[0] != b'0')
        && str::from_utf8(part)
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .is_some_and(|n| n <= 255)
}

/// A dotted IPv4 address.
fn ipv4_literal(text: &[u8]) -> bool {
    let parts: Vec<&[u8]> = text.split(|&c| c == b'.').collect();
    parts.len() == 4 && parts.iter().all(|p| octet(p))
}

/// One to four hex digits.
fn hex_group(group: &[u8]) -> bool {
    (1..=4).contains(&group.len()) && group.iter().all(u8::is_ascii_hexdigit)
}

/// Colon-separated hex groups (empty text: none), `None` if one is not
/// a group.
fn groups(text: &[u8]) -> Option<usize> {
    if text.is_empty() {
        return Some(0);
    }
    let parts: Vec<&[u8]> = text.split(|&c| c == b':').collect();
    parts.iter().all(|g| hex_group(g)).then_some(parts.len())
}

/// IPv6 groups: `full` groups, or at most `compressed` groups around one
/// `::`.
fn ipv6_groups(text: &[u8], full: usize, compressed: usize) -> bool {
    let double = text.windows(2).position(|w| w == b"::");
    double.map_or_else(
        || groups(text) == Some(full),
        |at| {
            let (left, right) = (&text[..at], &text[at + 2..]);
            match (groups(left), groups(right)) {
                (Some(l), Some(r)) => l + r <= compressed,
                _ => false,
            }
        },
    )
}

/// `[IPv4]`, `[IPv6:...]` or `[IPv6:...:IPv4]`.
fn address_literal(domain: &[u8]) -> bool {
    let Some(inner) = domain.strip_prefix(b"[").and_then(|d| d.strip_suffix(b"]")) else {
        return false;
    };
    let Some(v6) = inner
        .get(..5)
        .filter(|p| p.eq_ignore_ascii_case(b"IPv6:"))
        .map(|_| &inner[5..])
    else {
        return ipv4_literal(inner);
    };
    let last_colon = v6.iter().rposition(|&c| c == b':');
    if let Some(colon) = last_colon
        && v6[colon + 1..].contains(&b'.')
    {
        // IPv4 in the last 32 bits: six groups, or at most four around `::`.
        let (head, v4) = (&v6[..=colon], &v6[colon + 1..]);
        if !ipv4_literal(v4) {
            return false;
        }
        if head.ends_with(b"::") {
            return ipv6_groups(head, 6, 4);
        }
        let Some(head) = head.strip_suffix(b":") else {
            return false;
        };
        return ipv6_groups(head, 6, 4);
    }
    ipv6_groups(v6, 8, 6)
}
