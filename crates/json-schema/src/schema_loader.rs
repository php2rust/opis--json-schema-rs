//! `SchemaLoader`: loads schemas from objects, booleans and URIs, and
//! keeps every schema it saw by id, anchor, JSON pointer and object.
//!
//! Upstream keeps long cache keys as their `md5()`; here the keys are the
//! full strings (the same map, without the hash).
//!
//! Upstream: opis/json-schema src/SchemaLoader.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Value;

use crate::exceptions::{Error, SchemaException};
use crate::info::SchemaInfo;
use crate::json_pointer::{self, JsonPointer};
use crate::parsers::SchemaParser;
use crate::php;
use crate::resolvers::{Resolved, SchemaResolver};
use crate::schema::SchemaRef;
use crate::schemas::LazySchema;
use crate::uri::{self, Uri};

/// The next `spl_object_id()`-like number of [`SchemaLoader`] ids.
static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

/// Locks a mutex. A poisoned cache still holds whole entries (every
/// write inserts an entry whole), so its poison flag is cleared.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    loop {
        if let Ok(guard) = mutex.lock() {
            return guard;
        }
        mutex.clear_poison();
    }
}

/// The address of an object, which `SplObjectStorage` keys by.
fn object_key(data: &Value) -> Option<usize> {
    match data {
        Value::Object(object) => Some((&raw const **object).cast::<()>().addr()),
        _ => None,
    }
}

/// `SchemaLoader`.
#[derive(Debug)]
pub struct SchemaLoader {
    parser: RwLock<Arc<SchemaParser>>,
    resolver: RwLock<Option<Arc<SchemaResolver>>>,
    base: RwLock<Option<Uri>>,
    decode_json_string: bool,
    uri_cache: Mutex<HashMap<String, SchemaRef>>,
    /// Object address => (the object, kept alive so the address stays
    /// its own, and its schema).
    data_cache: Mutex<HashMap<usize, (Value, SchemaRef)>>,
}

impl SchemaLoader {
    /// `new SchemaLoader($parser, $resolver, $decodeJsonString)`.
    pub fn new(
        parser: Option<Arc<SchemaParser>>,
        resolver: Option<Arc<SchemaResolver>>,
        decode_json_string: bool,
    ) -> Self {
        Self {
            parser: RwLock::new(parser.unwrap_or_else(|| Arc::new(SchemaParser::default()))),
            resolver: RwLock::new(resolver),
            base: RwLock::new(None),
            decode_json_string,
            uri_cache: Mutex::new(HashMap::new()),
            data_cache: Mutex::new(HashMap::new()),
        }
    }

    /// `baseUri()`.
    pub fn base_uri(&self) -> Option<Uri> {
        self.base.read().ok().and_then(|base| base.clone())
    }

    /// `setBaseUri($uri)`.
    pub fn set_base_uri(&self, uri: Option<Uri>) {
        if let Ok(mut base) = self.base.write() {
            *base = uri;
        }
    }

    /// `parser()`.
    pub fn parser(&self) -> Arc<SchemaParser> {
        self.parser.read().map_or_else(
            |_| Arc::new(SchemaParser::default()),
            |parser| Arc::clone(&parser),
        )
    }

    /// `setParser($parser)`.
    pub fn set_parser(&self, parser: Arc<SchemaParser>) {
        if let Ok(mut current) = self.parser.write() {
            *current = parser;
        }
    }

    /// `resolver()`.
    pub fn resolver(&self) -> Option<Arc<SchemaResolver>> {
        self.resolver
            .read()
            .ok()
            .and_then(|resolver| resolver.clone())
    }

    /// `setResolver($resolver)`.
    pub fn set_resolver(&self, resolver: Option<Arc<SchemaResolver>>) {
        if let Ok(mut current) = self.resolver.write() {
            *current = resolver;
        }
    }

    /// `loadObjectSchema($data, $id, $draft)`. `id` is the id's string
    /// form; a falsy id gets a new `schema:///...json` id.
    ///
    /// # Errors
    ///
    /// A `SchemaException` for a root schema that does not parse or a
    /// duplicate id, and `Invalid uri` for an id that is not a URI.
    pub fn load_object_schema(
        &self,
        data: &Value,
        id: Option<&str>,
        draft: Option<&str>,
    ) -> Result<SchemaRef, Error> {
        // Check if already loaded
        if let Some(schema) = self.check_existing_object(data) {
            return Ok(schema);
        }
        let id = match id {
            Some(id) if php::is_truthy_str(id) => id.to_owned(),
            _ => Self::create_schema_id(data),
        };
        let Some(id) = uri::parse(&id, true) else {
            return Err(Error::InvalidArgument("Invalid uri".to_owned()));
        };
        let parser = self.parser();
        let schema = parser.parse_root_schema(
            data,
            id,
            |id| Ok(self.check_existing_uri(id)),
            |data, id, draft| {
                self.handle_object(
                    data,
                    Some(id.clone()),
                    None,
                    None,
                    &[],
                    draft,
                    &id.to_string(),
                )?;
                Ok(self.check_existing_object(data))
            },
            draft,
        )?;
        schema.ok_or_else(|| Error::InvalidArgument("Invalid schema".to_owned()))
    }

    /// `loadBooleanSchema($data, $id, $draft)`.
    ///
    /// # Errors
    ///
    /// `Invalid uri` for an id that is not a URI.
    pub fn load_boolean_schema(
        &self,
        data: bool,
        id: Option<&str>,
        draft: Option<&str>,
    ) -> Result<SchemaRef, Error> {
        let id = match id {
            Some(id) if php::is_truthy_str(id) => id.to_owned(),
            _ => Self::create_schema_id(&Value::Bool(data)),
        };
        let Some(id) = uri::parse(&id, true) else {
            return Err(Error::InvalidArgument("Invalid uri".to_owned()));
        };
        Ok(self.parser().parse_schema(SchemaInfo::new(
            Value::Bool(data),
            Some(id),
            None,
            None,
            Vec::new(),
            draft.map(str::to_owned),
        )))
    }

    /// `loadSchemaById($uri)`.
    ///
    /// # Errors
    ///
    /// What loading the resolved data throws (a `SchemaException`).
    pub fn load_schema_by_id(&self, uri: &Uri) -> Result<Option<SchemaRef>, Error> {
        let mut uri = uri.clone();
        if !uri.is_absolute() {
            match self.base_uri() {
                Some(base) if base.is_absolute() => uri = uri::resolve_ref(&base, &uri),
                _ => return Ok(None),
            }
        }

        let fragment = uri.fragment().map(str::to_owned);
        let fragment = fragment.unwrap_or_else(|| {
            if let Some(merged) = uri::merge(&uri, None::<&Uri>, true) {
                uri = merged;
            }
            String::new()
        });

        if let Some(schema) = self.check_existing_uri(&uri) {
            return Ok(Some(schema));
        }

        if fragment.is_empty() {
            return self.resolve(&uri);
        }

        let Some(root) = uri::merge("#", &uri, false) else {
            return Ok(None);
        };

        // Check if already resolved
        let schema = match self.check_existing_uri(&root) {
            Some(schema) => schema,
            // Try to resolve
            None => match self.resolve(&root)? {
                Some(schema) => schema,
                // Schema not found
                None => return Ok(None),
            },
        };

        // Resolve json pointer
        if schema.info().is_object()
            && let Some(pointer) =
                JsonPointer::parse(&fragment, true).filter(JsonPointer::is_absolute)
        {
            let draft = schema.info().draft().map(str::to_owned);
            let id = uri.to_string();
            let loaded = match pointer.data(schema.info().data(), None) {
                Some(Value::Bool(b)) => {
                    Some(self.load_boolean_schema(b, Some(&id), draft.as_deref())?)
                }
                Some(object @ Value::Object(_)) => {
                    Some(self.load_object_schema(&object, Some(&id), draft.as_deref())?)
                }
                _ => None,
            };
            if let Some(loaded) = loaded {
                lock(&self.uri_cache).insert(id, Arc::clone(&loaded));
                return Ok(Some(loaded));
            }
        }

        // Check fragment
        Ok(self.check_existing_uri(&uri))
    }

    /// `clearCache()`.
    pub fn clear_cache(&self) {
        lock(&self.data_cache).clear();
        lock(&self.uri_cache).clear();
    }

    /// `resolve($uri)`.
    fn resolve(&self, uri: &Uri) -> Result<Option<SchemaRef>, Error> {
        let Some(resolver) = self.resolver() else {
            return Ok(None);
        };

        let mut data = match resolver.resolve(uri) {
            None => return Ok(None),
            Some(Resolved::Schema(schema)) => return Ok(Some(schema)),
            Some(Resolved::Data(data)) => data,
        };

        if self.decode_json_string
            && let Value::String(json) = &data
        {
            data = php::json_decode(json.as_bytes()).unwrap_or_default();
        }

        let draft = self.parser().default_draft_version();
        match data {
            Value::Bool(b) => {
                self.handle_boolean(
                    b,
                    Some(uri.clone()),
                    None,
                    None,
                    &[],
                    &draft,
                    &uri.to_string(),
                );
                Ok(self.check_existing_uri(uri))
            }
            Value::Object(_) => {
                self.handle_object(
                    &data,
                    Some(uri.clone()),
                    None,
                    None,
                    &[],
                    &draft,
                    &uri.to_string(),
                )?;
                Ok(self.check_existing_object(&data))
            }
            _ => Ok(None),
        }
    }

    /// `checkExistingObject($data)`.
    fn check_existing_object(&self, data: &Value) -> Option<SchemaRef> {
        let key = object_key(data)?;
        let schema = lock(&self.data_cache)
            .get(&key)
            .map(|(_, schema)| Arc::clone(schema))?;
        let Some(lazy) = schema.as_lazy() else {
            return Some(schema);
        };
        // Parse without the lock held: parsing may load other schemas.
        let schema = lazy.schema();
        lock(&self.data_cache).insert(key, (data.clone(), Arc::clone(&schema)));
        Some(schema)
    }

    /// `checkExistingUri($uri)`.
    fn check_existing_uri(&self, uri: &Uri) -> Option<SchemaRef> {
        if uri.fragment().is_none() || !uri.is_absolute() {
            return None;
        }
        let key = uri.to_string();
        let schema = lock(&self.uri_cache).get(&key).map(Arc::clone)?;
        let Some(lazy) = schema.as_lazy() else {
            return Some(schema);
        };
        let schema = lazy.schema();
        lock(&self.uri_cache).insert(key, Arc::clone(&schema));
        Some(schema)
    }

    /// `handleBoolean(...)`.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's handleBoolean() parameters"
    )]
    fn handle_boolean(
        &self,
        data: bool,
        id: Option<Uri>,
        base: Option<Uri>,
        root: Option<Uri>,
        path: &[Key],
        draft: &str,
        pointer: &str,
    ) {
        if lock(&self.uri_cache).contains_key(pointer) {
            return;
        }
        let schema = self.parser().parse_schema(SchemaInfo::new(
            Value::Bool(data),
            id,
            base,
            root,
            path.to_vec(),
            Some(draft.to_owned()),
        ));
        lock(&self.uri_cache).insert(pointer.to_owned(), schema);
    }

    /// `handleArray(...)`.
    fn handle_array(
        &self,
        data: &Value,
        base: Option<&Uri>,
        root: Option<&Uri>,
        path: &[Key],
        draft: &str,
        pointer: &str,
    ) -> Result<(), Error> {
        let Value::Array(array) = data else {
            return Ok(());
        };
        for (key, value) in array.iter() {
            let Key::Int(index) = key else {
                continue;
            };
            let mut sub_path = path.to_vec();
            sub_path.push(key.clone());
            let sub_pointer = format!("{pointer}/{index}");
            self.handle_value(value, base, root, &sub_path, draft, &sub_pointer)?;
        }
        Ok(())
    }

    /// The `is_bool` / `is_array` / `is_object` branches of
    /// `handleArray()` and `handleObject()`.
    fn handle_value(
        &self,
        value: &Value,
        base: Option<&Uri>,
        root: Option<&Uri>,
        path: &[Key],
        draft: &str,
        pointer: &str,
    ) -> Result<(), Error> {
        match value {
            Value::Bool(b) => {
                self.handle_boolean(*b, None, base.cloned(), root.cloned(), path, draft, pointer);
                Ok(())
            }
            Value::Array(_) => self.handle_array(value, base, root, path, draft, pointer),
            Value::Object(_) => php::with_stack(|| {
                self.handle_object(
                    value,
                    None,
                    base.cloned(),
                    root.cloned(),
                    path,
                    draft,
                    pointer,
                )
            }),
            _ => Ok(()),
        }
    }

    /// `handleObject(...)`.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's handleObject() parameters"
    )]
    fn handle_object(
        &self,
        data: &Value,
        mut id: Option<Uri>,
        base: Option<Uri>,
        root: Option<Uri>,
        path: &[Key],
        draft: &str,
        pointer: &str,
    ) -> Result<(), Error> {
        let parser = self.parser();
        let schema_id = SchemaParser::parse_id(data);
        let schema_anchor = parser.parse_anchor(data, draft);
        let draft = SchemaParser::parse_schema_draft(data).unwrap_or_else(|| draft.to_owned());

        if let Some(schema_id) = &schema_id {
            id = uri::merge(schema_id.as_str(), base.as_ref(), true);
        } else if let Some(anchor) = &schema_anchor {
            id = uri::merge(format!("#{anchor}").as_str(), base.as_ref(), true);
        }

        let lazy: SchemaRef = Arc::new(LazySchema::new(
            SchemaInfo::new(
                data.clone(),
                id.clone(),
                base.clone(),
                root.clone(),
                path.to_vec(),
                Some(draft.clone()),
            ),
            Arc::clone(&parser),
        ));

        if let Some(id) = id.as_ref().filter(|id| id.is_absolute()) {
            let mut cache = lock(&self.uri_cache);
            let key = id.to_string();
            if cache.contains_key(&key) {
                return Err(
                    SchemaException::duplicate_schema_id(id.clone(), Some(data.clone())).into(),
                );
            }
            cache.insert(key, Arc::clone(&lazy));
        }

        // When $id and $anchor are both present add a reference to the same lazy object
        if let (Some(_), Some(anchor)) = (&schema_id, &schema_anchor)
            && let Some(anchor_id) = uri::merge(format!("#{anchor}").as_str(), id.as_ref(), true)
        {
            let mut cache = lock(&self.uri_cache);
            let key = anchor_id.to_string();
            if cache.contains_key(&key) {
                return Err(
                    SchemaException::duplicate_schema_id(anchor_id, Some(data.clone())).into(),
                );
            }
            cache.insert(key, Arc::clone(&lazy));
        }

        if let Some(key) = object_key(data) {
            lock(&self.data_cache).insert(key, (data.clone(), Arc::clone(&lazy)));
        }
        lock(&self.uri_cache).insert(pointer.to_owned(), lazy);

        let root = root.or_else(|| id.clone());
        let base = match (base, id) {
            (None, id) => id.or_else(|| root.clone()),
            (Some(_), Some(id)) => Some(id),
            (Some(base), None) => Some(base),
        };

        for (key, value) in php::object_vars(data).iter() {
            // A property name is a string for `foreach`, also "1".
            let mut sub_path = path.to_vec();
            sub_path.push(key.clone());
            let sub_pointer = format!("{pointer}/{}", json_pointer::encode_path(&key.bytes()));
            self.handle_value(
                value,
                base.as_ref(),
                root.as_ref(),
                &sub_path,
                &draft,
                &sub_pointer,
            )?;
        }
        Ok(())
    }

    /// `createSchemaId($data)`: `schema:///true.json`, `schema:///false.json`
    /// or a number that is new for each object (upstream uses
    /// `spl_object_id()`).
    fn create_schema_id(data: &Value) -> String {
        let name = match data {
            Value::Bool(true) => "true".to_owned(),
            Value::Bool(false) => "false".to_owned(),
            _ => format!(
                "{:016x}{:016x}",
                NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
                0
            ),
        };
        format!("schema:///{name}.json")
    }
}

impl Default for SchemaLoader {
    fn default() -> Self {
        Self::new(None, None, true)
    }
}
