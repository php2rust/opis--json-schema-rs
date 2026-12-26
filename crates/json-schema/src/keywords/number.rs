//! The number keywords: `minimum`, `maximum`, `exclusiveMinimum`,
//! `exclusiveMaximum` and `multipleOf`, with their `$data` forms. Their
//! number is a PHP `float` property.
//!
//! Upstream: opis/json-schema src/Keywords/MinimumKeyword.php
//! Upstream: opis/json-schema src/Keywords/MinimumDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/MaximumKeyword.php
//! Upstream: opis/json-schema src/Keywords/MaximumDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/ExclusiveMinimumKeyword.php
//! Upstream: opis/json-schema src/Keywords/ExclusiveMinimumDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/ExclusiveMaximumKeyword.php
//! Upstream: opis/json-schema src/Keywords/ExclusiveMaximumDataKeyword.php
//! Upstream: opis/json-schema src/Keywords/MultipleOfKeyword.php
//! Upstream: opis/json-schema src/Keywords/MultipleOfDataKeyword.php

use std::cmp::Ordering;

use php2rs_compatibility_tools::value::ops::to_float;
use php2rs_compatibility_tools::value::value::Value;

use super::{args, error, invalid_data};
use crate::errors::ValidationError;
use crate::json_pointer::JsonPointer;
use crate::schema::{Keyword, SchemaRef, Validation};
use crate::validation_context::ValidationContext;
use crate::{helper, php};

/// Which comparison a number keyword makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// `minimum`: `>=`.
    Minimum,
    /// `maximum`: `<=`.
    Maximum,
    /// `exclusiveMinimum`: `>`.
    ExclusiveMinimum,
    /// `exclusiveMaximum`: `<`.
    ExclusiveMaximum,
    /// `multipleOf`.
    MultipleOf,
}

impl Bound {
    /// The keyword name.
    pub const fn keyword(self) -> &'static str {
        match self {
            Self::Minimum => "minimum",
            Self::Maximum => "maximum",
            Self::ExclusiveMinimum => "exclusiveMinimum",
            Self::ExclusiveMaximum => "exclusiveMaximum",
            Self::MultipleOf => "multipleOf",
        }
    }

    /// The error message and the name of its argument.
    const fn message(self) -> (&'static str, &'static str) {
        match self {
            Self::Minimum => ("Number must be greater than or equal to {min}", "min"),
            Self::Maximum => ("Number must be lower than or equal to {max}", "max"),
            Self::ExclusiveMinimum => ("Number must be greater than {min}", "min"),
            Self::ExclusiveMaximum => ("Number must be lower than {max}", "max"),
            Self::MultipleOf => ("Number must be a multiple of {divisor}", "divisor"),
        }
    }

    fn passes(self, data: &Value, number: f64) -> bool {
        let n = Value::Float(number);
        if self == Self::MultipleOf {
            helper::is_multiple_of(data, &n, None)
        } else {
            let ordering = php::compare_values(data, &n);
            match self {
                Self::Minimum => ordering != Ordering::Less,
                Self::Maximum => ordering != Ordering::Greater,
                Self::ExclusiveMinimum => ordering == Ordering::Greater,
                _ => ordering == Ordering::Less,
            }
        }
    }
}

fn check(
    bound: Bound,
    number: f64,
    context: &mut ValidationContext,
    schema: &SchemaRef,
) -> Option<ValidationError> {
    if bound.passes(&context.current_data(), number) {
        return None;
    }
    let (message, name) = bound.message();
    Some(error(
        schema,
        context,
        bound.keyword(),
        message,
        args([(name, Value::Float(number))]),
        Vec::new(),
    ))
}

/// `MinimumKeyword`, `MaximumKeyword`, `ExclusiveMinimumKeyword`,
/// `ExclusiveMaximumKeyword` or `MultipleOfKeyword`.
#[derive(Debug)]
pub struct NumberKeyword {
    bound: Bound,
    number: f64,
}

impl NumberKeyword {
    /// `new MinimumKeyword($number)` (and the others): `$number` is an
    /// int or a float.
    pub fn new(bound: Bound, number: &Value) -> Self {
        Self {
            bound,
            number: to_float(number),
        }
    }
}

impl Keyword for NumberKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        Ok(check(self.bound, self.number, context, schema))
    }
}

/// The `$data` form of a number keyword (`MinimumDataKeyword`, ...).
#[derive(Debug)]
pub struct NumberDataKeyword {
    bound: Bound,
    value: JsonPointer,
}

impl NumberDataKeyword {
    /// `new MinimumDataKeyword($value)` (and the others).
    pub const fn new(bound: Bound, value: JsonPointer) -> Self {
        Self { bound, value }
    }
}

impl Keyword for NumberDataKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        let number = match self
            .value
            .data(context.root_data(), Some(context.current_data_path()))
        {
            Some(n @ (Value::Int(_) | Value::Float(_))) => to_float(&n),
            _ => {
                return Ok(Some(invalid_data(
                    schema,
                    context,
                    self.bound.keyword(),
                    &self.value,
                )));
            }
        };
        if self.bound == Bound::MultipleOf && number <= 0.0 {
            return Ok(Some(invalid_data(
                schema,
                context,
                self.bound.keyword(),
                &self.value,
            )));
        }
        Ok(check(self.bound, number, context, schema))
    }
}
