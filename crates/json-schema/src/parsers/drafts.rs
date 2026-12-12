//! The drafts: 06, 07, 2019-09 and 2020-12.
//!
//! Upstream: opis/json-schema src/Parsers/Drafts/Draft06.php
//! Upstream: opis/json-schema src/Parsers/Drafts/Draft07.php
//! Upstream: opis/json-schema src/Parsers/Drafts/Draft201909.php
//! Upstream: opis/json-schema src/Parsers/Drafts/Draft202012.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::Arc;

use super::keywords::{
    AdditionalItemsKeywordParser, AdditionalPropertiesKeywordParser, AllOfKeywordParser,
    AnyOfKeywordParser, ConstKeywordParser, ContainsKeywordParser, ContentEncodingKeywordParser,
    ContentMediaTypeKeywordParser, ContentSchemaKeywordParser, DefaultKeywordParser,
    DependenciesKeywordParser, DependentRequiredKeywordParser, DependentSchemasKeywordParser,
    EnumKeywordParser, FormatKeywordParser, IfThenElseKeywordParser, ItemsKeywordParser, ItemsMode,
    LengthKeywordParser, NotKeywordParser, NumberKeywordParser, OneOfKeywordParser,
    PatternKeywordParser, PatternPropertiesKeywordParser, PropertiesKeywordParser,
    PropertyNamesKeywordParser, RefKeywordParser, RefVariation, RequiredKeywordParser,
    TypeKeywordParser, UnevaluatedItemsKeywordParser, UnevaluatedPropertiesKeywordParser,
    UniqueItemsKeywordParser,
};
use super::{Draft, KeywordParser, Vocabulary};
use crate::keywords::number::Bound;

/// The keyword parsers drafts 06 and 07 share.
fn draft06_keywords() -> Vec<Arc<dyn KeywordParser>> {
    vec![
        // Generic
        Arc::new(TypeKeywordParser::new("type")),
        Arc::new(ConstKeywordParser::new("const")),
        Arc::new(EnumKeywordParser::new("enum")),
        Arc::new(FormatKeywordParser::new("format")),
        // String
        Arc::new(LengthKeywordParser::min_length("minLength")),
        Arc::new(LengthKeywordParser::max_length("maxLength")),
        Arc::new(PatternKeywordParser::new("pattern")),
        Arc::new(ContentEncodingKeywordParser::new("contentEncoding")),
        Arc::new(ContentMediaTypeKeywordParser::new("contentMediaType")),
        // Number
        Arc::new(NumberKeywordParser::new(
            Bound::Minimum,
            "minimum",
            Some("exclusiveMinimum"),
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::Maximum,
            "maximum",
            Some("exclusiveMaximum"),
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::ExclusiveMinimum,
            "exclusiveMinimum",
            None,
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::ExclusiveMaximum,
            "exclusiveMaximum",
            None,
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::MultipleOf,
            "multipleOf",
            None,
        )),
        // Array
        Arc::new(LengthKeywordParser::min_items("minItems")),
        Arc::new(LengthKeywordParser::max_items("maxItems")),
        Arc::new(UniqueItemsKeywordParser::new("uniqueItems")),
        Arc::new(ContainsKeywordParser::new("contains", None, None)),
        Arc::new(ItemsKeywordParser::new("items", ItemsMode::Both, None)),
        Arc::new(AdditionalItemsKeywordParser::new("additionalItems")),
        // Object
        Arc::new(LengthKeywordParser::min_properties("minProperties")),
        Arc::new(LengthKeywordParser::max_properties("maxProperties")),
        Arc::new(RequiredKeywordParser::new("required")),
        Arc::new(DependenciesKeywordParser::new("dependencies")),
        Arc::new(PropertyNamesKeywordParser::new("propertyNames")),
        Arc::new(PropertiesKeywordParser::new("properties")),
        Arc::new(PatternPropertiesKeywordParser::new("patternProperties")),
        Arc::new(AdditionalPropertiesKeywordParser::new(
            "additionalProperties",
        )),
        // Conditionals
        Arc::new(NotKeywordParser::new("not")),
        Arc::new(AnyOfKeywordParser::new("anyOf")),
        Arc::new(AllOfKeywordParser::new("allOf")),
        Arc::new(OneOfKeywordParser::new("oneOf")),
        // Optional
        Arc::new(DefaultKeywordParser::new("default", Some("properties"))),
    ]
}

/// `new Draft06($extraVocabulary)`.
pub fn draft06(extra: Option<&Vocabulary>) -> Draft {
    Draft::new(
        "06",
        false,
        false,
        Arc::new(RefKeywordParser::new("$ref", Vec::new())),
        draft06_keywords(),
        extra,
    )
}

/// `new Draft07($extraVocabulary)`.
pub fn draft07(extra: Option<&Vocabulary>) -> Draft {
    let mut keywords = draft06_keywords();
    keywords.push(Arc::new(IfThenElseKeywordParser::new("if", "then", "else")));
    Draft::new(
        "07",
        false,
        false,
        Arc::new(RefKeywordParser::new("$ref", Vec::new())),
        keywords,
        extra,
    )
}

/// The keyword parsers of drafts 2019-09 and 2020-12; `prefix_items`
/// adds `prefixItems` (2020-12).
fn draft2019_keywords(prefix_items: bool) -> Vec<Arc<dyn KeywordParser>> {
    let mut keywords: Vec<Arc<dyn KeywordParser>> = vec![
        // Generic
        Arc::new(TypeKeywordParser::new("type")),
        Arc::new(ConstKeywordParser::new("const")),
        Arc::new(EnumKeywordParser::new("enum")),
        Arc::new(FormatKeywordParser::new("format")),
        // String
        Arc::new(LengthKeywordParser::min_length("minLength")),
        Arc::new(LengthKeywordParser::max_length("maxLength")),
        Arc::new(PatternKeywordParser::new("pattern")),
        Arc::new(ContentEncodingKeywordParser::new("contentEncoding")),
        Arc::new(ContentMediaTypeKeywordParser::new("contentMediaType")),
        Arc::new(ContentSchemaKeywordParser::new("contentSchema")),
        // Number
        Arc::new(NumberKeywordParser::new(
            Bound::Minimum,
            "minimum",
            Some("exclusiveMinimum"),
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::Maximum,
            "maximum",
            Some("exclusiveMaximum"),
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::ExclusiveMinimum,
            "exclusiveMinimum",
            None,
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::ExclusiveMaximum,
            "exclusiveMaximum",
            None,
        )),
        Arc::new(NumberKeywordParser::new(
            Bound::MultipleOf,
            "multipleOf",
            None,
        )),
        // Array
        Arc::new(LengthKeywordParser::min_items("minItems")),
        Arc::new(LengthKeywordParser::max_items("maxItems")),
        Arc::new(UniqueItemsKeywordParser::new("uniqueItems")),
        Arc::new(ContainsKeywordParser::new(
            "contains",
            Some("minContains"),
            Some("maxContains"),
        )),
    ];
    if prefix_items {
        keywords.push(Arc::new(ItemsKeywordParser::new(
            "prefixItems",
            ItemsMode::OnlyArray,
            None,
        )));
        keywords.push(Arc::new(ItemsKeywordParser::new(
            "items",
            ItemsMode::OnlySchema,
            Some("prefixItems"),
        )));
    } else {
        keywords.push(Arc::new(ItemsKeywordParser::new(
            "items",
            ItemsMode::Both,
            None,
        )));
    }
    let rest: Vec<Arc<dyn KeywordParser>> = vec![
        Arc::new(AdditionalItemsKeywordParser::new("additionalItems")),
        // Object
        Arc::new(LengthKeywordParser::min_properties("minProperties")),
        Arc::new(LengthKeywordParser::max_properties("maxProperties")),
        Arc::new(RequiredKeywordParser::new("required")),
        Arc::new(DependenciesKeywordParser::new("dependencies")),
        Arc::new(DependentRequiredKeywordParser::new("dependentRequired")),
        Arc::new(DependentSchemasKeywordParser::new("dependentSchemas")),
        Arc::new(PropertyNamesKeywordParser::new("propertyNames")),
        Arc::new(PropertiesKeywordParser::new("properties")),
        Arc::new(PatternPropertiesKeywordParser::new("patternProperties")),
        Arc::new(AdditionalPropertiesKeywordParser::new(
            "additionalProperties",
        )),
        // Conditionals
        Arc::new(IfThenElseKeywordParser::new("if", "then", "else")),
        Arc::new(AnyOfKeywordParser::new("anyOf")),
        Arc::new(AllOfKeywordParser::new("allOf")),
        Arc::new(OneOfKeywordParser::new("oneOf")),
        Arc::new(NotKeywordParser::new("not")),
        // Unevaluated
        Arc::new(UnevaluatedPropertiesKeywordParser::new(
            "unevaluatedProperties",
        )),
        Arc::new(UnevaluatedItemsKeywordParser::new("unevaluatedItems")),
        // Optional
        Arc::new(DefaultKeywordParser::new("default", Some("properties"))),
    ];
    keywords.extend(rest);
    keywords
}

/// The `$recursiveRef` variation.
fn recursive_ref() -> RefVariation {
    RefVariation {
        reference: "$recursiveRef".to_owned(),
        anchor: "$recursiveAnchor".to_owned(),
        fragment: false,
    }
}

/// `new Draft201909($extraVocabulary)`.
pub fn draft201909(extra: Option<&Vocabulary>) -> Draft {
    Draft::new(
        "2019-09",
        true,
        true,
        Arc::new(RefKeywordParser::new("$ref", vec![recursive_ref()])),
        draft2019_keywords(false),
        extra,
    )
}

/// `new Draft202012($extraVocabulary)`.
pub fn draft202012(extra: Option<&Vocabulary>) -> Draft {
    Draft::new(
        "2020-12",
        true,
        true,
        Arc::new(RefKeywordParser::new(
            "$ref",
            vec![
                RefVariation {
                    reference: "$dynamicRef".to_owned(),
                    anchor: "$dynamicAnchor".to_owned(),
                    fragment: true,
                },
                recursive_ref(),
            ],
        )),
        draft2019_keywords(true),
        extra,
    )
}
