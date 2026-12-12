//! PHP functions and language rules the port needs: object properties
//! (`property_exists()`, `get_object_vars()`, `$o->{$name}`),
//! `preg_match()`, `json_decode()`, `round()` / `number_format()` and
//! the bcmath steps of `Helper::isMultipleOf()`.
//!
//! Upstream: none

use std::cmp::Ordering;
use std::iter;

use num_bigint::BigInt;
use php_pcre::Pcre;
use php_value::array::{Key, PhpArray};
use php_value::object::StdClass;
use php_value::ops::{compare, to_string};
use php_value::string::PhpString;
use php_value::value::Value;
use php_value::{compare, json};

/// `is_object($value)`.
pub const fn is_object(value: &Value) -> bool {
    matches!(value, Value::Object(_))
}

/// `get_object_vars($object)` (an empty array for a value that is not an
/// object).
pub fn object_vars(value: &Value) -> PhpArray {
    match value {
        Value::Object(object) => object.properties(),
        _ => PhpArray::new(),
    }
}

/// `property_exists($object, $name)`: also true for a `null` value.
pub fn property_exists(value: &Value, name: &Key) -> bool {
    match value {
        Value::Object(object) => object.properties().contains_key(name),
        _ => false,
    }
}

/// `property_exists($object, $name)` for a string name.
pub fn has_property(value: &Value, name: &str) -> bool {
    property_exists(value, &Key::from_bytes(name.as_bytes()))
}

/// `$object->{$name}` (`null` when it is not set).
pub fn property(value: &Value, name: &Key) -> Value {
    match value {
        Value::Object(object) => object.properties().get(name).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

/// `$object->{$name}` for a string name.
pub fn get(value: &Value, name: &str) -> Value {
    property(value, &Key::from_bytes(name.as_bytes()))
}

/// `$object->{$name} = $value` on a `stdClass` (or any object that keeps
/// its properties in a store).
pub fn set_property(object: &Value, name: &Key, value: Value) {
    if let Value::Object(object) = object {
        if let Some(store) = object.property_store() {
            store.set_bytes(&name.bytes(), value);
        } else if let Some(Err(_)) | None = object.set_property(&name.bytes(), value) {
            // An object without writable properties keeps its state, as
            // PHP's readonly classes would throw: nothing to do here.
        }
    }
}

/// `unset($object->{$name})`.
pub fn unset_property(object: &Value, name: &Key) {
    if let Value::Object(object) = object
        && let Some(store) = object.property_store()
    {
        store.unset(&String::from_utf8_lossy(&name.bytes()));
    }
}

/// `(object) $array`.
pub fn to_object(array: PhpArray) -> Value {
    StdClass::object(array)
}

/// `count($value)` of an array (0 for other values, which PHP refuses).
pub fn count(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        _ => 0,
    }
}

/// `(string) $value` of a scalar ("" when PHP would throw).
pub fn string_of(value: &Value) -> PhpString {
    to_string(value).unwrap_or_default()
}

/// A PHP string as Rust text (bytes that are not UTF-8 are replaced).
pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `$a == $b`.
pub fn loose_equals(a: &Value, b: &Value) -> bool {
    compare::loose_equals(a, b)
}

/// `$a < $b`, `$a <= $b`, ... through PHP's comparison.
pub fn compare_values(a: &Value, b: &Value) -> Ordering {
    compare(a, b)
}

/// `json_decode($json, false)`: `None` (PHP's `null`) on a syntax error.
pub fn json_decode(json: &[u8]) -> Option<Value> {
    json::decode_object(json, 512, false).ok()
}

/// `preg_match($pattern, $subject)`: `None` where PHP returns `false`
/// (a pattern that does not compile, or a match error).
pub fn preg_match(pattern: &[u8], subject: &[u8]) -> Option<bool> {
    let regex = Pcre::new(pattern).ok()?;
    regex.is_match(subject).ok()
}

/// `preg_match($pattern, $subject, $m)`: the groups (`""` for a group
/// that did not take part before the last one that did), `None` without
/// a match or on an error.
pub fn preg_match_groups(pattern: &Pcre, subject: &[u8]) -> Option<Vec<Vec<u8>>> {
    let groups = pattern.captures_from(subject, 0).ok()??;
    let last = groups.iter().rposition(Option::is_some)?;
    Some(
        groups[..=last]
            .iter()
            .map(|group| {
                group.map_or_else(Vec::new, |(start, end)| {
                    subject.get(start..end).unwrap_or_default().to_vec()
                })
            })
            .collect(),
    )
}

/// `10 ** $power` as PHP's `php_intpow10()`.
fn pow10(power: i32) -> f64 {
    10_f64.powi(power)
}

/// `round($value, $places)` (`PHP_ROUND_HALF_UP`).
pub fn round(value: f64, places: i32) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let exponent = pow10(places.abs());
    let scaled = if places > 0 {
        value * exponent
    } else {
        value / exponent
    };
    let truncated = if value >= 0.0 {
        scaled.floor()
    } else {
        scaled.ceil()
    };
    let back = if places > 0 {
        truncated / exponent
    } else {
        truncated * exponent
    };
    #[expect(clippy::float_cmp, reason = "PHP checks for an exact value")]
    if back == value {
        return value;
    }
    let rounded = if scaled >= 0.0 {
        (scaled + 0.5).floor()
    } else {
        (scaled - 0.5).ceil()
    };
    let result = if places > 0 {
        rounded / exponent
    } else {
        rounded * exponent
    };
    if result.is_finite() { result } else { value }
}

/// `number_format($value, $decimals, '.', '')`.
pub fn number_format(value: f64, decimals: u8) -> String {
    let rounded = round(value, i32::from(decimals));
    let text = format!("{rounded:.prec$}", prec = usize::from(decimals));
    if rounded == 0.0 && text.starts_with('-') {
        text[1..].to_owned()
    } else {
        text
    }
}

/// A decimal string as `number_format()` writes it, as an integer of
/// `scale` decimals (`"1.50"` with scale 2 is 150).
fn scaled_integer(decimal: &str, scale: usize) -> Option<BigInt> {
    let (integer, fraction) = decimal.split_once('.').unwrap_or((decimal, ""));
    let mut digits = String::with_capacity(integer.len() + scale);
    digits.push_str(integer);
    digits.push_str(fraction);
    digits.extend(iter::repeat_n('0', scale.saturating_sub(fraction.len())));
    digits.parse().ok()
}

/// The bcmath part of `Helper::isMultipleOf()` for two decimal strings
/// of `scale` decimals: `bcdiv` (scale 0), `bcmul`, `bcsub`, then
/// `bccomp($x, 0, $scale) === 0`.
pub fn bc_is_multiple_of(number: &str, divisor: &str, scale: usize) -> bool {
    let (Some(number), Some(divisor)) = (
        scaled_integer(number, scale),
        scaled_integer(divisor, scale),
    ) else {
        return false;
    };
    if divisor == BigInt::ZERO {
        return false;
    }
    // number - divisor * trunc(number / divisor), exact at this scale
    let quotient = &number / &divisor;
    number - divisor * quotient == BigInt::ZERO
}

/// `fmod($a, $b)`.
pub fn fmod(a: f64, b: f64) -> f64 {
    a % b
}

/// `quoted_printable_decode($string)`: `=XX` (hex, either case) is the
/// byte; `=` then optional spaces or tabs and a line break is a soft line
/// break (removed); any other `=` stays.
pub fn quoted_printable_decode(value: &[u8]) -> Vec<u8> {
    let hex = |c: u8| {
        char::from(c)
            .to_digit(16)
            .and_then(|d| u8::try_from(d).ok())
    };
    let mut out = Vec::with_capacity(value.len());
    let mut i = 0;
    while let Some(&c) = value.get(i) {
        if c != b'=' {
            out.push(c);
            i += 1;
            continue;
        }
        if let (Some(h), Some(l)) = (
            value.get(i + 1).copied().and_then(hex),
            value.get(i + 2).copied().and_then(hex),
        ) {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        let mut j = i + 1;
        while matches!(value.get(j), Some(b' ' | b'\t')) {
            j += 1;
        }
        match value.get(j) {
            Some(b'\r') if value.get(j + 1) == Some(&b'\n') => i = j + 2,
            Some(b'\r' | b'\n') => i = j + 1,
            // A soft line break at the end of the value
            None => i = j,
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Whether a string is truthy (`""` and `"0"` are not).
pub fn is_truthy_str(value: &str) -> bool {
    !value.is_empty() && value != "0"
}
