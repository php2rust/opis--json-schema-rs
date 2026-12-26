//! `ValidationContext`: the data being validated, its path, globals,
//! slots, error limits and the per-schema shared state (string length,
//! decoded content, checked and evaluated properties and items).
//!
//! Upstream builds a chain of contexts (`create()` / `newInstance()`
//! give a child whose `parent()` is the current one). Here one
//! [`ValidationContext`] holds that chain as a stack: [`ValidationContext::create`]
//! and [`ValidationContext::new_instance`] make a [`Frame`], and
//! [`ValidationContext::with_frame`] runs code with it on top (it is the
//! "current context" until the code returns). A child can still change
//! its parent, as upstream's `popSharedObject()` does.
//!
//! Upstream: opis/json-schema src/ValidationContext.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value;
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_string::UnicodeString;

use crate::exceptions::Error;
use crate::info::DataInfo;
use crate::schema::{SchemaRef, SchemaValidate, Validation, Variables};
use crate::schema_loader::SchemaLoader;
use crate::{helper, php};

/// A slot value given to a context: a schema, or what loads one.
#[derive(Debug, Clone)]
pub enum SlotValue {
    /// A boolean schema.
    Bool(bool),
    /// A schema object (`stdClass`), loaded with `loadObjectSchema()`.
    Object(Value),
    /// A loaded schema.
    Schema(SchemaRef),
    /// The name of a slot of the parent context.
    Name(String),
}

/// The slots of a context: name => schema.
pub type Slots = Vec<(Key, SchemaRef)>;

/// What upstream keeps in a schema's shared object.
#[derive(Debug, Clone, Default)]
pub struct SharedObject {
    string_length: Option<i64>,
    decoded_content: Option<Vec<u8>>,
    object_properties: Option<Vec<Key>>,
    checked_properties: Option<Vec<Key>>,
    evaluated_properties: Option<Vec<Key>>,
    evaluated_items: Option<Vec<i64>>,
}

#[derive(Debug)]
struct Shared {
    schema: SchemaRef,
    unevaluated: bool,
    object: Option<SharedObject>,
}

/// The properties and items a sub-schema evaluated (an entry of the
/// `ArrayObject` that `validateSchemaWithoutEvaluated()` fills).
#[derive(Debug, Clone, Default)]
pub struct EvaluatedDelta {
    /// `properties`.
    pub properties: Option<Vec<Key>>,
    /// `items`.
    pub items: Option<Vec<i64>>,
}

/// One context of upstream's chain.
#[derive(Debug)]
pub struct Frame {
    root_data: Value,
    current_data_path: Vec<Key>,
    globals: PhpArray,
    /// The data at each level of the path, with its cached JSON type
    /// (`None` until computed).
    #[expect(
        clippy::option_option,
        reason = "not computed yet, or a value with no JSON type"
    )]
    current_data: Vec<(Value, Option<Option<&'static str>>)>,
    sender: Option<SchemaRef>,
    shared: Vec<Shared>,
    slots: Option<Slots>,
    max_errors: i64,
    stop_at_first_error: bool,
}

impl Frame {
    fn new(
        data: Value,
        sender: Option<SchemaRef>,
        globals: PhpArray,
        max_errors: i64,
        stop_at_first_error: bool,
    ) -> Self {
        Self {
            root_data: data.clone(),
            current_data_path: Vec::new(),
            globals,
            current_data: vec![(data, None)],
            sender,
            shared: Vec::new(),
            slots: None,
            max_errors,
            stop_at_first_error,
        }
    }
}

/// `ValidationContext`.
#[derive(Debug)]
pub struct ValidationContext {
    loader: Arc<SchemaLoader>,
    frames: Vec<Frame>,
    /// How many schemas are being validated inside each other.
    depth: usize,
}

/// The most schemas that can be validated inside each other. Only a schema
/// that refers to itself for the same data gets there; PHP then uses all
/// the memory that it is allowed and stops the program.
const MAX_DEPTH: usize = 10_000;

/// `array_unique()` (first occurrence kept, compared as strings).
fn unique_keys(list: Vec<Key>) -> Vec<Key> {
    let mut out: Vec<Key> = Vec::with_capacity(list.len());
    for key in list {
        if !out.iter().any(|k| k.bytes() == key.bytes()) {
            out.push(key);
        }
    }
    out
}

fn unique_ints(list: Vec<i64>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(list.len());
    for item in list {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

/// `array_values(array_diff($a, $b))` of keys.
fn diff_keys(a: &[Key], b: &[Key]) -> Vec<Key> {
    a.iter()
        .filter(|k| !b.iter().any(|x| x.bytes() == k.bytes()))
        .cloned()
        .collect()
}

fn diff_ints(a: &[i64], b: &[i64]) -> Vec<i64> {
    a.iter().filter(|k| !b.contains(k)).copied().collect()
}

impl ValidationContext {
    /// `new ValidationContext($data, $loader, null, $sender, $globals,
    /// $slots, $max_errors, $stop_at_first_error)`.
    pub fn new(
        data: Value,
        loader: Arc<SchemaLoader>,
        sender: Option<SchemaRef>,
        globals: PhpArray,
        slots: Option<Vec<(Key, SlotValue)>>,
        max_errors: i64,
        stop_at_first_error: bool,
    ) -> Result<Self, Error> {
        let mut context = Self {
            loader,
            frames: Vec::new(),
            depth: 0,
        };
        let mut frame = Frame::new(data, sender, globals, max_errors, stop_at_first_error);
        if let Some(slots) = slots.filter(|s| !s.is_empty()) {
            frame.slots = context.resolve_slots(slots, None)?;
        }
        context.frames.push(frame);
        Ok(context)
    }

    /// Validates a schema inside the current one, on a new stack segment
    /// when the thread's stack is almost full.
    pub(crate) fn nested(&mut self, validate: impl FnOnce(&mut Self) -> Validation) -> Validation {
        if self.depth >= MAX_DEPTH {
            return Err(Error::Runtime(
                "Too many nested schemas: a schema refers to itself without end".to_owned(),
            ));
        }
        self.depth += 1;
        let result = php::with_stack(|| validate(self));
        self.depth -= 1;
        result
    }

    fn top(&self) -> &Frame {
        // There is always a frame: `new()` pushes one and `with_frame()`
        // pops only what it pushed.
        &self.frames[self.frames.len() - 1]
    }

    fn top_mut(&mut self) -> &mut Frame {
        let last = self.frames.len() - 1;
        &mut self.frames[last]
    }

    /// `newInstance($data, $sender, $globals, $slots, $max_errors,
    /// $stop_at_first_error)`: a child of the current context.
    pub fn new_instance(&self, data: Value, sender: Option<SchemaRef>) -> Frame {
        let top = self.top();
        let mut frame = Frame::new(
            data,
            sender,
            top.globals.clone(),
            top.max_errors,
            top.stop_at_first_error,
        );
        frame.slots.clone_from(&top.slots);
        frame
    }

    /// `create($sender, $mapper, $globals, $slots)`: a child of the current
    /// context for a reference: its data is the mapped or current data, its
    /// globals the resolved ones added to the current ones.
    pub fn create(
        &self,
        sender: SchemaRef,
        mapper: Option<&dyn Variables>,
        globals: Option<&dyn Variables>,
        slots: Option<Vec<(Key, SlotValue)>>,
    ) -> Result<Frame, Error> {
        let top = self.top();
        let globals = globals.map_or_else(
            || top.globals.clone(),
            |vars| {
                let resolved = vars.resolve(&top.root_data, &top.current_data_path);
                let mut resolved = to_array(resolved);
                resolved.union(&top.globals);
                resolved
            },
        );
        let data = mapper.map_or_else(
            || self.current_data(),
            |mapper| mapper.resolve(&top.root_data, &top.current_data_path),
        );
        let mut frame = Frame::new(
            data,
            Some(sender),
            globals,
            top.max_errors,
            top.stop_at_first_error,
        );
        match slots {
            Some(slots) if !slots.is_empty() => {
                frame.slots = self.resolve_slots(slots, None)?;
            }
            _ => frame.slots.clone_from(&top.slots),
        }
        Ok(frame)
    }

    /// Runs `f` with `frame` as the current context (upstream passes the
    /// new context to `$schema->validate()`).
    pub fn with_frame<R>(&mut self, frame: Frame, f: impl FnOnce(&mut Self) -> R) -> R {
        self.frames.push(frame);
        let result = f(self);
        self.frames.pop();
        result
    }

    /// `sender()`.
    pub fn sender(&self) -> Option<&SchemaRef> {
        self.top().sender.as_ref()
    }

    /// `sender()` of the context `depth` levels up (0 is this one); `None`
    /// past the root (`parent()` chains).
    #[expect(
        clippy::option_option,
        reason = "past the root, or a context with no sender"
    )]
    pub fn ancestor_sender(&self, depth: usize) -> Option<Option<&SchemaRef>> {
        let index = self.frames.len().checked_sub(depth + 1)?;
        Some(self.frames[index].sender.as_ref())
    }

    /// Whether this context has a `parent()`.
    pub const fn has_parent(&self) -> bool {
        self.frames.len() > 1
    }

    /// `loader()`.
    pub const fn loader(&self) -> &Arc<SchemaLoader> {
        &self.loader
    }

    /// `rootData()`.
    pub fn root_data(&self) -> &Value {
        &self.top().root_data
    }

    /// `currentData()`.
    pub fn current_data(&self) -> Value {
        self.top()
            .current_data
            .last()
            .map_or_default(|(v, _)| v.clone())
    }

    /// `setCurrentData($value)`.
    pub fn set_current_data(&mut self, value: Value) {
        if let Some(last) = self.top_mut().current_data.last_mut() {
            *last = (value, None);
        }
    }

    /// `currentDataType()`.
    pub fn current_data_type(&mut self) -> Option<&'static str> {
        let last = self.top_mut().current_data.last_mut()?;
        if let Some(type_) = last.1 {
            return type_;
        }
        let type_ = helper::get_json_type(&last.0, true);
        last.1 = Some(type_);
        type_
    }

    /// `fullDataPath()`.
    pub fn full_data_path(&self) -> Vec<Key> {
        self.frames
            .iter()
            .flat_map(|f| f.current_data_path.iter().cloned())
            .collect()
    }

    /// `currentDataPath()`.
    pub fn current_data_path(&self) -> &[Key] {
        &self.top().current_data_path
    }

    /// `pushDataPath($key)`.
    pub fn push_data_path(&mut self, key: Key) -> &mut Self {
        let data = self.current_data();
        let lookup = Key::from_bytes(&key.bytes());
        let data = match &data {
            Value::Array(array) => array.get(&lookup).cloned().unwrap_or_default(),
            Value::Object(_) => php::property(&data, &lookup),
            _ => Value::Null,
        };
        let top = self.top_mut();
        top.current_data_path.push(key);
        top.current_data.push((data, None));
        self
    }

    /// `popDataPath()`.
    pub fn pop_data_path(&mut self) -> &mut Self {
        let top = self.top_mut();
        if top.current_data.len() > 1 {
            top.current_data_path.pop();
            top.current_data.pop();
        }
        self
    }

    /// `globals()`.
    pub fn globals(&self) -> &PhpArray {
        &self.top().globals
    }

    /// `setGlobals($globals, $overwrite)`.
    pub fn set_globals(&mut self, globals: PhpArray, overwrite: bool) -> &mut Self {
        let top = self.top_mut();
        if overwrite {
            top.globals = globals;
        } else if !globals.is_empty() {
            let mut globals = globals;
            globals.union(&top.globals);
            top.globals = globals;
        }
        self
    }

    /// `slots()`.
    pub fn slots(&self) -> Option<&Slots> {
        self.top().slots.as_ref()
    }

    /// `setSlots($slots)`.
    pub fn set_slots(&mut self, slots: Option<Vec<(Key, SlotValue)>>) -> Result<&mut Self, Error> {
        let resolved = match slots {
            Some(slots) if !slots.is_empty() => {
                let own = self.top().slots.clone();
                self.resolve_slots(slots, own.as_ref())?
            }
            _ => None,
        };
        self.top_mut().slots = resolved;
        Ok(self)
    }

    /// The `setSlots()` loop: `own` are the slots of the context being set
    /// (`$this->slots`), the parent is the current top (for a new frame)
    /// or the one below it.
    fn resolve_slots(
        &self,
        slots: Vec<(Key, SlotValue)>,
        own: Option<&Slots>,
    ) -> Result<Option<Slots>, Error> {
        let mut list: Slots = Vec::new();
        for (name, value) in slots {
            let schema = match value {
                SlotValue::Bool(b) => Some(self.loader.load_boolean_schema(b, None, None)?),
                SlotValue::Schema(schema) => Some(schema),
                SlotValue::Object(object) => {
                    Some(self.loader.load_object_schema(&object, None, None)?)
                }
                SlotValue::Name(slot) => {
                    let key = Key::from_bytes(slot.as_bytes());
                    own.and_then(|own| find_slot(own, &key)).map_or_else(
                        || {
                            // `$this->parent->slot($value)`
                            let parent_index = if own.is_some() {
                                self.frames.len().checked_sub(2)
                            } else {
                                self.frames.len().checked_sub(1)
                            };
                            parent_index.and_then(|i| {
                                self.frames[i]
                                    .slots
                                    .as_ref()
                                    .and_then(|s| find_slot(s, &key))
                            })
                        },
                        Some,
                    )
                }
            };
            if let Some(schema) = schema {
                list.retain(|(k, _)| k != &name);
                list.push((name, schema));
            }
        }
        Ok(Some(list))
    }

    /// `slot($name)`.
    pub fn slot(&self, name: &str) -> Option<SchemaRef> {
        self.slot_at(0, name)
    }

    /// `slot($name)` of the context `depth` levels up (0 is this one).
    pub fn slot_at(&self, depth: usize, name: &str) -> Option<SchemaRef> {
        let index = self.frames.len().checked_sub(depth + 1)?;
        let key = Key::from_bytes(name.as_bytes());
        self.frames[index]
            .slots
            .as_ref()
            .and_then(|s| find_slot(s, &key))
    }

    /// The number of contexts in the chain (this one and its parents).
    pub const fn depth(&self) -> usize {
        self.frames.len()
    }

    /// `maxErrors()`.
    pub fn max_errors(&self) -> i64 {
        self.top().max_errors
    }

    /// `setMaxErrors($max)`.
    pub fn set_max_errors(&mut self, max: i64) -> &mut Self {
        self.top_mut().max_errors = max;
        self
    }

    /// `stopAtFirstError()`.
    pub fn stop_at_first_error(&self) -> bool {
        self.top().stop_at_first_error
    }

    /// `setStopAtFirstError($stop)`.
    pub fn set_stop_at_first_error(&mut self, stop: bool) -> &mut Self {
        self.top_mut().stop_at_first_error = stop;
        self
    }

    /// `pushSharedObject($schema)`.
    pub fn push_shared_object(&mut self, schema: SchemaRef) -> &mut Self {
        let mut unevaluated = !matches!(schema.info().draft(), Some("06" | "07"));
        if unevaluated
            && !self
                .loader
                .parser()
                .option_or("allowUnevaluated", Value::Bool(true))
                .is_truthy()
        {
            unevaluated = false;
        }
        self.top_mut().shared.push(Shared {
            schema,
            unevaluated,
            object: None,
        });
        self
    }

    /// `popSharedObject()`.
    pub fn pop_shared_object(&mut self) -> &mut Self {
        let Some(data) = self.top_mut().shared.pop() else {
            return self;
        };
        if data.unevaluated
            && let Some(object) = data.object
        {
            if !self.top().shared.is_empty() {
                self.merge_unevaluated(object);
            } else if self.frames.len() > 1 {
                let parent = self.frames.len() - 2;
                if !self.frames[parent].shared.is_empty() {
                    // `$this->parent->mergeUnevaluated()`: run it on the
                    // parent as the top context.
                    let frame = self.frames.pop();
                    self.merge_unevaluated(object);
                    if let Some(frame) = frame {
                        self.frames.push(frame);
                    }
                }
            }
        }
        self
    }

    fn shared_mut(&mut self) -> Option<&mut SharedObject> {
        self.top_mut()
            .shared
            .last_mut()
            .map(|s| s.object.get_or_insert_with(SharedObject::default))
    }

    fn shared(&self) -> Option<&SharedObject> {
        self.top().shared.last().and_then(|s| s.object.as_ref())
    }

    /// `schema()`.
    pub fn schema(&self) -> Option<&SchemaRef> {
        self.top().shared.last().map(|s| &s.schema)
    }

    /// `trackUnevaluated()`.
    pub fn track_unevaluated(&self) -> bool {
        self.top().shared.last().is_some_and(|s| s.unevaluated)
    }

    fn merge_unevaluated(&mut self, object: SharedObject) {
        match self.current_data_type() {
            Some("object") => {
                if let Some(props) = object.evaluated_properties {
                    self.add_evaluated_properties(Some(props));
                }
            }
            Some("array") => {
                if let Some(items) = object.evaluated_items {
                    self.add_evaluated_items(Some(items));
                }
            }
            _ => {}
        }
    }

    /// `getStringLength()`: opis/string throws on a string that is not
    /// UTF-8.
    pub fn get_string_length(&mut self) -> Result<Option<i64>, Error> {
        if self.current_data_type() != Some("string") {
            return Ok(None);
        }
        if let Some(length) = self.shared().and_then(|s| s.string_length) {
            return Ok(Some(length));
        }
        let data = self.current_data();
        let Value::String(text) = &data else {
            return Ok(None);
        };
        let length = UnicodeString::get_string_length(text.as_bytes()).map_err(|e| {
            Error::Thrown(value::Thrown::new(
                "Opis\\String\\Exception\\InvalidStringException",
                e.to_string(),
                0,
            ))
        })?;
        if let Some(shared) = self.shared_mut() {
            shared.string_length = Some(length);
        }
        Ok(Some(length))
    }

    /// `setDecodedContent($content)`.
    pub fn set_decoded_content(&mut self, content: Vec<u8>) -> bool {
        if self.current_data_type() != Some("string") {
            return false;
        }
        if let Some(shared) = self.shared_mut() {
            shared.decoded_content = Some(content);
        }
        true
    }

    /// `getDecodedContent()`.
    pub fn get_decoded_content(&mut self) -> Option<Vec<u8>> {
        if self.current_data_type() != Some("string") {
            return None;
        }
        if let Some(content) = self.shared().and_then(|s| s.decoded_content.clone()) {
            return Some(content);
        }
        match self.current_data() {
            Value::String(text) => Some(text.as_bytes().to_vec()),
            _ => None,
        }
    }

    /// `getObjectProperties()`.
    pub fn get_object_properties(&mut self) -> Option<Vec<Key>> {
        if self.current_data_type() != Some("object") {
            return None;
        }
        if let Some(props) = self.shared().and_then(|s| s.object_properties.clone()) {
            return Some(props);
        }
        let props: Vec<Key> = php::object_vars(&self.current_data())
            .keys()
            .cloned()
            .collect();
        if let Some(shared) = self.shared_mut() {
            shared.object_properties = Some(props.clone());
        }
        Some(props)
    }

    /// `addCheckedProperties($properties)`.
    pub fn add_checked_properties(&mut self, properties: Option<Vec<Key>>) -> bool {
        let Some(properties) = properties.filter(|p| !p.is_empty()) else {
            return false;
        };
        if let Some(shared) = self.shared_mut() {
            shared.checked_properties = Some(match shared.checked_properties.take() {
                None => properties,
                Some(mut checked) => {
                    checked.extend(properties);
                    unique_keys(checked)
                }
            });
        }
        true
    }

    /// `getCheckedProperties()`.
    pub fn get_checked_properties(&self) -> Option<Vec<Key>> {
        self.shared().and_then(|s| s.checked_properties.clone())
    }

    /// `getUncheckedProperties()`.
    pub fn get_unchecked_properties(&mut self) -> Option<Vec<Key>> {
        let properties = self.get_object_properties()?;
        if properties.is_empty() {
            return Some(properties);
        }
        match self.shared().and_then(|s| s.checked_properties.as_ref()) {
            Some(checked) if !checked.is_empty() => Some(diff_keys(&properties, checked)),
            _ => Some(properties),
        }
    }

    /// `markAllAsEvaluatedProperties()`.
    pub fn mark_all_as_evaluated_properties(&mut self) -> bool {
        let props = self.get_object_properties();
        self.add_evaluated_properties(props)
    }

    /// `addEvaluatedProperties($properties)`.
    pub fn add_evaluated_properties(&mut self, properties: Option<Vec<Key>>) -> bool {
        let Some(properties) = properties.filter(|p| !p.is_empty()) else {
            return false;
        };
        if self.current_data_type() != Some("object") || !self.track_unevaluated() {
            return false;
        }
        if let Some(shared) = self.shared_mut() {
            shared.evaluated_properties = Some(match shared.evaluated_properties.take() {
                None => properties,
                Some(mut evaluated) => {
                    evaluated.extend(properties);
                    unique_keys(evaluated)
                }
            });
        }
        true
    }

    /// `getEvaluatedProperties()`.
    pub fn get_evaluated_properties(&self) -> Option<Vec<Key>> {
        self.shared().and_then(|s| s.evaluated_properties.clone())
    }

    /// `getUnevaluatedProperties()`.
    pub fn get_unevaluated_properties(&mut self) -> Option<Vec<Key>> {
        let properties = self.get_object_properties()?;
        if properties.is_empty() {
            return Some(properties);
        }
        match self.shared().and_then(|s| s.evaluated_properties.as_ref()) {
            Some(evaluated) if !evaluated.is_empty() => Some(diff_keys(&properties, evaluated)),
            _ => Some(properties),
        }
    }

    /// `markAllAsEvaluatedItems()`: `range(0, count($data))`.
    pub fn mark_all_as_evaluated_items(&mut self) -> bool {
        let count = i64::try_from(php::count(&self.current_data())).unwrap_or(i64::MAX);
        self.add_evaluated_items(Some((0..=count).collect()))
    }

    /// `markCountAsEvaluatedItems($count)`: `range(0, $count)`.
    pub fn mark_count_as_evaluated_items(&mut self, count: i64) -> bool {
        if count == 0 {
            return false;
        }
        let items = if count > 0 {
            (0..=count).collect()
        } else {
            (count..=0).rev().collect()
        };
        self.add_evaluated_items(Some(items))
    }

    /// `addEvaluatedItems($items)`.
    pub fn add_evaluated_items(&mut self, items: Option<Vec<i64>>) -> bool {
        let Some(items) = items.filter(|i| !i.is_empty()) else {
            return false;
        };
        if self.current_data_type() != Some("array") || !self.track_unevaluated() {
            return false;
        }
        if let Some(shared) = self.shared_mut() {
            shared.evaluated_items = Some(match shared.evaluated_items.take() {
                None => items,
                Some(mut evaluated) => {
                    evaluated.extend(items);
                    unique_ints(evaluated)
                }
            });
        }
        true
    }

    /// `getEvaluatedItems()`.
    pub fn get_evaluated_items(&self) -> Option<Vec<i64>> {
        self.shared().and_then(|s| s.evaluated_items.clone())
    }

    /// `getUnevaluatedItems()`.
    pub fn get_unevaluated_items(&mut self) -> Option<Vec<i64>> {
        if self.current_data_type() != Some("array") {
            return None;
        }
        let items: Vec<i64> = match self.current_data() {
            Value::Array(array) => array.keys().filter_map(Key::as_int).collect(),
            _ => Vec::new(),
        };
        if items.is_empty() {
            return Some(items);
        }
        match self.shared().and_then(|s| s.evaluated_items.as_ref()) {
            Some(evaluated) if !evaluated.is_empty() => Some(diff_ints(&items, evaluated)),
            _ => Some(items),
        }
    }

    /// `validateSchemaWithoutEvaluated($schema, $maxErrors,
    /// $reset_on_error_only, $array)`.
    pub fn validate_schema_without_evaluated(
        &mut self,
        schema: &SchemaRef,
        max_errors: Option<i64>,
        reset_on_error_only: bool,
        array: Option<&mut Vec<EvaluatedDelta>>,
    ) -> Validation {
        let current_max_errors = self.max_errors();
        self.top_mut().max_errors = max_errors.unwrap_or(current_max_errors);
        let result = if self.track_unevaluated() {
            let (props, items) = {
                let shared = self.shared_mut();
                (
                    shared.as_ref().and_then(|s| s.evaluated_properties.clone()),
                    shared.and_then(|s| s.evaluated_items.clone()),
                )
            };
            let result = schema.validate(self);
            if let Some(array) = array {
                let mut value = EvaluatedDelta::default();
                let mut any = false;
                if let Some(evaluated) = self
                    .shared()
                    .and_then(|s| s.evaluated_properties.clone())
                    .filter(|e| !e.is_empty())
                {
                    match &props {
                        Some(props) if !props.is_empty() => {
                            let diff = diff_keys(&evaluated, props);
                            if !diff.is_empty() {
                                value.properties = Some(diff);
                                any = true;
                            }
                        }
                        _ => {
                            value.properties = Some(evaluated);
                            any = true;
                        }
                    }
                }
                if let Some(evaluated) = self
                    .shared()
                    .and_then(|s| s.evaluated_items.clone())
                    .filter(|e| !e.is_empty())
                {
                    match &items {
                        Some(items) if !items.is_empty() => {
                            let diff = diff_ints(&evaluated, items);
                            if !diff.is_empty() {
                                value.items = Some(diff);
                                any = true;
                            }
                        }
                        _ => {
                            value.items = Some(evaluated);
                            any = true;
                        }
                    }
                }
                if any {
                    array.push(value);
                }
            }
            let failed = !matches!(result, Ok(None));
            if (!reset_on_error_only || failed)
                && let Some(shared) = self.shared_mut()
            {
                shared.evaluated_properties = props;
                shared.evaluated_items = items;
            }
            result
        } else {
            schema.validate(self)
        };
        self.top_mut().max_errors = current_max_errors;
        result
    }

    /// `DataInfo::fromContext($context)`.
    pub fn data_info(&mut self) -> DataInfo {
        // compute the type of the current data of every frame first
        let mut parent: Option<Box<DataInfo>> = None;
        for index in 0..self.frames.len() {
            let frame = &mut self.frames[index];
            let Some(last) = frame.current_data.last_mut() else {
                continue;
            };
            let type_ = if let Some(t) = last.1 {
                t
            } else {
                let t = helper::get_json_type(&last.0, true);
                last.1 = Some(t);
                t
            };
            let info = DataInfo::new(
                last.0.clone(),
                type_.map(str::to_owned),
                frame.root_data.clone(),
                frame.current_data_path.clone(),
                parent.take(),
            );
            parent = Some(Box::new(info));
        }
        parent.map_or_else(
            || DataInfo::new(Value::Null, None, Value::Null, Vec::new(), None),
            |info| *info,
        )
    }
}

fn find_slot(slots: &Slots, name: &Key) -> Option<SchemaRef> {
    slots
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, schema)| Arc::clone(schema))
}

/// `(array) $value`.
pub fn to_array(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        Value::Object(_) => php::object_vars(&value),
        Value::Null => PhpArray::new(),
        scalar => PhpArray::list([scalar]),
    }
}
