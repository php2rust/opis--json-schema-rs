//! The array keywords: `minItems`, `maxItems`, `uniqueItems`,
//! `contains`, `items`, `additionalItems` and `unevaluatedItems`.
//!
//! Upstream: opis/json-schema src/Keywords/MinItemsKeyword.php
//! Upstream: opis/json-schema src/Keywords/MinItemsDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/MaxItemsKeyword.php
//! Upstream: opis/json-schema src/Keywords/MaxItemsDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/UniqueItemsKeyword.php
//! Upstream: opis/json-schema src/Keywords/UniqueItemsDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/ContainsKeyword.php
//! Upstream: opis/json-schema src/Keywords/ItemsKeyword.php
//! Upstream: opis/json-schema src/Keywords/AdditionalItemsKeyword.php
//! Upstream: opis/json-schema src/Keywords/UnevaluatedItemsKeyword.php

#![expect(
    clippy::literal_string_with_formatting_args,
    reason = "upstream's error messages are templates with {name} placeholders"
)]

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;

use super::{
    SubSchema, args, create_array_object, error, int_list, invalid_data, simple_error,
    validate_iterable_data,
};
use crate::errors::{ErrorContainer, ValidationError};
use crate::json_pointer::JsonPointer;
use crate::schema::{Keyword, SchemaRef, SchemaValidate, Validation};
use crate::validation_context::ValidationContext;
use crate::{helper, php};

/// The items of the current data (an array).
fn items(context: &ValidationContext) -> PhpArray {
    match context.current_data() {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// `count($context->currentData())`.
fn data_count(context: &ValidationContext) -> i64 {
    i64::try_from(php::count(&context.current_data())).unwrap_or(i64::MAX)
}

/// The integer keys among `keys`.
fn ints(keys: &[Key]) -> Vec<i64> {
    keys.iter().filter_map(Key::as_int).collect()
}

/// `$start..$max` as keys.
fn indexes(start: i64, max: i64) -> impl Iterator<Item = Key> {
    (start..max).map(Key::Int)
}

/// The `$data` number of a data keyword: a non-negative integer.
fn data_count_arg(context: &ValidationContext, pointer: &JsonPointer) -> Option<i64> {
    match pointer.data(context.root_data(), Some(context.current_data_path())) {
        Some(Value::Int(n)) if n >= 0 => Some(n),
        _ => None,
    }
}

/// `MinItemsKeyword`.
#[derive(Debug)]
pub struct MinItemsKeyword {
    count: i64,
}

impl MinItemsKeyword {
    /// `new MinItemsKeyword($count)`.
    pub const fn new(count: i64) -> Self {
        Self { count }
    }
}

fn min_items(
    minimum: i64,
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    let count = data_count(context);
    if count >= minimum {
        return None;
    }
    Some(error(
        schema,
        context,
        "minItems",
        "Array should have at least {min} items, {count} found",
        args([("min", Value::Int(minimum)), ("count", Value::Int(count))]),
        Vec::new(),
    ))
}

impl Keyword for MinItemsKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(min_items(self.count, context, schema))
    }
}

/// `MinItemsDataKeyword`.
#[derive(Debug)]
pub struct MinItemsDataKeyword {
    value: JsonPointer,
}

impl MinItemsDataKeyword {
    /// `new MinItemsDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for MinItemsDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match data_count_arg(context, &self.value) {
            Some(count) => Ok(min_items(count, context, schema)),
            None => Ok(Some(invalid_data(schema, context, "minItems", &self.value))),
        }
    }
}

/// `MaxItemsKeyword`.
#[derive(Debug)]
pub struct MaxItemsKeyword {
    count: i64,
}

impl MaxItemsKeyword {
    /// `new MaxItemsKeyword($count)`.
    pub const fn new(count: i64) -> Self {
        Self { count }
    }
}

fn max_items(
    maximum: i64,
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    let count = data_count(context);
    if count <= maximum {
        return None;
    }
    Some(error(
        schema,
        context,
        "maxItems",
        "Array should have at most {max} items, {count} found",
        args([("max", Value::Int(maximum)), ("count", Value::Int(count))]),
        Vec::new(),
    ))
}

impl Keyword for MaxItemsKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(max_items(self.count, context, schema))
    }
}

/// `MaxItemsDataKeyword`.
#[derive(Debug)]
pub struct MaxItemsDataKeyword {
    value: JsonPointer,
}

impl MaxItemsDataKeyword {
    /// `new MaxItemsDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for MaxItemsDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match data_count_arg(context, &self.value) {
            Some(count) => Ok(max_items(count, context, schema)),
            None => Ok(Some(invalid_data(schema, context, "maxItems", &self.value))),
        }
    }
}

/// `UniqueItemsKeyword`.
#[derive(Debug, Default)]
pub struct UniqueItemsKeyword;

#[expect(
    clippy::tuple_array_conversions,
    reason = "the two indexes of a duplicate, as a list"
)]
fn unique_items(context: &mut ValidationContext, schema: &SchemaRef) -> Option<ValidationError> {
    let data = items(context);
    if data.is_empty() {
        return None;
    }
    let values: Vec<&Value> = data.values().collect();
    for (i, a) in values.iter().enumerate() {
        for (j, b) in values.iter().enumerate().skip(i + 1) {
            if helper::equals(a, b) {
                let (i, j) = (
                    i64::try_from(i).unwrap_or(i64::MAX),
                    i64::try_from(j).unwrap_or(i64::MAX),
                );
                return Some(error(
                    schema,
                    context,
                    "uniqueItems",
                    "Array must have unique items",
                    args([("duplicate", (*a).clone()), ("indexes", int_list(&[i, j]))]),
                    Vec::new(),
                ));
            }
        }
    }
    None
}

impl Keyword for UniqueItemsKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(unique_items(context, schema))
    }
}

/// `UniqueItemsDataKeyword`.
#[derive(Debug)]
pub struct UniqueItemsDataKeyword {
    value: JsonPointer,
}

impl UniqueItemsDataKeyword {
    /// `new UniqueItemsDataKeyword($value)`.
    pub const fn new(value: JsonPointer) -> Self {
        Self { value }
    }
}

impl Keyword for UniqueItemsDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        match self
            .value
            .data(context.root_data(), Some(context.current_data_path()))
        {
            Some(Value::Bool(true)) => Ok(unique_items(context, schema)),
            Some(Value::Bool(false)) => Ok(None),
            _ => Ok(Some(invalid_data(
                schema,
                context,
                "uniqueItems",
                &self.value,
            ))),
        }
    }
}

/// `ContainsKeyword`.
#[derive(Debug)]
pub struct ContainsKeyword {
    value: SubSchema,
    min: Option<i64>,
    max: Option<i64>,
}

impl ContainsKeyword {
    /// `new ContainsKeyword($value, $min, $max)`.
    pub fn new(value: &Value, min: Option<i64>, max: Option<i64>) -> Self {
        Self {
            value: SubSchema::new(value),
            min,
            max,
        }
    }
}

impl Keyword for ContainsKeyword {
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let data = items(context);
        let count = data_count(context);
        context.mark_all_as_evaluated_items();
        if self.min == Some(0) && self.max.is_none_or(|max| count <= max) {
            return Ok(None);
        }
        // `$this->min > $count` (null > int is false)
        if let Some(min) = self.min
            && min > count
        {
            return Ok(Some(error(
                schema,
                context,
                "minContains",
                "Array must have at least {min} items",
                args([("min", Value::Int(min)), ("count", Value::Int(count))]),
                Vec::new(),
            )));
        }
        if self.value.is_true() {
            if count > 0 {
                if let Some(max) = self.max
                    && count > max
                {
                    return Ok(Some(error(
                        schema,
                        context,
                        "maxContains",
                        "Array must have at most {max} items",
                        args([("max", Value::Int(max)), ("count", Value::Int(count))]),
                        Vec::new(),
                    )));
                }
                return Ok(None);
            }
            return Ok(Some(simple_error(
                schema,
                context,
                "contains",
                "Array must not be empty",
            )));
        }
        let Some(sub) = self.value.load(context)? else {
            return Ok(Some(simple_error(
                schema,
                context,
                "contains",
                "Any array is invalid",
            )));
        };
        let mut errors = Vec::new();
        let mut valid = 0;
        let keys: Vec<Key> = data.keys().cloned().collect();
        if self.max.is_none() && self.min.is_none() {
            for key in keys {
                context.push_data_path(key);
                let result = sub.validate(context);
                context.pop_data_path();
                match result? {
                    Some(error) => errors.push(error),
                    None => return Ok(None),
                }
            }
            return Ok(Some(error(
                schema,
                context,
                "contains",
                "At least one array item must match schema",
                PhpArray::new(),
                errors,
            )));
        }
        for key in keys {
            context.push_data_path(key);
            let result = sub.validate(context);
            context.pop_data_path();
            match result? {
                Some(error) => errors.push(error),
                None => valid += 1,
            }
        }
        if let Some(min) = self.min
            && valid < min
        {
            return Ok(Some(error(
                schema,
                context,
                "minContains",
                "At least {min} array items must match schema",
                args([("min", Value::Int(min)), ("count", Value::Int(valid))]),
                Vec::new(),
            )));
        }
        if let Some(max) = self.max
            && valid > max
        {
            return Ok(Some(error(
                schema,
                context,
                "maxContains",
                "At most {max} array items must match schema",
                args([("max", Value::Int(max)), ("count", Value::Int(valid))]),
                Vec::new(),
            )));
        }
        if valid > 0 || self.min == Some(0) {
            return Ok(None);
        }
        Ok(Some(error(
            schema,
            context,
            "contains",
            "At least one array item must match schema",
            PhpArray::new(),
            errors,
        )))
    }
}

/// The value of `items`: one schema, or one schema per index.
#[derive(Debug)]
enum ItemsValue {
    One(SubSchema),
    List(Vec<SubSchema>),
}

/// `ItemsKeyword` (`items`, and `prefixItems` in draft 2020-12).
#[derive(Debug)]
pub struct ItemsKeyword {
    value: ItemsValue,
    always_valid: bool,
    keyword: String,
    start_index: i64,
}

impl ItemsKeyword {
    /// `new ItemsKeyword($value, $alwaysValid, $keyword, $startIndex)`.
    pub fn new(value: &Value, always_valid: bool, keyword: &str, start_index: i64) -> Self {
        let value = match value {
            Value::Array(list) => ItemsValue::List(list.values().map(SubSchema::new).collect()),
            other => ItemsValue::One(SubSchema::new(other)),
        };
        Self {
            value,
            always_valid,
            keyword: keyword.to_owned(),
            start_index,
        }
    }
}

impl Keyword for ItemsKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let list_count = match &self.value {
            ItemsValue::List(list) => Some(i64::try_from(list.len()).unwrap_or(i64::MAX)),
            ItemsValue::One(_) => None,
        };
        let is_true = matches!(&self.value, ItemsValue::One(s) if s.is_true());
        if self.always_valid || is_true {
            match list_count {
                None => context.mark_all_as_evaluated_items(),
                Some(n) => context.mark_count_as_evaluated_items(n),
            };
            return Ok(None);
        }
        let count = data_count(context);
        if self.start_index >= count {
            // Already validated by other keyword
            return Ok(None);
        }
        match &self.value {
            ItemsValue::One(SubSchema::Bool(false)) => {
                if count == 0 {
                    return Ok(None);
                }
                Ok(Some(simple_error(
                    schema,
                    context,
                    &self.keyword,
                    "Array must be empty",
                )))
            }
            ItemsValue::List(list) => {
                let mut errors = ErrorContainer::new(context.max_errors());
                let max = count.min(list_count.unwrap_or(0));
                let mut evaluated = Vec::new();
                for i in self.start_index..max {
                    let Some(item) = usize::try_from(i).ok().and_then(|i| list.get(i)) else {
                        continue;
                    };
                    if item.is_true() {
                        evaluated.push(i);
                        continue;
                    }
                    let Some(sub) = item.load(context)? else {
                        context.add_evaluated_items(Some(evaluated));
                        return Ok(Some(error(
                            schema,
                            context,
                            &self.keyword,
                            "Array item at index {index} is not allowed",
                            args([("index", Value::Int(i))]),
                            Vec::new(),
                        )));
                    };
                    context.push_data_path(Key::Int(i));
                    let result = sub.validate(context);
                    context.pop_data_path();
                    match result? {
                        Some(error) => {
                            errors.add(error);
                            if errors.is_full() {
                                break;
                            }
                        }
                        None => evaluated.push(i),
                    }
                }
                context.add_evaluated_items(Some(evaluated));
                if errors.is_empty() {
                    return Ok(None);
                }
                Ok(Some(error(
                    schema,
                    context,
                    &self.keyword,
                    "Array items must match corresponding schemas",
                    PhpArray::new(),
                    errors.into_all(),
                )))
            }
            ItemsValue::One(value) => {
                let Some(sub) = value.load(context)? else {
                    return Ok(None);
                };
                let mut object = create_array_object(context).map(|_| Vec::new());
                let result = validate_iterable_data(
                    schema,
                    &sub,
                    context,
                    indexes(self.start_index, count),
                    &self.keyword,
                    "All array items must match schema",
                    PhpArray::new(),
                    object.as_mut(),
                )?;
                if let Some(object) = object.filter(|o| !o.is_empty()) {
                    context.add_evaluated_items(Some(ints(&object)));
                }
                Ok(result)
            }
        }
    }
}

/// `AdditionalItemsKeyword`.
#[derive(Debug)]
pub struct AdditionalItemsKeyword {
    value: SubSchema,
    index: i64,
}

impl AdditionalItemsKeyword {
    /// `new AdditionalItemsKeyword($value, $startIndex)`.
    pub fn new(value: &Value, start_index: i64) -> Self {
        Self {
            value: SubSchema::new(value),
            index: start_index,
        }
    }
}

impl Keyword for AdditionalItemsKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        if self.value.is_true() {
            context.mark_all_as_evaluated_items();
            return Ok(None);
        }
        let count = data_count(context);
        if self.index >= count {
            return Ok(None);
        }
        let Some(sub) = self.value.load(context)? else {
            return Ok(Some(error(
                schema,
                context,
                "additionalItems",
                "Array should not have additional items",
                args([("index", Value::Int(self.index))]),
                Vec::new(),
            )));
        };
        let mut object = create_array_object(context).map(|_| Vec::new());
        let result = validate_iterable_data(
            schema,
            &sub,
            context,
            indexes(self.index, count),
            "additionalItems",
            "All additional array items must match schema",
            PhpArray::new(),
            object.as_mut(),
        )?;
        if let Some(object) = object.filter(|o| !o.is_empty()) {
            context.add_evaluated_items(Some(ints(&object)));
        }
        Ok(result)
    }
}

/// `UnevaluatedItemsKeyword`.
#[derive(Debug)]
pub struct UnevaluatedItemsKeyword {
    value: SubSchema,
}

impl UnevaluatedItemsKeyword {
    /// `new UnevaluatedItemsKeyword($value)`.
    pub fn new(value: &Value) -> Self {
        Self {
            value: SubSchema::new(value),
        }
    }
}

impl Keyword for UnevaluatedItemsKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let Some(unevaluated) = context.get_unevaluated_items().filter(|u| !u.is_empty()) else {
            return Ok(None);
        };
        if self.value.is_true() {
            context.add_evaluated_items(Some(unevaluated));
            return Ok(None);
        }
        let Some(sub) = self.value.load(context)? else {
            return Ok(Some(error(
                schema,
                context,
                "unevaluatedItems",
                "Unevaluated array items are not allowed: {indexes}",
                args([("indexes", int_list(&unevaluated))]),
                Vec::new(),
            )));
        };
        let mut object = create_array_object(context).map(|_| Vec::new());
        let result = validate_iterable_data(
            schema,
            &sub,
            context,
            unevaluated.iter().map(|i| Key::Int(*i)),
            "unevaluatedItems",
            "All unevaluated array items must match schema: {indexes}",
            args([("indexes", int_list(&unevaluated))]),
            object.as_mut(),
        )?;
        if let Some(object) = object.filter(|o| !o.is_empty()) {
            context.add_evaluated_items(Some(ints(&object)));
        }
        Ok(result)
    }
}
