//! `Opis\Uri\Uri`: an RFC 3986 URI as its components.
//!
//! PHP keeps the components in an array whose keys may be missing or
//! `null`; both read as `None` here (upstream only tests them with
//! `isset()` and `??`). The extra `authority` key some arrays carry
//! (`parseComponents(..., $expand_authority = false)`) is
//! [`Components::authority`].
//!
//! Upstream: opis/uri src/Uri.php

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::sync::{LazyLock, RwLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::net;
use php2rs_compatibility_tools::value::ops::compare;
use php2rs_compatibility_tools::value::string::PhpString;
use php2rs_compatibility_tools::value::url::{rawurldecode, rawurlencode};
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_string::{UnicodeError, UnicodeString};

use crate::php::{group, int_of_digits, preg_match};

/// A compiled constant pattern (`None` if this port cannot compile it,
/// which the tests rule out).
type Pattern = LazyLock<Option<Pcre>>;

macro_rules! pattern {
    ($name:ident, $source:expr) => {
        static $name: Pattern = LazyLock::new(|| Pcre::new($source).ok());
    };
}

pattern!(
    URI_REGEX,
    br"`^(([^:/?#]+):)?(//([^/?#]*))?([^?#]*)(\?([^#]*))?(#(.*))?\z`"
);
pattern!(SCHEME_REGEX, br"`^[a-z][a-z0-9-+.]*\z`i");
pattern!(
    USER_OR_PASS_REGEX,
    br"`^(?:(?:%[a-f0-9]{2})+|[a-z0-9-._~!$&'()*+,:;=]+)*\z`i"
);
pattern!(USERINFO_REGEX, br"`^(?<user>[^:]+)(?::(?<pass>.*))?\z`");
pattern!(
    HOST_LABEL_REGEX,
    br"`^(?:(?:%[a-f0-9]{2})+|[a-z0-9-]+)*\z`i"
);
pattern!(
    AUTHORITY_REGEX,
    br"`^(?:(?<userinfo>[^@]+)\@)?(?<host>(\[[a-f0-9:]+\]|[^:]+))(?::(?<port>\d+))?\z`i"
);
pattern!(
    PATH_REGEX,
    br"`^(?:(?:%[a-f0-9]{2})+|[a-z0-9-._~!$&'()*+,;=:@/]+)*\z`i"
);
pattern!(
    QUERY_OR_FRAGMENT_REGEX,
    br#"`^(?:(?:%[a-f0-9]{2})+|[a-z0-9-._~!$&'"()\[\]*+,;=:@?/%]+)*\z`i"#
);
// Upstream escapes the `$`, so this needs a literal `$` at the end.
pattern!(IPV4_REGEX, br"`^\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\$`");

/// The named groups of `AUTHORITY_REGEX` and `USERINFO_REGEX`.
const USERINFO: usize = 1;
const HOST: usize = 2;
const PORT: usize = 4;
const USER: usize = 1;
const PASS: usize = 2;

/// The patterns, for a test that checks this port compiles them all.
#[doc(hidden)]
#[must_use]
pub fn patterns_compile() -> bool {
    [
        &URI_REGEX,
        &SCHEME_REGEX,
        &USER_OR_PASS_REGEX,
        &USERINFO_REGEX,
        &HOST_LABEL_REGEX,
        &AUTHORITY_REGEX,
        &PATH_REGEX,
        &QUERY_OR_FRAGMENT_REGEX,
        &IPV4_REGEX,
    ]
    .iter()
    .all(|pattern| pattern.is_some())
}

/// The components array.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Components {
    /// `scheme`.
    pub scheme: Option<String>,
    /// `user`.
    pub user: Option<String>,
    /// `pass`.
    pub pass: Option<String>,
    /// `host`.
    pub host: Option<String>,
    /// `port`.
    pub port: Option<i64>,
    /// `path`.
    pub path: Option<String>,
    /// `query`.
    pub query: Option<String>,
    /// `fragment`.
    pub fragment: Option<String>,
    /// `authority`: only in arrays from `parseComponents()` without
    /// `$expand_authority`, or given by the caller.
    pub authority: Option<String>,
}

impl Components {
    /// `!$components`: an array with no key.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What `resolveComponents()` accepts: `self|string|array`.
#[derive(Debug, Clone, Copy)]
pub enum UriRef<'a> {
    /// A `Uri`.
    Uri(&'a Uri),
    /// A string, parsed with `parseComponents()`.
    Str(&'a str),
    /// A components array.
    Components(&'a Components),
    /// Anything else (`null`): resolves to nothing.
    None,
}

impl<T: Into<Self>> From<Option<T>> for UriRef<'_> {
    /// `null` for `None`.
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::None, Into::into)
    }
}

impl<'a> From<&'a Uri> for UriRef<'a> {
    fn from(uri: &'a Uri) -> Self {
        Self::Uri(uri)
    }
}

impl<'a> From<&'a str> for UriRef<'a> {
    fn from(uri: &'a str) -> Self {
        Self::Str(uri)
    }
}

impl<'a> From<&'a String> for UriRef<'a> {
    fn from(uri: &'a String) -> Self {
        Self::Str(uri)
    }
}

impl<'a> From<&'a Components> for UriRef<'a> {
    fn from(components: &'a Components) -> Self {
        Self::Components(components)
    }
}

/// `Uri`: a URI reference in its components. `Display` writes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Uri {
    components: Components,
}

impl Uri {
    /// `new Uri($components)`: the components as given (normalized ones,
    /// upstream says).
    #[must_use]
    pub const fn new(components: Components) -> Self {
        Self { components }
    }

    /// `scheme()`.
    #[must_use]
    pub fn scheme(&self) -> Option<&str> {
        self.components.scheme.as_deref()
    }

    /// `user()`.
    #[must_use]
    pub fn user(&self) -> Option<&str> {
        self.components.user.as_deref()
    }

    /// `pass()`.
    #[must_use]
    pub fn pass(&self) -> Option<&str> {
        self.components.pass.as_deref()
    }

    /// `userInfo()`: `user` or `user:pass`.
    #[must_use]
    pub fn user_info(&self) -> Option<String> {
        let user = self.components.user.as_deref()?;
        Some(
            self.components
                .pass
                .as_ref()
                .map_or_else(|| user.to_owned(), |pass| format!("{user}:{pass}")),
        )
    }

    /// `host()`.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        self.components.host.as_deref()
    }

    /// `port()`.
    #[must_use]
    pub const fn port(&self) -> Option<i64> {
        self.components.port
    }

    /// `authority()`: `[userinfo@]host[:port]`, `None` without a host.
    #[must_use]
    pub fn authority(&self) -> Option<String> {
        let host = self.components.host.as_deref()?;
        let mut authority = self
            .user_info()
            .map_or_else(String::new, |user_info| user_info + "@");
        authority.push_str(host);
        if let Some(port) = self.components.port {
            authority.push(':');
            authority.push_str(&port.to_string());
        }
        Some(authority)
    }

    /// `path()`.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        self.components.path.as_deref()
    }

    /// `query()`.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.components.query.as_deref()
    }

    /// `fragment()`.
    #[must_use]
    pub fn fragment(&self) -> Option<&str> {
        self.components.fragment.as_deref()
    }

    /// `components()`.
    #[must_use]
    pub const fn components(&self) -> &Components {
        &self.components
    }

    /// `isAbsolute()`: it has a scheme.
    #[must_use]
    pub const fn is_absolute(&self) -> bool {
        self.components.scheme.is_some()
    }

    /// `resolveRef($ref, $normalize)`: `$ref` resolved with this URI as
    /// base; this URI if `$ref` does not parse.
    #[must_use]
    pub fn resolve_ref<'a>(&self, reference: impl Into<UriRef<'a>>, normalize: bool) -> Self {
        Self::resolve_components(reference).map_or_else(
            || self.clone(),
            |reference| {
                Self::new(Self::merge_components(
                    reference,
                    self.components.clone(),
                    normalize,
                ))
            },
        )
    }

    /// `resolve($base, $normalize)`: this reference resolved against
    /// `$base`; itself if it is absolute or `$base` does not parse.
    #[must_use]
    pub fn resolve<'a>(&self, base: impl Into<UriRef<'a>>, normalize: bool) -> Self {
        if self.is_absolute() {
            return self.clone();
        }
        Self::resolve_components(base).map_or_else(
            || self.clone(),
            |base| {
                Self::new(Self::merge_components(
                    self.components.clone(),
                    base,
                    normalize,
                ))
            },
        )
    }

    /// `Uri::create($uri, $normalize)`: `None` if it does not parse.
    #[must_use]
    pub fn create(uri: &str, normalize: bool) -> Option<Self> {
        let components = Self::parse_components(uri, true, true)?;
        if components.is_empty() {
            return None;
        }
        Some(Self::new(if normalize {
            Self::normalize_components(components)
        } else {
            components
        }))
    }

    /// `isValidScheme($scheme)`.
    #[must_use]
    pub fn is_valid_scheme(scheme: &str) -> bool {
        preg_match(SCHEME_REGEX.as_ref(), scheme).is_some()
    }

    /// `isValidUser($user)`.
    #[must_use]
    pub fn is_valid_user(user: &str) -> bool {
        preg_match(USER_OR_PASS_REGEX.as_ref(), user).is_some()
    }

    /// `isValidPass($pass)`.
    #[must_use]
    pub fn is_valid_pass(pass: &str) -> bool {
        preg_match(USER_OR_PASS_REGEX.as_ref(), pass).is_some()
    }

    /// `isValidUserInfo($userInfo)`.
    #[must_use]
    pub fn is_valid_user_info(user_info: &str) -> bool {
        let Some(matches) = preg_match(USERINFO_REGEX.as_ref(), user_info) else {
            return false;
        };
        if !Self::is_valid_user(group(&matches, USER).unwrap_or("")) {
            return false;
        }
        group(&matches, PASS).is_none_or(Self::is_valid_pass)
    }

    /// `isValidHost($host)`: an IPv6 literal, or dot-separated labels of
    /// at most 63 bytes (at most 253 bytes in all).
    #[must_use]
    pub fn is_valid_host(host: &str) -> bool {
        // min and max length
        if host.is_empty() || host.len() > 253 {
            return false;
        }
        let bytes = host.as_bytes();
        // check ipv6
        if bytes[0] == b'[' {
            if bytes[bytes.len() - 1] != b']' {
                return false;
            }
            let inner = bytes.get(1..bytes.len() - 1).unwrap_or_default();
            return is_ip(inner, Family::V6);
        }
        // check ipv4
        if preg_match(IPV4_REGEX.as_ref(), host).is_some() {
            return is_ip(bytes, Family::V4);
        }
        host.split('.').all(|label| {
            let label_bytes = label.as_bytes();
            // empty or too long label
            !(label.is_empty()
                || label.len() > 63
                || label_bytes[0] == b'-'
                || label_bytes[label_bytes.len() - 1] == b'-'
                || preg_match(HOST_LABEL_REGEX.as_ref(), label).is_none())
        })
    }

    /// `isValidPort($port)`: 0 to 65535.
    #[must_use]
    pub const fn is_valid_port(port: i64) -> bool {
        port >= 0 && port <= 65535
    }

    /// `isValidAuthority($authority)`. As in PHP, a userinfo group that
    /// did not take part is `""` (set), so an authority without `@`
    /// fails `isValidUserInfo('')` unless it has a port only.
    #[must_use]
    pub fn is_valid_authority(authority: &str) -> bool {
        if authority.is_empty() {
            return true;
        }
        let Some(matches) = preg_match(AUTHORITY_REGEX.as_ref(), authority) else {
            return false;
        };
        if group(&matches, PORT).is_some_and(|port| !Self::is_valid_port(int_of_digits(port))) {
            return false;
        }
        if group(&matches, USERINFO).is_some_and(|user_info| !Self::is_valid_user_info(user_info)) {
            return false;
        }
        Self::is_valid_host(group(&matches, HOST).unwrap_or(""))
    }

    /// `isValidPath($path)`.
    #[must_use]
    pub fn is_valid_path(path: &str) -> bool {
        path.is_empty() || preg_match(PATH_REGEX.as_ref(), path).is_some()
    }

    /// `isValidQuery($query)`.
    #[must_use]
    pub fn is_valid_query(query: &str) -> bool {
        query.is_empty() || preg_match(QUERY_OR_FRAGMENT_REGEX.as_ref(), query).is_some()
    }

    /// `isValidFragment($fragment)`.
    #[must_use]
    pub fn is_valid_fragment(fragment: &str) -> bool {
        fragment.is_empty() || preg_match(QUERY_OR_FRAGMENT_REGEX.as_ref(), fragment).is_some()
    }

    /// `parseComponents($uri, $expand_authority, $validate)`: `None` if it
    /// does not parse (or, with `$validate`, a part is not valid).
    #[expect(clippy::fn_params_excessive_bools, reason = "PHP's signature")]
    #[must_use]
    pub fn parse_components(
        uri: &str,
        expand_authority: bool,
        validate: bool,
    ) -> Option<Components> {
        let matches = preg_match(URI_REGEX.as_ref(), uri)?;
        let mut components = Components::default();
        let set = |index: usize| group(&matches, index);
        let non_empty = |index: usize| set(index).is_some_and(|value| !value.is_empty());

        // scheme
        if let Some(scheme) = set(2).filter(|scheme| !scheme.is_empty()) {
            if validate && !Self::is_valid_scheme(scheme) {
                return None;
            }
            components.scheme = Some(scheme.to_owned());
        }

        // authority
        if let Some(authority) = set(4).filter(|_| non_empty(3)) {
            if authority.is_empty() {
                if expand_authority {
                    components.host = Some(String::new());
                } else {
                    components.authority = Some(String::new());
                }
            } else if expand_authority {
                let parts = Self::parse_authority_components(authority, validate)?;
                components.user = parts.user;
                components.pass = parts.pass;
                components.host = parts.host;
                components.port = parts.port;
            } else {
                if validate && !Self::is_valid_authority(authority) {
                    return None;
                }
                components.authority = Some(authority.to_owned());
            }
        }

        // path
        if let Some(path) = set(5) {
            if validate && !Self::is_valid_path(path) {
                return None;
            }
            // not a relative uri, remove dot segments
            let absolute = components.scheme.is_some()
                || components.authority.is_some()
                || components.host.is_some();
            components.path = Some(if absolute {
                Self::remove_dot_segments_from_path(path)
            } else {
                path.to_owned()
            });
        }

        // query
        if let Some(query) = set(7).filter(|_| non_empty(6)) {
            if validate && !Self::is_valid_query(query) {
                return None;
            }
            components.query = Some(query.to_owned());
        }

        // fragment
        if let Some(fragment) = set(9).filter(|_| non_empty(8)) {
            if validate && !Self::is_valid_fragment(fragment) {
                return None;
            }
            components.fragment = Some(fragment.to_owned());
        }

        Some(components)
    }

    /// `resolveComponents($uri)`: the components of a URI, of a text that is
    /// parsed, or as given. `None` if the text does not parse.
    #[must_use]
    pub fn resolve_components<'a>(uri: impl Into<UriRef<'a>>) -> Option<Components> {
        match uri.into() {
            UriRef::Uri(uri) => Some(uri.components.clone()),
            UriRef::Str(uri) => Self::parse_components(uri, true, true),
            UriRef::Components(components) => {
                let mut components = components.clone();
                if components.host.is_some() {
                    components.authority = None;
                } else if let Some(authority) = components.authority.take()
                    && let Some(parts) = Self::parse_authority_components(&authority, true)
                {
                    // unset user, pass, host, port; then `$uri += $au`
                    components.user = parts.user;
                    components.pass = parts.pass;
                    components.host = parts.host;
                    components.port = parts.port;
                }
                Some(components)
            }
            UriRef::None => None,
        }
    }

    /// `parseAuthorityComponents($authority, $validate)`: `user`, `pass`,
    /// `host` and `port`.
    #[must_use]
    pub fn parse_authority_components(authority: &str, validate: bool) -> Option<Components> {
        let matches = preg_match(AUTHORITY_REGEX.as_ref(), authority)?;
        let mut components = Components::default();

        // userinfo
        if let Some(user_info) = group(&matches, USERINFO).filter(|user_info| !user_info.is_empty())
        {
            let parts = preg_match(USERINFO_REGEX.as_ref(), user_info)?;
            // user
            let user = group(&parts, USER).unwrap_or("");
            if validate && !Self::is_valid_user(user) {
                return None;
            }
            components.user = Some(user.to_owned());
            // pass
            if let Some(pass) = group(&parts, PASS).filter(|pass| !pass.is_empty()) {
                if validate && !Self::is_valid_pass(pass) {
                    return None;
                }
                components.pass = Some(pass.to_owned());
            }
        }

        // host
        let host = group(&matches, HOST).unwrap_or("");
        if validate && !Self::is_valid_host(host) {
            return None;
        }
        components.host = Some(host.to_owned());

        // port
        if let Some(port) = group(&matches, PORT) {
            let port = int_of_digits(port);
            if !Self::is_valid_port(port) {
                return None;
            }
            components.port = Some(port);
        }

        Some(components)
    }

    /// `mergeComponents($ref, $base, $normalize)`: RFC 3986 section 5.2.2.
    #[must_use]
    pub fn merge_components(
        reference: Components,
        base: Components,
        normalize: bool,
    ) -> Components {
        let fragment = reference.fragment.clone();
        let mut dest = if reference.scheme.is_some() {
            reference
        } else if reference.authority.is_some() || reference.host.is_some() {
            // `$dest += $ref` keeps the scheme already in `$dest`
            Components {
                scheme: base.scheme,
                ..reference
            }
        } else {
            let mut dest = Components {
                scheme: base.scheme,
                ..Components::default()
            };
            if base.authority.is_some() {
                dest.authority.clone_from(&base.authority);
            } else {
                dest.user = base.user;
                dest.pass = base.pass;
                dest.host.clone_from(&base.host);
                dest.port = base.port;
            }
            let ref_path = reference.path.unwrap_or_default();
            let base_path = base.path.unwrap_or_default();
            if ref_path.is_empty() {
                dest.path = Some(base_path);
                dest.query = reference.query.or(base.query);
            } else {
                dest.path = Some(if ref_path.starts_with('/') {
                    ref_path
                } else if (base.authority.is_some() || base.host.is_some()) && base_path.is_empty()
                {
                    format!("/{ref_path}")
                } else {
                    let directory = base_path.rfind('/').map_or("", |pos| &base_path[..pos]);
                    format!("{directory}/{ref_path}")
                });
                dest.query = reference.query;
            }
            dest
        };
        dest.fragment = fragment;
        if normalize {
            return Self::normalize_components(dest);
        }
        if let Some(path) = &dest.path {
            dest.path = Some(Self::remove_dot_segments_from_path(path));
        }
        dest
    }

    /// `normalizeComponents($components)`: lower-cases scheme and host,
    /// drops the scheme's default port, removes dot segments and sorts
    /// the query.
    #[must_use]
    pub fn normalize_components(mut components: Components) -> Components {
        if let Some(scheme) = &components.scheme {
            let scheme = scheme.to_ascii_lowercase();
            // Remove default port
            if components.port.is_some() && Self::get_scheme_port(&scheme) == components.port {
                components.port = None;
            }
            components.scheme = Some(scheme);
        }
        if let Some(host) = &components.host {
            components.host = Some(host.to_ascii_lowercase());
        }
        if let Some(path) = &components.path {
            components.path = Some(Self::remove_dot_segments_from_path(path));
        }
        if let Some(query) = &components.query {
            components.query = Some(Self::normalize_query_string(query));
        }
        components
    }

    /// `removeDotSegmentsFromPath($path)`: `/a/./b/../c` becomes `/a/c` (RFC
    /// 3986, 5.2.4).
    #[must_use]
    pub fn remove_dot_segments_from_path(path: &str) -> String {
        // Fast check common simple paths
        if path.is_empty() || path == "/" {
            return path.to_owned();
        }
        let path = path.as_bytes();
        let len = path.len();
        let mut output: Vec<u8> = Vec::new();
        let mut last_slash = 0;
        let mut i = 0;
        while i < len {
            if path[i] == b'.' {
                let j = i + 1;
                // search for .
                if j >= len {
                    break;
                }
                // search for ./
                if path[j] == b'/' {
                    i = j + 1;
                    continue;
                }
                // search for ../
                if path[j] == b'.' {
                    let k = j + 1;
                    if k >= len {
                        break;
                    }
                    if path[k] == b'/' {
                        i = k + 1;
                        continue;
                    }
                }
            } else if path[i] == b'/' {
                let j = i + 1;
                if j >= len {
                    output.push(b'/');
                    break;
                }
                // search for /.
                if path[j] == b'.' {
                    let k = j + 1;
                    if k >= len {
                        output.push(b'/');
                        break;
                    }
                    // search for /./
                    if path[k] == b'/' {
                        i = k;
                        continue;
                    }
                    // search for /..
                    if path[k] == b'.' {
                        let n = k + 1;
                        if n >= len {
                            // keep the slash
                            output.truncate(last_slash + 1);
                            break;
                        }
                        // search for /../
                        if path[n] == b'/' {
                            output.truncate(last_slash);
                            last_slash = output.iter().rposition(|&byte| byte == b'/').unwrap_or(0);
                            i = n;
                            continue;
                        }
                    }
                }
            }
            match path[i + 1..].iter().position(|&byte| byte == b'/') {
                None => {
                    output.extend_from_slice(&path[i..]);
                    break;
                }
                Some(offset) => {
                    let pos = i + 1 + offset;
                    last_slash = output.len();
                    output.extend_from_slice(&path[i..pos]);
                    i = pos;
                }
            }
        }
        String::from_utf8_lossy(&output).into_owned()
    }

    /// `parseQueryString($query)`: name => decoded value (`null` without
    /// `=`); a later name replaces an earlier one, as array keys do.
    #[must_use]
    pub fn parse_query_string(query: Option<&str>) -> PhpArray {
        let mut list = PhpArray::new();
        let Some(query) = query else {
            return list;
        };
        for part in query.as_bytes().split(|&byte| byte == b'&') {
            let (name, value) = part.iter().position(|&byte| byte == b'=').map_or_else(
                || (Self::decode_component(part), Value::Null),
                |pos| {
                    (
                        Self::decode_component(&part[..pos]),
                        Value::String(PhpString::from(Self::decode_component(&part[pos + 1..]))),
                    )
                },
            );
            list.insert(Key::from(PhpString::from(name)), value);
        }
        list
    }

    /// `buildQueryString($qs, $prefix, $separator, $sort)`: nested arrays
    /// become `name[key]` (`name[]` for a list under a prefix).
    #[must_use]
    pub fn build_query_string(
        qs: &PhpArray,
        prefix: Option<&[u8]>,
        separator: &str,
        sort: bool,
    ) -> String {
        let mut pairs = Vec::new();
        flatten(qs, prefix, &mut pairs);
        let mut data: Vec<Value> = Vec::new();
        for (key, value) in pairs {
            let mut item = match &key {
                Key::Str(name) => rawurlencode(name.as_bytes()),
                Key::Int(int) => int.to_string().into_bytes(),
            };
            if !matches!(value, Value::Null) {
                item.push(b'=');
                match &value {
                    Value::String(text) => item.extend(rawurlencode(text.as_bytes())),
                    other => {
                        item.extend_from_slice(
                            other.to_php_string().unwrap_or_default().as_bytes(),
                        );
                    }
                }
            } else if let Key::Int(int) = key {
                // `$item` stays an int
                data.push(Value::Int(int));
                continue;
            }
            if item.is_empty() || item == b"=" {
                continue;
            }
            data.push(Value::String(PhpString::from(item)));
        }
        if sort {
            data.sort_by(compare);
        }
        let items: Vec<Vec<u8>> = data
            .iter()
            .map(|item| item.to_php_string().unwrap_or_default().as_bytes().to_vec())
            .collect();
        String::from_utf8_lossy(&items.join(separator.as_bytes())).into_owned()
    }

    /// `normalizeQueryString($query)`: parsed, then built sorted.
    #[must_use]
    pub fn normalize_query_string(query: &str) -> String {
        Self::build_query_string(&Self::parse_query_string(Some(query)), None, "&", true)
    }

    /// `decodeComponent($component)`: `rawurldecode()`.
    #[must_use]
    pub fn decode_component(component: &[u8]) -> Vec<u8> {
        rawurldecode(component)
    }

    /// `encodeComponent($component, $skip)`: `rawurlencode()` without a
    /// skip list; with one, each ASCII char not unreserved and not in
    /// `$skip` becomes `%` and its code in hex without zero padding (as
    /// upstream's `dechex()`), and each byte of a non-ASCII char `%XX`.
    pub fn encode_component(
        component: &[u8],
        skip: Option<&[i64]>,
    ) -> Result<String, UnicodeError> {
        let Some(skip) = skip.filter(|skip| !skip.is_empty()) else {
            return Ok(String::from_utf8_lossy(&rawurlencode(component)).into_owned());
        };
        let mut out = String::new();
        for item in UnicodeString::walk_string(component) {
            let (_, code, bytes) = item?;
            if code < 0x80 {
                let unreserved = matches!(code, 0x2D | 0x2E | 0x5F | 0x7E | 0x41..=0x5A | 0x61..=0x7A | 0x30..=0x39);
                if unreserved || skip.contains(&code) {
                    out.push_str(&UnicodeString::get_char_from_code_point(code));
                } else {
                    let _ = write!(out, "%{code:X}");
                }
            } else {
                for byte in bytes {
                    let _ = write!(out, "%{byte:X}");
                }
            }
        }
        Ok(out)
    }

    /// `setSchemePort($scheme, $port)`: `None` forgets the scheme.
    pub fn set_scheme_port(scheme: &str, port: Option<i64>) {
        // A poisoned lock still holds a whole map: no writer panics.
        let Ok(mut ports) = KNOWN_PORTS.write() else {
            return;
        };
        let scheme = scheme.to_ascii_lowercase();
        match port {
            None => ports.remove(&scheme),
            Some(port) => ports.insert(scheme, port),
        };
    }

    /// `getSchemePort($scheme)`: the default port of the scheme, if it is
    /// known.
    #[must_use]
    pub fn get_scheme_port(scheme: &str) -> Option<i64> {
        KNOWN_PORTS
            .read()
            .ok()?
            .get(&scheme.to_ascii_lowercase())
            .copied()
    }
}

impl fmt::Display for Uri {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let components = &self.components;
        if let Some(scheme) = &components.scheme {
            write!(f, "{scheme}:")?;
        }
        if components.host.is_some() {
            write!(f, "//{}", self.authority().unwrap_or_default())?;
        }
        f.write_str(components.path.as_deref().unwrap_or(""))?;
        if let Some(query) = &components.query {
            write!(f, "?{query}")?;
        }
        if let Some(fragment) = &components.fragment {
            write!(f, "#{fragment}")?;
        }
        Ok(())
    }
}

/// `$KNOWN_PORTS`.
static KNOWN_PORTS: LazyLock<RwLock<HashMap<String, i64>>> = LazyLock::new(|| {
    RwLock::new(
        [
            ("ftp", 21),
            ("ssh", 22),
            ("telnet", 23),
            ("smtp", 25),
            ("tftp", 69),
            ("http", 80),
            ("pop", 110),
            ("sftp", 115),
            ("imap", 143),
            ("irc", 194),
            ("ldap", 389),
            ("https", 443),
            ("ldaps", 636),
            ("telnets", 992),
            ("imaps", 993),
            ("ircs", 994),
            ("pops", 995),
        ]
        .into_iter()
        .map(|(scheme, port)| (scheme.to_owned(), port))
        .collect(),
    )
});

/// `filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_IPV4 or _IPV6) !==
/// false` (`php2rs_compatibility_tools::value`'s `filter_var()` leaves this filter to
/// `net::validate_ip`).
fn is_ip(ip: &[u8], family: Family) -> bool {
    net::validate_ip(ip, family == Family::V4, family == Family::V6)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    V4,
    V6,
}

/// The generator in `buildQueryString()`: leaf name => value pairs.
fn flatten(array: &PhpArray, prefix: Option<&[u8]>, out: &mut Vec<(Key, Value)>) {
    let indexed = prefix.is_some() && is_indexed(array);
    for (key, value) in array.iter() {
        let key = prefix.map_or_else(
            || key.clone(),
            |prefix| {
                let mut name = prefix.to_vec();
                if indexed {
                    name.extend_from_slice(b"[]");
                } else {
                    name.push(b'[');
                    name.extend_from_slice(&key_bytes(key));
                    name.push(b']');
                }
                Key::Str(PhpString::from(name))
            },
        );
        if let Value::Array(inner) = value {
            flatten(inner, Some(&key_bytes(&key)), out);
        } else {
            out.push((key, value.clone()));
        }
    }
}

/// `$isIndexed`: the keys 0 to count - 1 all exist.
fn is_indexed(array: &PhpArray) -> bool {
    (0..i64::try_from(array.len()).unwrap_or(i64::MAX)).all(|i| array.get(&Key::Int(i)).is_some())
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Str(name) => name.as_bytes().to_vec(),
        Key::Int(int) => int.to_string().into_bytes(),
    }
}
