//! `DateTimeFilters`: the `min-date`, `max-date`, `not-date`,
//! `min-time`, `max-time`, `min-datetime` and `max-datetime` filters.
//! Dates are read by `new DateTime($value, $timezone)` (`php2rs-compatibility-tools`).
//!
//! Upstream: opis/json-schema src/Filters/DateTimeFilters.php

use php2rs_compatibility_tools::date::{DateError, DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::value::{Thrown, Value};

use crate::errors::CallableError;
use crate::php;

/// A date error as the exception PHP throws.
fn date_error(error: &DateError) -> CallableError {
    CallableError::Thrown(Thrown::new(error.class(), error.message(), 0))
}

/// The `TypeError` of a `string` parameter given another type.
fn type_error(given: &Value) -> CallableError {
    CallableError::Thrown(Thrown::new(
        "TypeError",
        format!(
            "Opis\\JsonSchema\\Filters\\DateTimeFilters::CreateDate(): Argument #1 ($value) must be of type string, {} given",
            given.debug_type()
        ),
        0,
    ))
}

/// A `string` parameter in PHP's coercive typing mode: scalars become
/// strings, anything else is a `TypeError`.
fn string_param(value: &Value) -> Result<String, CallableError> {
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            Ok(php::text(php::string_of(value).as_bytes()))
        }
        _ => Err(type_error(value)),
    }
}

/// `$args[$name]` (`null` when not set).
fn arg(args: &PhpArray, name: &str) -> Value {
    args.get(&name.into()).cloned().unwrap_or_default()
}

/// `$args['timezone'] ?? null`, as a zone when truthy.
fn timezone(args: &PhpArray) -> Result<Option<DateTimeZone>, CallableError> {
    let tz = arg(args, "timezone");
    if !tz.is_truthy() {
        return Ok(None);
    }
    let name = string_param(&tz)?;
    DateTimeZone::new(&name)
        .map(Some)
        .map_err(|e| date_error(&e))
}

/// `DateTimeFilters::CreateDate($value, $timezone, $time)`.
fn create_date(
    value: &Value,
    timezone: Option<&DateTimeZone>,
    time: bool,
) -> Result<DateTimeImmutable, CallableError> {
    let value = string_param(value)?;
    let date = DateTimeImmutable::new(&value, timezone).map_err(|e| date_error(&e))?;
    if time {
        Ok(date)
    } else {
        date.set_time(0, 0, 0, 0).map_err(|e| date_error(&e))
    }
}

/// `DateTimeFilters::MinDate($date, $args)`.
pub fn min_date(date: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let tz = timezone(args)?;
    Ok(create_date(date, tz.as_ref(), false)?
        >= create_date(&arg(args, "value"), tz.as_ref(), false)?)
}

/// `DateTimeFilters::MaxDate($date, $args)`.
pub fn max_date(date: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let tz = timezone(args)?;
    Ok(create_date(date, tz.as_ref(), false)?
        <= create_date(&arg(args, "value"), tz.as_ref(), false)?)
}

/// `DateTimeFilters::NotDate($date, $args)`: false when the date is one
/// of `$args['value']` (a date or a list of dates).
pub fn not_date(date: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let tz = timezone(args)?;
    let not = match arg(args, "value") {
        Value::Array(list) => list.values().cloned().collect(),
        other => vec![other],
    };
    let date = create_date(date, tz.as_ref(), false)?;
    for d in &not {
        if date == create_date(d, tz.as_ref(), false)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `DateTimeFilters::MinDateTime($date, $args)`.
pub fn min_date_time(date: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let tz = timezone(args)?;
    Ok(create_date(date, tz.as_ref(), true)?
        >= create_date(&arg(args, "value"), tz.as_ref(), true)?)
}

/// `DateTimeFilters::MaxDateTime($date, $args)`.
pub fn max_date_time(date: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let tz = timezone(args)?;
    Ok(create_date(date, tz.as_ref(), true)?
        <= create_date(&arg(args, "value"), tz.as_ref(), true)?)
}

/// `'1970-01-01 ' . $time`.
fn on_epoch_day(time: &Value) -> Result<Value, CallableError> {
    Ok(Value::from(format!("1970-01-01 {}", string_param(time)?)))
}

/// `DateTimeFilters::MinTime($time, $args)`.
pub fn min_time(time: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let min = on_epoch_day(&arg(args, "value"))?;
    Ok(create_date(&on_epoch_day(time)?, None, true)? >= create_date(&min, None, true)?)
}

/// `DateTimeFilters::MaxTime($time, $args)`.
pub fn max_time(time: &Value, args: &PhpArray) -> Result<bool, CallableError> {
    let max = on_epoch_day(&arg(args, "value"))?;
    Ok(create_date(&on_epoch_day(time)?, None, true)? <= create_date(&max, None, true)?)
}
