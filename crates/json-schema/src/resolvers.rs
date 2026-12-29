//! The resolvers.
//!
//! They are `SchemaResolver` (URI => schema data from raw data,
//! files, protocol handlers, directories and prefixes),
//! `FilterResolver`, `FormatResolver`, `ContentEncodingResolver` and
//! `ContentMediaTypeResolver`. Their state is behind locks, so a resolver
//! shared with a parser can still be changed, as in PHP.
//!
//! Upstream: opis/json-schema src/Resolvers/SchemaResolver.php
//! Upstream: opis/json-schema src/Resolvers/FilterResolver.php
//! Upstream: opis/json-schema src/Resolvers/FormatResolver.php
//! Upstream: opis/json-schema src/Resolvers/ContentEncodingResolver.php
//! Upstream: opis/json-schema src/Resolvers/ContentMediaTypeResolver.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::{fmt, fs};

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::base64;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_rustfony_fileinfo::buffer_mime_type;

use crate::errors::CallableError;
use crate::schema::{ContentEncoding, ContentMediaType, Filter, Format, SchemaRef};
use crate::uri::Uri;
use crate::{filters, formats, helper, json_pointer, php};

/// Reads a lock. A poisoned lock still holds whole entries (every write
/// replaces entries whole), so its poison flag is cleared.
fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    loop {
        if let Ok(guard) = lock.read() {
            return guard;
        }
        lock.clear_poison();
    }
}

/// Writes a lock (see [`read`]).
fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    loop {
        if let Ok(guard) = lock.write() {
            return guard;
        }
        lock.clear_poison();
    }
}

/// What a schema resolver or a protocol handler gives for a URI.
#[derive(Debug, Clone)]
pub enum Resolved {
    /// Schema data (a `stdClass`, a boolean, or a JSON string to decode).
    Data(Value),
    /// A loaded `Schema` object.
    Schema(SchemaRef),
}

/// A protocol handler of `registerProtocol()`.
pub type ProtocolHandler = Arc<dyn Fn(&Uri) -> Option<Resolved> + Send + Sync>;

#[derive(Default)]
struct SchemaResolverState {
    raw: HashMap<String, Value>,
    files: HashMap<String, String>,
    protocols: HashMap<String, ProtocolHandler>,
    /// Sorted: longest first, then by bytes.
    prefixes: Vec<(String, String)>,
    dirs: HashMap<String, HashMap<String, String>>,
}

/// `SchemaResolver`.
#[derive(Default)]
pub struct SchemaResolver {
    state: RwLock<SchemaResolverState>,
}

impl fmt::Debug for SchemaResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SchemaResolver")
    }
}

fn with_fragment(id: &str) -> String {
    if id.contains('#') {
        id.to_owned()
    } else {
        format!("{id}#")
    }
}

impl SchemaResolver {
    /// `new SchemaResolver()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `resolve($uri)`.
    pub fn resolve(&self, uri: &Uri) -> Option<Resolved> {
        if !uri.is_absolute() {
            return None;
        }
        let protocol = uri
            .scheme()
            .and_then(|scheme| read(&self.state).protocols.get(scheme).cloned());
        if let Some(handler) = protocol {
            return handler(uri);
        }
        let id = uri.to_string();
        if let Some(raw) = read(&self.state).raw.get(&id) {
            return Some(Resolved::Data(raw.clone()));
        }
        let path = self.resolve_path(uri)?;
        if !Path::new(&path).is_file() {
            return None;
        }
        let data = fs::read(&path).ok()?;
        Some(Resolved::Data(php::json_decode(&data).unwrap_or_default()))
    }

    /// `registerRaw($schema, $id)`.
    pub fn register_raw(&self, schema: Value, id: Option<&str>) -> bool {
        let schema = match schema {
            Value::String(json) => php::json_decode(json.as_bytes()).unwrap_or_default(),
            other => other,
        };
        let id = id.map(with_fragment);
        let id = match &schema {
            Value::Bool(_) => match id {
                Some(id) => id,
                None => return false,
            },
            Value::Object(_) => match id {
                Some(id) => id,
                None => match php::get(&schema, "$id") {
                    Value::String(id) => with_fragment(&php::text(id.as_bytes())),
                    _ => return false,
                },
            },
            _ => return false,
        };
        write(&self.state).raw.insert(id, schema);
        true
    }

    /// `unregisterRaw($id)`.
    pub fn unregister_raw(&self, id: &str) -> bool {
        write(&self.state).raw.remove(&with_fragment(id)).is_some()
    }

    /// `registerFile($id, $file)`.
    pub fn register_file(&self, id: &str, file: impl Into<String>) -> &Self {
        write(&self.state)
            .files
            .insert(with_fragment(id), file.into());
        self
    }

    /// `unregisterFile($id)`.
    pub fn unregister_file(&self, id: &str) -> bool {
        write(&self.state)
            .files
            .remove(&with_fragment(id))
            .is_some()
    }

    /// `registerProtocol($scheme, $handler)`.
    pub fn register_protocol(&self, scheme: impl Into<String>, handler: ProtocolHandler) -> &Self {
        write(&self.state).protocols.insert(scheme.into(), handler);
        self
    }

    /// `unregisterProtocol($scheme)`.
    pub fn unregister_protocol(&self, scheme: &str) -> bool {
        write(&self.state).protocols.remove(scheme).is_some()
    }

    /// `registerProtocolDir($scheme, $host, $dir)`.
    pub fn register_protocol_dir(&self, scheme: &str, host: &str, dir: Option<&str>) -> &Self {
        let mut state = write(&self.state);
        match dir {
            None => {
                if let Some(hosts) = state.dirs.get_mut(scheme) {
                    hosts.remove(host);
                }
            }
            Some(dir) => {
                state
                    .dirs
                    .entry(scheme.to_owned())
                    .or_default()
                    .insert(host.to_owned(), dir.trim_end_matches('/').to_owned());
            }
        }
        drop(state);
        self
    }

    /// `unregisterProtocolDirs($scheme)`.
    pub fn unregister_protocol_dirs(&self, scheme: &str) -> bool {
        write(&self.state).dirs.remove(scheme).is_some()
    }

    fn sort_prefixes(prefixes: &mut [(String, String)]) {
        prefixes.sort_by(|(a, _), (b, _)| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    }

    /// `registerPrefix($prefix, $dir)`.
    pub fn register_prefix(&self, prefix: &str, dir: &str) -> &Self {
        let mut state = write(&self.state);
        state.prefixes.retain(|(p, _)| p != prefix);
        state
            .prefixes
            .push((prefix.to_owned(), dir.trim_end_matches('/').to_owned()));
        Self::sort_prefixes(&mut state.prefixes);
        drop(state);
        self
    }

    /// `unregisterPrefix($prefix)`.
    pub fn unregister_prefix(&self, prefix: &str) -> &Self {
        write(&self.state).prefixes.retain(|(p, _)| p != prefix);
        self
    }

    fn resolve_path(&self, uri: &Uri) -> Option<String> {
        let id = uri.to_string();
        let state = read(&self.state);
        if let Some(file) = state.files.get(&id) {
            return Some(file.clone());
        }
        if let Some(scheme) = uri.scheme()
            && let Some(hosts) = state.dirs.get(scheme)
        {
            let host = uri.host().unwrap_or_default();
            if let Some(dir) = hosts.get(host) {
                return Some(format!(
                    "{dir}/{}",
                    uri.path().unwrap_or_default().trim_start_matches('/')
                ));
            }
        }
        for (prefix, dir) in &state.prefixes {
            if prefix.is_empty() || id.starts_with(prefix.as_str()) {
                let rest = &id[prefix.len()..];
                if rest.is_empty() {
                    continue;
                }
                if let Some(components) = Uri::parse_components(rest, true, true)
                    && !components.is_empty()
                    && let Some(path) = &components.path
                {
                    return Some(format!("{dir}/{}", path.trim_start_matches('/')));
                }
            }
        }
        drop(state);
        None
    }
}

/// A filter callable: `($data, $args): bool`.
pub type FilterFn = Arc<dyn Fn(&Value, &PhpArray) -> Result<bool, CallableError> + Send + Sync>;

/// A registered filter: a `Filter` object or a callable.
#[derive(Clone)]
pub enum FilterHandler {
    /// A `Filter`.
    Filter(Arc<dyn Filter>),
    /// A callable.
    Callable(FilterFn),
}

impl fmt::Debug for FilterHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Filter(filter) => write!(f, "Filter({filter:?})"),
            Self::Callable(_) => f.write_str("Callable"),
        }
    }
}

/// The filters of one name, by data type.
pub type FilterTypes = Vec<(String, FilterHandler)>;

/// The filters of one namespace: name => its types (`None`: a namespace
/// resolver had none).
type FilterNames = Vec<(String, Option<FilterTypes>)>;

/// A built-in filter function.
type FilterFunction = fn(&Value, &PhpArray) -> Result<bool, CallableError>;

/// A built-in string format function.
type StringFormat = fn(&[u8]) -> bool;

/// A built-in content decoding function.
type DecodeFunction = fn(&[u8], &str) -> Option<Vec<u8>>;

#[derive(Default)]
struct FilterState {
    /// ns => name => type => filter (`None`: a namespace resolver had none).
    filters: Vec<(String, FilterNames)>,
    ns: Vec<(String, Arc<FilterResolver>)>,
}

impl FilterState {
    fn names_mut(&mut self, ns: &str) -> &mut Vec<(String, Option<FilterTypes>)> {
        if let Some(index) = self.filters.iter().position(|(n, _)| n == ns) {
            return &mut self.filters[index].1;
        }
        self.filters.push((ns.to_owned(), Vec::new()));
        let last = self.filters.len() - 1;
        &mut self.filters[last].1
    }

    fn get(&self, ns: &str, name: &str) -> Option<&Option<FilterTypes>> {
        self.filters
            .iter()
            .find(|(n, _)| n == ns)?
            .1
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t)
    }

    fn set(&mut self, ns: &str, name: &str, type_: &str, handler: FilterHandler) {
        let names = self.names_mut(ns);
        let entry = if let Some(index) = names.iter().position(|(n, _)| n == name) {
            &mut names[index].1
        } else {
            names.push((name.to_owned(), None));
            let last = names.len() - 1;
            &mut names[last].1
        };
        let handlers = entry.get_or_insert_with(Vec::new);
        if let Some(slot) = handlers.iter_mut().find(|(t, _)| t == type_) {
            slot.1 = handler;
        } else {
            handlers.push((type_.to_owned(), handler));
        }
    }
}

/// `FilterResolver`.
pub struct FilterResolver {
    separator: String,
    default_ns: String,
    state: RwLock<FilterState>,
}

impl fmt::Debug for FilterResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FilterResolver")
    }
}

impl Default for FilterResolver {
    fn default() -> Self {
        Self::new("::", "default")
    }
}

impl FilterResolver {
    /// `new FilterResolver($ns_separator, $default_ns)`, with the default
    /// filters.
    pub fn new(separator: &str, default_ns: &str) -> Self {
        let resolver = Self {
            separator: separator.to_owned(),
            default_ns: default_ns.to_owned(),
            state: RwLock::new(FilterState::default()),
        };
        resolver.register_default_filters();
        resolver
    }

    fn register_default_filters(&self) {
        self.register_multiple_types(
            "schema-exists",
            &FilterHandler::Filter(Arc::new(filters::SchemaExistsFilter)),
            None,
        );
        self.register_multiple_types(
            "data-exists",
            &FilterHandler::Filter(Arc::new(filters::DataExistsFilter)),
            None,
        );
        self.register_multiple_types(
            "global-exists",
            &FilterHandler::Filter(Arc::new(filters::GlobalVarExistsFilter)),
            None,
        );
        self.register_multiple_types(
            "slot-exists",
            &FilterHandler::Filter(Arc::new(filters::SlotExistsFilter)),
            None,
        );
        self.register_multiple_types(
            "filter-exists",
            &FilterHandler::Filter(Arc::new(filters::FilterExistsFilter)),
            None,
        );
        self.register_multiple_types(
            "format-exists",
            &FilterHandler::Filter(Arc::new(filters::FormatExistsFilter)),
            None,
        );
        let date_time: [(&str, FilterFunction); 7] = [
            ("min-date", filters::date_time::min_date),
            ("max-date", filters::date_time::max_date),
            ("not-date", filters::date_time::not_date),
            ("min-time", filters::date_time::min_time),
            ("max-time", filters::date_time::max_time),
            ("min-datetime", filters::date_time::min_date_time),
            ("max-datetime", filters::date_time::max_date_time),
        ];
        for (name, f) in date_time {
            self.register_callable("string", name, Arc::new(f));
        }
        self.register_callable("string", "regex", Arc::new(filters::common::regex));
        self.register_multiple_types(
            "equals",
            &FilterHandler::Callable(Arc::new(filters::common::equals)),
            None,
        );
    }

    /// `parseName($name)`.
    fn parse_name(&self, name: &str) -> (String, String) {
        let name = name.to_ascii_lowercase();
        match name.split_once(self.separator.as_str()) {
            None => (self.default_ns.clone(), name),
            Some((ns, name)) => (ns.to_owned(), name.to_owned()),
        }
    }

    /// `resolve($name, $type)`.
    pub fn resolve(&self, name: &str, type_: &str) -> Option<FilterHandler> {
        let all = self.resolve_all(name)?;
        all.into_iter().find(|(t, _)| t == type_).map(|(_, h)| h)
    }

    /// `resolveAll($name)`.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the lock is held while the entry is changed"
    )]
    pub fn resolve_all(&self, name: &str) -> Option<FilterTypes> {
        let (ns, name) = self.parse_name(name);
        let state = read(&self.state);
        if let Some(Some(types)) = state.get(&ns, &name) {
            return Some(types.clone());
        }
        let resolver = state
            .ns
            .iter()
            .find(|(n, _)| *n == ns)
            .map(|(_, r)| Arc::clone(r))?;
        drop(state);
        let types = resolver.resolve_all(&name);
        let mut state = write(&self.state);
        let names = state.names_mut(&ns);
        names.retain(|(n, _)| *n != name);
        names.push((name, types.clone()));
        types
    }

    /// `register($type, $name, $filter)`.
    pub fn register(&self, type_: &str, name: &str, filter: Arc<dyn Filter>) -> &Self {
        let (ns, name) = self.parse_name(name);
        write(&self.state).set(&ns, &name, type_, FilterHandler::Filter(filter));
        self
    }

    /// `unregister($name, $type)`.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the lock is held while the entry is changed"
    )]
    pub fn unregister(&self, name: &str, type_: Option<&str>) -> bool {
        let (ns, name) = self.parse_name(name);
        let mut state = write(&self.state);
        let names = state.names_mut(&ns);
        let Some(index) = names.iter().position(|(n, t)| *n == name && t.is_some()) else {
            return false;
        };
        let Some(type_) = type_ else {
            names.remove(index);
            return true;
        };
        if let Some(types) = &mut names[index].1
            && let Some(i) = types.iter().position(|(t, _)| t == type_)
        {
            types.remove(i);
            return true;
        }
        false
    }

    /// `registerMultipleTypes($name, $filter, $types)` (all JSON types by
    /// default).
    pub fn register_multiple_types(
        &self,
        name: &str,
        filter: &FilterHandler,
        types: Option<&[&str]>,
    ) -> &Self {
        let (ns, name) = self.parse_name(name);
        let mut state = write(&self.state);
        for type_ in types.unwrap_or(&helper::JSON_TYPES) {
            state.set(&ns, &name, type_, filter.clone());
        }
        drop(state);
        self
    }

    /// `registerCallable($type, $name, $filter)`.
    pub fn register_callable(&self, type_: &str, name: &str, filter: FilterFn) -> &Self {
        let (ns, name) = self.parse_name(name);
        write(&self.state).set(&ns, &name, type_, FilterHandler::Callable(filter));
        self
    }

    /// `registerNS($ns, $resolver)`.
    pub fn register_ns(&self, ns: &str, resolver: Arc<Self>) -> &Self {
        let mut state = write(&self.state);
        state.ns.retain(|(n, _)| n != ns);
        state.ns.push((ns.to_owned(), resolver));
        drop(state);
        self
    }

    /// `unregisterNS($ns)`.
    pub fn unregister_ns(&self, ns: &str) -> bool {
        let mut state = write(&self.state);
        if let Some(index) = state.filters.iter().position(|(n, _)| n == ns) {
            state.filters.remove(index);
            state.ns.retain(|(n, _)| n != ns);
            return true;
        }
        let before = state.ns.len();
        state.ns.retain(|(n, _)| n != ns);
        state.ns.len() != before
    }
}

/// A format callable: `($data): bool`.
pub type FormatFn = Arc<dyn Fn(&Value) -> Result<bool, CallableError> + Send + Sync>;

/// A registered format: a `Format` object or a callable.
#[derive(Clone)]
pub enum FormatHandler {
    /// A `Format`.
    Format(Arc<dyn Format>),
    /// A callable.
    Callable(FormatFn),
}

impl fmt::Debug for FormatHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(format) => write!(f, "Format({format:?})"),
            Self::Callable(_) => f.write_str("Callable"),
        }
    }
}

impl FormatHandler {
    /// `$format->validate($data)` or `$format($data)`.
    pub fn call(&self, data: &Value) -> Result<bool, CallableError> {
        match self {
            Self::Format(format) => format.validate(data),
            Self::Callable(f) => f(data),
        }
    }
}

/// The formats of one name, by data type.
pub type FormatTypes = Vec<(String, FormatHandler)>;

/// `FormatResolver`.
pub struct FormatResolver {
    /// type => name => format
    formats: RwLock<Vec<(String, FormatTypes)>>,
}

impl fmt::Debug for FormatResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FormatResolver")
    }
}

/// A string format function as a format callable.
fn string_format(f: StringFormat) -> FormatHandler {
    FormatHandler::Callable(Arc::new(move |data: &Value| {
        Ok(f(php::string_of(data).as_bytes()))
    }))
}

impl Default for FormatResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl FormatResolver {
    /// `new FormatResolver()`, with the string formats.
    pub fn new() -> Self {
        let list: [(&str, StringFormat); 18] = [
            ("date", formats::date),
            ("time", formats::time),
            ("date-time", formats::date_time),
            ("duration", formats::duration),
            ("uri", formats::uri),
            ("uri-reference", formats::uri_reference),
            ("uri-template", formats::uri_template),
            ("regex", helper::is_valid_pattern),
            ("ipv4", formats::ipv4),
            ("ipv6", formats::ipv6),
            ("uuid", formats::uuid),
            ("email", formats::email),
            ("hostname", formats::hostname),
            ("json-pointer", |v| {
                json_pointer::JsonPointer::is_absolute_pointer(&php::text(v))
            }),
            ("relative-json-pointer", |v| {
                json_pointer::JsonPointer::is_relative_pointer(&php::text(v))
            }),
            ("idn-email", formats::idn_email),
            ("iri", formats::iri),
            ("iri-reference", formats::iri_reference),
        ];
        let mut strings: FormatTypes = list
            .into_iter()
            .map(|(name, f)| (name.to_owned(), string_format(f)))
            .collect();
        let idn_hostname: FormatFn = Arc::new(|data: &Value| {
            formats::idn_hostname(php::string_of(data).as_bytes()).map_err(CallableError::Thrown)
        });
        let at = strings
            .iter()
            .position(|(name, _)| name == "idn-email")
            .unwrap_or(strings.len());
        strings.insert(
            at,
            (
                "idn-hostname".to_owned(),
                FormatHandler::Callable(idn_hostname),
            ),
        );
        Self {
            formats: RwLock::new(vec![("string".to_owned(), strings)]),
        }
    }

    /// `resolve($name, $type)`.
    pub fn resolve(&self, name: &str, type_: &str) -> Option<FormatHandler> {
        read(&self.formats)
            .iter()
            .find(|(t, _)| t == type_)?
            .1
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, h)| h.clone())
    }

    /// `resolveAll($name)`: the format by type, `None` for none.
    pub fn resolve_all(&self, name: &str) -> Option<FormatTypes> {
        let list: FormatTypes = read(&self.formats)
            .iter()
            .filter_map(|(type_, items)| {
                items
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, h)| (type_.clone(), h.clone()))
            })
            .collect();
        (!list.is_empty()).then_some(list)
    }

    fn set(&self, type_: &str, name: &str, handler: FormatHandler) {
        let mut formats = write(&self.formats);
        let items = if let Some(index) = formats.iter().position(|(t, _)| t == type_) {
            &mut formats[index].1
        } else {
            formats.push((type_.to_owned(), Vec::new()));
            let last = formats.len() - 1;
            &mut formats[last].1
        };
        if let Some(slot) = items.iter_mut().find(|(n, _)| n == name) {
            slot.1 = handler;
        } else {
            items.push((name.to_owned(), handler));
        }
    }

    /// `register($type, $name, $format)`.
    pub fn register(&self, type_: &str, name: &str, format: Arc<dyn Format>) -> &Self {
        self.set(type_, name, FormatHandler::Format(format));
        self
    }

    /// `registerCallable($type, $name, $format)`.
    pub fn register_callable(&self, type_: &str, name: &str, format: FormatFn) -> &Self {
        self.set(type_, name, FormatHandler::Callable(format));
        self
    }

    /// `unregister($type, $name)`.
    pub fn unregister(&self, type_: &str, name: &str) -> bool {
        let mut formats = write(&self.formats);
        if let Some((_, items)) = formats.iter_mut().find(|(t, _)| t == type_)
            && let Some(i) = items.iter().position(|(n, _)| n == name)
        {
            items.remove(i);
            return true;
        }
        drop(formats);
        false
    }
}

/// A content encoding callable: `($value, $type): ?string`.
pub type ContentEncodingFn = Arc<dyn Fn(&[u8], &str) -> Option<Vec<u8>> + Send + Sync>;

/// A registered content encoding.
#[derive(Clone)]
pub enum ContentEncodingHandler {
    /// A `ContentEncoding`.
    Encoding(Arc<dyn ContentEncoding>),
    /// A callable.
    Callable(ContentEncodingFn),
}

impl fmt::Debug for ContentEncodingHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ContentEncodingHandler")
    }
}

impl ContentEncodingHandler {
    /// `$encoding->decode($value, $name)` or `$encoding($value, $name)`.
    pub fn decode(&self, value: &[u8], name: &str) -> Option<Vec<u8>> {
        match self {
            Self::Encoding(e) => e.decode(value, name),
            Self::Callable(f) => f(value, name),
        }
    }
}

struct ContentEncodingState {
    list: Vec<(String, ContentEncodingHandler)>,
    default_encoding: Option<ContentEncodingHandler>,
}

/// `ContentEncodingResolver`.
pub struct ContentEncodingResolver {
    state: RwLock<ContentEncodingState>,
}

impl fmt::Debug for ContentEncodingResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ContentEncodingResolver")
    }
}

impl Default for ContentEncodingResolver {
    fn default() -> Self {
        Self::new(Vec::new(), None)
    }
}

impl ContentEncodingResolver {
    /// `new ContentEncodingResolver($list, $defaultEncoding)`: `binary`,
    /// `base64` and `quoted-printable` are added where `$list` has none.
    pub fn new(
        mut list: Vec<(String, ContentEncodingHandler)>,
        default_encoding: Option<ContentEncodingHandler>,
    ) -> Self {
        let defaults: [(&str, DecodeFunction); 3] = [
            ("binary", |v, _| Self::decode_binary(v)),
            ("base64", |v, _| Self::decode_base64(v)),
            ("quoted-printable", |v, _| Self::decode_quoted_printable(v)),
        ];
        for (name, f) in defaults {
            if !list.iter().any(|(n, _)| n == name) {
                list.push((
                    name.to_owned(),
                    ContentEncodingHandler::Callable(Arc::new(f)),
                ));
            }
        }
        Self {
            state: RwLock::new(ContentEncodingState {
                list,
                default_encoding,
            }),
        }
    }

    /// `resolve($name)`.
    pub fn resolve(&self, name: &str) -> Option<ContentEncodingHandler> {
        let state = read(&self.state);
        state
            .list
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, h)| h.clone())
            .or_else(|| state.default_encoding.clone())
    }

    /// `register($name, $encoding)` / `registerCallable($name, $encoding)`.
    pub fn register(&self, name: &str, encoding: ContentEncodingHandler) -> &Self {
        let mut state = write(&self.state);
        state.list.retain(|(n, _)| n != name);
        state.list.push((name.to_owned(), encoding));
        drop(state);
        self
    }

    /// `unregister($name)`.
    pub fn unregister(&self, name: &str) -> bool {
        let mut state = write(&self.state);
        let before = state.list.len();
        state.list.retain(|(n, _)| n != name);
        state.list.len() != before
    }

    /// `setDefaultHandler($handler)`.
    pub fn set_default_handler(&self, handler: Option<ContentEncodingHandler>) -> &Self {
        write(&self.state).default_encoding = handler;
        self
    }

    /// `ContentEncodingResolver::DecodeBinary($value)`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the signature of a content encoding handler"
    )]
    pub fn decode_binary(value: &[u8]) -> Option<Vec<u8>> {
        Some(value.to_vec())
    }

    /// `ContentEncodingResolver::DecodeBase64($value)`:
    /// `base64_decode($value, true)`.
    pub fn decode_base64(value: &[u8]) -> Option<Vec<u8>> {
        base64::decode_strict(value)
    }

    /// `ContentEncodingResolver::DecodeQuotedPrintable($value)`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the signature of a content encoding handler"
    )]
    pub fn decode_quoted_printable(value: &[u8]) -> Option<Vec<u8>> {
        Some(php::quoted_printable_decode(value))
    }
}

/// A content media type callable: `($value, $type): bool`.
pub type ContentMediaTypeFn = Arc<dyn Fn(&[u8], &str) -> bool + Send + Sync>;

/// A registered content media type.
#[derive(Clone)]
pub enum ContentMediaTypeHandler {
    /// A `ContentMediaType`.
    Media(Arc<dyn ContentMediaType>),
    /// A callable.
    Callable(ContentMediaTypeFn),
}

impl fmt::Debug for ContentMediaTypeHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ContentMediaTypeHandler")
    }
}

impl ContentMediaTypeHandler {
    /// `$media->validate($data, $name)` or `$media($data, $name)`.
    pub fn validate(&self, content: &[u8], name: &str) -> bool {
        match self {
            Self::Media(m) => m.validate(content, name),
            Self::Callable(f) => f(content, name),
        }
    }
}

struct ContentMediaTypeState {
    media: Vec<(String, ContentMediaTypeHandler)>,
    default_media: Option<ContentMediaTypeHandler>,
}

/// `ContentMediaTypeResolver`.
pub struct ContentMediaTypeResolver {
    state: RwLock<ContentMediaTypeState>,
}

impl fmt::Debug for ContentMediaTypeResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ContentMediaTypeResolver")
    }
}

impl Default for ContentMediaTypeResolver {
    fn default() -> Self {
        Self::new(Vec::new(), None)
    }
}

impl ContentMediaTypeResolver {
    /// `new ContentMediaTypeResolver($media, $defaultMedia)`:
    /// `application/json` is added where `$media` has none; the default
    /// handler is `IsEncodedAsType`.
    pub fn new(
        mut media: Vec<(String, ContentMediaTypeHandler)>,
        default_media: Option<ContentMediaTypeHandler>,
    ) -> Self {
        if !media.iter().any(|(n, _)| n == "application/json") {
            media.push((
                "application/json".to_owned(),
                ContentMediaTypeHandler::Callable(Arc::new(|v, _| Self::is_json_encoded(v))),
            ));
        }
        let default_media = default_media.unwrap_or_else(|| {
            ContentMediaTypeHandler::Callable(Arc::new(Self::is_encoded_as_type))
        });
        Self {
            state: RwLock::new(ContentMediaTypeState {
                media,
                default_media: Some(default_media),
            }),
        }
    }

    /// `resolve($name)`.
    pub fn resolve(&self, name: &str) -> Option<ContentMediaTypeHandler> {
        let state = read(&self.state);
        state
            .media
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, h)| h.clone())
            .or_else(|| state.default_media.clone())
    }

    /// `register($name, $media)` / `registerCallable($name, $media)`.
    pub fn register(&self, name: &str, media: ContentMediaTypeHandler) -> &Self {
        let mut state = write(&self.state);
        state.media.retain(|(n, _)| n != name);
        state.media.push((name.to_owned(), media));
        drop(state);
        self
    }

    /// `unregister($name)`.
    pub fn unregister(&self, name: &str) -> bool {
        let mut state = write(&self.state);
        let before = state.media.len();
        state.media.retain(|(n, _)| n != name);
        state.media.len() != before
    }

    /// `setDefaultHandler($handler)`.
    pub fn set_default_handler(&self, handler: Option<ContentMediaTypeHandler>) -> &Self {
        write(&self.state).default_media = handler;
        self
    }

    /// `ContentMediaTypeResolver::IsJsonEncoded($value)`.
    pub fn is_json_encoded(value: &[u8]) -> bool {
        php::json_decode(value).is_some()
    }

    /// `ContentMediaTypeResolver::IsEncodedAsType($value, $type)`: `finfo`
    /// finds `$type`, or the content is empty.
    pub fn is_encoded_as_type(value: &[u8], r#type: &str) -> bool {
        let found = buffer_mime_type(value).unwrap_or_default();
        found == r#type || found == "application/x-empty"
    }
}
