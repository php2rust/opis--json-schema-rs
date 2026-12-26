//! The `$pragma` keyword validator parser.
//!
//! Upstream: opis/json-schema src/Parsers/KeywordValidators/PragmaKeywordValidatorParser.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;

use super::{
    KeywordValidatorParser, ParseResult, SchemaParser, Shared, keyword_exception, keyword_exists,
    keyword_value,
};
use crate::info::SchemaInfo;
use crate::keyword_validators::PragmaKeywordValidator;
use crate::php;
use crate::schemas::KeywordValidatorRef;

/// `PragmaKeywordValidatorParser`.
#[derive(Debug)]
pub struct PragmaKeywordValidatorParser {
    keyword: String,
}

impl PragmaKeywordValidatorParser {
    /// `new PragmaKeywordValidatorParser($keyword)`.
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
        }
    }
}

impl KeywordValidatorParser for PragmaKeywordValidatorParser {
    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        shared: &mut Shared,
    ) -> ParseResult<KeywordValidatorRef> {
        if !parser.option("allowPragmas").is_truthy() || !keyword_exists(info, &self.keyword) {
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
        let draft = info
            .draft()
            .map_or_else(|| parser.default_draft_version(), str::to_owned);
        let mut path = info.path().to_vec();
        path.push(Key::from(self.keyword.as_str()));
        let pragma_info = SchemaInfo::new(
            value,
            None,
            info.id().or_else(|| info.base()).cloned(),
            info.root().cloned(),
            path,
            Some(draft.clone()),
        );
        let mut list = Vec::new();
        if let Some(draft) = parser.draft(&draft) {
            for pragma in draft.vocabulary().pragmas() {
                if let Some(handler) = pragma.parse(&pragma_info, parser, shared)? {
                    list.push(handler);
                }
            }
        }
        if list.is_empty() {
            return Ok(None);
        }
        Ok(Some(Arc::new(PragmaKeywordValidator::new(list))))
    }
}
