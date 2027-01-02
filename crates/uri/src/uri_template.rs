//! `Opis\Uri\UriTemplate`: RFC 6570 URI templates.
//!
//! Upstream finds the expressions with a PCRE pattern that calls named
//! groups as subroutines (`(?P>varspec)`) and encodes literals with
//! `(*SKIP)(*FAIL)` verbs; neither translates to the regex crates, so
//! both are matched by hand here, with the same results.
//!
//! The variables are PHP values ([`php2rs_compatibility_tools::value::value::Value`]): a list is
//! a list, any other array an object, as in `prepareVars()`.
//!
//! Upstream: opis/uri src/UriTemplate.php

use std::error::Error;
use std::fmt;
use std::sync::OnceLock;

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::ops::to_string;
use php2rs_compatibility_tools::value::string::PhpString;
use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_string::{Mode, UnicodeError, UnicodeString};

/// An error `resolve()` raises: a value PHP cannot pass or cast to a
/// string, or a prefix of a value that is not UTF-8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    /// `TypeError`: `encodeTemplateString()` got a list item that is not
    /// a string (PHP adds `, called in <file> on line <n>`, which a port
    /// has no source for).
    Type(String),
    /// `Error` from a `(string)` cast of an object.
    Cast(String),
    /// `InvalidStringException` from `UnicodeString::from()`.
    Unicode(UnicodeError),
}

impl TemplateError {
    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Type(message) | Self::Cast(message) => message.clone(),
            Self::Unicode(error) => error.message(),
        }
    }
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl Error for TemplateError {}

impl From<UnicodeError> for TemplateError {
    fn from(error: UnicodeError) -> Self {
        Self::Unicode(error)
    }
}

/// A row of `TEMPLATE_TABLE`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the columns of upstream's table"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Table {
    first: &'static str,
    sep: &'static str,
    named: bool,
    ifemp: &'static str,
    allow: bool,
}

/// `TEMPLATE_TABLE[$operator]`.
const fn table(operator: Option<u8>) -> Table {
    let (first, sep, named, ifemp, allow) = match operator {
        Some(b'+') => ("", ",", false, "", true),
        Some(b'.') => (".", ".", false, "", false),
        Some(b'/') => ("/", "/", false, "", false),
        Some(b';') => (";", ";", true, "", false),
        Some(b'?') => ("?", "&", true, "=", false),
        Some(b'&') => ("&", "&", true, "=", false),
        Some(b'#') => ("#", ",", false, "", true),
        _ => ("", ",", false, "", false),
    };
    Table {
        first,
        sep,
        named,
        ifemp,
        allow,
    }
}

/// One `$vars` entry of a parsed expression.
#[derive(Debug, Clone, PartialEq, Eq)]
struct VarSpec {
    name: String,
    explode: bool,
    prefix: i64,
}

/// One item of the parsed template.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Literal(String),
    Expression {
        operator: Option<u8>,
        vars: Vec<VarSpec>,
    },
}

/// `UriTemplate`: an RFC 6570 template, such as `/users/{id}{?page}`.
#[derive(Debug, Clone, Default)]
pub struct UriTemplate {
    uri: String,
    /// `$parsed`: unset (PHP's `false`) until `resolve()` parses.
    parsed: OnceLock<Option<Vec<Item>>>,
}

impl UriTemplate {
    /// `new UriTemplate($uri_template)`: the template is parsed by
    /// [`Self::resolve`].
    #[must_use]
    pub fn new(uri_template: &str) -> Self {
        Self {
            uri: uri_template.to_owned(),
            parsed: OnceLock::new(),
        }
    }

    /// `resolve($vars)`: the template expanded; the template itself if it
    /// has no expression or `$vars` is empty.
    pub fn resolve(&self, vars: &PhpArray) -> Result<String, TemplateError> {
        let parsed = self.parsed.get_or_init(|| parse(&self.uri));
        let Some(parsed) = parsed else {
            return Ok(self.uri.clone());
        };
        if vars.is_empty() {
            return Ok(self.uri.clone());
        }
        let vars = prepare_vars(vars);
        let mut data = String::new();
        for item in parsed {
            match item {
                Item::Literal(literal) => data.push_str(literal),
                Item::Expression {
                    operator,
                    vars: specs,
                } => {
                    let resolved: Vec<(&VarSpec, &Prepared)> = specs
                        .iter()
                        .filter_map(|spec| {
                            vars.iter()
                                .find(|(key, _)| *key == Key::from(spec.name.as_str()))
                                .map(|(_, value)| (spec, value))
                                .filter(|(_, value)| !matches!(value, Prepared::Other(Value::Null)))
                        })
                        .collect();
                    data.push_str(&parse_template_expression(table(*operator), &resolved)?);
                }
            }
        }
        Ok(data)
    }

    /// `hasPlaceholders()`. Upstream parses without keeping the result,
    /// so before a `resolve()` this is always `true`; after one, it says
    /// whether the template has an expression.
    #[must_use]
    pub fn has_placeholders(&self) -> bool {
        self.parsed.get().is_none_or(Option::is_some)
    }

    /// `value()`: the template.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.uri
    }

    /// `UriTemplate::isTemplate($uri)`: as many `{` as `}`, and each `{`
    /// starts an expression.
    #[must_use]
    pub fn is_template(uri: &str) -> bool {
        let open = uri.matches('{').count();
        if open == 0 {
            return false;
        }
        if open != uri.matches('}').count() {
            return false;
        }
        find_expressions(uri).len() == open
    }
}

impl fmt::Display for UriTemplate {
    /// `__toString()`: the template.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.uri)
    }
}

/// A match of `TEMPLATE_REGEX`.
struct Expression<'a> {
    offset: usize,
    matched: &'a str,
    operator: Option<u8>,
    varlist: &'a str,
}

/// `preg_match_all(TEMPLATE_REGEX, $uri)`.
fn find_expressions(uri: &str) -> Vec<Expression<'_>> {
    let bytes = uri.as_bytes();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = bytes[from..]
        .iter()
        .position(|&byte| byte == b'{')
        .map(|at| from + at)
    {
        match match_expression(uri, open) {
            Some(expression) => {
                from = expression.offset + expression.matched.len();
                found.push(expression);
            }
            None => from = open + 1,
        }
    }
    found
}

/// `TEMPLATE_REGEX` at the `{` at `open`.
fn match_expression(uri: &str, open: usize) -> Option<Expression<'_>> {
    let bytes = uri.as_bytes();
    let mut start = open + 1;
    let operator = bytes
        .get(start)
        .copied()
        .filter(|byte| b"+#./;?&".contains(byte));
    if operator.is_some() {
        start += 1;
    }
    let length = bytes[start..]
        .iter()
        .position(|&byte| !(byte.is_ascii_alphanumeric() || b"_%.,*:".contains(&byte)))?;
    let end = start + length;
    if bytes[end] != b'}' {
        return None;
    }
    let varlist = &uri[start..end];
    if !varlist.split(',').all(is_varspec) {
        return None;
    }
    Some(Expression {
        offset: open,
        matched: &uri[open..=end],
        operator,
        varlist,
    })
}

/// The `varspec` group: `varchar(.varchar)*` and an optional `*` or
/// `:` and 1 to 4 digits not starting with 0.
fn is_varspec(spec: &str) -> bool {
    let (body, modifier_ok) = spec.strip_suffix('*').map_or_else(
        || {
            spec.split_once(':').map_or((spec, true), |(body, digits)| {
                let ok = (1..=4).contains(&digits.len())
                    && digits.bytes().all(|byte| byte.is_ascii_digit())
                    && !digits.starts_with('0');
                (body, ok)
            })
        },
        |body| (body, true),
    );
    modifier_ok && body.split('.').all(is_varchar)
}

/// The `varchar` group: one or more `[a-zA-Z0-9_]` or `%` and two hex
/// digits.
fn is_varchar(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' {
            i += 1;
        } else if bytes[i] == b'%'
            && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit)
        {
            i += 3;
        } else {
            return false;
        }
    }
    !bytes.is_empty()
}

/// `TEMPLATE_VARSPEC_REGEX`: name, explode flag and prefix length.
fn var_spec(var: &str) -> Option<VarSpec> {
    let name_len = var
        .bytes()
        .position(|byte| !(byte.is_ascii_alphanumeric() || b"_%.".contains(&byte)))
        .unwrap_or(var.len());
    if name_len == 0 {
        return None;
    }
    let (name, rest) = var.split_at(name_len);
    let (explode, prefix) = match rest {
        "" => (false, 0),
        "*" => (true, 0),
        _ => {
            let digits = rest.strip_prefix(':')?;
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            (
                false,
                digits.bytes().fold(0_i64, |n, d| {
                    n.saturating_mul(10).saturating_add(i64::from(d - b'0'))
                }),
            )
        }
    };
    Some(VarSpec {
        name: name.to_owned(),
        explode,
        prefix,
    })
}

/// `parse($uri)`: literals and expressions; `None` without an
/// expression.
fn parse(uri: &str) -> Option<Vec<Item>> {
    let expressions = find_expressions(uri);
    if expressions.is_empty() {
        return None;
    }
    let mut has_literals = false;
    let mut data: Vec<Item> = Vec::new();
    let mut next_offset = 0;
    for expression in expressions {
        if next_offset < expression.offset {
            data.push(Item::Literal(
                uri[next_offset..expression.offset].to_owned(),
            ));
            has_literals = true;
        }
        next_offset = expression.offset + expression.matched.len();
        let vars: Vec<VarSpec> = if expression.varlist.is_empty() {
            Vec::new()
        } else {
            expression.varlist.split(',').filter_map(var_spec).collect()
        };
        if vars.is_empty() {
            push_literal(&mut data, expression.matched);
            has_literals = true;
        } else {
            data.push(Item::Expression {
                operator: expression.operator,
                vars,
            });
        }
    }
    let rest = &uri[next_offset..];
    if !rest.is_empty() {
        push_literal(&mut data, rest);
        has_literals = true;
    }
    if has_literals {
        for item in &mut data {
            if let Item::Literal(literal) = item {
                *literal = encode_literal(literal);
            }
        }
    }
    Some(data)
}

/// Appends to the last literal, or adds one.
fn push_literal(data: &mut Vec<Item>, text: &str) {
    if let Some(Item::Literal(last)) = data.last_mut() {
        last.push_str(text);
    } else {
        data.push(Item::Literal(text.to_owned()));
    }
}

/// `preg_replace_callback(LITERAL_REGEX, rawurlencode, $literal)`: a
/// `%XX` triple and the chars RFC 6570 allows in literals stay; any
/// other char is percent-encoded.
fn encode_literal(literal: &str) -> String {
    let bytes = literal.as_bytes();
    let mut out = String::new();
    let mut chars = literal.char_indices();
    while let Some((at, char)) = chars.next() {
        if char == '%'
            && bytes.get(at + 1).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(at + 2).is_some_and(u8::is_ascii_hexdigit)
        {
            out.push_str(&literal[at..at + 3]);
            chars.next();
            chars.next();
        } else if matches!(u32::from(char), 0x21 | 0x23 | 0x24 | 0x26..=0x3B | 0x3D | 0x3F..=0x5B | 0x5D | 0x5F | 0x61..=0x7A | 0x7E)
        {
            out.push(char);
        } else {
            let mut buffer = [0; 4];
            out.push_str(&String::from_utf8_lossy(&rawurlencode(
                char.encode_utf8(&mut buffer).as_bytes(),
            )));
        }
    }
    out
}

/// A variable after `prepareVars()`.
#[derive(Debug, Clone)]
enum Prepared {
    /// A scalar, cast to a string.
    Str(PhpString),
    /// A list (keys 0 to n - 1).
    List(PhpArray),
    /// Another array (cast to an object) or an object: its properties.
    Object(PhpArray),
    /// Anything else (`null`, a resource).
    Other(Value),
}

/// `prepareVars($vars)`.
fn prepare_vars(vars: &PhpArray) -> Vec<(Key, Prepared)> {
    vars.iter()
        .map(|(key, value)| {
            let prepared = match value {
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                    Prepared::Str(value.to_php_string().unwrap_or_default())
                }
                Value::Array(array) => {
                    let len = i64::try_from(array.len()).unwrap_or(i64::MAX);
                    if (0..len).all(|i| array.get(&Key::Int(i)).is_some()) {
                        Prepared::List(array.clone())
                    } else {
                        Prepared::Object(array.clone())
                    }
                }
                Value::Object(object) => Prepared::Object(object.properties()),
                other => Prepared::Other(other.clone()),
            };
            (key.clone(), prepared)
        })
        .collect()
}

const fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    )
}

/// `(string) $value`.
fn cast(value: &Value) -> Result<PhpString, TemplateError> {
    to_string(value).map_err(|thrown| {
        TemplateError::Cast(String::from_utf8_lossy(thrown.message.as_bytes()).into_owned())
    })
}

/// `(string) $prop` for an array key.
fn key_string(key: &Key) -> PhpString {
    match key {
        Key::Str(name) => name.clone(),
        Key::Int(int) => PhpString::from(int.to_string()),
    }
}

/// A list item passed to `encodeTemplateString(string $data)`: scalars
/// and `\Stringable` objects are coerced, others are a `TypeError`.
fn string_argument(value: &Value) -> Result<PhpString, TemplateError> {
    if let Some(string) = value
        .to_php_string_or_stringable()
        .filter(|_| !matches!(value, Value::Null))
    {
        return Ok(string);
    }
    let given = match value {
        Value::Null => "null".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(object) => object.class().to_owned(),
        _ => "resource".to_owned(),
    };
    Err(TemplateError::Type(format!(
        "Opis\\Uri\\UriTemplate::encodeTemplateString(): Argument #1 ($data) must be of type string, {given} given"
    )))
}

/// `parseTemplateExpression($table, $data)`.
fn parse_template_expression(
    table: Table,
    data: &[(&VarSpec, &Prepared)],
) -> Result<String, TemplateError> {
    let mut result: Vec<String> = Vec::new();
    for (spec, value) in data {
        let mut str: Option<String> = None;
        if let Prepared::Str(value) = value {
            let mut text = String::new();
            if table.named {
                text.push_str(&spec.name);
                text.push_str(if value.as_bytes().is_empty() {
                    table.ifemp
                } else {
                    "="
                });
            }
            if spec.prefix != 0 {
                text.push_str(&encode_template_string(
                    &prefix(value.as_bytes(), spec.prefix)?,
                    table.allow,
                ));
            } else {
                text.push_str(&encode_template_string(value.as_bytes(), table.allow));
            }
            str = Some(text);
        } else if spec.prefix != 0 {
            // max-length is only for strings
            continue;
        } else if spec.explode {
            let mut list: Vec<String> = Vec::new();
            match value {
                Prepared::List(array) => {
                    for (_, item) in array.iter() {
                        if !is_scalar(item) {
                            continue;
                        }
                        let item = encode_template_string(cast(item)?.as_bytes(), table.allow);
                        list.push(if !table.named {
                            item
                        } else if item.is_empty() {
                            format!("{}{}", spec.name, table.ifemp)
                        } else {
                            format!("{}={item}", spec.name)
                        });
                    }
                }
                Prepared::Object(properties) => {
                    for (prop, item) in properties.iter() {
                        if !is_scalar(item) {
                            continue;
                        }
                        let item = encode_template_string(cast(item)?.as_bytes(), table.allow);
                        let prop = encode_template_string(key_string(prop).as_bytes(), table.allow);
                        list.push(if table.named && item.is_empty() {
                            format!("{prop}{}", table.ifemp)
                        } else {
                            format!("{prop}={item}")
                        });
                    }
                }
                Prepared::Str(_) | Prepared::Other(_) => {}
            }
            if !list.is_empty() {
                str = Some(list.join(table.sep));
            }
        } else {
            let mut list: Vec<String> = Vec::new();
            match value {
                Prepared::List(array) => {
                    for (_, item) in array.iter() {
                        list.push(encode_template_string(
                            string_argument(item)?.as_bytes(),
                            table.allow,
                        ));
                    }
                }
                Prepared::Object(properties) => {
                    for (prop, item) in properties.iter() {
                        list.push(encode_template_string(
                            key_string(prop).as_bytes(),
                            table.allow,
                        ));
                        list.push(encode_template_string(cast(item)?.as_bytes(), table.allow));
                    }
                }
                Prepared::Str(_) | Prepared::Other(_) => {}
            }
            if !list.is_empty() {
                let joined = list.join(",");
                str = Some(if table.named {
                    format!("{}={joined}", spec.name)
                } else {
                    joined
                });
            }
        }
        if let Some(str) = str {
            result.push(str);
        }
    }
    if result.is_empty() {
        return Ok(String::new());
    }
    Ok(format!("{}{}", table.first, result.join(table.sep)))
}

/// `encodeTemplateString($data, $reserved)`. As upstream, a `%XX` kept
/// in reserved mode does not clear the bytes waiting to be encoded, so
/// they are written again at the next flush.
fn encode_template_string(data: &[u8], reserved: bool) -> String {
    const UNRESERVED: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~";
    const RESERVED: &[u8] = b":/?#[]@!$&'()*+,;=";
    const HEX: &[u8] = b"ABCDEF0123456789";
    let skip = |byte: &u8| UNRESERVED.contains(byte) || (reserved && RESERVED.contains(byte));
    let encode = |temp: &[u8]| String::from_utf8_lossy(&rawurlencode(temp)).into_owned();
    let mut result = String::new();
    let mut temp: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let byte = data[i];
        if skip(&byte) {
            if !temp.is_empty() {
                result.push_str(&encode(&temp));
                temp.clear();
            }
            result.push(char::from(byte));
            i += 1;
            continue;
        }
        if reserved
            && byte == b'%'
            && let (Some(first), Some(second)) = (data.get(i + 1), data.get(i + 2))
            && HEX.contains(first)
            && HEX.contains(second)
        {
            if !temp.is_empty() {
                result.push_str(&encode(&temp));
            }
            result.push('%');
            result.push(char::from(*first));
            result.push(char::from(*second));
            i += 3;
            continue;
        }
        temp.push(byte);
        i += 1;
    }
    if !temp.is_empty() {
        result.push_str(&encode(&temp));
    }
    result
}

/// `prefix($str, $len)`: the first `$len` code points.
fn prefix(string: &[u8], len: i64) -> Result<Vec<u8>, TemplateError> {
    if len == 0 {
        return Ok(Vec::new());
    }
    if usize::try_from(len).is_ok_and(|len| len >= string.len()) {
        // Prefix is longer than string length
        return Ok(string.to_vec());
    }
    Ok(UnicodeString::from(string, None, Mode::KeepCase)?
        .substring(0, Some(len))
        .to_string()
        .into_bytes())
}
