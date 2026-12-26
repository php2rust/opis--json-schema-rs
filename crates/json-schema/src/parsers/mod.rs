//! The schema parser and its parts: keyword, keyword validator and
//! pragma parsers, vocabularies and drafts.
//!
//! Upstream: opis/json-schema src/Parsers/KeywordParser.php
//! Upstream: opis/json-schema src/Parsers/KeywordParserTrait.php
//! Upstream: opis/json-schema src/Parsers/KeywordValidatorParser.php
//! Upstream: opis/json-schema src/Parsers/PragmaParser.php
//! Upstream: opis/json-schema src/Parsers/DataKeywordTrait.php
//! Upstream: opis/json-schema src/Parsers/DraftOptionTrait.php
//! Upstream: opis/json-schema src/Parsers/ResolverTrait.php
//! Upstream: opis/json-schema src/Parsers/VariablesTrait.php
//! Upstream: opis/json-schema src/Parsers/Vocabulary.php
//! Upstream: opis/json-schema src/Parsers/DefaultVocabulary.php
//! Upstream: opis/json-schema src/Parsers/Draft.php

#![expect(
    clippy::literal_string_with_formatting_args,
    reason = "upstream's error messages are templates with {name} placeholders"
)]
#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Value;

use crate::exceptions::SchemaException;
use crate::info::SchemaInfo;
use crate::json_pointer::JsonPointer;
use crate::schema::{Pragma, Variables};
use crate::schemas::{KeywordRef, KeywordValidatorRef};
use crate::variables::VariablesContainer;
use crate::{helper, php};

pub mod drafts;
pub mod keyword_validators;
pub mod keywords;
pub mod pragmas;
pub mod schema_parser;

pub use schema_parser::SchemaParser;

/// `KeywordParser::TYPE_PREPEND`.
pub const TYPE_PREPEND: &str = "_prepend";
/// `KeywordParser::TYPE_BEFORE`.
pub const TYPE_BEFORE: &str = "_before";
/// `KeywordParser::TYPE_AFTER`.
pub const TYPE_AFTER: &str = "_after";
/// `KeywordParser::TYPE_APPEND`.
pub const TYPE_APPEND: &str = "_append";
/// `KeywordParser::TYPE_AFTER_REF`.
pub const TYPE_AFTER_REF: &str = "_after_ref";
/// `KeywordParser::TYPE_STRING`.
pub const TYPE_STRING: &str = "string";
/// `KeywordParser::TYPE_NUMBER`.
pub const TYPE_NUMBER: &str = "number";
/// `KeywordParser::TYPE_ARRAY`.
pub const TYPE_ARRAY: &str = "array";
/// `KeywordParser::TYPE_OBJECT`.
pub const TYPE_OBJECT: &str = "object";

/// The `$shared` object keyword parsers of one schema share: the types
/// `type`, `const` and `enum` allow.
#[derive(Debug, Default)]
pub struct Shared {
    /// `$shared->types`.
    pub types: Option<Vec<String>>,
}

/// What a parser returns: the parsed item, `None`, or the exception.
pub type ParseResult<T> = Result<Option<T>, SchemaException>;

/// `KeywordParser`.
pub trait KeywordParser: Send + Sync + fmt::Debug {
    /// `type()`: a data type or one of the `TYPE_*` positions.
    fn type_(&self) -> &str;

    /// `parse($info, $parser, $shared)`.
    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        shared: &mut Shared,
    ) -> ParseResult<KeywordRef>;
}

/// `KeywordValidatorParser`.
pub trait KeywordValidatorParser: Send + Sync + fmt::Debug {
    /// `parse($info, $parser, $shared)`.
    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        shared: &mut Shared,
    ) -> ParseResult<KeywordValidatorRef>;
}

/// `PragmaParser`.
pub trait PragmaParser: Send + Sync + fmt::Debug {
    /// `parse($info, $parser, $shared)`.
    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        shared: &mut Shared,
    ) -> ParseResult<Arc<dyn Pragma>>;
}

/// `keywordExists($schema, $keyword)`.
pub fn keyword_exists(info: &SchemaInfo, keyword: &str) -> bool {
    php::has_property(info.data(), keyword)
}

/// `keywordValue($schema, $keyword)`.
pub fn keyword_value(info: &SchemaInfo, keyword: &str) -> Value {
    php::get(info.data(), keyword)
}

/// `keywordException($message, $info, $keyword)`: `{keyword}` in the
/// message is the keyword.
pub fn keyword_exception(message: &str, info: &SchemaInfo, keyword: &str) -> SchemaException {
    SchemaException::invalid_keyword(
        message.replace("{keyword}", keyword),
        keyword,
        Some(info.clone()),
    )
}

/// `pragmaExists($info, $pragma)`.
pub fn pragma_exists(info: &SchemaInfo, pragma: &str) -> bool {
    info.is_object() && php::has_property(info.data(), pragma)
}

/// `pragmaValue($info, $pragma)`.
pub fn pragma_value(info: &SchemaInfo, pragma: &str) -> Value {
    if info.is_object() {
        php::get(info.data(), pragma)
    } else {
        Value::Null
    }
}

/// `pragmaException($message, $info, $pragma)`.
pub fn pragma_exception(message: &str, info: &SchemaInfo, pragma: &str) -> SchemaException {
    SchemaException::invalid_pragma(
        message.replace("{pragma}", pragma),
        pragma,
        Some(info.clone()),
    )
}

/// `KeywordParser::trackEvaluated($info)`.
pub fn track_evaluated(info: &SchemaInfo) -> bool {
    !matches!(info.draft(), Some("06" | "07"))
}

/// `DraftOptionTrait::optionAllowedForDraft($option, $info, $parser)`:
/// the option is `true`, the draft, or a list holding the draft.
pub fn option_allowed_for_draft(option: &str, info: &SchemaInfo, parser: &SchemaParser) -> bool {
    let value = parser.option(option);
    if !value.is_truthy() {
        return false;
    }
    let draft = Value::from(info.draft().unwrap_or(""));
    match &value {
        Value::Bool(true) => true,
        // in_array() compares loosely
        Value::Array(list) => list.values().any(|v| php::loose_equals(v, &draft)),
        other => other.identical(&draft),
    }
}

/// `DataKeywordTrait::getDataKeywordPointer($value)`: the pointer of a
/// `{"$data": "..."}` object.
pub fn data_keyword_pointer(value: &Value) -> Option<JsonPointer> {
    if !php::is_object(value) || php::object_vars(value).len() != 1 {
        return None;
    }
    match php::get(value, "$data") {
        Value::String(pointer) if php::has_property(value, "$data") => {
            JsonPointer::parse(&php::text(pointer.as_bytes()), true)
        }
        _ => None,
    }
}

/// `DataKeywordTrait::isDataKeywordAllowed($parser, $keyword)`.
pub fn is_data_keyword_allowed(parser: &SchemaParser, keyword: &str) -> bool {
    match parser.option("allowDataKeyword") {
        Value::Bool(true) => true,
        Value::Array(list) => {
            let keyword = Value::from(keyword);
            list.values().any(|v| php::loose_equals(v, &keyword))
        }
        _ => false,
    }
}

/// `ResolverTrait::resolveSubTypes($list)`: a sub type gets its super
/// type's entry when it has none.
pub fn resolve_sub_types<T: Clone>(mut list: Vec<(String, T)>) -> Vec<(String, T)> {
    for (sub, sup) in helper::JSON_SUBTYPES {
        if !list.iter().any(|(t, _)| t == sub)
            && let Some((_, entry)) = list.iter().find(|(t, _)| t == sup)
        {
            let entry = entry.clone();
            list.push(((*sub).to_owned(), entry));
        }
    }
    list
}

/// `VariablesTrait::createVariables($parser, $vars)`.
pub fn create_variables(parser: &SchemaParser, vars: Value) -> Arc<dyn Variables> {
    let key = |name: &str, default: &str| match parser.option(name) {
        Value::String(s) => php::text(s.as_bytes()),
        Value::Null => default.to_owned(),
        other => php::text(php::string_of(&other).as_bytes()),
    };
    Arc::new(VariablesContainer::new(
        vars,
        key("varRefKey", "$ref"),
        key("varEachKey", "$each"),
        key("varDefaultKey", "default"),
    ))
}

/// `Vocabulary`: keyword, keyword validator and pragma parsers.
#[derive(Debug, Clone, Default)]
pub struct Vocabulary {
    keywords: Vec<Arc<dyn KeywordParser>>,
    keyword_validators: Vec<Arc<dyn KeywordValidatorParser>>,
    pragmas: Vec<Arc<dyn PragmaParser>>,
}

impl Vocabulary {
    /// `new Vocabulary($keywords, $keywordValidators, $pragmas)`.
    pub fn new(
        keywords: Vec<Arc<dyn KeywordParser>>,
        keyword_validators: Vec<Arc<dyn KeywordValidatorParser>>,
        pragmas: Vec<Arc<dyn PragmaParser>>,
    ) -> Self {
        Self {
            keywords,
            keyword_validators,
            pragmas,
        }
    }

    /// `new DefaultVocabulary($keywords, $keywordValidators, $pragmas)`:
    /// adds `$filters`, `$slots`, `$pragma` and the pragmas `maxErrors`,
    /// `slots`, `globals` and `cast`.
    pub fn default_vocabulary(
        mut keywords: Vec<Arc<dyn KeywordParser>>,
        keyword_validators: Vec<Arc<dyn KeywordValidatorParser>>,
        mut pragmas: Vec<Arc<dyn PragmaParser>>,
    ) -> Self {
        keywords.push(Arc::new(keywords::FiltersKeywordParser::new("$filters")));
        keywords.push(Arc::new(keywords::SlotsKeywordParser::new("$slots")));
        let mut validators: Vec<Arc<dyn KeywordValidatorParser>> = vec![Arc::new(
            keyword_validators::PragmaKeywordValidatorParser::new("$pragma"),
        )];
        validators.extend(keyword_validators);
        pragmas.push(Arc::new(pragmas::MaxErrorsPragmaParser::new("maxErrors")));
        pragmas.push(Arc::new(pragmas::SlotsPragmaParser::new("slots")));
        pragmas.push(Arc::new(pragmas::GlobalsPragmaParser::new("globals")));
        pragmas.push(Arc::new(pragmas::CastPragmaParser::new("cast")));
        Self::new(keywords, validators, pragmas)
    }

    /// `keywords()`.
    pub fn keywords(&self) -> &[Arc<dyn KeywordParser>] {
        &self.keywords
    }

    /// `keywordValidators()`.
    pub fn keyword_validators(&self) -> &[Arc<dyn KeywordValidatorParser>] {
        &self.keyword_validators
    }

    /// `pragmas()`.
    pub fn pragmas(&self) -> &[Arc<dyn PragmaParser>] {
        &self.pragmas
    }

    /// `appendKeyword($keyword)`.
    pub fn append_keyword(&mut self, keyword: Arc<dyn KeywordParser>) -> &mut Self {
        self.keywords.push(keyword);
        self
    }

    /// `prependKeyword($keyword)`.
    pub fn prepend_keyword(&mut self, keyword: Arc<dyn KeywordParser>) -> &mut Self {
        self.keywords.insert(0, keyword);
        self
    }

    /// `appendKeywordValidator($keywordValidator)`.
    pub fn append_keyword_validator(
        &mut self,
        keyword_validator: Arc<dyn KeywordValidatorParser>,
    ) -> &mut Self {
        self.keyword_validators.push(keyword_validator);
        self
    }

    /// `prependKeywordValidator($keywordValidator)`.
    pub fn prepend_keyword_validator(
        &mut self,
        keyword_validator: Arc<dyn KeywordValidatorParser>,
    ) -> &mut Self {
        self.keyword_validators.insert(0, keyword_validator);
        self
    }

    /// `appendPragma($pragma)`.
    pub fn append_pragma(&mut self, pragma: Arc<dyn PragmaParser>) -> &mut Self {
        self.pragmas.push(pragma);
        self
    }

    /// `prependPragma($pragma)`.
    pub fn prepend_pragma(&mut self, pragma: Arc<dyn PragmaParser>) -> &mut Self {
        self.pragmas.insert(0, pragma);
        self
    }
}

/// `Draft`: a vocabulary with a version, the `$ref` parser first.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's draft flags")]
pub struct Draft {
    version: String,
    allow_keywords_alongside_ref: bool,
    supports_anchor_id: bool,
    vocabulary: Vocabulary,
}

impl Draft {
    /// `new Draft($extraVocabulary)` of a draft with these keyword
    /// parsers and `$ref` parser.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's abstract methods"
    )]
    pub fn new(
        version: impl Into<String>,
        allow_keywords_alongside_ref: bool,
        supports_anchor_id: bool,
        ref_parser: Arc<dyn KeywordParser>,
        keywords: Vec<Arc<dyn KeywordParser>>,
        extra: Option<&Vocabulary>,
    ) -> Self {
        let mut keywords = keywords;
        let mut keyword_validators = Vec::new();
        let mut pragmas = Vec::new();
        if let Some(extra) = extra {
            keywords.extend(extra.keywords.iter().cloned());
            keyword_validators.extend(extra.keyword_validators.iter().cloned());
            pragmas.extend(extra.pragmas.iter().cloned());
        }
        keywords.insert(0, ref_parser);
        Self {
            version: version.into(),
            allow_keywords_alongside_ref,
            supports_anchor_id,
            vocabulary: Vocabulary::new(keywords, keyword_validators, pragmas),
        }
    }

    /// `version()`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// `allowKeywordsAlongsideRef()`.
    pub const fn allow_keywords_alongside_ref(&self) -> bool {
        self.allow_keywords_alongside_ref
    }

    /// `supportsAnchorId()`.
    pub const fn supports_anchor_id(&self) -> bool {
        self.supports_anchor_id
    }

    /// The draft's vocabulary (`keywords()`, `keywordValidators()`,
    /// `pragmas()`).
    pub const fn vocabulary(&self) -> &Vocabulary {
        &self.vocabulary
    }

    /// The draft's vocabulary, to change it.
    pub const fn vocabulary_mut(&mut self) -> &mut Vocabulary {
        &mut self.vocabulary
    }
}
