//! The keyword parsers.
//!
//! Upstream: opis/json-schema src/Parsers/Keywords/AdditionalItemsKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/AdditionalPropertiesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/AllOfKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/AnyOfKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ConstKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ContainsKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ContentEncodingKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ContentMediaTypeKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ContentSchemaKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/DefaultKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/DependenciesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/DependentRequiredKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/DependentSchemasKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/EnumKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ExclusiveMaximumKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ExclusiveMinimumKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/FiltersKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/FormatKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/IfThenElseKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/ItemsKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MaxItemsKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MaxLengthKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MaxPropertiesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MaximumKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MinItemsKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MinLengthKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MinPropertiesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MinimumKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/MultipleOfKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/NotKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/OneOfKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/PatternKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/PatternPropertiesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/PropertiesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/PropertyNamesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/RefKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/RequiredKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/SlotsKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/TypeKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/UnevaluatedItemsKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/UnevaluatedPropertiesKeywordParser.php
//! Upstream: opis/json-schema src/Parsers/Keywords/UniqueItemsKeywordParser.php

#![expect(
    clippy::literal_string_with_formatting_args,
    reason = "upstream's error messages are templates with {name} placeholders"
)]
#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::cmp;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::{Key, PhpArray};
use php2rs_compatibility_tools::value::value::Value;
use php2rs_opis_uri::UriTemplate;

use super::{
    KeywordParser, ParseResult, SchemaParser, Shared, TYPE_AFTER, TYPE_AFTER_REF, TYPE_APPEND,
    TYPE_ARRAY, TYPE_BEFORE, TYPE_NUMBER, TYPE_OBJECT, TYPE_STRING, create_variables,
    data_keyword_pointer, is_data_keyword_allowed, keyword_exception, keyword_exists,
    keyword_value, option_allowed_for_draft, resolve_sub_types,
};
use crate::exceptions::SchemaException;
use crate::info::SchemaInfo;
use crate::json_pointer::JsonPointer;
use crate::keywords::array::{
    AdditionalItemsKeyword, ContainsKeyword, ItemsKeyword, MaxItemsDataKeyword, MaxItemsKeyword,
    MinItemsDataKeyword, MinItemsKeyword, UnevaluatedItemsKeyword, UniqueItemsDataKeyword,
    UniqueItemsKeyword,
};
use crate::keywords::conditional::{
    AllOfKeyword, AnyOfKeyword, IfThenElseKeyword, NotKeyword, OneOfKeyword,
};
use crate::keywords::generic::{
    ConstDataKeyword, ConstKeyword, DefaultKeyword, EnumDataKeyword, EnumKeyword, FilterEntry,
    FiltersKeyword, FormatDataKeyword, FormatKeyword, SlotFallback, SlotsKeyword, TypeKeyword,
    TypeValue,
};
use crate::keywords::number::{Bound, NumberDataKeyword, NumberKeyword};
use crate::keywords::object::{
    AdditionalPropertiesKeyword, DependenciesKeyword, Dependency, DependentRequiredKeyword,
    DependentSchemasKeyword, MaxPropertiesDataKeyword, MaxPropertiesKeyword,
    MinPropertiesDataKeyword, MinPropertiesKeyword, PatternPropertiesKeyword, PropertiesKeyword,
    PropertyNamesKeyword, RequiredDataKeyword, RequiredFilter, RequiredKeyword,
    UnevaluatedPropertiesKeyword, unique,
};
use crate::keywords::refs::{
    PointerRefKeyword, RecursiveRefKeyword, RefOptions, TemplateRefKeyword, UriRefKeyword,
};
use crate::keywords::string::{
    ContentEncodingKeyword, ContentMediaTypeKeyword, ContentSchemaKeyword, MaxLengthDataKeyword,
    MaxLengthKeyword, MinLengthDataKeyword, MinLengthKeyword, PatternDataKeyword, PatternKeyword,
};
use crate::resolvers::FilterResolver;
use crate::schemas::KeywordRef;
use crate::validation_context::SlotValue;
use crate::{helper, keywords, php, schema, uri};

/// A keyword as a shared keyword.
#[expect(
    clippy::unnecessary_wraps,
    reason = "what every keyword parser returns"
)]
fn keyword(k: impl schema::Keyword + 'static) -> ParseResult<KeywordRef> {
    Ok(Some(Arc::new(k)))
}

/// `is_bool($value) || is_object($value)`.
const fn is_schema(value: &Value) -> bool {
    matches!(value, Value::Bool(_) | Value::Object(_))
}

/// `!count(get_object_vars($value))` of an object.
fn is_empty_object(value: &Value) -> bool {
    php::is_object(value) && php::object_vars(value).is_empty()
}

/// The values of a PHP list.
fn values(list: &PhpArray) -> Vec<Value> {
    list.values().cloned().collect()
}

/// `(string) $key` for a message.
fn key_text(key: &Key) -> String {
    php::text(&key.bytes())
}

/// `is_int($value) || is_float($value)`, not NaN and finite.
const fn is_valid_number(value: &Value) -> bool {
    match value {
        Value::Int(_) => true,
        Value::Float(f) => f.is_finite(),
        _ => false,
    }
}

macro_rules! simple_parser {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $name {
            keyword: String,
        }

        impl $name {
            /// `new ...($keyword)`.
            pub fn new(keyword: impl Into<String>) -> Self {
                Self { keyword: keyword.into() }
            }
        }
    };
}

simple_parser!(
    /// `AdditionalItemsKeywordParser`.
    AdditionalItemsKeywordParser
);

impl KeywordParser for AdditionalItemsKeywordParser {
    fn type_(&self) -> &str {
        TYPE_ARRAY
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !parser.option("keepAdditionalItemsKeyword").is_truthy()
            && info.draft() == Some("2020-12")
        {
            return Ok(None);
        }
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let Value::Array(items) = keyword_value(info, "items") else {
            // Ignore additionalItems
            return Ok(None);
        };
        let value = keyword_value(info, &self.keyword);
        if !is_schema(&value) {
            return Err(keyword_exception(
                "{keyword} must be a json schema (object or boolean)",
                info,
                &self.keyword,
            ));
        }
        keyword(AdditionalItemsKeyword::new(
            &value,
            i64::try_from(items.len()).unwrap_or(i64::MAX),
        ))
    }
}

simple_parser!(
    /// `AdditionalPropertiesKeywordParser`.
    AdditionalPropertiesKeywordParser
);

impl KeywordParser for AdditionalPropertiesKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !is_schema(&value) {
            return Err(keyword_exception(
                "{keyword} must be a json schema (object or boolean)",
                info,
                &self.keyword,
            ));
        }
        keyword(AdditionalPropertiesKeyword::new(&value))
    }
}

/// The list of an `*Of` keyword, or its exception.
fn of_list(info: &SchemaInfo, name: &str) -> Result<Vec<Value>, SchemaException> {
    let Value::Array(list) = keyword_value(info, name) else {
        return Err(keyword_exception(
            "{keyword} should be an array of json schemas",
            info,
            name,
        ));
    };
    if list.is_empty() {
        return Err(keyword_exception(
            "{keyword} must have at least one element",
            info,
            name,
        ));
    }
    Ok(values(&list))
}

/// `{keyword}[{$index}] must be a json schema`.
fn not_a_schema(info: &SchemaInfo, name: &str, index: usize) -> SchemaException {
    keyword_exception(
        &format!("{{keyword}}[{index}] must be a json schema"),
        info,
        name,
    )
}

simple_parser!(
    /// `AllOfKeywordParser`.
    AllOfKeywordParser
);

impl KeywordParser for AllOfKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let list = of_list(info, &self.keyword)?;
        let mut valid = 0;
        for (index, item) in list.iter().enumerate() {
            match item {
                Value::Bool(false) => {
                    return Err(keyword_exception(
                        "{keyword} contains false schema",
                        info,
                        &self.keyword,
                    ));
                }
                Value::Bool(true) => valid += 1,
                Value::Object(_) => {
                    if is_empty_object(item) {
                        valid += 1;
                    }
                }
                _ => return Err(not_a_schema(info, &self.keyword, index)),
            }
        }
        if valid == list.len() {
            return Ok(None);
        }
        keyword(AllOfKeyword::new(&list))
    }
}

simple_parser!(
    /// `AnyOfKeywordParser`.
    AnyOfKeywordParser
);

impl KeywordParser for AnyOfKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let list = of_list(info, &self.keyword)?;
        let mut always_valid = false;
        for (index, item) in list.iter().enumerate() {
            match item {
                Value::Bool(true) => always_valid = true,
                Value::Bool(false) => {}
                Value::Object(_) => {
                    if is_empty_object(item) {
                        always_valid = true;
                    }
                }
                _ => return Err(not_a_schema(info, &self.keyword, index)),
            }
        }
        keyword(AnyOfKeyword::new(&list, always_valid))
    }
}

simple_parser!(
    /// `OneOfKeywordParser`.
    OneOfKeywordParser
);

impl KeywordParser for OneOfKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let list = of_list(info, &self.keyword)?;
        let mut valid = 0;
        for (index, item) in list.iter().enumerate() {
            let always = match item {
                Value::Bool(false) => false,
                Value::Bool(true) => true,
                Value::Object(_) => is_empty_object(item),
                _ => return Err(not_a_schema(info, &self.keyword, index)),
            };
            if always {
                valid += 1;
                if valid > 1 {
                    return Err(keyword_exception(
                        "{keyword} contains multiple true values",
                        info,
                        &self.keyword,
                    ));
                }
            }
        }
        keyword(OneOfKeyword::new(&list))
    }
}

simple_parser!(
    /// `NotKeywordParser`.
    NotKeywordParser
);

impl KeywordParser for NotKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        match &value {
            Value::Bool(false) => Ok(None),
            Value::Bool(true) | Value::Object(_) => keyword(NotKeyword::new(&value)),
            _ => Err(keyword_exception(
                "{keyword} must contain a json schema (object or boolean)",
                info,
                &self.keyword,
            )),
        }
    }
}

/// `IfThenElseKeywordParser`.
#[derive(Debug)]
pub struct IfThenElseKeywordParser {
    keyword: String,
    then: String,
    else_: String,
}

impl IfThenElseKeywordParser {
    /// `new IfThenElseKeywordParser($if, $then, $else)`.
    pub fn new(if_: impl Into<String>, then: impl Into<String>, else_: impl Into<String>) -> Self {
        Self {
            keyword: if_.into(),
            then: then.into(),
            else_: else_.into(),
        }
    }
}

impl KeywordParser for IfThenElseKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let if_ = keyword_value(info, &self.keyword);
        if !is_schema(&if_) {
            return Err(keyword_exception(
                "{keyword} keyword must be a json schema",
                info,
                &self.keyword,
            ));
        }
        let mut then = if keyword_exists(info, &self.then) {
            keyword_value(info, &self.then)
        } else {
            Value::Bool(true)
        };
        if !is_schema(&then) {
            return Err(keyword_exception(
                "{keyword} keyword must be a json schema",
                info,
                &self.then,
            ));
        }
        let mut else_ = if keyword_exists(info, &self.else_) {
            keyword_value(info, &self.else_)
        } else {
            Value::Bool(true)
        };
        if !is_schema(&else_) {
            return Err(keyword_exception(
                "{keyword} keyword must be a json schema",
                info,
                &self.else_,
            ));
        }
        let is_true = |v: &Value| matches!(v, Value::Bool(true));
        match &if_ {
            Value::Bool(true) => {
                if is_true(&then) {
                    return Ok(None);
                }
                else_ = Value::Bool(true);
            }
            Value::Bool(false) => {
                if is_true(&else_) {
                    return Ok(None);
                }
                then = Value::Bool(true);
            }
            _ => {
                if is_true(&then)
                    && is_true(&else_)
                    && !parser.option("allowUnevaluated").is_truthy()
                {
                    return Ok(None);
                }
            }
        }
        keyword(IfThenElseKeyword::new(&if_, &then, &else_))
    }
}

/// `ConstKeywordParser`.
#[derive(Debug)]
pub struct ConstKeywordParser {
    keyword: String,
}

impl ConstKeywordParser {
    /// `new ConstKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }
}

impl KeywordParser for ConstKeywordParser {
    fn type_(&self) -> &str {
        TYPE_BEFORE
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return keyword(ConstDataKeyword::new(pointer));
        }
        let Some(type_) = helper::get_json_type(&value, true) else {
            return Err(keyword_exception(
                "{keyword} contains unknown json data type",
                info,
                &self.keyword,
            ));
        };
        if let Some(types) = &shared.types {
            if !helper::json_type_matches_any(type_, types) {
                return Err(keyword_exception(
                    "{keyword} contains a value that doesn't match the type keyword",
                    info,
                    &self.keyword,
                ));
            }
        } else {
            shared.types = Some(vec![type_.to_owned()]);
        }
        keyword(ConstKeyword::new(value))
    }
}

/// `array_unique(array_merge($a, $b))` of type names.
fn merge_types(a: &[String], b: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in a.iter().chain(b) {
        if !out.contains(t) {
            out.push(t.clone());
        }
    }
    out
}

/// `EnumKeywordParser`.
#[derive(Debug)]
pub struct EnumKeywordParser {
    keyword: String,
}

impl EnumKeywordParser {
    /// `new EnumKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }
}

impl KeywordParser for EnumKeywordParser {
    fn type_(&self) -> &str {
        TYPE_BEFORE
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return keyword(EnumDataKeyword::new(pointer));
        }
        let list = match &value {
            Value::Array(list) if !list.is_empty() => values(list),
            _ => {
                return Err(keyword_exception(
                    "{keyword} must be a non-empty array",
                    info,
                    &self.keyword,
                ));
            }
        };
        let has_const = keyword_exists(info, "const");
        let constant = keyword_value(info, "const");
        let mut const_matched = false;
        let allowed = shared.types.clone().filter(|t| !t.is_empty());
        let mut found: Vec<String> = Vec::new();
        let mut kept = Vec::new();
        for item in list {
            let Some(type_) = helper::get_json_type(&item, true) else {
                return Err(keyword_exception(
                    "{keyword} contains invalid json data type",
                    info,
                    &self.keyword,
                ));
            };
            if let Some(allowed) = &allowed
                && !helper::json_type_matches_any(type_, allowed)
            {
                continue;
            }
            if has_const && helper::equals(&item, &constant) {
                const_matched = true;
                break;
            }
            if !found.iter().any(|t| t == type_) {
                found.push(type_.to_owned());
            }
            kept.push(item);
        }
        if has_const {
            if const_matched {
                return Ok(None);
            }
            return Err(keyword_exception(
                "{keyword} does not contain the value of const keyword",
                info,
                &self.keyword,
            ));
        }
        if !found.is_empty() {
            shared.types = Some(match &shared.types {
                None => found,
                Some(types) => merge_types(types, &found),
            });
        }
        keyword(EnumKeyword::new(&kept))
    }
}

/// `TypeKeywordParser`.
#[derive(Debug)]
pub struct TypeKeywordParser {
    keyword: String,
}

impl TypeKeywordParser {
    /// `new TypeKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }
}

impl KeywordParser for TypeKeywordParser {
    fn type_(&self) -> &str {
        TYPE_BEFORE
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let list = match keyword_value(info, &self.keyword) {
            v @ Value::String(_) => vec![v],
            Value::Array(list) => values(&list),
            _ => {
                return Err(keyword_exception(
                    "{keyword} can only be a string or an array of string",
                    info,
                    &self.keyword,
                ));
            }
        };
        let mut types: Vec<String> = Vec::new();
        for t in &list {
            let text = php::text(php::string_of(t).as_bytes());
            if !matches!(t, Value::String(_)) || !helper::is_valid_json_type(&text) {
                return Err(keyword_exception(
                    &format!("{{keyword}} contains invalid json type: {text}"),
                    info,
                    &self.keyword,
                ));
            }
            if !types.contains(&text) {
                types.push(text);
            }
        }
        shared.types = Some(
            shared
                .types
                .as_ref()
                .map_or_else(|| types.clone(), |existing| merge_types(existing, &types)),
        );
        match types.len() {
            0 => Err(keyword_exception(
                "{keyword} cannot be an empty array",
                info,
                &self.keyword,
            )),
            1 => keyword(TypeKeyword::new(TypeValue::One(types.remove(0)))),
            _ => keyword(TypeKeyword::new(TypeValue::List(types))),
        }
    }
}

/// `FormatKeywordParser`.
#[derive(Debug)]
pub struct FormatKeywordParser {
    keyword: String,
}

impl FormatKeywordParser {
    /// `new FormatKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }
}

impl KeywordParser for FormatKeywordParser {
    fn type_(&self) -> &str {
        TYPE_BEFORE
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        let Some(resolver) = parser.format_resolver() else {
            return Ok(None);
        };
        if !parser.option("allowFormats").is_truthy() || !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return keyword(FormatDataKeyword::new(pointer, resolver));
        }
        let Value::String(name) = value else {
            return Err(keyword_exception(
                "{keyword} must be a string",
                info,
                &self.keyword,
            ));
        };
        let name = php::text(name.as_bytes());
        let Some(list) = resolver.resolve_all(&name).filter(|l| !l.is_empty()) else {
            return Ok(None);
        };
        keyword(FormatKeyword::new(name, resolve_sub_types(list)))
    }
}

/// Which length keyword a [`LengthKeywordParser`] parses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LengthKind {
    MinLength,
    MaxLength,
    MinItems,
    MaxItems,
    MinProperties,
    MaxProperties,
}

/// `MinLengthKeywordParser`, `MaxLengthKeywordParser`,
/// `MinItemsKeywordParser`, `MaxItemsKeywordParser`,
/// `MinPropertiesKeywordParser` and `MaxPropertiesKeywordParser`.
#[derive(Debug)]
pub struct LengthKeywordParser {
    keyword: String,
    kind: LengthKind,
}

impl LengthKeywordParser {
    /// `new MinLengthKeywordParser($keyword)`.
    pub fn min_length(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
            kind: LengthKind::MinLength,
        }
    }

    /// `new MaxLengthKeywordParser($keyword)`.
    pub fn max_length(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
            kind: LengthKind::MaxLength,
        }
    }

    /// `new MinItemsKeywordParser($keyword)`.
    pub fn min_items(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
            kind: LengthKind::MinItems,
        }
    }

    /// `new MaxItemsKeywordParser($keyword)`.
    pub fn max_items(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
            kind: LengthKind::MaxItems,
        }
    }

    /// `new MinPropertiesKeywordParser($keyword)`.
    pub fn min_properties(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
            kind: LengthKind::MinProperties,
        }
    }

    /// `new MaxPropertiesKeywordParser($keyword)`.
    pub fn max_properties(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
            kind: LengthKind::MaxProperties,
        }
    }
}

impl KeywordParser for LengthKeywordParser {
    fn type_(&self) -> &str {
        match self.kind {
            LengthKind::MinLength | LengthKind::MaxLength => TYPE_STRING,
            LengthKind::MinItems | LengthKind::MaxItems => TYPE_ARRAY,
            LengthKind::MinProperties | LengthKind::MaxProperties => TYPE_OBJECT,
        }
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return match self.kind {
                LengthKind::MinLength => keyword(MinLengthDataKeyword::new(pointer)),
                LengthKind::MaxLength => keyword(MaxLengthDataKeyword::new(pointer)),
                LengthKind::MinItems => keyword(MinItemsDataKeyword::new(pointer)),
                LengthKind::MaxItems => keyword(MaxItemsDataKeyword::new(pointer)),
                LengthKind::MinProperties => keyword(MinPropertiesDataKeyword::new(pointer)),
                LengthKind::MaxProperties => keyword(MaxPropertiesDataKeyword::new(pointer)),
            };
        }
        let n = match value {
            Value::Int(n) if n >= 0 => n,
            _ => {
                let message = match self.kind {
                    LengthKind::MinItems | LengthKind::MaxItems => {
                        "{keyword} most be a positive integer"
                    }
                    _ => "{keyword} must be a non-negative integer",
                };
                return Err(keyword_exception(message, info, &self.keyword));
            }
        };
        match self.kind {
            LengthKind::MinLength | LengthKind::MinItems | LengthKind::MinProperties if n == 0 => {
                Ok(None)
            }
            LengthKind::MinLength => keyword(MinLengthKeyword::new(n)),
            LengthKind::MaxLength => keyword(MaxLengthKeyword::new(n)),
            LengthKind::MinItems => keyword(MinItemsKeyword::new(n)),
            LengthKind::MaxItems => keyword(MaxItemsKeyword::new(n)),
            LengthKind::MinProperties => keyword(MinPropertiesKeyword::new(n)),
            LengthKind::MaxProperties => keyword(MaxPropertiesKeyword::new(n)),
        }
    }
}

/// `MinimumKeywordParser`, `MaximumKeywordParser`,
/// `ExclusiveMinimumKeywordParser`, `ExclusiveMaximumKeywordParser` and
/// `MultipleOfKeywordParser`.
#[derive(Debug)]
pub struct NumberKeywordParser {
    bound: Bound,
    keyword: String,
    exclusive_keyword: Option<String>,
}

impl NumberKeywordParser {
    /// `new MinimumKeywordParser($keyword, $exclusiveKeyword)` (and the
    /// others, without an exclusive keyword).
    pub fn new(bound: Bound, keyword: impl Into<String>, exclusive_keyword: Option<&str>) -> Self {
        Self {
            bound,
            keyword: keyword.into(),
            exclusive_keyword: exclusive_keyword.map(str::to_owned),
        }
    }
}

impl KeywordParser for NumberKeywordParser {
    fn type_(&self) -> &str {
        TYPE_NUMBER
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        let exclusive_bound = matches!(
            self.bound,
            Bound::ExclusiveMinimum | Bound::ExclusiveMaximum
        );
        if exclusive_bound
            && matches!(value, Value::Bool(_))
            && parser.option("allowExclusiveMinMaxAsBool").is_truthy()
        {
            return Ok(None);
        }
        let mut bound = self.bound;
        if parser.option("allowExclusiveMinMaxAsBool").is_truthy()
            && let Some(exclusive) = &self.exclusive_keyword
            && keyword_exists(info, exclusive)
            && matches!(keyword_value(info, exclusive), Value::Bool(true))
        {
            bound = match bound {
                Bound::Minimum => Bound::ExclusiveMinimum,
                Bound::Maximum => Bound::ExclusiveMaximum,
                other => other,
            };
        }
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return keyword(NumberDataKeyword::new(bound, pointer));
        }
        if !is_valid_number(&value) {
            let message = if self.bound == Bound::MultipleOf {
                "{keyword} must be a valid number (integer or float)"
            } else {
                "{keyword} must contain a valid number"
            };
            return Err(keyword_exception(message, info, &self.keyword));
        }
        if self.bound == Bound::MultipleOf
            && php::compare_values(&value, &Value::Int(0)) != cmp::Ordering::Greater
        {
            return Err(keyword_exception(
                "{keyword} must be greater than zero",
                info,
                &self.keyword,
            ));
        }
        keyword(NumberKeyword::new(bound, &value))
    }
}

/// `PatternKeywordParser`.
#[derive(Debug)]
pub struct PatternKeywordParser {
    keyword: String,
}

impl PatternKeywordParser {
    /// `new PatternKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }
}

impl KeywordParser for PatternKeywordParser {
    fn type_(&self) -> &str {
        TYPE_STRING
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return keyword(PatternDataKeyword::new(pointer));
        }
        let Value::String(pattern) = value else {
            return Err(keyword_exception(
                "{keyword} value must be a string",
                info,
                &self.keyword,
            ));
        };
        if !helper::is_valid_pattern(pattern.as_bytes()) {
            return Err(keyword_exception(
                "{keyword} value must be a valid regex",
                info,
                &self.keyword,
            ));
        }
        keyword(PatternKeyword::new(pattern.as_bytes()))
    }
}

simple_parser!(
    /// `ContentEncodingKeywordParser`.
    ContentEncodingKeywordParser
);

impl KeywordParser for ContentEncodingKeywordParser {
    fn type_(&self) -> &str {
        TYPE_STRING
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !option_allowed_for_draft("decodeContent", info, parser) {
            return Ok(None);
        }
        let Some(resolver) = parser.content_encoding_resolver() else {
            return Ok(None);
        };
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let Value::String(value) = keyword_value(info, &self.keyword) else {
            return Err(keyword_exception(
                "{keyword} must be a string",
                info,
                &self.keyword,
            ));
        };
        keyword(ContentEncodingKeyword::new(
            php::text(value.as_bytes()).to_ascii_lowercase(),
            Some(resolver),
        ))
    }
}

simple_parser!(
    /// `ContentMediaTypeKeywordParser`.
    ContentMediaTypeKeywordParser
);

impl KeywordParser for ContentMediaTypeKeywordParser {
    fn type_(&self) -> &str {
        TYPE_STRING
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !option_allowed_for_draft("decodeContent", info, parser) {
            return Ok(None);
        }
        let Some(resolver) = parser.media_type_resolver() else {
            return Ok(None);
        };
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let Value::String(value) = keyword_value(info, &self.keyword) else {
            return Err(keyword_exception(
                "{keyword} must be a string",
                info,
                &self.keyword,
            ));
        };
        keyword(ContentMediaTypeKeyword::new(
            php::text(value.as_bytes()),
            Some(resolver),
        ))
    }
}

simple_parser!(
    /// `ContentSchemaKeywordParser`.
    ContentSchemaKeywordParser
);

impl KeywordParser for ContentSchemaKeywordParser {
    fn type_(&self) -> &str {
        TYPE_STRING
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !option_allowed_for_draft("decodeContent", info, parser) {
            return Ok(None);
        }
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !php::is_object(&value) {
            return Err(keyword_exception(
                "{keyword} must be a valid json schema object",
                info,
                &self.keyword,
            ));
        }
        keyword(ContentSchemaKeyword::new(&value))
    }
}

/// `DefaultKeywordParser`.
#[derive(Debug)]
pub struct DefaultKeywordParser {
    keyword: String,
    properties: Option<String>,
}

impl DefaultKeywordParser {
    /// `new DefaultKeywordParser($keyword, $properties)`.
    pub fn new(keyword: impl Into<String>, properties: Option<&str>) -> Self {
        Self {
            keyword: keyword.into(),
            properties: properties.map(str::to_owned),
        }
    }
}

impl KeywordParser for DefaultKeywordParser {
    fn type_(&self) -> &str {
        TYPE_APPEND
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !parser.option("allowDefaults").is_truthy() {
            return Ok(None);
        }
        let mut defaults: Vec<(Key, Value)> = Vec::new();
        if keyword_exists(info, &self.keyword) {
            let value = keyword_value(info, &self.keyword);
            if php::is_object(&value) {
                let cloned = helper::clone_value(&value);
                defaults = php::object_vars(&cloned)
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
            }
        }
        if let Some(properties) = &self.properties
            && keyword_exists(info, properties)
        {
            let props = keyword_value(info, properties);
            if php::is_object(&props) {
                for (name, value) in php::object_vars(&props).iter() {
                    if php::is_object(value) && php::has_property(value, &self.keyword) {
                        let default = php::get(value, &self.keyword);
                        if let Some(slot) = defaults.iter_mut().find(|(k, _)| k == name) {
                            slot.1 = default;
                        } else {
                            defaults.push((name.clone(), default));
                        }
                    }
                }
            }
        }
        if defaults.is_empty() {
            return Ok(None);
        }
        keyword(DefaultKeyword::new(defaults))
    }
}

/// `{keyword} must be an object containing json schemas or arrays of
/// property names`.
const DEPENDENCIES_MESSAGE: &str =
    "{keyword} must be an object containing json schemas or arrays of property names";

/// The names of a list of property names, or `None` if one is not a
/// string.
fn string_keys(list: &PhpArray) -> Option<Vec<Key>> {
    list.values()
        .map(|v| match v {
            Value::String(s) => Some(Key::from_bytes(s.as_bytes())),
            _ => None,
        })
        .collect()
}

simple_parser!(
    /// `DependenciesKeywordParser`.
    DependenciesKeywordParser
);

impl KeywordParser for DependenciesKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !parser.option("keepDependenciesKeyword").is_truthy()
            && !matches!(info.draft(), Some("06" | "07"))
        {
            return Ok(None);
        }
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !php::is_object(&value) {
            return Err(keyword_exception(
                "{keyword} must be an object",
                info,
                &self.keyword,
            ));
        }
        let mut list = Vec::new();
        for (name, s) in php::object_vars(&value).iter() {
            match s {
                Value::Array(names) => {
                    if names.is_empty() {
                        continue;
                    }
                    let Some(names) = string_keys(names) else {
                        return Err(keyword_exception(DEPENDENCIES_MESSAGE, info, &self.keyword));
                    };
                    list.push((name.clone(), Dependency::Names(unique(names))));
                }
                Value::Bool(true) => {}
                Value::Bool(false) | Value::Object(_) => {
                    list.push((
                        name.clone(),
                        Dependency::Schema(keywords::SubSchema::new(s)),
                    ));
                }
                _ => return Err(keyword_exception(DEPENDENCIES_MESSAGE, info, &self.keyword)),
            }
        }
        if list.is_empty() {
            return Ok(None);
        }
        keyword(DependenciesKeyword::new(list))
    }
}

simple_parser!(
    /// `DependentRequiredKeywordParser`.
    DependentRequiredKeywordParser
);

impl KeywordParser for DependentRequiredKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !php::is_object(&value) {
            return Err(keyword_exception(
                "{keyword} must be an object",
                info,
                &self.keyword,
            ));
        }
        let mut list = Vec::new();
        for (name, s) in php::object_vars(&value).iter() {
            let Value::Array(names) = s else {
                return Err(keyword_exception(DEPENDENCIES_MESSAGE, info, &self.keyword));
            };
            if names.is_empty() {
                // Empty array
                continue;
            }
            let Some(names) = string_keys(names) else {
                return Err(keyword_exception(
                    "{keyword} must be an object containing arrays of property names",
                    info,
                    &self.keyword,
                ));
            };
            list.push((name.clone(), unique(names)));
        }
        if list.is_empty() {
            return Ok(None);
        }
        keyword(DependentRequiredKeyword::new(list))
    }
}

simple_parser!(
    /// `DependentSchemasKeywordParser`.
    DependentSchemasKeywordParser
);

impl KeywordParser for DependentSchemasKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !php::is_object(&value) {
            return Err(keyword_exception(
                "{keyword} must be an object",
                info,
                &self.keyword,
            ));
        }
        let mut valid = 0;
        let mut total = 0;
        for (_, s) in php::object_vars(&value).iter() {
            total += 1;
            match s {
                Value::Bool(b) => {
                    if *b {
                        valid += 1;
                    }
                }
                Value::Object(_) => {
                    if is_empty_object(s) {
                        valid += 1;
                    }
                }
                _ => {
                    return Err(keyword_exception(
                        "{keyword} must be an object containing json schemas",
                        info,
                        &self.keyword,
                    ));
                }
            }
        }
        if total == 0 || valid == total {
            return Ok(None);
        }
        keyword(DependentSchemasKeyword::new(&value))
    }
}

simple_parser!(
    /// `PropertyNamesKeywordParser`.
    PropertyNamesKeywordParser
);

impl KeywordParser for PropertyNamesKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        match &value {
            Value::Bool(true) => Ok(None),
            Value::Bool(false) | Value::Object(_) => keyword(PropertyNamesKeyword::new(&value)),
            _ => Err(keyword_exception(
                "{keyword} must be a valid json schema (object or boolean)",
                info,
                &self.keyword,
            )),
        }
    }
}

simple_parser!(
    /// `PropertiesKeywordParser`.
    PropertiesKeywordParser
);

impl KeywordParser for PropertiesKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !php::is_object(&value) {
            return Err(keyword_exception(
                "{keyword} must be an object",
                info,
                &self.keyword,
            ));
        }
        let mut list = Vec::new();
        for (name, s) in php::object_vars(&value).iter() {
            if !is_schema(s) {
                return Err(keyword_exception(
                    &format!(
                        "{{keyword}}[{}] must be a json schema (object or boolean)",
                        key_text(name)
                    ),
                    info,
                    &self.keyword,
                ));
            }
            list.push((name.clone(), s.clone()));
        }
        if list.is_empty() {
            return Ok(None);
        }
        keyword(PropertiesKeyword::new(list))
    }
}

simple_parser!(
    /// `PatternPropertiesKeywordParser`.
    PatternPropertiesKeywordParser
);

impl KeywordParser for PatternPropertiesKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !php::is_object(&value) {
            return Err(keyword_exception(
                "{keyword} must be an object",
                info,
                &self.keyword,
            ));
        }
        let mut list = Vec::new();
        for (pattern, item) in php::object_vars(&value).iter() {
            if !helper::is_valid_pattern(&pattern.bytes()) {
                return Err(keyword_exception(
                    "Each property name from {keyword} must be valid regex",
                    info,
                    &self.keyword,
                ));
            }
            if !is_schema(item) {
                return Err(keyword_exception(
                    &format!(
                        "{{keyword}}[{}] must be a json schema (object or boolean)",
                        key_text(pattern)
                    ),
                    info,
                    &self.keyword,
                ));
            }
            list.push((pattern.clone(), item.clone()));
        }
        if list.is_empty() {
            return Ok(None);
        }
        keyword(PatternPropertiesKeyword::new(list))
    }
}

/// `RequiredKeywordParser`.
#[derive(Debug)]
pub struct RequiredKeywordParser {
    keyword: String,
}

impl RequiredKeywordParser {
    /// `new RequiredKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }

    /// `propertiesFilter($parser, $schema)`: drop the names whose
    /// property schema has a default.
    fn properties_filter(parser: &SchemaParser, info: &SchemaInfo) -> Option<RequiredFilter> {
        if !parser.option("allowDefaults").is_truthy() || !keyword_exists(info, "properties") {
            return None;
        }
        let props = keyword_value(info, "properties");
        if !php::is_object(&props) {
            return None;
        }
        Some(Arc::new(move |name: &Key| {
            if !php::property_exists(&props, name) {
                return true;
            }
            let prop = php::property(&props, name);
            !(php::is_object(&prop) && php::has_property(&prop, "default"))
        }))
    }
}

impl KeywordParser for RequiredKeywordParser {
    fn type_(&self) -> &str {
        TYPE_OBJECT
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        let filter = Self::properties_filter(parser, info);
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return keyword(RequiredDataKeyword::new(pointer, filter));
        }
        let names = match &value {
            Value::Array(list) => string_keys(list),
            _ => None,
        };
        let Some(mut names) = names else {
            return Err(keyword_exception(
                "{keyword} must be an array of strings",
                info,
                &self.keyword,
            ));
        };
        if let Some(filter) = &filter {
            names.retain(|n| filter(n));
        }
        if names.is_empty() {
            return Ok(None);
        }
        keyword(RequiredKeyword::new(unique(names)))
    }
}

/// `UniqueItemsKeywordParser`.
#[derive(Debug)]
pub struct UniqueItemsKeywordParser {
    keyword: String,
}

impl UniqueItemsKeywordParser {
    /// `new UniqueItemsKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }
}

impl KeywordParser for UniqueItemsKeywordParser {
    fn type_(&self) -> &str {
        TYPE_ARRAY
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if is_data_keyword_allowed(parser, &self.keyword)
            && let Some(pointer) = data_keyword_pointer(&value)
        {
            return keyword(UniqueItemsDataKeyword::new(pointer));
        }
        match value {
            Value::Bool(true) => keyword(UniqueItemsKeyword),
            Value::Bool(false) => Ok(None),
            _ => Err(keyword_exception(
                "{keyword} must be a boolean",
                info,
                &self.keyword,
            )),
        }
    }
}

/// `ContainsKeywordParser`.
#[derive(Debug)]
pub struct ContainsKeywordParser {
    keyword: String,
    min_contains: Option<String>,
    max_contains: Option<String>,
}

impl ContainsKeywordParser {
    /// `new ContainsKeywordParser($keyword, $minContains, $maxContains)`.
    pub fn new(
        keyword: impl Into<String>,
        min_contains: Option<&str>,
        max_contains: Option<&str>,
    ) -> Self {
        Self {
            keyword: keyword.into(),
            min_contains: min_contains.map(str::to_owned),
            max_contains: max_contains.map(str::to_owned),
        }
    }
}

/// A `minContains` or `maxContains` value: an integral float counts as
/// an integer.
fn contains_count(value: &Value) -> Option<i64> {
    match value {
        Value::Int(n) if *n >= 0 => Some(*n),
        Value::Float(f) if f.fract() == 0.0 && *f >= 0.0 && *f < 9.2e18 =>
        {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "(int) of an integral float"
            )]
            Some(*f as i64)
        }
        _ => None,
    }
}

impl KeywordParser for ContainsKeywordParser {
    fn type_(&self) -> &str {
        TYPE_ARRAY
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !is_schema(&value) {
            return Err(keyword_exception(
                "{keyword} must be a json schema (object or boolean)",
                info,
                &self.keyword,
            ));
        }
        let min = if let Some(name) = self
            .min_contains
            .as_deref()
            .filter(|n| keyword_exists(info, n))
        {
            let Some(n) = contains_count(&keyword_value(info, name)) else {
                return Err(keyword_exception(
                    "{keyword} must be a non-negative integer",
                    info,
                    name,
                ));
            };
            Some(n)
        } else {
            None
        };
        let mut max = None;
        if let Some(name) = self
            .max_contains
            .as_deref()
            .filter(|n| keyword_exists(info, n))
        {
            let Some(n) = contains_count(&keyword_value(info, name)) else {
                return Err(keyword_exception(
                    "{keyword} must be a non-negative integer",
                    info,
                    name,
                ));
            };
            if let Some(min) = min
                && n < min
            {
                return Err(keyword_exception(
                    &format!(
                        "{{keyword}} must be greater than {}",
                        self.min_contains.as_deref().unwrap_or("")
                    ),
                    info,
                    name,
                ));
            }
            max = Some(n);
        } else if min == Some(0) {
            return Ok(None);
        }
        keyword(ContainsKeyword::new(&value, min, max))
    }
}

/// `ItemsKeywordParser::ONLY_SCHEMA`, `ONLY_ARRAY` or `BOTH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemsMode {
    /// `ONLY_SCHEMA`.
    OnlySchema,
    /// `ONLY_ARRAY`.
    OnlyArray,
    /// `BOTH`.
    Both,
}

/// `ItemsKeywordParser`.
#[derive(Debug)]
pub struct ItemsKeywordParser {
    keyword: String,
    mode: ItemsMode,
    start_index_keyword: Option<String>,
}

impl ItemsKeywordParser {
    /// `new ItemsKeywordParser($keyword, $mode, $startIndexKeyword)`.
    pub fn new(
        keyword: impl Into<String>,
        mode: ItemsMode,
        start_index_keyword: Option<&str>,
    ) -> Self {
        Self {
            keyword: keyword.into(),
            mode,
            start_index_keyword: start_index_keyword.map(str::to_owned),
        }
    }
}

impl KeywordParser for ItemsKeywordParser {
    fn type_(&self) -> &str {
        TYPE_ARRAY
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        let only_array = || {
            keyword_exception(
                "{keyword} must contain an array of json schemas",
                info,
                &self.keyword,
            )
        };
        let only_schema = || {
            keyword_exception(
                "{keyword} must contain a valid json schema",
                info,
                &self.keyword,
            )
        };
        let mut always_valid = false;
        match &value {
            Value::Bool(b) => {
                if self.mode == ItemsMode::OnlyArray {
                    return Err(only_array());
                }
                always_valid = *b;
            }
            Value::Array(list) => {
                if self.mode == ItemsMode::OnlySchema {
                    return Err(only_schema());
                }
                let mut valid = 0;
                for (index, v) in list.iter() {
                    match v {
                        Value::Bool(b) => {
                            if *b {
                                valid += 1;
                            }
                        }
                        Value::Object(_) => {
                            if is_empty_object(v) {
                                valid += 1;
                            }
                        }
                        _ => {
                            return Err(keyword_exception(
                                &format!(
                                    "{{keyword}}[{}] must contain a valid json schema",
                                    key_text(index)
                                ),
                                info,
                                &self.keyword,
                            ));
                        }
                    }
                }
                if valid == list.len() {
                    always_valid = true;
                }
            }
            Value::Object(_) => {
                if self.mode == ItemsMode::OnlyArray {
                    return Err(only_array());
                }
                if is_empty_object(&value) {
                    always_valid = true;
                }
            }
            _ => {
                return Err(match self.mode {
                    ItemsMode::Both => keyword_exception(
                        "{keyword} must be a json schema or an array of json schemas",
                        info,
                        &self.keyword,
                    ),
                    ItemsMode::OnlyArray => only_array(),
                    ItemsMode::OnlySchema => only_schema(),
                });
            }
        }
        let start_index = if let Some(name) = self
            .start_index_keyword
            .as_deref()
            .filter(|n| keyword_exists(info, n))
            && let Value::Array(start) = keyword_value(info, name)
        {
            i64::try_from(start.len()).unwrap_or(i64::MAX)
        } else {
            0
        };
        keyword(ItemsKeyword::new(
            &value,
            always_valid,
            &self.keyword,
            start_index,
        ))
    }
}

simple_parser!(
    /// `UnevaluatedItemsKeywordParser`.
    UnevaluatedItemsKeywordParser
);

impl KeywordParser for UnevaluatedItemsKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER_REF
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) || !parser.option("allowUnevaluated").is_truthy() {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !is_schema(&value) {
            return Err(keyword_exception(
                "{keyword} must be a json schema (object or boolean)",
                info,
                &self.keyword,
            ));
        }
        keyword(UnevaluatedItemsKeyword::new(&value))
    }
}

simple_parser!(
    /// `UnevaluatedPropertiesKeywordParser`.
    UnevaluatedPropertiesKeywordParser
);

impl KeywordParser for UnevaluatedPropertiesKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER_REF
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !keyword_exists(info, &self.keyword) || !parser.option("allowUnevaluated").is_truthy() {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !is_schema(&value) {
            return Err(keyword_exception(
                "{keyword} must be a json schema (object or boolean)",
                info,
                &self.keyword,
            ));
        }
        keyword(UnevaluatedPropertiesKeyword::new(&value))
    }
}

simple_parser!(
    /// `SlotsKeywordParser`.
    SlotsKeywordParser
);

impl KeywordParser for SlotsKeywordParser {
    fn type_(&self) -> &str {
        TYPE_APPEND
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !parser.option("allowSlots").is_truthy() || !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let value = keyword_value(info, &self.keyword);
        if !php::is_object(&value) {
            return Err(keyword_exception(
                "{keyword} keyword value must be an object",
                info,
                &self.keyword,
            ));
        }
        let mut slots = Vec::new();
        for (name, fallback) in php::object_vars(&value).iter() {
            // !is_string($name) || $name === ''
            let Key::Str(name) = name else {
                continue;
            };
            let name = php::text(name.as_bytes());
            if name.is_empty() {
                continue;
            }
            let fallback = match fallback {
                Value::Bool(b) => SlotFallback::Bool(*b),
                Value::String(s) => SlotFallback::Name(php::text(s.as_bytes())),
                Value::Object(_) => SlotFallback::Object(fallback.clone(), OnceLock::new()),
                _ => continue,
            };
            slots.push((name, fallback));
        }
        if slots.is_empty() {
            return Ok(None);
        }
        keyword(SlotsKeyword::new(slots))
    }
}

/// `FiltersKeywordParser`.
#[derive(Debug)]
pub struct FiltersKeywordParser {
    keyword: String,
}

impl FiltersKeywordParser {
    /// `new FiltersKeywordParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }

    /// `parseFilters($parser, $filterResolver, $filters, $info)`.
    fn parse_filters(
        &self,
        parser: &SchemaParser,
        resolver: &FilterResolver,
        filters: &Value,
        info: &SchemaInfo,
    ) -> Result<Option<Vec<FilterEntry>>, SchemaException> {
        match filters {
            Value::String(_) | Value::Object(_) => Ok(self
                .parse_filter(parser, resolver, filters, info)?
                .map(|f| vec![f])),
            Value::Array(list) => {
                if list.is_empty() {
                    return Ok(None);
                }
                let mut out = Vec::new();
                for filter in list.values() {
                    if let Some(f) = self.parse_filter(parser, resolver, filter, info)? {
                        out.push(f);
                    }
                }
                Ok((!out.is_empty()).then_some(out))
            }
            _ => Err(keyword_exception(
                "{keyword} can be a non-empty string, an object or an array of string and objects",
                info,
                &self.keyword,
            )),
        }
    }

    /// `parseFilter($parser, $resolver, $filter, $info)`.
    fn parse_filter(
        &self,
        parser: &SchemaParser,
        resolver: &FilterResolver,
        filter: &Value,
        info: &SchemaInfo,
    ) -> Result<Option<FilterEntry>, SchemaException> {
        let mut vars: Option<PhpArray> = None;
        let name = if php::is_object(filter) {
            let func = php::get(filter, "$func");
            let func = match &func {
                Value::String(f)
                    if !f.as_bytes().is_empty() && php::has_property(filter, "$func") =>
                {
                    php::text(f.as_bytes())
                }
                _ => {
                    return Err(keyword_exception(
                        "$func (for {keyword}) must be a non-empty string",
                        info,
                        &self.keyword,
                    ));
                }
            };
            let mut list = php::object_vars(filter);
            list.remove(&Key::from("$func"));
            if php::has_property(filter, "$vars") {
                let own = php::get(filter, "$vars");
                if !php::is_object(&own) {
                    return Err(keyword_exception(
                        "$vars (for {keyword}) must be an object",
                        info,
                        &self.keyword,
                    ));
                }
                list.remove(&Key::from("$vars"));
                let mut merged = php::object_vars(&own);
                merged.union(&list);
                list = merged;
            }
            vars = Some(list);
            func
        } else {
            match filter {
                Value::String(f) if !f.as_bytes().is_empty() => php::text(f.as_bytes()),
                _ => {
                    return Err(keyword_exception(
                        "{keyword} can be a non-empty string, an object or an array of string and objects",
                        info,
                        &self.keyword,
                    ));
                }
            }
        };
        let Some(list) = resolver.resolve_all(&name).filter(|l| !l.is_empty()) else {
            return Err(keyword_exception(
                &format!("{{keyword}}: {name} doesn't exists"),
                info,
                &self.keyword,
            ));
        };
        Ok(Some(FilterEntry {
            name,
            args: vars
                .filter(|v| !v.is_empty())
                .map(|v| create_variables(parser, Value::Array(v))),
            types: resolve_sub_types(list),
        }))
    }
}

impl KeywordParser for FiltersKeywordParser {
    fn type_(&self) -> &str {
        TYPE_APPEND
    }

    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        if !parser.option("allowFilters").is_truthy() {
            return Ok(None);
        }
        let Some(resolver) = parser.filter_resolver() else {
            return Ok(None);
        };
        if !keyword_exists(info, &self.keyword) {
            return Ok(None);
        }
        let filters =
            self.parse_filters(parser, &resolver, &keyword_value(info, &self.keyword), info)?;
        filters.map_or_else(|| Ok(None), |filters| keyword(FiltersKeyword::new(filters)))
    }
}

/// A `$recursiveRef` / `$dynamicRef` variation of `$ref`.
#[derive(Debug, Clone)]
pub struct RefVariation {
    /// The reference keyword (`$dynamicRef`).
    pub reference: String,
    /// The anchor keyword (`$dynamicAnchor`).
    pub anchor: String,
    /// Whether the reference is a fragment (`#name`) rather than `#`.
    pub fragment: bool,
}

/// `RefKeywordParser`.
#[derive(Debug)]
pub struct RefKeywordParser {
    keyword: String,
    variations: Vec<RefVariation>,
}

impl RefKeywordParser {
    /// `new RefKeywordParser($keyword, $variations)`.
    pub fn new(keyword: impl Into<String>, variations: Vec<RefVariation>) -> Self {
        Self {
            keyword: keyword.into(),
            variations,
        }
    }

    /// `parseInjectedSlots($info, $parser, $keyword)`.
    fn parse_injected_slots(
        info: &SchemaInfo,
        parser: &SchemaParser,
        keyword: &str,
    ) -> Result<Option<Vec<(Key, SlotValue)>>, SchemaException> {
        let slots = keyword_value(info, keyword);
        if !php::is_object(&slots) {
            return Err(keyword_exception(
                "{keyword} keyword value must be an object",
                info,
                keyword,
            ));
        }
        let mut path = info.path().to_vec();
        path.push(Key::from(keyword));
        let mut list = Vec::new();
        for (name, value) in php::object_vars(&slots).iter() {
            match value {
                Value::Null => {}
                Value::String(s) => {
                    list.push((name.clone(), SlotValue::Name(php::text(s.as_bytes()))));
                }
                Value::Object(_) => list.push((name.clone(), SlotValue::Object(value.clone()))),
                Value::Bool(_) => {
                    let mut slot_path = path.clone();
                    slot_path.push(name.clone());
                    let schema = parser.parse_schema(SchemaInfo::new(
                        value.clone(),
                        None,
                        info.id().or_else(|| info.base()).cloned(),
                        info.root().cloned(),
                        slot_path,
                        Some(
                            info.draft()
                                .map_or_else(|| parser.default_draft_version(), str::to_owned),
                        ),
                    ));
                    list.push((name.clone(), SlotValue::Schema(schema)));
                }
                _ => {
                    return Err(keyword_exception(
                        "Slots must contain valid json schemas or slot names",
                        info,
                        keyword,
                    ));
                }
            }
        }
        Ok((!list.is_empty()).then_some(list))
    }
}

/// `empty($value)` of an object or array.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Array(a) => a.is_empty(),
        // an object is never empty()
        Value::Object(_) => false,
        other => !other.is_truthy(),
    }
}

impl KeywordParser for RefKeywordParser {
    fn type_(&self) -> &str {
        TYPE_AFTER_REF
    }

    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<KeywordRef> {
        let mut variation = None;
        let reference = if keyword_exists(info, &self.keyword) {
            match keyword_value(info, &self.keyword) {
                Value::String(r) if !r.as_bytes().is_empty() => php::text(r.as_bytes()),
                _ => {
                    return Err(keyword_exception(
                        "{keyword} must be a non-empty string",
                        info,
                        &self.keyword,
                    ));
                }
            }
        } else {
            let Some(v) = self
                .variations
                .iter()
                .find(|v| keyword_exists(info, &v.reference))
            else {
                return Ok(None);
            };
            // upstream builds (and drops) an exception for a malformed value
            variation = Some(v.clone());
            php::text(php::string_of(&keyword_value(info, &v.reference)).as_bytes())
        };

        // Mappers
        let mut mapper = None;
        if parser.option("allowMappers").is_truthy() && keyword_exists(info, "$map") {
            let map = keyword_value(info, "$map");
            if !matches!(map, Value::Object(_) | Value::Array(_)) {
                return Err(keyword_exception(
                    "$map keyword must be an object or an array",
                    info,
                    "$map",
                ));
            }
            if !is_empty(&map) {
                mapper = Some(create_variables(parser, map));
            }
        }

        // Globals
        let globals =
            if parser.option("allowGlobals").is_truthy() && keyword_exists(info, "$globals") {
                let value = keyword_value(info, "$globals");
                if !php::is_object(&value) {
                    return Err(keyword_exception(
                        "$globals keyword must be an object",
                        info,
                        "$globals",
                    ));
                }
                // An object is never empty()
                Some(create_variables(parser, value))
            } else {
                None
            };

        // Pass slots
        let slots = if parser.option("allowSlots").is_truthy() && keyword_exists(info, "$inject") {
            Self::parse_injected_slots(info, parser, "$inject")?
        } else {
            None
        };

        let options = |keyword: &str| RefOptions {
            mapper: mapper.clone(),
            globals: globals.clone(),
            slots: slots.clone(),
            keyword: keyword.to_owned(),
        };

        if let Some(variation) = variation {
            let Some(base) = info.id_base_root() else {
                return Err(keyword_exception(
                    "{keyword} must be a valid uri, uri-reference, uri-template or json-pointer",
                    info,
                    &self.keyword,
                ));
            };
            let resolved = uri::resolve_ref(base, reference.as_str());
            if variation.fragment {
                let fragment = resolved.fragment().map_or(Value::Null, Value::from);
                return keyword(RecursiveRefKeyword::new(
                    uri::resolve_ref(&resolved, "#"),
                    options(&variation.reference),
                    variation.anchor,
                    fragment,
                ));
            }
            return keyword(RecursiveRefKeyword::new(
                resolved,
                options(&variation.reference),
                variation.anchor,
                Value::Bool(true),
            ));
        }

        if reference == "#" {
            let Some(id) = uri::merge("#", info.id_base_root(), false) else {
                return Err(keyword_exception(
                    "{keyword} must be a valid uri, uri-reference, uri-template or json-pointer",
                    info,
                    &self.keyword,
                ));
            };
            return keyword(UriRefKeyword::new(id, options(&self.keyword)));
        }

        if parser.option("allowTemplates").is_truthy() && UriTemplate::is_template(&reference) {
            let template = UriTemplate::new(&reference);
            if template.has_placeholders() {
                let vars = if keyword_exists(info, "$vars") {
                    let value = keyword_value(info, "$vars");
                    if !php::is_object(&value) {
                        return Err(keyword_exception(
                            "$vars keyword must be an object",
                            info,
                            "$vars",
                        ));
                    }
                    // An object is never empty()
                    Some(create_variables(parser, value))
                } else {
                    None
                };
                return keyword(TemplateRefKeyword::new(
                    template,
                    vars,
                    options(&self.keyword),
                    parser.option("allowRelativeJsonPointerInRef").is_truthy(),
                ));
            }
        }

        if let Some(fragment) = reference.strip_prefix('#') {
            if let Some(pointer) = JsonPointer::parse(fragment, true)
                && pointer.is_absolute()
            {
                return keyword(PointerRefKeyword::new(pointer, options(&self.keyword)));
            }
        } else if parser.option("allowRelativeJsonPointerInRef").is_truthy()
            && let Some(pointer) = JsonPointer::parse(&reference, true)
            && pointer.is_relative()
        {
            return keyword(PointerRefKeyword::new(pointer, options(&self.keyword)));
        }

        match uri::merge(reference.as_str(), info.id_base_root(), true) {
            Some(id) if id.is_absolute() => keyword(UriRefKeyword::new(id, options(&self.keyword))),
            _ => Err(keyword_exception(
                "{keyword} must be a valid uri, uri-reference, uri-template or json-pointer",
                info,
                &self.keyword,
            )),
        }
    }
}
