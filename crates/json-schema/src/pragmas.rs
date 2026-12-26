//! The `$pragma` handlers: `cast` (convert the data to a type),
//! `globals`, `maxErrors` and `slots`.
//!
//! Upstream: opis/json-schema src/Pragmas/CastPragma.php
//! Upstream: opis/json-schema src/Pragmas/GlobalsPragma.php
//! Upstream: opis/json-schema src/Pragmas/MaxErrorsPragma.php
//! Upstream: opis/json-schema src/Pragmas/SlotsPragma.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::ops::{to_float, to_int, to_string};
use php2rs_compatibility_tools::value::value::Value;

use crate::exceptions::Error;
use crate::schema::{Pragma, PragmaState, Variables};
use crate::validation_context::{SlotValue, Slots, ValidationContext, to_array};
use crate::{helper, php};

/// `CastPragma`.
#[derive(Debug)]
pub struct CastPragma {
    cast: String,
}

impl CastPragma {
    /// `new CastPragma($cast)`.
    pub fn new(cast: impl Into<String>) -> Self {
        Self { cast: cast.into() }
    }

    /// The cast function of `getCastFunction($type)`.
    fn cast(&self, value: &Value) -> Value {
        match self.cast.as_str() {
            "integer" => Self::to_integer(value),
            "number" => Self::to_number(value),
            "string" => Self::to_string(value),
            "array" => Self::to_array(value),
            "object" => Self::to_object(value),
            "boolean" => Value::Bool(Self::to_boolean(value)),
            _ => Value::Null,
        }
    }

    const fn is_scalar(value: &Value) -> bool {
        matches!(
            value,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        )
    }

    /// `toInteger($value)`.
    pub fn to_integer(value: &Value) -> Value {
        match value {
            Value::Null => Value::Int(0),
            v if Self::is_scalar(v) => Value::Int(to_int(v)),
            _ => Value::Null,
        }
    }

    /// `toNumber($value)`.
    pub fn to_number(value: &Value) -> Value {
        match value {
            Value::Null => Value::Float(0.0),
            v if Self::is_scalar(v) => Value::Float(to_float(v)),
            _ => Value::Null,
        }
    }

    /// `toString($value)`.
    pub fn to_string(value: &Value) -> Value {
        match value {
            Value::Null => Value::string(""),
            v if Self::is_scalar(v) => to_string(v).map_or(Value::Null, Value::String),
            _ => Value::Null,
        }
    }

    /// `toArray($value)`.
    pub fn to_array(value: &Value) -> Value {
        match value {
            Value::Null => Value::Array(PhpArray::new()),
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                Value::Array(PhpArray::list([value.clone()]))
            }
            Value::Array(array) => Value::Array(PhpArray::list(array.values().cloned())),
            Value::Object(_) => {
                Value::Array(PhpArray::list(php::object_vars(value).values().cloned()))
            }
            Value::Resource(_) => Value::Null,
        }
    }

    /// `toObject($value)`.
    pub fn to_object(value: &Value) -> Value {
        match value {
            Value::Object(_) => value.clone(),
            Value::Array(array) => php::to_object(array.clone()),
            _ => Value::Null,
        }
    }

    /// `toBoolean($value)`.
    pub fn to_boolean(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::String(s) => !s.as_bytes().is_empty(),
            Value::Object(_) => !php::object_vars(value).is_empty(),
            other => other.is_truthy(),
        }
    }
}

impl Pragma for CastPragma {
    fn enter(&self, context: &mut ValidationContext) -> Result<PragmaState, Error> {
        if let Some(current) = context.current_data_type()
            && helper::json_type_matches(current, &self.cast)
        {
            // `return $this`: nothing to restore
            return Ok(Box::new(None::<Value>));
        }
        let current = context.current_data();
        context.set_current_data(self.cast(&current));
        Ok(Box::new(Some(current)))
    }

    fn leave(&self, context: &mut ValidationContext, data: PragmaState) -> Result<(), Error> {
        if let Ok(data) = data.downcast::<Option<Value>>()
            && let Some(data) = *data
        {
            context.set_current_data(data);
        }
        Ok(())
    }
}

/// `GlobalsPragma`.
#[derive(Debug)]
pub struct GlobalsPragma {
    globals: Arc<dyn Variables>,
}

impl GlobalsPragma {
    /// `new GlobalsPragma($globals)`.
    pub fn new(globals: Arc<dyn Variables>) -> Self {
        Self { globals }
    }
}

impl Pragma for GlobalsPragma {
    fn enter(&self, context: &mut ValidationContext) -> Result<PragmaState, Error> {
        let resolved = to_array(
            self.globals
                .resolve(context.root_data(), context.current_data_path()),
        );
        if resolved.is_empty() {
            return Ok(Box::new(None::<PhpArray>));
        }
        let data = context.globals().clone();
        context.set_globals(resolved, false);
        Ok(Box::new(Some(data)))
    }

    fn leave(&self, context: &mut ValidationContext, data: PragmaState) -> Result<(), Error> {
        if let Ok(data) = data.downcast::<Option<PhpArray>>()
            && let Some(data) = *data
        {
            context.set_globals(data, true);
        }
        Ok(())
    }
}

/// `MaxErrorsPragma`.
#[derive(Debug)]
pub struct MaxErrorsPragma {
    max_errors: i64,
}

impl MaxErrorsPragma {
    /// `new MaxErrorsPragma($maxErrors)`.
    pub const fn new(max_errors: i64) -> Self {
        Self { max_errors }
    }
}

impl Pragma for MaxErrorsPragma {
    fn enter(&self, context: &mut ValidationContext) -> Result<PragmaState, Error> {
        let data = context.max_errors();
        context.set_max_errors(self.max_errors);
        Ok(Box::new(data))
    }

    fn leave(&self, context: &mut ValidationContext, data: PragmaState) -> Result<(), Error> {
        if let Ok(data) = data.downcast::<i64>() {
            context.set_max_errors(*data);
        }
        Ok(())
    }
}

/// `SlotsPragma`.
#[derive(Debug)]
pub struct SlotsPragma {
    slots: Vec<(Key, SlotValue)>,
}

impl SlotsPragma {
    /// `new SlotsPragma($slots)`.
    pub const fn new(slots: Vec<(Key, SlotValue)>) -> Self {
        Self { slots }
    }
}

impl Pragma for SlotsPragma {
    fn enter(&self, context: &mut ValidationContext) -> Result<PragmaState, Error> {
        let data: Option<Slots> = context.slots().cloned();
        // `$this->slots + $data`
        let mut slots = self.slots.clone();
        if let Some(existing) = &data {
            for (name, schema) in existing {
                if !slots.iter().any(|(k, _)| k == name) {
                    slots.push((name.clone(), SlotValue::Schema(Arc::clone(schema))));
                }
            }
        }
        context.set_slots(Some(slots))?;
        Ok(Box::new(data))
    }

    fn leave(&self, context: &mut ValidationContext, data: PragmaState) -> Result<(), Error> {
        let data = data.downcast::<Option<Slots>>().ok().and_then(|d| *d);
        let slots = data.map(|slots| {
            slots
                .into_iter()
                .map(|(k, s)| (k, SlotValue::Schema(s)))
                .collect()
        });
        context.set_slots(slots)?;
        Ok(())
    }
}
