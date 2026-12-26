//! The conditional keywords: `not`, `anyOf`, `allOf`, `oneOf` and
//! `if`/`then`/`else`.
//!
//! Upstream: opis/json-schema src/Keywords/NotKeyword.php
//! Upstream: opis/json-schema src/Keywords/AnyOfKeyword.php
//! Upstream: opis/json-schema src/Keywords/AllOfKeyword.php
//! Upstream: opis/json-schema src/Keywords/OneOfKeyword.php
//! Upstream: opis/json-schema src/Keywords/IfThenElseKeyword.php

#![expect(
    clippy::literal_string_with_formatting_args,
    reason = "upstream's error messages are templates with {name} placeholders"
)]

use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::value::Value;

use super::{
    SubSchema, add_evaluated_from_array_object, args, create_array_object, error, int_list,
    simple_error,
};
use crate::schema::{Keyword, SchemaRef, SchemaValidate, Validation};
use crate::validation_context::ValidationContext;

/// The sub schemas of an `*Of` keyword.
fn sub_schemas(value: &[Value]) -> Vec<SubSchema> {
    value.iter().map(SubSchema::new).collect()
}

/// An index as a PHP int.
fn index_value(index: usize) -> Value {
    Value::Int(i64::try_from(index).unwrap_or(i64::MAX))
}

/// `NotKeyword`.
#[derive(Debug)]
pub struct NotKeyword {
    value: SubSchema,
}

impl NotKeyword {
    /// `new NotKeyword($value)`.
    pub fn new(value: &Value) -> Self {
        Self {
            value: SubSchema::new(value),
        }
    }
}

impl Keyword for NotKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        if self.value.is_false() {
            return Ok(None);
        }
        let Some(sub) = self.value.load(context)? else {
            return Ok(Some(simple_error(
                schema,
                context,
                "not",
                "The data is never valid",
            )));
        };
        if context
            .validate_schema_without_evaluated(&sub, Some(1), false, None)?
            .is_some()
        {
            return Ok(None);
        }
        Ok(Some(simple_error(
            schema,
            context,
            "not",
            "The data must not match schema",
        )))
    }
}

/// `AnyOfKeyword`.
#[derive(Debug)]
pub struct AnyOfKeyword {
    value: Vec<SubSchema>,
    always_valid: bool,
}

impl AnyOfKeyword {
    /// `new AnyOfKeyword($value, $alwaysValid)`.
    pub fn new(value: &[Value], always_valid: bool) -> Self {
        Self {
            value: sub_schemas(value),
            always_valid,
        }
    }
}

impl Keyword for AnyOfKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let mut object = create_array_object(context);
        if self.always_valid && object.is_none() {
            return Ok(None);
        }
        let mut errors = Vec::new();
        let mut ok = false;
        for value in &self.value {
            if value.is_true() {
                ok = true;
                if object.is_some() {
                    continue;
                }
                return Ok(None);
            }
            let Some(sub) = value.load(context)? else {
                continue;
            };
            if let Some(e) =
                context.validate_schema_without_evaluated(&sub, None, false, object.as_mut())?
            {
                errors.push(e);
                continue;
            }
            if object.is_none() {
                return Ok(None);
            }
            ok = true;
        }
        add_evaluated_from_array_object(object, context);
        if ok {
            return Ok(None);
        }
        Ok(Some(error(
            schema,
            context,
            "anyOf",
            "The data should match at least one schema",
            PhpArray::new(),
            errors,
        )))
    }
}

/// `AllOfKeyword`.
#[derive(Debug)]
pub struct AllOfKeyword {
    value: Vec<SubSchema>,
}

impl AllOfKeyword {
    /// `new AllOfKeyword($value)`.
    pub fn new(value: &[Value]) -> Self {
        Self {
            value: sub_schemas(value),
        }
    }
}

impl Keyword for AllOfKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let mut object = create_array_object(context);
        for (index, value) in self.value.iter().enumerate() {
            if value.is_true() {
                continue;
            }
            let Some(sub) = value.load(context)? else {
                add_evaluated_from_array_object(object, context);
                return Ok(Some(error(
                    schema,
                    context,
                    "allOf",
                    "The data should match all schemas",
                    args([("index", index_value(index))]),
                    Vec::new(),
                )));
            };
            if let Some(e) =
                context.validate_schema_without_evaluated(&sub, None, false, object.as_mut())?
            {
                add_evaluated_from_array_object(object, context);
                return Ok(Some(error(
                    schema,
                    context,
                    "allOf",
                    "The data should match all schemas",
                    args([("index", index_value(index))]),
                    vec![e],
                )));
            }
        }
        add_evaluated_from_array_object(object, context);
        Ok(None)
    }
}

/// `OneOfKeyword`.
#[derive(Debug)]
pub struct OneOfKeyword {
    value: Vec<SubSchema>,
}

impl OneOfKeyword {
    /// `new OneOfKeyword($value)`.
    pub fn new(value: &[Value]) -> Self {
        Self {
            value: sub_schemas(value),
        }
    }
}

impl Keyword for OneOfKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let mut count = 0;
        let mut matched_index: i64 = -1;
        let mut object = create_array_object(context);
        let mut errors = Vec::new();
        for (index, value) in self.value.iter().enumerate() {
            let index = i64::try_from(index).unwrap_or(i64::MAX);
            if value.is_false() {
                continue;
            }
            let matched = if value.is_true() {
                true
            } else {
                let Some(sub) = value.load(context)? else {
                    continue;
                };
                context
                    .validate_schema_without_evaluated(&sub, None, false, object.as_mut())?
                    .is_none_or(|e| {
                        errors.push(e);
                        false
                    })
            };
            if matched {
                count += 1;
                if count > 1 {
                    add_evaluated_from_array_object(object, context);
                    return Ok(Some(error(
                        schema,
                        context,
                        "oneOf",
                        "The data should match exactly one schema",
                        args([("matched", int_list(&[matched_index, index]))]),
                        Vec::new(),
                    )));
                }
                matched_index = index;
            }
        }
        add_evaluated_from_array_object(object, context);
        if count == 1 {
            return Ok(None);
        }
        Ok(Some(error(
            schema,
            context,
            "oneOf",
            "The data should match exactly one schema",
            args([("matched", Value::Array(PhpArray::new()))]),
            errors,
        )))
    }
}

/// `IfThenElseKeyword`.
#[derive(Debug)]
pub struct IfThenElseKeyword {
    if_: SubSchema,
    then: SubSchema,
    else_: SubSchema,
}

impl IfThenElseKeyword {
    /// `new IfThenElseKeyword($if, $then, $else)`.
    pub fn new(if_: &Value, then: &Value, else_: &Value) -> Self {
        Self {
            if_: SubSchema::new(if_),
            then: SubSchema::new(then),
            else_: SubSchema::new(else_),
        }
    }

    /// `validateBranch($branch, $context, $schema)`.
    fn validate_branch(
        &self,
        branch: &str,
        context: &mut ValidationContext,
        schema: &SchemaRef,
    ) -> Validation {
        let value = if branch == "then" {
            &self.then
        } else {
            &self.else_
        };
        if value.is_true() {
            return Ok(None);
        }
        let Some(sub) = value.load(context)? else {
            return Ok(Some(error(
                schema,
                context,
                branch,
                "The data is never valid on '{branch}' branch",
                args([("branch", Value::from(branch))]),
                Vec::new(),
            )));
        };
        if let Some(e) = sub.validate(context)? {
            return Ok(Some(error(
                schema,
                context,
                branch,
                "The data is not valid on '{branch}' branch",
                args([("branch", Value::from(branch))]),
                vec![e],
            )));
        }
        Ok(None)
    }
}

impl Keyword for IfThenElseKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let Some(if_) = self.if_.load(context)? else {
            let branch = if self.if_.is_true() { "then" } else { "else" };
            return self.validate_branch(branch, context, schema);
        };
        if context
            .validate_schema_without_evaluated(&if_, None, true, None)?
            .is_some()
        {
            return self.validate_branch("else", context, schema);
        }
        self.validate_branch("then", context, schema)
    }
}
