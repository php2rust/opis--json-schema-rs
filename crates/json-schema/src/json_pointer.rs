//! `Opis\JsonSchema\JsonPointer`: absolute (`/a/b`) and relative
//! (`1/a`, `0+1`, `2#`) JSON pointers.
//!
//! Upstream: opis/json-schema src/JsonPointer.php

use std::fmt;
use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::numeric;
use php2rs_compatibility_tools::value::string::PhpString;
use php2rs_compatibility_tools::value::url::{rawurldecode, rawurlencode};
use php2rs_compatibility_tools::value::value::Value;

use crate::php;

/// `JsonPointer::PATTERN`.
static PATTERN: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(
        br"~^(?:(?<level>0|[1-9][0-9]*)(?<shift>(?:\+|-)(?:0|[1-9][0-9]*))?)?(?<pointer>(?:/[^/#]*)*)(?<fragment>#)?\z~",
    )
    .ok()
});

/// `JsonPointer::UNESCAPED`: a `~` not followed by 0 or 1.
fn is_unescaped(pointer: &[u8]) -> bool {
    pointer
        .iter()
        .enumerate()
        .any(|(i, &b)| b == b'~' && !matches!(pointer.get(i + 1), Some(b'0' | b'1')))
}

/// The named groups of `PATTERN` (`None` without a match).
struct PatternMatch {
    level: Option<Vec<u8>>,
    shift: Option<Vec<u8>>,
    pointer: Option<Vec<u8>>,
    fragment: bool,
}

fn match_pattern(pointer: &[u8]) -> Option<PatternMatch> {
    let pattern = PATTERN.as_ref()?;
    let groups = pattern.captures_from(pointer, 0).ok()??;
    let group = |i: usize| -> Option<Vec<u8>> {
        groups
            .get(i)
            .copied()
            .flatten()
            .and_then(|(s, e)| pointer.get(s..e))
            .map(<[u8]>::to_vec)
    };
    Some(PatternMatch {
        level: group(1),
        shift: group(2),
        pointer: group(3),
        fragment: group(4).is_some(),
    })
}

/// A JSON pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonPointer {
    level: i64,
    shift: i64,
    fragment: bool,
    path: Vec<Key>,
}

impl JsonPointer {
    const fn new(path: Vec<Key>, level: i64, shift: i64, fragment: bool) -> Self {
        Self {
            path,
            level: if level < 0 { -1 } else { level },
            shift,
            fragment: level >= 0 && fragment,
        }
    }

    /// `isRelative()`.
    pub const fn is_relative(&self) -> bool {
        self.level >= 0
    }

    /// `isAbsolute()`.
    pub const fn is_absolute(&self) -> bool {
        self.level < 0
    }

    /// `level()`.
    pub const fn level(&self) -> i64 {
        self.level
    }

    /// `shift()`.
    pub const fn shift(&self) -> i64 {
        self.shift
    }

    /// `path()`.
    pub fn path(&self) -> &[Key] {
        &self.path
    }

    /// `hasFragment()`.
    pub const fn has_fragment(&self) -> bool {
        self.fragment
    }

    /// `data($data, $path, $default)`: `None` stands for `$default`.
    pub fn data(&self, data: &Value, path: Option<&[Key]>) -> Option<Value> {
        if self.level < 0 {
            return get_data(data, Some(&self.path), false);
        }
        let path = self.absolute_path(path?)?;
        get_data(data, Some(&path), self.fragment)
    }

    /// `absolutePath($path)`.
    pub fn absolute_path(&self, path: &[Key]) -> Option<Vec<Key>> {
        if self.level < 0 {
            return Some(self.path.clone());
        }
        let mut path = path.to_vec();
        if self.level == 0 {
            if self.shift != 0 && !self.handle_shift(&mut path) {
                return None;
            }
            path.extend(self.path.iter().cloned());
            return Some(path);
        }
        let count = i64::try_from(path.len()).ok()?;
        if count == self.level {
            if self.shift != 0 {
                return None;
            }
            return Some(self.path.clone());
        }
        if count > self.level {
            let keep = usize::try_from(count - self.level).ok()?;
            path.truncate(keep);
            if self.shift != 0 && !self.handle_shift(&mut path) {
                return None;
            }
            path.extend(self.path.iter().cloned());
            return Some(path);
        }
        None
    }

    fn handle_shift(&self, path: &mut [Key]) -> bool {
        let Some(last) = path.last_mut() else {
            return false;
        };
        let index = match &*last {
            Key::Int(i) => *i,
            Key::Str(s) => {
                // preg_match('/^[1-9]\d*\z/', $last)
                let bytes = s.as_bytes();
                if bytes.first().is_some_and(|b| (b'1'..=b'9').contains(b))
                    && bytes.iter().all(u8::is_ascii_digit)
                {
                    numeric::string_to_int(bytes)
                } else {
                    return false;
                }
            }
        };
        *last = Key::Int(index.wrapping_add(self.shift));
        true
    }

    /// `JsonPointer::parse($pointer, $decode)`.
    pub fn parse(pointer: &str, decode: bool) -> Option<Self> {
        let bytes = pointer.as_bytes();
        if bytes.is_empty() {
            return None;
        }
        let m = match_pattern(bytes)?;
        let pointer = m.pointer;
        if decode
            && pointer
                .as_ref()
                .is_some_and(|p| !p.is_empty() && is_unescaped(p))
        {
            return None;
        }
        let level = match &m.level {
            Some(level) if !level.is_empty() => numeric::string_to_int(level),
            _ => -1,
        };
        let shift = if level >= 0
            && let Some(s) = &m.shift
            && !s.is_empty()
        {
            numeric::string_to_int(s)
        } else {
            0
        };
        if m.fragment && level < 0 {
            return None;
        }
        let path = match pointer {
            Some(p) if p.len() > 1 => decode_path_list(p[1..].split(|&b| b == b'/')),
            _ => Vec::new(),
        };
        Some(Self::new(path, level, shift, m.fragment))
    }

    /// `JsonPointer::isAbsolutePointer($pointer)`.
    pub fn is_absolute_pointer(pointer: &str) -> bool {
        if pointer == "/" {
            return true;
        }
        let Some(m) = match_pattern(pointer.as_bytes()) else {
            return false;
        };
        // isset($m['fragment']) is true for an unmatched group before a
        // matched one ("" in $m); this group is the last one.
        if m.fragment || m.level.as_ref().is_some_and(|l| !l.is_empty()) {
            return false;
        }
        match m.pointer {
            None => true,
            Some(p) if p.is_empty() => true,
            Some(p) => !is_unescaped(&p),
        }
    }

    /// `JsonPointer::isRelativePointer($pointer)`.
    pub fn is_relative_pointer(pointer: &str) -> bool {
        if pointer.is_empty() {
            return false;
        }
        let Some(m) = match_pattern(pointer.as_bytes()) else {
            return false;
        };
        match &m.level {
            Some(level) if !level.is_empty() => {}
            _ => return false,
        }
        match m.pointer {
            None => true,
            Some(p) if p.is_empty() => true,
            Some(p) => !is_unescaped(&p),
        }
    }

    /// `JsonPointer::createAbsolute($path)`.
    pub const fn create_absolute(path: Vec<Key>) -> Self {
        Self::new(path, -1, 0, false)
    }

    /// `JsonPointer::createRelative($level, $path, $shift, $fragment)`.
    pub const fn create_relative(level: i64, path: Vec<Key>, shift: i64, fragment: bool) -> Self {
        Self::new(path, level, shift, fragment)
    }
}

impl fmt::Display for JsonPointer {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.level >= 0 {
            write!(f, "{}", self.level)?;
            if self.shift > 0 {
                write!(f, "+{}", self.shift)?;
            } else if self.shift < 0 {
                write!(f, "{}", self.shift)?;
            }
            if !self.path.is_empty() {
                write!(f, "/{}", encode_path_list(&self.path).join("/"))?;
            }
            if self.fragment {
                f.write_str("#")?;
            }
            Ok(())
        } else {
            write!(f, "/{}", encode_path_list(&self.path).join("/"))
        }
    }
}

/// `JsonPointer::getData($data, $path, $fragment, $default)`: `None`
/// stands for `$default`.
pub fn get_data(data: &Value, path: Option<&[Key]>, fragment: bool) -> Option<Value> {
    let path = path?;
    if path.is_empty() {
        return if fragment { None } else { Some(data.clone()) };
    }
    if fragment {
        return path.last().map(Key::to_value);
    }
    let mut data = data.clone();
    for key in path {
        // A string key such as "0" reads the int key 0, as in PHP.
        let key = &Key::from_bytes(&key.bytes());
        data = match &data {
            Value::Array(array) => array.get(key)?.clone(),
            Value::Object(_) => {
                if !php::property_exists(&data, key) {
                    return None;
                }
                php::property(&data, key)
            }
            _ => return None,
        };
    }
    Some(data)
}

/// `JsonPointer::encodePath($path)` of one part.
pub fn encode_path(part: &[u8]) -> String {
    let mut escaped = Vec::with_capacity(part.len());
    for &b in part {
        match b {
            b'~' => escaped.extend_from_slice(b"~0"),
            b'/' => escaped.extend_from_slice(b"~1"),
            _ => escaped.push(b),
        }
    }
    String::from_utf8_lossy(&rawurlencode(&escaped)).into_owned()
}

/// `JsonPointer::encodePath($path)` of a list.
pub fn encode_path_list(path: &[Key]) -> Vec<String> {
    path.iter().map(|key| encode_path(&key.bytes())).collect()
}

/// `JsonPointer::decodePath($path)` of one part.
pub fn decode_path(part: &[u8]) -> Vec<u8> {
    let decoded = rawurldecode(part);
    let mut out = Vec::with_capacity(decoded.len());
    let mut i = 0;
    // str_replace('~1', '/') then str_replace('~0', '~')
    let mut first = Vec::with_capacity(decoded.len());
    while i < decoded.len() {
        if decoded[i] == b'~' && decoded.get(i + 1) == Some(&b'1') {
            first.push(b'/');
            i += 2;
        } else {
            first.push(decoded[i]);
            i += 1;
        }
    }
    i = 0;
    while i < first.len() {
        if first[i] == b'~' && first.get(i + 1) == Some(&b'0') {
            out.push(b'~');
            i += 2;
        } else {
            out.push(first[i]);
            i += 1;
        }
    }
    out
}

/// `JsonPointer::decodePath(explode('/', ...))`: string parts (as PHP
/// strings, so `"0"` stays a string until it is used as an array key).
fn decode_path_list<'a>(parts: impl Iterator<Item = &'a [u8]>) -> Vec<Key> {
    parts
        .map(|part| Key::Str(PhpString::from(decode_path(part))))
        .collect()
}

/// `JsonPointer::pathToString($path)`.
pub fn path_to_string(path: &[Key]) -> String {
    format!("/{}", encode_path_list(path).join("/"))
}

/// `JsonPointer::pathToFragment($path)`.
pub fn path_to_fragment(path: &[Key]) -> String {
    if path.is_empty() {
        return "#".to_owned();
    }
    format!("#/{}", encode_path_list(path).join("/"))
}
