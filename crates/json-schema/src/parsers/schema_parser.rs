//! `SchemaParser`: options, resolvers and drafts, and the parse of a
//! schema into its keywords.
//!
//! Upstream: opis/json-schema src/Parsers/SchemaParser.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::{Arc, LazyLock, RwLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::array::PhpArray;
use php2rs_compatibility_tools::value::value::Value;

use super::{
    Draft, KeywordParser, Shared, TYPE_AFTER, TYPE_AFTER_REF, TYPE_APPEND, TYPE_BEFORE,
    TYPE_PREPEND, Vocabulary, drafts,
};
use crate::exceptions::{Error, SchemaException};
use crate::info::SchemaInfo;
use crate::php;
use crate::resolvers::{
    ContentEncodingResolver, ContentMediaTypeResolver, FilterResolver, FormatResolver,
};
use crate::schema::SchemaRef;
use crate::schemas::{self, BooleanSchema, EmptySchema, ExceptionSchema, KeywordRef, ObjectSchema};
use crate::uri::{self, Uri};

/// `SchemaParser::DRAFT_REGEX`.
static DRAFT_REGEX: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br"~^https?://json-schema\.org/draft(?:/|-)(\d[0-9-]*\d)/schema#?\z~i").ok()
});

/// `SchemaParser::ANCHOR_REGEX`.
static ANCHOR_REGEX: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"/^[a-z][a-z0-9\-.:_]*/i").ok());

/// `SchemaParser::DEFAULT_DRAFT`.
pub const DEFAULT_DRAFT: &str = "2020-12";

/// `SchemaParser::DEFAULT_OPTIONS`.
pub fn default_options() -> PhpArray {
    let mut options = PhpArray::new();
    for name in [
        "allowFilters",
        "allowFormats",
        "allowMappers",
        "allowTemplates",
        "allowGlobals",
        "allowDefaults",
        "allowSlots",
        "allowKeywordValidators",
        "allowPragmas",
        "allowDataKeyword",
    ] {
        options.insert(name, Value::Bool(true));
    }
    options.insert("allowKeywordsAlongsideRef", Value::Bool(false));
    options.insert("allowUnevaluated", Value::Bool(true));
    options.insert("allowRelativeJsonPointerInRef", Value::Bool(true));
    options.insert("allowExclusiveMinMaxAsBool", Value::Bool(true));
    options.insert("keepDependenciesKeyword", Value::Bool(true));
    options.insert("keepAdditionalItemsKeyword", Value::Bool(true));
    options.insert(
        "decodeContent",
        Value::Array(PhpArray::list([Value::from("06"), Value::from("07")])),
    );
    options.insert("defaultDraft", Value::from(DEFAULT_DRAFT));
    options.insert("varRefKey", Value::from("$ref"));
    options.insert("varEachKey", Value::from("$each"));
    options.insert("varDefaultKey", Value::from("default"));
    options
}

/// The resolvers a parser holds (`$resolvers`).
#[derive(Debug, Clone)]
pub struct Resolvers {
    /// `format`.
    pub format: Option<Arc<FormatResolver>>,
    /// `contentEncoding`.
    pub content_encoding: Option<Arc<ContentEncodingResolver>>,
    /// `contentMediaType`.
    pub content_media_type: Option<Arc<ContentMediaTypeResolver>>,
    /// `$filters`.
    pub filters: Option<Arc<FilterResolver>>,
}

impl Default for Resolvers {
    /// `getResolvers([])`: a new resolver of each kind.
    fn default() -> Self {
        Self {
            format: Some(Arc::new(FormatResolver::new())),
            content_encoding: Some(Arc::new(ContentEncodingResolver::default())),
            content_media_type: Some(Arc::new(ContentMediaTypeResolver::default())),
            filters: Some(Arc::new(FilterResolver::default())),
        }
    }
}

/// `SchemaParser`.
#[derive(Debug)]
pub struct SchemaParser {
    options: RwLock<PhpArray>,
    resolvers: RwLock<Resolvers>,
    drafts: RwLock<Vec<(String, Arc<Draft>)>>,
}

impl Default for SchemaParser {
    fn default() -> Self {
        Self::new(Resolvers::default(), PhpArray::new(), None)
    }
}

impl SchemaParser {
    /// `new SchemaParser($resolvers, $options, $extraVocabulary)`: the
    /// options are added to the defaults; the extra vocabulary is the
    /// default one when `None`.
    pub fn new(
        resolvers: Resolvers,
        options: PhpArray,
        extra_vocabulary: Option<Vocabulary>,
    ) -> Self {
        let mut all = options;
        all.union(&default_options());
        let extra = extra_vocabulary
            .unwrap_or_else(|| Vocabulary::default_vocabulary(Vec::new(), Vec::new(), Vec::new()));
        let drafts = vec![
            ("06".to_owned(), Arc::new(drafts::draft06(Some(&extra)))),
            ("07".to_owned(), Arc::new(drafts::draft07(Some(&extra)))),
            (
                "2019-09".to_owned(),
                Arc::new(drafts::draft201909(Some(&extra))),
            ),
            (
                "2020-12".to_owned(),
                Arc::new(drafts::draft202012(Some(&extra))),
            ),
        ];
        Self {
            options: RwLock::new(all),
            resolvers: RwLock::new(resolvers),
            drafts: RwLock::new(drafts),
        }
    }

    /// `option($name)`: `null` when not set.
    pub fn option(&self, name: &str) -> Value {
        self.options
            .read()
            .ok()
            .and_then(|o| o.get(&name.into()).cloned())
            .unwrap_or_default()
    }

    /// `option($name, $default)`: `$default` when not set or `null`.
    pub fn option_or(&self, name: &str, default: Value) -> Value {
        match self.option(name) {
            Value::Null => default,
            value => value,
        }
    }

    /// `setOption($name, $value)`.
    pub fn set_option(&self, name: &str, value: Value) -> &Self {
        if let Ok(mut options) = self.options.write() {
            options.insert(name, value);
        }
        self
    }

    /// `getOptions()`.
    pub fn options(&self) -> PhpArray {
        self.options.read().map_or_default(|o| o.clone())
    }

    fn resolvers(&self) -> Resolvers {
        self.resolvers.read().map_or_else(
            |_| Resolvers {
                format: None,
                content_encoding: None,
                content_media_type: None,
                filters: None,
            },
            |r| r.clone(),
        )
    }

    /// `getFilterResolver()`.
    pub fn filter_resolver(&self) -> Option<Arc<FilterResolver>> {
        self.resolvers().filters
    }

    /// `setFilterResolver($resolver)`.
    pub fn set_filter_resolver(&self, resolver: Option<Arc<FilterResolver>>) -> &Self {
        if let Ok(mut r) = self.resolvers.write() {
            r.filters = resolver;
        }
        self
    }

    /// `getFormatResolver()`.
    pub fn format_resolver(&self) -> Option<Arc<FormatResolver>> {
        self.resolvers().format
    }

    /// `setFormatResolver($resolver)`.
    pub fn set_format_resolver(&self, resolver: Option<Arc<FormatResolver>>) -> &Self {
        if let Ok(mut r) = self.resolvers.write() {
            r.format = resolver;
        }
        self
    }

    /// `getContentEncodingResolver()`.
    pub fn content_encoding_resolver(&self) -> Option<Arc<ContentEncodingResolver>> {
        self.resolvers().content_encoding
    }

    /// `setContentEncodingResolver($resolver)`.
    pub fn set_content_encoding_resolver(
        &self,
        resolver: Option<Arc<ContentEncodingResolver>>,
    ) -> &Self {
        if let Ok(mut r) = self.resolvers.write() {
            r.content_encoding = resolver;
        }
        self
    }

    /// `getMediaTypeResolver()`.
    pub fn media_type_resolver(&self) -> Option<Arc<ContentMediaTypeResolver>> {
        self.resolvers().content_media_type
    }

    /// `setMediaTypeResolver($resolver)`.
    pub fn set_media_type_resolver(
        &self,
        resolver: Option<Arc<ContentMediaTypeResolver>>,
    ) -> &Self {
        if let Ok(mut r) = self.resolvers.write() {
            r.content_media_type = resolver;
        }
        self
    }

    /// `defaultDraftVersion()`.
    pub fn default_draft_version(&self) -> String {
        match self.option("defaultDraft") {
            Value::Null => DEFAULT_DRAFT.to_owned(),
            other => php::text(php::string_of(&other).as_bytes()),
        }
    }

    /// `setDefaultDraftVersion($draft)`.
    pub fn set_default_draft_version(&self, draft: &str) -> &Self {
        self.set_option("defaultDraft", Value::from(draft))
    }

    /// `parseDraftVersion($schema)`.
    pub fn parse_draft_version(schema: &str) -> Option<String> {
        let groups = php::preg_match_groups(DRAFT_REGEX.as_ref()?, schema.as_bytes())?;
        groups.get(1).map(|g| php::text(g))
    }

    /// `parseId($schema)`.
    pub fn parse_id(schema: &Value) -> Option<String> {
        match php::get(schema, "$id") {
            Value::String(id) if php::has_property(schema, "$id") => Some(php::text(id.as_bytes())),
            _ => None,
        }
    }

    /// `parseAnchor($schema, $draft)`.
    pub fn parse_anchor(&self, schema: &Value, draft: &str) -> Option<String> {
        if !php::has_property(schema, "$anchor")
            || !self.draft(draft).is_some_and(|d| d.supports_anchor_id())
        {
            return None;
        }
        let Value::String(anchor) = php::get(schema, "$anchor") else {
            return None;
        };
        let matches = ANCHOR_REGEX
            .as_ref()
            .is_some_and(|r| r.is_match(anchor.as_bytes()).unwrap_or(false));
        matches.then(|| php::text(anchor.as_bytes()))
    }

    /// `parseSchemaDraft($schema)`.
    pub fn parse_schema_draft(schema: &Value) -> Option<String> {
        match php::get(schema, "$schema") {
            Value::String(s) if php::has_property(schema, "$schema") => {
                Self::parse_draft_version(&php::text(s.as_bytes()))
            }
            _ => None,
        }
    }

    /// `parseRootSchema($schema, $id, $handle_id, $handle_object,
    /// $draft)`.
    pub fn parse_root_schema(
        &self,
        schema: &Value,
        id: Uri,
        handle_id: impl FnOnce(&Uri) -> Result<Option<SchemaRef>, Error>,
        handle_object: impl FnOnce(&Value, &Uri, &str) -> Result<Option<SchemaRef>, Error>,
        draft: Option<&str>,
    ) -> Result<Option<SchemaRef>, Error> {
        let mut id = Some(id);
        let existent = php::has_property(schema, "$id");
        if existent {
            id = match php::get(schema, "$id") {
                Value::String(s) => uri::parse(&php::text(s.as_bytes()), true),
                _ => None,
            };
        }
        let Some(mut id) = id else {
            return Err(SchemaException::parse(
                "Root schema id must be an URI",
                Some(SchemaInfo::new(
                    schema.clone(),
                    None,
                    None,
                    None,
                    Vec::new(),
                    None,
                )),
            )
            .into());
        };
        if id.fragment().is_none() {
            id = uri::merge(&id, None::<&Uri>, true).unwrap_or(id);
        }
        let info = || {
            SchemaInfo::new(
                schema.clone(),
                Some(id.clone()),
                None,
                None,
                Vec::new(),
                None,
            )
        };
        if !id.is_absolute() {
            return Err(SchemaException::parse(
                "Root schema id must be an absolute URI",
                Some(info()),
            )
            .into());
        }
        if id.fragment() != Some("") {
            return Err(SchemaException::parse(
                "Root schema id must have an empty fragment or none",
                Some(info()),
            )
            .into());
        }

        // Check if id exists
        if let Some(resolved) = handle_id(&id)? {
            return Ok(Some(resolved));
        }

        let draft = if php::has_property(schema, "$schema") {
            let Value::String(s) = php::get(schema, "$schema") else {
                return Err(
                    SchemaException::parse("Schema draft must be a string", Some(info())).into(),
                );
            };
            Self::parse_draft_version(&php::text(s.as_bytes()))
        } else {
            draft.map(str::to_owned)
        };
        let draft = draft.unwrap_or_else(|| self.default_draft_version());

        let id_key = "$id".into();
        if !existent {
            php::set_property(schema, &id_key, Value::from(id.to_string()));
        }
        let resolved = handle_object(schema, &id, &draft);
        if !existent {
            php::unset_property(schema, &id_key);
        }
        resolved
    }

    /// `parseSchema($info)`: a boolean schema, or the object's schema (an
    /// `ExceptionSchema` when it does not parse).
    pub fn parse_schema(&self, info: SchemaInfo) -> SchemaRef {
        if info.is_boolean() {
            return Arc::new(BooleanSchema::new(info));
        }
        match self.parse_schema_object(&info) {
            Ok(schema) => schema,
            Err(exception) => Arc::new(ExceptionSchema::new(info, exception)),
        }
    }

    /// `draft($version)`.
    pub fn draft(&self, version: &str) -> Option<Arc<Draft>> {
        self.drafts
            .read()
            .ok()?
            .iter()
            .find(|(v, _)| v == version)
            .map(|(_, d)| Arc::clone(d))
    }

    /// `addDraft($draft)`.
    pub fn add_draft(&self, draft: Draft) -> &Self {
        if let Ok(mut drafts) = self.drafts.write() {
            let version = draft.version().to_owned();
            let draft = Arc::new(draft);
            if let Some(slot) = drafts.iter_mut().find(|(v, _)| *v == version) {
                slot.1 = draft;
            } else {
                drafts.push((version, draft));
            }
        }
        self
    }

    /// `supportedDrafts()`.
    pub fn supported_drafts(&self) -> Vec<String> {
        self.drafts
            .read()
            .map_or_default(|d| d.iter().map(|(v, _)| v.clone()).collect())
    }

    /// `parseSchemaObject($info)`.
    fn parse_schema_object(&self, info: &SchemaInfo) -> Result<SchemaRef, SchemaException> {
        let draft_version = info.draft().unwrap_or("");
        let Some(draft) = self.draft(draft_version) else {
            return Err(SchemaException::parse(
                format!("Unsupported draft-{draft_version}"),
                Some(info.clone()),
            ));
        };
        let schema = info.data();

        // Check id
        if php::has_property(schema, "$id") && !info.id().is_some_and(Uri::is_absolute) {
            return Err(SchemaException::parse(
                "Schema id must be a valid URI",
                Some(info.clone()),
            ));
        }

        let mut has_ref = php::has_property(schema, "$ref");
        if has_ref
            && (self.option("allowKeywordsAlongsideRef").is_truthy()
                || draft.allow_keywords_alongside_ref())
        {
            has_ref = false;
        }

        let mut shared = Shared::default();
        let mut keyword_validators = Vec::new();
        if self.option("allowKeywordValidators").is_truthy() {
            for parser in draft.vocabulary().keyword_validators() {
                if let Some(validator) = parser.parse(info, self, &mut shared)? {
                    keyword_validators.push(validator);
                }
            }
        }
        self.parse_schema_keywords(
            info,
            keyword_validators,
            draft.vocabulary().keywords(),
            &mut shared,
            has_ref,
        )
    }

    /// `parseSchemaKeywords($info, $keywordValidator, $parsers, $shared,
    /// $hasRef)`.
    fn parse_schema_keywords(
        &self,
        info: &SchemaInfo,
        keyword_validators: Vec<schemas::KeywordValidatorRef>,
        parsers: &[Arc<dyn KeywordParser>],
        shared: &mut Shared,
        has_ref: bool,
    ) -> Result<SchemaRef, SchemaException> {
        let mut prepend: Vec<KeywordRef> = Vec::new();
        let mut append: Vec<KeywordRef> = Vec::new();
        let mut before: Vec<KeywordRef> = Vec::new();
        let mut after: Vec<KeywordRef> = Vec::new();
        let mut reference: Vec<KeywordRef> = Vec::new();
        let mut types: Vec<(String, Vec<KeywordRef>)> = Vec::new();

        for parser in parsers {
            let k_type = parser.type_();
            if has_ref && ![TYPE_APPEND, TYPE_AFTER_REF, TYPE_PREPEND].contains(&k_type) {
                continue;
            }
            let Some(keyword) = parser.parse(info, self, shared)? else {
                continue;
            };
            match k_type {
                TYPE_PREPEND => prepend.push(keyword),
                TYPE_APPEND => append.push(keyword),
                TYPE_BEFORE => before.push(keyword),
                TYPE_AFTER => after.push(keyword),
                TYPE_AFTER_REF => reference.push(keyword),
                other => {
                    if let Some(slot) = types.iter_mut().find(|(t, _)| t == other) {
                        slot.1.push(keyword);
                    } else {
                        types.push((other.to_owned(), vec![keyword]));
                    }
                }
            }
        }

        prepend.extend(before);
        let before = prepend;
        after.extend(reference);
        after.extend(append);

        if types.is_empty() && before.is_empty() && after.is_empty() {
            return Ok(Arc::new(EmptySchema::new(info.clone(), keyword_validators)));
        }
        Ok(Arc::new(ObjectSchema::new(
            info.clone(),
            keyword_validators,
            (!types.is_empty()).then_some(types),
            (!before.is_empty()).then_some(before),
            (!after.is_empty()).then_some(after),
        )))
    }
}
