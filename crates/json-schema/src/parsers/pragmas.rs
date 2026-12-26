//! The pragma parsers: `cast`, `globals`, `maxErrors` and `slots`.
//!
//! Upstream: opis/json-schema src/Parsers/Pragmas/CastPragmaParser.php
//! Upstream: opis/json-schema src/Parsers/Pragmas/GlobalsPragmaParser.php
//! Upstream: opis/json-schema src/Parsers/Pragmas/MaxErrorsPragmaParser.php
//! Upstream: opis/json-schema src/Parsers/Pragmas/SlotsPragmaParser.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Value;

use super::{
    ParseResult, PragmaParser, SchemaParser, Shared, create_variables, pragma_exception,
    pragma_exists, pragma_value,
};
use crate::info::SchemaInfo;
use crate::pragmas::{CastPragma, GlobalsPragma, MaxErrorsPragma, SlotsPragma};
use crate::schema::Pragma;
use crate::validation_context::SlotValue;
use crate::{helper, php};

macro_rules! pragma_parser {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $name {
            pragma: String,
        }

        impl $name {
            /// `new ...($pragma)`.
            pub fn new(pragma: impl Into<String>) -> Self {
                Self { pragma: pragma.into() }
            }
        }
    };
}

pragma_parser!(
    /// `CastPragmaParser`.
    CastPragmaParser
);

impl PragmaParser for CastPragmaParser {
    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<Arc<dyn Pragma>> {
        if !pragma_exists(info, &self.pragma) {
            return Ok(None);
        }
        match pragma_value(info, &self.pragma) {
            Value::String(t) if helper::is_valid_json_type(&php::text(t.as_bytes())) => {
                Ok(Some(Arc::new(CastPragma::new(php::text(t.as_bytes())))))
            }
            _ => Err(pragma_exception(
                "Pragma {pragma} must contain a valid json type name",
                info,
                &self.pragma,
            )),
        }
    }
}

pragma_parser!(
    /// `GlobalsPragmaParser`.
    GlobalsPragmaParser
);

impl PragmaParser for GlobalsPragmaParser {
    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<Arc<dyn Pragma>> {
        if !parser.option("allowGlobals").is_truthy() || !pragma_exists(info, &self.pragma) {
            return Ok(None);
        }
        let value = pragma_value(info, &self.pragma);
        if !php::is_object(&value) {
            return Err(pragma_exception(
                "Pragma {pragma} must be an object",
                info,
                &self.pragma,
            ));
        }
        let vars = php::object_vars(&value);
        if vars.is_empty() {
            return Ok(None);
        }
        Ok(Some(Arc::new(GlobalsPragma::new(create_variables(
            parser,
            Value::Array(vars),
        )))))
    }
}

pragma_parser!(
    /// `MaxErrorsPragmaParser`.
    MaxErrorsPragmaParser
);

impl PragmaParser for MaxErrorsPragmaParser {
    fn parse(
        &self,
        info: &SchemaInfo,
        _parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<Arc<dyn Pragma>> {
        if !pragma_exists(info, &self.pragma) {
            return Ok(None);
        }
        match pragma_value(info, &self.pragma) {
            Value::Int(n) => Ok(Some(Arc::new(MaxErrorsPragma::new(n)))),
            _ => Err(pragma_exception(
                "Pragma {pragma} must be an integer",
                info,
                &self.pragma,
            )),
        }
    }
}

pragma_parser!(
    /// `SlotsPragmaParser`.
    SlotsPragmaParser
);

impl PragmaParser for SlotsPragmaParser {
    fn parse(
        &self,
        info: &SchemaInfo,
        parser: &SchemaParser,
        _shared: &mut Shared,
    ) -> ParseResult<Arc<dyn Pragma>> {
        if !parser.option("allowSlots").is_truthy() || !pragma_exists(info, &self.pragma) {
            return Ok(None);
        }
        let value = pragma_value(info, &self.pragma);
        if !php::is_object(&value) {
            return Err(pragma_exception(
                "Pragma {pragma} must be an object",
                info,
                &self.pragma,
            ));
        }
        let mut list = Vec::new();
        for (name, slot) in php::object_vars(&value).iter() {
            match slot {
                Value::Null => {}
                Value::Bool(_) => {
                    let mut path = info.path().to_vec();
                    path.push(Key::from(self.pragma.as_str()));
                    path.push(name.clone());
                    let schema = parser.parse_schema(SchemaInfo::new(
                        slot.clone(),
                        None,
                        info.base().cloned(),
                        info.root().cloned(),
                        path,
                        Some(
                            info.draft()
                                .map_or_else(|| parser.default_draft_version(), str::to_owned),
                        ),
                    ));
                    list.push((name.clone(), SlotValue::Schema(schema)));
                }
                Value::String(s) => {
                    list.push((name.clone(), SlotValue::Name(php::text(s.as_bytes()))));
                }
                Value::Object(_) => list.push((name.clone(), SlotValue::Object(slot.clone()))),
                _ => {
                    return Err(pragma_exception(
                        &format!(
                            "Pragma {{pragma}} contains invalid value for slot {}",
                            php::text(&name.bytes())
                        ),
                        info,
                        &self.pragma,
                    ));
                }
            }
        }
        if list.is_empty() {
            return Ok(None);
        }
        Ok(Some(Arc::new(SlotsPragma::new(list))))
    }
}
