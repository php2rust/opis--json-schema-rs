//! `Opis\String\UnicodeString`: a string as a list of code points.
//!
//! PHP passes a text argument as `string|self|int[]|string[]`; the port
//! takes a [`Text`]. Methods that read a PHP string argument return
//! `Err(UnicodeError::InvalidString)` where PHP throws on bad UTF-8.
//!
//! Upstream: opis/string src/UnicodeString.php
//! Upstream: opis/string res/ascii.php
//! Upstream: opis/string res/fold.php
//! Upstream: opis/string res/lower.php
//! Upstream: opis/string res/upper.php

// PHP's per-instance caches only save work, so the port recomputes. The
// `res/*.php` maps are kept as `res/*.tsv` (`scripts/string_maps.py`).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::result::Result as StdResult;
use std::sync::OnceLock;

use crate::exception::{AccessError, UnicodeError};
use crate::php::{array_pad, array_slice, array_splice, chr, to_i64, to_usize};

/// The case (or ASCII) map a method applies (`KEEP_CASE` and friends).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    /// `KEEP_CASE`: no map.
    #[default]
    KeepCase,
    /// `LOWER_CASE` (`res/lower.php`).
    LowerCase,
    /// `UPPER_CASE` (`res/upper.php`).
    UpperCase,
    /// `FOLD_CASE` (`res/fold.php`), for case-insensitive compares.
    FoldCase,
    /// `ASCII_CONV` (`res/ascii.php`).
    AsciiConv,
}

/// What `getStringFromCodePoints()` does with an invalid code point
/// (`INVALID_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Invalid {
    /// `INVALID_IGNORE`: leave it out.
    #[default]
    Ignore,
    /// `INVALID_SUBSTITUTE`: write U+FFFD.
    Substitute,
    /// `INVALID_THROW`: `InvalidCodePointException`.
    Throw,
}

/// A text argument: `string|self|int[]|string[]` (and the `int` that
/// `pad()` and `offsetSet()` accept).
#[derive(Debug, Clone, Copy)]
pub enum Text<'a> {
    /// A PHP string (bytes, read as UTF-8).
    Bytes(&'a [u8]),
    /// A `UnicodeString`.
    Unicode(&'a UnicodeString),
    /// An `int[]` of code points.
    CodePoints(&'a [i64]),
    /// A `string[]` of chars. Only `pad()` and `offsetSet()` read it (its
    /// first char); elsewhere PHP takes it as no text.
    Chars(&'a [&'a str]),
    /// An `int`: a code point for `pad()` and `offsetSet()`, no text
    /// elsewhere.
    Int(i64),
}

impl<'a> From<&'a str> for Text<'a> {
    fn from(text: &'a str) -> Self {
        Self::Bytes(text.as_bytes())
    }
}

impl<'a> From<&'a String> for Text<'a> {
    fn from(text: &'a String) -> Self {
        Self::Bytes(text.as_bytes())
    }
}

impl<'a> From<&'a [u8]> for Text<'a> {
    fn from(text: &'a [u8]) -> Self {
        Self::Bytes(text)
    }
}

impl<'a, const N: usize> From<&'a [u8; N]> for Text<'a> {
    fn from(text: &'a [u8; N]) -> Self {
        Self::Bytes(text)
    }
}

impl<'a> From<&'a UnicodeString> for Text<'a> {
    fn from(text: &'a UnicodeString) -> Self {
        Self::Unicode(text)
    }
}

impl<'a> From<&'a [i64]> for Text<'a> {
    fn from(codes: &'a [i64]) -> Self {
        Self::CodePoints(codes)
    }
}

impl<'a> From<&'a Vec<i64>> for Text<'a> {
    fn from(codes: &'a Vec<i64>) -> Self {
        Self::CodePoints(codes)
    }
}

impl<'a> From<&'a [&'a str]> for Text<'a> {
    fn from(chars: &'a [&'a str]) -> Self {
        Self::Chars(chars)
    }
}

impl From<i64> for Text<'_> {
    fn from(code: i64) -> Self {
        Self::Int(code)
    }
}

/// `UnicodeString`: an immutable list of code points (only
/// [`UnicodeString::offset_set`] changes one in place).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct UnicodeString {
    codes: Vec<i64>,
}

/// The characters `trim()` removes by default (`" \t\n\r\0\x0B"`).
pub const TRIM_MASK: &str = " \t\n\r\0\x0B";

/// The result of a method that reads a text argument.
pub type Result<T> = StdResult<T, UnicodeError>;

impl UnicodeString {
    const fn new(codes: Vec<i64>) -> Self {
        Self { codes }
    }

    /// `codePoints()`.
    #[must_use]
    pub fn code_points(&self) -> &[i64] {
        &self.codes
    }

    /// `chars()`: each code point as a UTF-8 string.
    #[must_use]
    pub fn chars(&self) -> Vec<String> {
        self.codes
            .iter()
            .map(|&code| Self::get_char_from_code_point(code))
            .collect()
    }

    /// `length()`: the number of code points.
    #[must_use]
    pub fn length(&self) -> i64 {
        to_i64(self.codes.len())
    }

    /// `isEmpty()`.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// `equals($text, $ignoreCase)`.
    pub fn equals<'a>(&self, text: impl Into<Text<'a>>, ignore_case: bool) -> Result<bool> {
        Ok(self.compare_to(text, ignore_case)? == 0)
    }

    /// `compareTo($text, $ignoreCase)`: -1, 0 or 1 (shorter is less;
    /// then code point by code point).
    pub fn compare_to<'a>(&self, text: impl Into<Text<'a>>, ignore_case: bool) -> Result<i64> {
        let mode = case_mode(ignore_case);
        let text = resolve_code_points(text.into(), mode)?;
        let ordering = match self.codes.len().cmp(&text.len()) {
            Ordering::Equal => self.mapped_codes(mode).cmp(&text),
            other => other,
        };
        Ok(match ordering {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        })
    }

    /// `contains($text, $ignoreCase)`.
    pub fn contains<'a>(&self, text: impl Into<Text<'a>>, ignore_case: bool) -> Result<bool> {
        Ok(self.index_of(text, 0, ignore_case)? != -1)
    }

    /// `startsWith($text, $ignoreCase)`.
    pub fn starts_with<'a>(&self, text: impl Into<Text<'a>>, ignore_case: bool) -> Result<bool> {
        let mode = case_mode(ignore_case);
        let text = resolve_code_points(text.into(), mode)?;
        let len = text.len();
        if len == 0 || len > self.codes.len() {
            return Ok(false);
        }
        Ok(self.mapped_codes(mode)[..len] == text[..])
    }

    /// `endsWith($text, $ignoreCase)`.
    pub fn ends_with<'a>(&self, text: impl Into<Text<'a>>, ignore_case: bool) -> Result<bool> {
        let mode = case_mode(ignore_case);
        let text = resolve_code_points(text.into(), mode)?;
        if text.is_empty() || text.len() > self.codes.len() {
            return Ok(false);
        }
        let codes = self.mapped_codes(mode);
        Ok(codes[codes.len() - text.len()..] == text[..])
    }

    /// `indexOf($text, $offset, $ignoreCase)`: -1 if not found.
    pub fn index_of<'a>(
        &self,
        text: impl Into<Text<'a>>,
        offset: i64,
        ignore_case: bool,
    ) -> Result<i64> {
        let length = self.length();
        let offset = if offset < 0 { offset + length } else { offset };
        if offset < 0 || offset >= length {
            return Ok(-1);
        }
        let mode = case_mode(ignore_case);
        let text = resolve_code_points(text.into(), mode)?;
        let len = to_i64(text.len());
        if len == 0 || offset + len > length {
            return Ok(-1);
        }
        Ok(do_index_of(&self.mapped_codes(mode), &text, offset))
    }

    /// `lastIndexOf($text, $offset, $ignoreCase)`, like `strrpos()`:
    /// -1 if not found.
    pub fn last_index_of<'a>(
        &self,
        text: impl Into<Text<'a>>,
        offset: i64,
        ignore_case: bool,
    ) -> Result<i64> {
        let length = self.length();
        let (mut start, last) = if offset < 0 {
            let start = length + offset;
            if start < 0 {
                return Ok(-1);
            }
            (start, 0)
        } else {
            if offset >= length {
                return Ok(-1);
            }
            (length - 1, offset)
        };
        let mode = case_mode(ignore_case);
        let text = resolve_code_points(text.into(), mode)?;
        let len = to_i64(text.len());
        if len == 0 {
            return Ok(-1);
        }
        if offset < 0 {
            if len > length {
                return Ok(-1);
            }
            start = start.min(length - len);
        } else if offset + len > length {
            return Ok(-1);
        }
        let codes = self.mapped_codes(mode);
        let mut i = start;
        while i >= last {
            let at = to_usize(i);
            if codes.get(at..at + text.len()) == Some(&text[..]) {
                return Ok(i);
            }
            i -= 1;
        }
        Ok(-1)
    }

    /// `ensurePrefix($text, $ignoreCase, $allowPrefixOnly)`: prepends
    /// the part of `$text` the string does not already start with.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "PHP's signature: ($text, $ignoreCase, $allowPrefixOnly)"
    )]
    pub fn ensure_prefix<'a>(
        &self,
        text: impl Into<Text<'a>>,
        ignore_case: bool,
        allow_prefix_only: bool,
    ) -> Result<Self> {
        let mut text = resolve_code_points(text.into(), Mode::KeepCase)?;
        let len = text.len();
        if len == 0 {
            return Ok(self.clone());
        }
        if self.codes.is_empty() {
            return Ok(Self::new(text));
        }
        let prefix = if ignore_case {
            Self::get_mapped_code_points(&text, Mode::FoldCase)
        } else {
            text.clone()
        };
        let mode = case_mode(ignore_case);
        let this_len = self.codes.len();
        let mut part;
        #[expect(clippy::comparison_chain, reason = "keeps upstream's if/elseif/else")]
        if this_len == len {
            part = self.mapped_codes(mode);
            if allow_prefix_only && part == prefix {
                return Ok(self.clone());
            }
            // Remove last element to avoid double check
            part.pop();
        } else if this_len < len {
            part = self.mapped_codes(mode);
            // Checks if this can be a suffix
            if allow_prefix_only && prefix[..this_len] == part[..] {
                let mut codes = self.codes.clone();
                codes.extend_from_slice(&text[this_len..]);
                return Ok(Self::new(codes));
            }
        } else {
            part = self.codes[..len].to_vec();
            if ignore_case {
                part = Self::get_mapped_code_points(&part, Mode::FoldCase);
            }
            if part == prefix {
                return Ok(self.clone());
            }
            // Remove last element to avoid double check
            part.pop();
        }
        let mut copy = len;
        while !part.is_empty() {
            if part == array_slice(&prefix, -to_i64(part.len()), None) {
                copy = len - part.len();
                break;
            }
            part.pop();
        }
        if copy == 0 {
            return Ok(self.clone());
        }
        text.truncate(copy);
        text.extend_from_slice(&self.codes);
        Ok(Self::new(text))
    }

    /// `ensureSuffix($text, $ignoreCase, $allowSuffixOnly)`: appends the
    /// part of `$text` the string does not already end with.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "PHP's signature: ($text, $ignoreCase, $allowSuffixOnly)"
    )]
    pub fn ensure_suffix<'a>(
        &self,
        text: impl Into<Text<'a>>,
        ignore_case: bool,
        allow_suffix_only: bool,
    ) -> Result<Self> {
        let mut text = resolve_code_points(text.into(), Mode::KeepCase)?;
        let len = text.len();
        if len == 0 {
            return Ok(self.clone());
        }
        if self.codes.is_empty() {
            return Ok(Self::new(text));
        }
        let suffix = if ignore_case {
            Self::get_mapped_code_points(&text, Mode::FoldCase)
        } else {
            text.clone()
        };
        let mode = case_mode(ignore_case);
        let this_len = self.codes.len();
        let mut part;
        #[expect(clippy::comparison_chain, reason = "keeps upstream's if/elseif/else")]
        if this_len == len {
            part = self.mapped_codes(mode);
            if allow_suffix_only && part == suffix {
                return Ok(self.clone());
            }
            // Remove first element to avoid double check
            part.remove(0);
        } else if this_len < len {
            part = self.mapped_codes(mode);
            // Checks if this can be a prefix
            if allow_suffix_only && suffix[len - this_len..] == part[..] {
                text.truncate(len - this_len);
                text.extend_from_slice(&self.codes);
                return Ok(Self::new(text));
            }
        } else {
            part = self.codes[this_len - len..].to_vec();
            if ignore_case {
                part = Self::get_mapped_code_points(&part, Mode::FoldCase);
            }
            if part == suffix {
                return Ok(self.clone());
            }
            // Remove first element to avoid double check
            part.remove(0);
        }
        let mut skip = 0;
        while !part.is_empty() {
            if part[..] == suffix[..part.len().min(len)] {
                skip = part.len();
                break;
            }
            part.remove(0);
        }
        if skip == len {
            return Ok(self.clone());
        }
        let mut codes = self.codes.clone();
        codes.extend_from_slice(&text[skip..]);
        Ok(Self::new(codes))
    }

    /// `append($text, $mode)`.
    pub fn append<'a>(&self, text: impl Into<Text<'a>>, mode: Mode) -> Result<Self> {
        let mut codes = self.codes.clone();
        codes.extend(resolve_code_points(text.into(), mode)?);
        Ok(Self::new(codes))
    }

    /// `prepend($text, $mode)`.
    pub fn prepend<'a>(&self, text: impl Into<Text<'a>>, mode: Mode) -> Result<Self> {
        let mut codes = resolve_code_points(text.into(), mode)?;
        codes.extend_from_slice(&self.codes);
        Ok(Self::new(codes))
    }

    /// `insert($text, $offset, $mode)`. A negative offset counts from the
    /// end.
    pub fn insert<'a>(&self, text: impl Into<Text<'a>>, offset: i64, mode: Mode) -> Result<Self> {
        let mut codes = self.codes.clone();
        array_splice(
            &mut codes,
            offset,
            Some(0),
            &resolve_code_points(text.into(), mode)?,
        );
        Ok(Self::new(codes))
    }

    /// `remove($offset, $length)`: the string without that part. A negative
    /// offset counts from the end, and a negative length stops that far from
    /// the end. `None` removes everything from the offset.
    #[must_use]
    pub fn remove(&self, offset: i64, length: Option<i64>) -> Self {
        let mut codes = self.codes.clone();
        array_splice(&mut codes, offset, length, &[]);
        Self::new(codes)
    }

    /// `trim($mask)` (the default mask is [`TRIM_MASK`]).
    pub fn trim<'a>(&self, mask: impl Into<Text<'a>>) -> Result<Self> {
        self.do_trim(mask.into(), true, true)
    }

    /// `trimLeft($mask)`.
    pub fn trim_left<'a>(&self, mask: impl Into<Text<'a>>) -> Result<Self> {
        self.do_trim(mask.into(), true, false)
    }

    /// `trimRight($mask)`.
    pub fn trim_right<'a>(&self, mask: impl Into<Text<'a>>) -> Result<Self> {
        self.do_trim(mask.into(), false, true)
    }

    /// `reverse()`.
    #[must_use]
    pub fn reverse(&self) -> Self {
        Self::new(self.codes.iter().rev().copied().collect())
    }

    /// `repeat($times)`.
    #[must_use]
    pub fn repeat(&self, times: i64) -> Self {
        if times <= 1 {
            return self.clone();
        }
        Self::new(self.codes.repeat(to_usize(times)))
    }

    /// `replace($subject, $replace, $offset, $ignoreCase)`: the first
    /// match from `$offset`.
    pub fn replace<'a, 'b>(
        &self,
        subject: impl Into<Text<'a>>,
        replace: impl Into<Text<'b>>,
        offset: i64,
        ignore_case: bool,
    ) -> Result<Self> {
        let length = self.length();
        let offset = if offset < 0 { offset + length } else { offset };
        if offset < 0 || offset >= length {
            return Ok(self.clone());
        }
        let mode = case_mode(ignore_case);
        let subject = resolve_code_points(subject.into(), mode)?;
        let len = to_i64(subject.len());
        if len == 0 || offset + len > length {
            return Ok(self.clone());
        }
        let offset = do_index_of(&self.mapped_codes(mode), &subject, offset);
        if offset == -1 {
            return Ok(self.clone());
        }
        let mut codes = self.codes.clone();
        array_splice(
            &mut codes,
            offset,
            Some(len),
            &resolve_code_points(replace.into(), Mode::KeepCase)?,
        );
        Ok(Self::new(codes))
    }

    /// `replaceAll($subject, $replace, $offset, $ignoreCase)`: every match
    /// from `$offset`.
    pub fn replace_all<'a, 'b>(
        &self,
        subject: impl Into<Text<'a>>,
        replace: impl Into<Text<'b>>,
        offset: i64,
        ignore_case: bool,
    ) -> Result<Self> {
        let length = self.length();
        let mut offset = if offset < 0 { offset + length } else { offset };
        if offset < 0 || offset >= length {
            return Ok(self.clone());
        }
        let mode = case_mode(ignore_case);
        let subject = resolve_code_points(subject.into(), mode)?;
        let len = to_i64(subject.len());
        if len == 0 || offset + len > length {
            return Ok(self.clone());
        }
        let replace = resolve_code_points(replace.into(), Mode::KeepCase)?;
        let codes = self.mapped_codes(mode);
        let mut copy = self.codes.clone();
        let fix = to_i64(replace.len()) - len;
        let mut t = 0;
        loop {
            let pos = do_index_of(&codes, &subject, offset);
            if pos < 0 {
                break;
            }
            array_splice(&mut copy, pos + t * fix, Some(len), &replace);
            offset = pos + len;
            t += 1;
        }
        Ok(Self::new(copy))
    }

    /// `split($delimiter, $ignoreCase)`; an empty delimiter splits into
    /// code points.
    pub fn split<'a>(
        &self,
        delimiter: impl Into<Text<'a>>,
        ignore_case: bool,
    ) -> Result<Vec<Self>> {
        let mode = case_mode(ignore_case);
        let delimiter = resolve_code_points(delimiter.into(), mode)?;
        if delimiter.is_empty() {
            return Ok(self
                .codes
                .iter()
                .map(|&code| Self::new(vec![code]))
                .collect());
        }
        let len = to_i64(delimiter.len());
        let codes = self.mapped_codes(mode);
        let mut parts = Vec::new();
        let mut offset = 0;
        loop {
            let pos = do_index_of(&codes, &delimiter, offset);
            if pos < 0 {
                break;
            }
            parts.push(Self::new(array_slice(
                &self.codes,
                offset,
                Some(pos - offset),
            )));
            offset = pos + len;
        }
        parts.push(Self::new(array_slice(&self.codes, offset, None)));
        Ok(parts)
    }

    /// `substring($start, $length)`. A negative start counts from the end,
    /// and a negative length stops that far from the end. `None` takes
    /// everything from the start.
    #[must_use]
    pub fn substring(&self, start: i64, length: Option<i64>) -> Self {
        Self::new(array_slice(&self.codes, start, length))
    }

    /// `pad($size, $char)`: a negative size pads on the left; only the
    /// first char of `$char` is used (U+0020 if it has none).
    pub fn pad<'a>(&self, size: i64, char: impl Into<Text<'a>>) -> Result<Self> {
        let code = resolve_first_code_point(char.into(), 0x20)?;
        Ok(Self::new(array_pad(&self.codes, size, &code)))
    }

    /// `padLeft($size, $char)`.
    pub fn pad_left<'a>(&self, size: i64, char: impl Into<Text<'a>>) -> Result<Self> {
        self.pad(-size.saturating_abs(), char)
    }

    /// `padRight($size, $char)`.
    pub fn pad_right<'a>(&self, size: i64, char: impl Into<Text<'a>>) -> Result<Self> {
        self.pad(size.saturating_abs(), char)
    }

    /// `isLowerCase()`: no code point has a lower case map.
    #[must_use]
    pub fn is_lower_case(&self) -> bool {
        self.is_case(Mode::LowerCase)
    }

    /// `isUpperCase()`: no code point has an upper case map.
    #[must_use]
    pub fn is_upper_case(&self) -> bool {
        self.is_case(Mode::UpperCase)
    }

    /// `isAscii()`.
    #[must_use]
    pub fn is_ascii(&self) -> bool {
        self.codes.iter().all(|&code| code < 0x80)
    }

    /// `toLower()`.
    #[must_use]
    pub fn to_lower(&self) -> Self {
        Self::new(self.mapped_codes(Mode::LowerCase))
    }

    /// `toUpper()`.
    #[must_use]
    pub fn to_upper(&self) -> Self {
        Self::new(self.mapped_codes(Mode::UpperCase))
    }

    /// `toAscii()`: each char's ASCII equivalent, where it has one.
    #[must_use]
    pub fn to_ascii(&self) -> Self {
        Self::new(self.mapped_codes(Mode::AsciiConv))
    }

    /// `charAt($index)`: `""` out of range; a negative index counts from
    /// the end.
    #[must_use]
    pub fn char_at(&self, index: i64) -> String {
        self.index(index).map_or_else(String::new, |at| {
            Self::get_char_from_code_point(self.codes[at])
        })
    }

    /// `codePointAt($index)`: -1 out of range.
    #[must_use]
    pub fn code_point_at(&self, index: i64) -> i64 {
        self.index(index).map_or(-1, |at| self.codes[at])
    }

    /// `$str($offset)`: the code point, or `OutOfBoundsException`.
    pub fn invoke(&self, offset: i64) -> StdResult<i64, AccessError> {
        self.index(offset)
            .map(|at| self.codes[at])
            .ok_or(AccessError::OutOfBounds(offset))
    }

    /// `isset($str[$offset])`.
    #[must_use]
    pub fn offset_exists(&self, offset: i64) -> bool {
        let offset = if offset < 0 {
            offset + self.length()
        } else {
            offset
        };
        offset >= 0 && offset < self.length()
    }

    /// `$str[$offset]`: the char, or `OutOfBoundsException`.
    pub fn offset_get(&self, offset: i64) -> StdResult<String, AccessError> {
        self.index(offset)
            .map(|at| Self::get_char_from_code_point(self.codes[at]))
            .ok_or(AccessError::OutOfBounds(offset))
    }

    /// `$str[$offset] = $value`: sets the first code point of `$value`;
    /// does nothing out of range or without a valid first code point.
    pub fn offset_set<'a>(&mut self, offset: i64, value: impl Into<Text<'a>>) -> Result<()> {
        let offset = if offset < 0 {
            offset + self.length()
        } else {
            offset
        };
        if offset < 0 || offset >= self.length() {
            return Ok(());
        }
        let value = resolve_first_code_point(value.into(), -1)?;
        if value != -1 {
            self.codes[to_usize(offset)] = value;
        }
        Ok(())
    }

    /// `unset($str[$offset])`: always `RuntimeException`.
    #[expect(clippy::unused_self, reason = "PHP's offsetUnset() is a method")]
    pub const fn offset_unset(&self, _offset: i64) -> StdResult<(), AccessError> {
        Err(AccessError::InvalidOperation)
    }

    /// `count()`.
    #[must_use]
    pub fn count(&self) -> i64 {
        self.length()
    }

    /// `jsonSerialize()`: the string.
    #[must_use]
    pub fn json_serialize(&self) -> String {
        self.to_string()
    }

    /// `UnicodeString::from($string, $encoding, $mode)`. A non-UTF-8
    /// encoding is converted with `encoding_rs` (the WHATWG labels) where
    /// PHP calls `iconv()`.
    pub fn from<'a>(
        string: impl Into<Text<'a>>,
        encoding: Option<&str>,
        mode: Mode,
    ) -> Result<Self> {
        let bytes: Vec<u8> = match string.into() {
            Text::Bytes(bytes) => bytes.to_vec(),
            Text::Unicode(text) => text.to_string().into_bytes(),
            _ => Vec::new(),
        };
        let bytes = match encoding {
            Some(encoding) if !encoding.eq_ignore_ascii_case("UTF-8") => convert(&bytes, encoding)
                .ok_or_else(|| {
                    UnicodeError::Unicode(format!(
                        "Could not convert string from '{encoding}' encoding to UTF-8 encoding"
                    ))
                })?,
            _ => bytes,
        };
        Ok(Self::new(Self::get_code_points_from_string(&bytes, mode)?))
    }

    /// `UnicodeString::fromCodePoints($codes, $mode)`. Upstream checks
    /// `is_int($codes)` (the array), so any code point throws
    /// `InvalidCodePointException`; only an empty list gives a string.
    pub fn from_code_points(codes: &[i64], _mode: Mode) -> Result<Self> {
        match codes.first() {
            Some(&code) => Err(UnicodeError::InvalidCodePoint(code)),
            None => Ok(Self::default()),
        }
    }

    /// `getCharFromCodePoint($code)`: `""` for an invalid code point.
    #[must_use]
    pub fn get_char_from_code_point(code: i64) -> String {
        u32::try_from(code)
            .ok()
            .and_then(char::from_u32)
            .map_or_else(String::new, String::from)
    }

    /// `getCodePointsFromString($str, $mode)`.
    pub fn get_code_points_from_string(string: &[u8], mode: Mode) -> Result<Vec<i64>> {
        let map = map_by_mode(mode);
        Decoder::new(string)
            .map(|item| item.map(|(_, code, _)| map.get(&code).copied().unwrap_or(code)))
            .collect()
    }

    /// `walkString($str)`: per char, its byte index, code point and bytes.
    /// Like PHP's generator, it yields the chars before an invalid byte,
    /// then the error.
    #[must_use]
    pub const fn walk_string(string: &[u8]) -> WalkString<'_> {
        WalkString {
            decoder: Decoder::new(string),
        }
    }

    /// `getStringLength($str)`.
    pub fn get_string_length(string: &[u8]) -> Result<i64> {
        let mut count = 0;
        for item in Decoder::new(string) {
            item?;
            count += 1;
        }
        Ok(count)
    }

    /// `getCharsFromCodePoints($codes, $mode)`.
    pub fn get_chars_from_code_points(codes: &[i64], mode: Mode) -> Result<Vec<String>> {
        let map = map_by_mode(mode);
        codes
            .iter()
            .map(|&code| {
                let char = Self::get_char_from_code_point(map.get(&code).copied().unwrap_or(code));
                if char.is_empty() {
                    Err(UnicodeError::InvalidCodePoint(code))
                } else {
                    Ok(char)
                }
            })
            .collect()
    }

    /// `getCharsFromString($str, $mode)`.
    pub fn get_chars_from_string(string: &[u8], mode: Mode) -> Result<Vec<String>> {
        Self::get_chars_from_code_points(
            &Self::get_code_points_from_string(string, Mode::KeepCase)?,
            mode,
        )
    }

    /// `getStringFromCodePoints($codes, $mode, $invalid)`. A negative code
    /// point gives the byte `chr()` gives, as in PHP.
    pub fn get_string_from_code_points(
        codes: &[i64],
        mode: Mode,
        invalid: Invalid,
    ) -> Result<Vec<u8>> {
        let map = map_by_mode(mode);
        let mut out = Vec::new();
        for &code in codes {
            let code = map.get(&code).copied().unwrap_or(code);
            if code < 0x80 {
                out.push(chr(code));
            } else if (0xd800..=0xdfff).contains(&code) || code > 0x10_ffff {
                match invalid {
                    Invalid::Throw => return Err(UnicodeError::InvalidCodePoint(code)),
                    Invalid::Substitute => out.extend_from_slice("\u{FFFD}".as_bytes()),
                    Invalid::Ignore => {}
                }
            } else {
                out.extend_from_slice(Self::get_char_from_code_point(code).as_bytes());
            }
        }
        Ok(out)
    }

    /// `getMappedCodePoints($codes, $mode)`.
    #[must_use]
    pub fn get_mapped_code_points(codes: &[i64], mode: Mode) -> Vec<i64> {
        let map = map_by_mode(mode);
        codes
            .iter()
            .map(|code| map.get(code).copied().unwrap_or(*code))
            .collect()
    }

    /// `isValidCodePoint($code)`.
    #[must_use]
    pub fn is_valid_code_point(code: i64) -> bool {
        (0..=0x10_ffff).contains(&code) && !(0xd800..=0xdfff).contains(&code)
    }

    fn mapped_codes(&self, mode: Mode) -> Vec<i64> {
        Self::get_mapped_code_points(&self.codes, mode)
    }

    fn is_case(&self, mode: Mode) -> bool {
        let map = map_by_mode(mode);
        !self.codes.iter().any(|code| map.contains_key(code))
    }

    /// A PHP index (negative counts from the end) as a position.
    fn index(&self, index: i64) -> Option<usize> {
        let length = self.length();
        let index = if index < 0 && index + length >= 0 {
            index + length
        } else {
            index
        };
        (index >= 0 && index < length).then(|| to_usize(index))
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "PHP's doTrim($mask, $left, $right)"
    )]
    fn do_trim(&self, mask: Text<'_>, left: bool, right: bool) -> Result<Self> {
        if self.codes.is_empty() {
            return Ok(self.clone());
        }
        let mask = resolve_code_points(mask, Mode::KeepCase)?;
        if mask.is_empty() {
            return Ok(self.clone());
        }
        let mut codes = &self.codes[..];
        if left {
            while let Some((first, rest)) = codes.split_first() {
                if !mask.contains(first) {
                    break;
                }
                codes = rest;
            }
        }
        if right {
            while let Some((last, rest)) = codes.split_last() {
                if !mask.contains(last) {
                    break;
                }
                codes = rest;
            }
        }
        Ok(Self::new(codes.to_vec()))
    }
}

impl fmt::Display for UnicodeString {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for &code in &self.codes {
            f.write_str(&Self::get_char_from_code_point(code))?;
        }
        Ok(())
    }
}

impl PartialEq<str> for UnicodeString {
    /// `assertEquals("...", $str)`: compares the string form.
    fn eq(&self, other: &str) -> bool {
        self.codes
            .iter()
            .copied()
            .eq(other.chars().map(|c| i64::from(u32::from(c))))
    }
}

impl PartialEq<&str> for UnicodeString {
    fn eq(&self, other: &&str) -> bool {
        *self == **other
    }
}

/// The iterator [`UnicodeString::walk_string`] returns.
#[derive(Debug, Clone)]
pub struct WalkString<'a> {
    decoder: Decoder<'a>,
}

impl Iterator for WalkString<'_> {
    /// The char's byte index, its code point and its bytes.
    type Item = Result<(usize, i64, Vec<u8>)>;

    fn next(&mut self) -> Option<Self::Item> {
        self.decoder
            .next()
            .map(|item| item.map(|(index, code, bytes)| (index, code, bytes.to_vec())))
    }
}

/// The UTF-8 reader shared by `getCodePointsFromString()`,
/// `walkString()` and `getStringLength()`, with their error offsets.
#[derive(Debug, Clone)]
struct Decoder<'a> {
    string: &'a [u8],
    i: usize,
    failed: bool,
}

impl<'a> Decoder<'a> {
    const fn new(string: &'a [u8]) -> Self {
        Self {
            string,
            i: 0,
            failed: false,
        }
    }

    fn error(&mut self, offset: usize) -> UnicodeError {
        self.failed = true;
        UnicodeError::InvalidString {
            string: self.string.to_vec(),
            offset: to_i64(offset),
        }
    }

    fn take(&mut self) -> i64 {
        let byte = self.string[self.i];
        self.i += 1;
        i64::from(byte)
    }

    fn decode(&mut self) -> StdResult<i64, UnicodeError> {
        let length = self.string.len();
        let ord0 = self.take();
        if ord0 < 0x80 {
            return Ok(ord0);
        }
        if self.i == length || !(0xc2..=0xf4).contains(&ord0) {
            return Err(self.error(self.i - 1));
        }
        let ord1 = self.take();
        if ord0 < 0xe0 {
            if !(0x80..0xc0).contains(&ord1) {
                return Err(self.error(self.i - 1));
            }
            return Ok((ord0 - 0xc0) * 64 + ord1 - 0x80);
        }
        if self.i == length {
            return Err(self.error(self.i - 1));
        }
        let ord2 = self.take();
        if ord0 < 0xf0 {
            let second = match ord0 {
                0xe0 => 0xa0..0xc0,
                0xed => 0x80..0xa0,
                _ => 0x80..0xc0,
            };
            if !second.contains(&ord1) {
                return Err(self.error(self.i - 2));
            }
            if !(0x80..0xc0).contains(&ord2) {
                return Err(self.error(self.i - 1));
            }
            return Ok((ord0 - 0xe0) * 0x1000 + (ord1 - 0x80) * 64 + ord2 - 0x80);
        }
        if self.i == length {
            return Err(self.error(self.i - 1));
        }
        let ord3 = self.take();
        let second = match ord0 {
            0xf0 => 0x90..0xc0,
            0xf4 => 0x80..0x90,
            _ => 0x80..0xc0,
        };
        if !second.contains(&ord1) {
            return Err(self.error(self.i - 3));
        }
        if !(0x80..0xc0).contains(&ord2) {
            return Err(self.error(self.i - 2));
        }
        if !(0x80..0xc0).contains(&ord3) {
            return Err(self.error(self.i - 1));
        }
        Ok((ord0 - 0xf0) * 0x4_0000 + (ord1 - 0x80) * 0x1000 + (ord2 - 0x80) * 64 + ord3 - 0x80)
    }
}

impl<'a> Iterator for Decoder<'a> {
    type Item = StdResult<(usize, i64, &'a [u8]), UnicodeError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed || self.i >= self.string.len() {
            return None;
        }
        let index = self.i;
        let string = self.string;
        Some(
            self.decode()
                .map(|code| (index, code, &string[index..self.i])),
        )
    }
}

const fn case_mode(ignore_case: bool) -> Mode {
    if ignore_case {
        Mode::FoldCase
    } else {
        Mode::KeepCase
    }
}

/// `doIndexOf($codes, $text, $offset)`.
fn do_index_of(codes: &[i64], text: &[i64], offset: i64) -> i64 {
    let last = to_i64(codes.len()) - to_i64(text.len());
    let mut i = offset;
    while i <= last {
        let at = to_usize(i);
        if codes[at..at + text.len()] == *text {
            return i;
        }
        i += 1;
    }
    -1
}

/// `resolveCodePoints($text, $mode)`.
fn resolve_code_points(text: Text<'_>, mode: Mode) -> Result<Vec<i64>> {
    Ok(match text {
        Text::Unicode(text) => text.mapped_codes(mode),
        Text::Bytes(bytes) => UnicodeString::get_code_points_from_string(bytes, mode)?,
        Text::CodePoints(codes) => UnicodeString::get_mapped_code_points(codes, mode),
        Text::Chars(_) | Text::Int(_) => Vec::new(),
    })
}

/// `resolveFirstCodePoint($text, $invalid)`.
fn resolve_first_code_point(text: Text<'_>, invalid: i64) -> Result<i64> {
    match text {
        Text::Unicode(text) => Ok(text.codes.first().copied().unwrap_or(invalid)),
        Text::CodePoints(codes) => Ok(codes.first().map_or(invalid, |&code| {
            if UnicodeString::is_valid_code_point(code) {
                code
            } else {
                invalid
            }
        })),
        Text::Chars(chars) => chars.first().map_or(Ok(invalid), |first| {
            resolve_first_code_point(Text::Bytes(first.as_bytes()), invalid)
        }),
        Text::Bytes(bytes) => {
            let bytes = &bytes[..bytes.len().min(4)];
            Ok(
                UnicodeString::get_code_points_from_string(bytes, Mode::KeepCase)?
                    .first()
                    .copied()
                    .unwrap_or(invalid),
            )
        }
        Text::Int(code) => Ok(if UnicodeString::is_valid_code_point(code) {
            code
        } else {
            invalid
        }),
    }
}

/// `iconv($encoding, 'UTF-8', $string)`: `None` for an unknown encoding
/// or bytes the encoding does not allow.
fn convert(bytes: &[u8], encoding: &str) -> Option<Vec<u8>> {
    let encoding = encoding_rs::Encoding::for_label(encoding.as_bytes())?;
    encoding
        .decode_without_bom_handling_and_without_replacement(bytes)
        .map(|text| text.into_owned().into_bytes())
}

/// `getMapByMode($mode)`: the `res/*.php` maps, read once.
fn map_by_mode(mode: Mode) -> &'static HashMap<i64, i64> {
    static EMPTY: OnceLock<HashMap<i64, i64>> = OnceLock::new();
    static LOWER: OnceLock<HashMap<i64, i64>> = OnceLock::new();
    static UPPER: OnceLock<HashMap<i64, i64>> = OnceLock::new();
    static FOLD: OnceLock<HashMap<i64, i64>> = OnceLock::new();
    static ASCII: OnceLock<HashMap<i64, i64>> = OnceLock::new();
    match mode {
        Mode::KeepCase => EMPTY.get_or_init(HashMap::new),
        Mode::LowerCase => LOWER.get_or_init(|| parse_map(include_str!("../res/lower.tsv"))),
        Mode::UpperCase => UPPER.get_or_init(|| parse_map(include_str!("../res/upper.tsv"))),
        Mode::FoldCase => FOLD.get_or_init(|| parse_map(include_str!("../res/fold.tsv"))),
        Mode::AsciiConv => ASCII.get_or_init(|| parse_map(include_str!("../res/ascii.tsv"))),
    }
}

/// A map file: one `FROM<TAB>TO` pair of hex code points per line
/// (`scripts/string_maps.py` writes them from upstream's PHP files).
fn parse_map(text: &str) -> HashMap<i64, i64> {
    text.lines()
        .filter_map(|line| {
            let (from, to) = line.split_once('\t')?;
            Some((
                i64::from_str_radix(from, 16).ok()?,
                i64::from_str_radix(to, 16).ok()?,
            ))
        })
        .collect()
}
