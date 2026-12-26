//! `Opis\Uri\Punycode`: RFC 3492 Punycode for host names, one label at a
//! time (`xn--` prefix).
//!
//! Upstream: opis/uri src/Punycode.php
//! Upstream: opis/uri src/PunycodeException.php

use std::error::Error;
use std::fmt;

use php2rs_opis_string::{Invalid, Mode, UnicodeError, UnicodeString};

const BASE: i64 = 36;
const TMIN: i64 = 1;
const TMAX: i64 = 26;
const SKEW: i64 = 38;
const DAMP: i64 = 700;
const INITIAL_BIAS: i64 = 72;
const INITIAL_N: i64 = 0x80;
const PREFIX: &[u8] = b"xn--";
const DELIMITER: i64 = 0x2d;
const MAX_INT: i64 = 0x7fff_ffff;

/// `PunycodeException` (a `RuntimeException`), or the opis/string
/// exception a label that is not UTF-8 raises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PunycodeError {
    /// `PunycodeException($message)`.
    Punycode(String),
    /// `InvalidStringException` from `UnicodeString`.
    Unicode(UnicodeError),
}

impl PunycodeError {
    /// The PHP class name (without namespace).
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Punycode(_) => "PunycodeException",
            Self::Unicode(error) => error.class(),
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Punycode(message) => message.clone(),
            Self::Unicode(error) => error.message(),
        }
    }
}

impl fmt::Display for PunycodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl Error for PunycodeError {}

impl From<UnicodeError> for PunycodeError {
    fn from(error: UnicodeError) -> Self {
        Self::Unicode(error)
    }
}

fn overflow() -> PunycodeError {
    PunycodeError::Punycode("Punycode overflow".to_owned())
}

/// `Punycode`: static functions over byte strings, as PHP's are.
#[derive(Debug, Clone, Copy)]
pub struct Punycode;

impl Punycode {
    /// `encode($input)`: each `.`-separated label with `encodePart()`.
    pub fn encode(input: &[u8]) -> Result<Vec<u8>, PunycodeError> {
        map_labels(input, Self::encode_part)
    }

    /// `decode($input)`: each label with `decodePart()`.
    pub fn decode(input: &[u8]) -> Result<Vec<u8>, PunycodeError> {
        map_labels(input, Self::decode_part)
    }

    /// `normalize($input)`: each label with `normalizePart()`.
    pub fn normalize(input: &[u8]) -> Result<Vec<u8>, PunycodeError> {
        map_labels(input, Self::normalize_part)
    }

    /// `encodePart($input)`: a label with a byte above 0x7E becomes
    /// `xn--` and its lower-cased Punycode; others stay as they are.
    #[expect(
        clippy::many_single_char_names,
        reason = "RFC 3492 names (n, q, t, k, h)"
    )]
    pub fn encode_part(input: &[u8]) -> Result<Vec<u8>, PunycodeError> {
        // NON_ASCII = '#[^\0-\x7E]#'
        if !input.iter().any(|&byte| byte > 0x7e) {
            return Ok(input.to_vec());
        }
        let input = UnicodeString::get_code_points_from_string(input, Mode::LowerCase)?;
        let input_len = to_i64(input.len());
        let mut output: Vec<i64> = input.iter().copied().filter(|&code| code < 0x80).collect();
        let mut delta: i64 = 0;
        let mut n = INITIAL_N;
        let mut bias = INITIAL_BIAS;
        let basic_length = to_i64(output.len());
        let mut handled = basic_length;
        if basic_length != 0 {
            output.push(DELIMITER);
        }
        while handled < input_len {
            let mut m = MAX_INT;
            for &code in &input {
                if code >= n && code < m {
                    m = code;
                }
            }
            if m - n > (MAX_INT - delta) / (handled + 1) {
                return Err(overflow());
            }
            delta += (m - n) * (handled + 1);
            n = m;
            for &code in &input {
                if code < n {
                    delta += 1;
                    if delta == 0 {
                        return Err(overflow());
                    }
                }
                if code == n {
                    let mut q = delta;
                    let mut k = BASE;
                    loop {
                        let t = threshold(k, bias);
                        if q < t {
                            break;
                        }
                        let base_minus_t = BASE - t;
                        q -= t;
                        output.push(encode_digit(t + q % base_minus_t));
                        q /= base_minus_t;
                        k += BASE;
                    }
                    output.push(encode_digit(q));
                    bias = adapt(delta, handled + 1, handled == basic_length);
                    delta = 0;
                    handled += 1;
                }
            }
            delta += 1;
            n += 1;
        }
        let mut result = PREFIX.to_vec();
        result.extend(UnicodeString::get_string_from_code_points(
            &output,
            Mode::KeepCase,
            Invalid::Ignore,
        )?);
        Ok(result)
    }

    /// `decodePart($input)`: a label that starts with `xn--` (any case)
    /// is decoded; others stay as they are. As upstream, the basic code
    /// points before the last `-` are kept with that `-`.
    #[expect(
        clippy::many_single_char_names,
        reason = "RFC 3492 names (n, i, k, t, w)"
    )]
    pub fn decode_part(input: &[u8]) -> Result<Vec<u8>, PunycodeError> {
        if !input
            .get(..PREFIX.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(PREFIX))
        {
            return Ok(input.to_vec());
        }
        let input =
            UnicodeString::get_code_points_from_string(&input[PREFIX.len()..], Mode::LowerCase)?;
        let input_len = to_i64(input.len());
        let (mut output, mut pos, mut output_len) =
            match input.iter().rposition(|&code| code == DELIMITER) {
                None => (Vec::new(), 0, 0),
                Some(last) => {
                    let output = input[..=last].to_vec();
                    if let Some(&code) = output.iter().find(|&&code| code >= 0x80) {
                        return Err(PunycodeError::Punycode(format!(
                            "Non-basic code point is not allowed: {code}"
                        )));
                    }
                    (output, to_i64(last) + 1, to_i64(last) + 1)
                }
            };
        let mut i: i64 = 0;
        let mut n = INITIAL_N;
        let mut bias = INITIAL_BIAS;
        while pos < input_len {
            let old_i = i;
            let mut w: i64 = 1;
            let mut k = BASE;
            loop {
                if pos >= input_len {
                    return Err(PunycodeError::Punycode("Punycode bad input".to_owned()));
                }
                let digit = decode_digit(input[to_usize(pos)]);
                pos += 1;
                if digit >= BASE || digit > (MAX_INT - i) / w {
                    return Err(overflow());
                }
                i += digit * w;
                let t = threshold(k, bias);
                if digit < t {
                    break;
                }
                let t = BASE - t;
                if w > MAX_INT / t {
                    return Err(overflow());
                }
                w *= t;
                k += BASE;
            }
            output_len += 1;
            if i / output_len > MAX_INT - n {
                return Err(overflow());
            }
            n += i / output_len;
            bias = adapt(i - old_i, output_len, old_i == 0);
            i %= output_len;
            splice_in(&mut output, i, n);
            i += 1;
        }
        Ok(UnicodeString::get_string_from_code_points(
            &output,
            Mode::KeepCase,
            Invalid::Ignore,
        )?)
    }

    /// `normalizePart($input)`: lower-cases the label, then encodes it.
    /// Upstream tests `strpos($input, self::DELIMITER) === 0` with the
    /// int 0x2D, which PHP 8 reads as the string `"45"`: a label that
    /// starts with `45` is only validated.
    pub fn normalize_part(input: &[u8]) -> Result<Vec<u8>, PunycodeError> {
        let input = input.to_ascii_lowercase();
        if input.starts_with(b"45") {
            // just validate
            Self::decode_part(&input)?;
            return Ok(input);
        }
        Self::encode_part(&input)
    }
}

fn map_labels(
    input: &[u8],
    part: fn(&[u8]) -> Result<Vec<u8>, PunycodeError>,
) -> Result<Vec<u8>, PunycodeError> {
    let parts = input
        .split(|&byte| byte == b'.')
        .map(part)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(parts.join(&b'.'))
}

/// `array_splice($output, $i, 0, $n)`.
fn splice_in(output: &mut Vec<i64>, i: i64, n: i64) {
    let len = to_i64(output.len());
    let at = if i < 0 { (len + i).max(0) } else { i.min(len) };
    output.insert(to_usize(at), n);
}

const fn encode_digit(digit: i64) -> i64 {
    digit + 0x16 + if digit < 0x1a { 0x4b } else { 0x00 }
}

const fn decode_digit(code: i64) -> i64 {
    if code < 0x3a {
        code - 0x16
    } else if code < 0x5b {
        code - 0x41
    } else if code < 0x7b {
        code - 0x61
    } else {
        BASE
    }
}

const fn threshold(k: i64, bias: i64) -> i64 {
    let d = k - bias;
    if d <= TMIN {
        TMIN
    } else if d >= TMAX {
        TMAX
    } else {
        d
    }
}

const fn adapt(delta: i64, num_points: i64, first_time: bool) -> i64 {
    let mut delta = delta / if first_time { DAMP } else { 2 };
    delta += delta / num_points;
    let mut k = 0;
    let base_tmin_diff = BASE - TMIN;
    let lim = base_tmin_diff * TMAX / 2;
    while delta > lim {
        delta /= base_tmin_diff;
        k += BASE;
    }
    k + (base_tmin_diff + 1) * delta / (delta + SKEW)
}

fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn to_usize(n: i64) -> usize {
    usize::try_from(n).unwrap_or(0)
}
