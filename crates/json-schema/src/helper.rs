//! `Opis\JsonSchema\Helper`: JSON types of PHP values, value equality,
//! `multipleOf`, patterns and array/object conversions.
//!
//! Upstream: opis/json-schema src/Helper.php

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::numeric::round;
use php2rs_compatibility_tools::value::ops;
use php2rs_compatibility_tools::value::value::Value;

use crate::php;

/// `Helper::JSON_TYPES`.
pub const JSON_TYPES: [&str; 6] = ["string", "number", "boolean", "null", "object", "array"];

/// `Helper::JSON_SUBTYPES`: subtype => super type.
pub const JSON_SUBTYPES: [(&str, &str); 1] = [("integer", "number")];

/// `Helper::$useBCMath`.
static USE_BC_MATH: AtomicBool = AtomicBool::new(true);

/// `Helper::$numberScale`.
static NUMBER_SCALE: AtomicU8 = AtomicU8::new(14);

/// `Helper::$useBCMath = $value` (true by default; the bcmath steps are
/// always available in this port).
pub fn set_use_bc_math(value: bool) {
    USE_BC_MATH.store(value, Ordering::Relaxed);
}

/// `Helper::$numberScale = $scale` (14 by default).
pub fn set_number_scale(scale: u8) {
    NUMBER_SCALE.store(scale, Ordering::Relaxed);
}

/// `Helper::$numberScale`.
pub fn number_scale() -> u8 {
    NUMBER_SCALE.load(Ordering::Relaxed)
}

/// `Helper::isValidJsonType($type)`.
pub fn is_valid_json_type(type_: &str) -> bool {
    JSON_SUBTYPES.iter().any(|(sub, _)| *sub == type_) || JSON_TYPES.contains(&type_)
}

/// `Helper::getJsonSuperType($type)`.
pub fn get_json_super_type(type_: &str) -> Option<&'static str> {
    JSON_SUBTYPES
        .iter()
        .find(|(sub, _)| *sub == type_)
        .map(|(_, sup)| *sup)
}

/// `Helper::getJsonType($value, $use_subtypes)`.
pub fn get_json_type(value: &Value, use_subtypes: bool) -> Option<&'static str> {
    let type_ = match value {
        Value::Null => "null",
        Value::Int(_) => "integer",
        Value::Float(_) => "number",
        Value::Bool(_) => "boolean",
        Value::String(_) => "string",
        Value::Object(_) => "object",
        Value::Array(array) => return is_indexed_array(array).then_some("array"),
        Value::Resource(_) => return None,
    };
    if use_subtypes {
        if type_ == "number" && is_multiple_of(value, &Value::Int(1), None) {
            return Some("integer");
        }
    } else if type_ == "integer" {
        return Some("number");
    }
    Some(type_)
}

/// `Helper::jsonTypeMatches($type, $allowed)` with a single allowed type.
#[expect(
    clippy::suspicious_operation_groupings,
    reason = "the super type of the data type is compared with the allowed type"
)]
pub fn json_type_matches(type_: &str, allowed: &str) -> bool {
    if allowed.is_empty() {
        return false;
    }
    type_ == allowed || get_json_super_type(type_) == Some(allowed)
}

/// `Helper::jsonTypeMatches($type, $allowed)` with a list of types.
pub fn json_type_matches_any<S: AsRef<str>>(type_: &str, allowed: &[S]) -> bool {
    if allowed.is_empty() {
        return false;
    }
    if allowed.iter().any(|a| a.as_ref() == type_) {
        return true;
    }
    get_json_super_type(type_).is_some_and(|sup| allowed.iter().any(|a| a.as_ref() == sup))
}

/// `Helper::valueIsOfJsonType($value, $type)`.
pub fn value_is_of_json_type<S: AsRef<str>>(value: &Value, allowed: &[S]) -> bool {
    get_json_type(value, true).is_some_and(|t| json_type_matches_any(t, allowed))
}

/// `Helper::isIndexedArray($array)`: keys 0 to count - 1 all exist.
pub fn is_indexed_array(array: &PhpArray) -> bool {
    (0..i64::try_from(array.len()).unwrap_or(i64::MAX)).all(|i| array.contains_key(&Key::Int(i)))
}

/// `Helper::convertAssocArrayToObject($schema)`.
pub fn convert_assoc_array_to_object(schema: &Value) -> Value {
    let (entries, keep_array) = match schema {
        Value::Array(array) => (array.clone(), is_indexed_array(array)),
        Value::Object(_) => (php::object_vars(schema), false),
        _ => return schema.clone(),
    };
    let mut data = PhpArray::new();
    for (key, value) in entries.iter() {
        let value = if matches!(value, Value::Array(_) | Value::Object(_)) {
            convert_assoc_array_to_object(value)
        } else {
            value.clone()
        };
        data.insert(key.clone(), value);
    }
    if keep_array {
        Value::Array(data)
    } else {
        php::to_object(data)
    }
}

/// `Helper::equals($a, $b)`.
pub fn equals(a: &Value, b: &Value) -> bool {
    if a.identical(b) {
        return true;
    }
    let Some(type_) = get_json_type(a, false) else {
        return false;
    };
    if Some(type_) != get_json_type(b, false) {
        return false;
    }
    match (type_, a, b) {
        ("number", _, _) => php::loose_equals(a, b),
        ("array", Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return false;
            }
            (0..i64::try_from(a.len()).unwrap_or(i64::MAX)).all(|i| {
                let key = Key::Int(i);
                match (a.get(&key), b.get(&key)) {
                    (Some(x), Some(y)) => equals(x, y),
                    _ => false,
                }
            })
        }
        ("object", _, _) => {
            let a = php::object_vars(a);
            let b = php::object_vars(b);
            a.len() == b.len()
                && a.iter()
                    .all(|(prop, value)| b.get(prop).is_some_and(|other| equals(value, other)))
        }
        _ => false,
    }
}

/// A PHP number as a float (`(float)` of the value).
fn float_of(value: &Value) -> f64 {
    ops::to_float(value)
}

/// `Helper::isMultipleOf($number, $divisor, $scale)`.
pub fn is_multiple_of(number: &Value, divisor: &Value, scale: Option<u8>) -> bool {
    let math = if USE_BC_MATH.load(Ordering::Relaxed) {
        Math::BcMath
    } else {
        Math::Float
    };
    is_multiple_of_with(number, divisor, scale, math)
}

/// How [`is_multiple_of_with`] checks the remainder (`Helper::$useBCMath`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Math {
    /// bcmath on the numbers formatted with the scale.
    BcMath,
    /// The float approximation.
    Float,
}

/// `Helper::isMultipleOf($number, $divisor, $scale)` with `$useBCMath`
/// given.
pub fn is_multiple_of_with(number: &Value, divisor: &Value, scale: Option<u8>, math: Math) -> bool {
    let (number_value, divisor_value) = (number, divisor);
    if !number.is_truthy() || php::loose_equals(number, divisor) {
        return true;
    }
    let number = float_of(number);
    let divisor = float_of(divisor);
    if divisor == 0.0 {
        return number == 0.0;
    }
    // maybe we get lucky
    if php::fmod(number, divisor) == 0.0 {
        return true;
    }
    let divisor = divisor.abs();
    #[expect(clippy::float_cmp, reason = "PHP compares with ==")]
    if divisor == 1.0 {
        return false;
    }
    let number = number.abs();
    if divisor > number {
        return false;
    }
    let scale = scale.unwrap_or_else(number_scale);
    if math == Math::Float {
        return approximately_multiple(number, divisor, scale);
    }
    let number = number_text(number_value, number, scale);
    let divisor = number_text(divisor_value, divisor, scale);
    if divisor.parse::<f64>().unwrap_or(0.0) == 0.0 {
        return number == divisor;
    }
    php::bc_is_multiple_of(&number, &divisor, usize::from(scale))
}

/// `Helper::cloneValue($value)`.
pub fn clone_value(value: &Value) -> Value {
    match value {
        Value::Array(array) => {
            let mut out = PhpArray::new();
            for (key, item) in array.iter() {
                out.insert(key.clone(), clone_value(item));
            }
            Value::Array(out)
        }
        Value::Object(_) => {
            let mut out = PhpArray::new();
            for (key, item) in php::object_vars(value).iter() {
                out.insert(key.clone(), clone_value(item));
            }
            php::to_object(out)
        }
        Value::Resource(_) => Value::Null,
        scalar => scalar.clone(),
    }
}

/// `Helper::isValidPattern($pattern)`. A pattern that PHP accepts but
/// the `regex` module does not translate (recursion, conditionals, verbs,
/// ...) counts as valid, as PHP compiles it.
pub fn is_valid_pattern(pattern: &[u8]) -> bool {
    if pattern.windows(2).any(|w| w == b"\\Z") {
        return false;
    }
    let mut regex = vec![0x07];
    regex.extend_from_slice(pattern);
    regex.extend_from_slice(b"\x07u");
    // A pattern the port cannot translate is still one PHP compiles.
    match Pcre::new(&regex) {
        Ok(pcre) => pcre.is_match(b"").is_ok(),
        Err(PcreError::Unsupported(_)) => true,
        Err(PcreError::Compile(_)) => false,
    }
}

/// `Helper::patternToRegex($pattern)`.
pub fn pattern_to_regex(pattern: &[u8]) -> Vec<u8> {
    let mut regex = vec![0x07];
    regex.extend_from_slice(pattern);
    regex.extend_from_slice(b"\x07uD");
    regex
}

/// `Helper::toJSON($data)`.
pub fn to_json(data: &Value) -> Value {
    let (entries, is_object) = match data {
        Value::Array(array) => (array.clone(), false),
        Value::Object(_) => (php::object_vars(data), true),
        _ => return data.clone(),
    };
    let mut map = PhpArray::new();
    let mut is_array = true;
    let mut index = 0_i64;
    for (key, value) in entries.iter() {
        map.insert(key.clone(), to_json(value));
        if is_array {
            if *key == Key::Int(index) {
                index += 1;
            } else {
                is_array = false;
            }
        }
    }
    if is_array && !(map.is_empty() && is_object) {
        Value::Array(map)
    } else {
        php::to_object(map)
    }
}

/// `abs($number - round($number / $divisor) * $divisor) < (10 ** -$scale)`.
#[expect(
    clippy::suboptimal_flops,
    reason = "PHP rounds the product before the subtraction (no fused multiply-add)"
)]
fn approximately_multiple(number: f64, divisor: f64, scale: u8) -> bool {
    (number - round(number / divisor, 0) * divisor).abs() < 10_f64.powi(-i32::from(scale))
}

/// `number_format(abs($value), $scale, '.', '')`: an integer keeps all
/// its digits, as PHP formats an `int` without a float conversion.
fn number_text(value: &Value, as_float: f64, scale: u8) -> String {
    match value {
        Value::Int(i) if *i != i64::MIN => {
            let digits = i.unsigned_abs().to_string();
            if scale == 0 {
                digits
            } else {
                format!("{digits}.{}", "0".repeat(usize::from(scale)))
            }
        }
        _ => php::number_format(as_float, scale),
    }
}
