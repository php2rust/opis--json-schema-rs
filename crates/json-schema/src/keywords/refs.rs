//! The reference keywords: `$ref` to a URI, a JSON pointer or a URI
//! template, and `$recursiveRef` / `$dynamicRef`.
//!
//! Upstream: opis/json-schema src/Keywords/AbstractRefKeyword.php
//! Upstream: opis/json-schema src/Keywords/URIRefKeyword.php
//! Upstream: opis/json-schema src/Keywords/PointerRefKeyword.php
//! Upstream: opis/json-schema src/Keywords/TemplateRefKeyword.php
//! Upstream: opis/json-schema src/Keywords/RecursiveRefKeyword.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::{Thrown, Value};
use php2rs_opis_uri::{TemplateError, UriTemplate};

use super::{args, error};
use crate::exceptions::{Error, SchemaException, UnresolvedKind};
use crate::json_pointer::{self, JsonPointer};
use crate::php;
use crate::schema::{Keyword, SchemaRef, SchemaValidate, Validation, Variables};
use crate::schema_loader::SchemaLoader;
use crate::uri::{self, Uri};
use crate::validation_context::{SlotValue, ValidationContext, to_array};

/// What every reference keyword has: the `$map`, `$globals` and
/// `$inject` values and the keyword name (`AbstractRefKeyword`).
#[derive(Debug)]
pub struct RefOptions {
    /// `$map`.
    pub mapper: Option<Arc<dyn Variables>>,
    /// `$globals`.
    pub globals: Option<Arc<dyn Variables>>,
    /// `$inject`.
    pub slots: Option<Vec<(Key, SlotValue)>>,
    /// `$ref`, `$recursiveRef` or `$dynamicRef`.
    pub keyword: String,
}

impl RefOptions {
    /// `AbstractRefKeyword::validate()`: the error of `do_validate`
    /// wrapped in the keyword's error, with the URI of the last schema
    /// it validated against.
    fn validate(
        &self,
        context: &mut ValidationContext,
        schema: &SchemaRef,
        do_validate: impl FnOnce(&mut ValidationContext) -> Result<(Validation, Option<Uri>), Error>,
    ) -> Validation {
        let (result, uri) = do_validate(context)?;
        if let Some(e) = result? {
            return Ok(Some(error(
                schema,
                context,
                &self.keyword,
                "The data must match {keyword}",
                args([
                    ("keyword", Value::from(self.keyword.as_str())),
                    ("uri", Value::from(uri.map_or_default(|u| u.to_string()))),
                ]),
                vec![e],
            )));
        }
        Ok(None)
    }

    /// `createContext($context, $schema)` and the validation of `target`
    /// in it.
    fn validate_in_new_context(
        &self,
        context: &mut ValidationContext,
        schema: &SchemaRef,
        target: &SchemaRef,
    ) -> Validation {
        let frame = context.create(
            Arc::clone(schema),
            self.mapper.as_deref(),
            self.globals.as_deref(),
            self.slots.clone(),
        )?;
        context.with_frame(frame, |c| target.validate(c))
    }
}

/// `setLastRefSchema($schema)`: the id of the schema, or its path as a
/// fragment of its base.
fn last_ref_uri(schema: &SchemaRef) -> Option<Uri> {
    let info = schema.info();
    if let Some(id) = info.id() {
        return Some(id.clone());
    }
    uri::merge(
        json_pointer::path_to_fragment(info.path()).as_str(),
        info.id_base_root(),
        false,
    )
}

/// The `UnresolvedReferenceException` for `reference`.
fn unresolved(reference: String, context: &mut ValidationContext, schema: &SchemaRef) -> Error {
    let data = context.data_info();
    SchemaException::unresolved(
        UnresolvedKind::Reference(reference),
        Arc::clone(schema),
        data,
    )
    .into()
}

/// `resolvePointer($repo, $pointer, $base, $path)`.
fn resolve_pointer(
    repo: &SchemaLoader,
    pointer: &JsonPointer,
    base: Option<&Uri>,
    path: Option<&[Key]>,
) -> Result<Option<SchemaRef>, Error> {
    let path = if pointer.is_absolute() {
        pointer.to_string()
    } else {
        if pointer.has_fragment() {
            return Ok(None);
        }
        let path = path.filter(|p| !p.is_empty()).map_or_else(
            || Some(pointer.path().to_vec()),
            |path| pointer.absolute_path(path),
        );
        let Some(path) = path else {
            return Ok(None);
        };
        json_pointer::path_to_string(&path)
    };
    let Some(id) = uri::merge(format!("#{path}").as_str(), base, false) else {
        return Ok(None);
    };
    repo.load_schema_by_id(&id)
}

/// A schema resolved once.
#[derive(Debug, Default)]
struct Resolved(OnceLock<Option<SchemaRef>>);

impl Resolved {
    fn get_or_try(
        &self,
        f: impl FnOnce() -> Result<Option<SchemaRef>, Error>,
    ) -> Result<Option<SchemaRef>, Error> {
        if let Some(resolved) = self.0.get() {
            return Ok(resolved.clone());
        }
        let resolved = f()?;
        Ok(self.0.get_or_init(|| resolved).clone())
    }
}

/// `URIRefKeyword`.
#[derive(Debug)]
pub struct UriRefKeyword {
    options: RefOptions,
    uri: Uri,
    resolved: Resolved,
}

impl UriRefKeyword {
    /// `new URIRefKeyword($uri, $mapper, $globals, $slots, $keyword)`.
    pub fn new(uri: Uri, options: RefOptions) -> Self {
        Self {
            options,
            uri,
            resolved: Resolved::default(),
        }
    }
}

impl Keyword for UriRefKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        self.options.validate(context, schema, |context| {
            let resolved = self
                .resolved
                .get_or_try(|| context.loader().load_schema_by_id(&self.uri))?;
            let Some(resolved) = resolved else {
                return Err(unresolved(self.uri.to_string(), context, schema));
            };
            let uri = last_ref_uri(&resolved);
            Ok((
                self.options
                    .validate_in_new_context(context, schema, &resolved),
                uri,
            ))
        })
    }
}

/// `PointerRefKeyword`.
#[derive(Debug)]
pub struct PointerRefKeyword {
    options: RefOptions,
    pointer: JsonPointer,
    resolved: Resolved,
}

impl PointerRefKeyword {
    /// `new PointerRefKeyword($pointer, $mapper, $globals, $slots,
    /// $keyword)`.
    pub fn new(pointer: JsonPointer, options: RefOptions) -> Self {
        Self {
            options,
            pointer,
            resolved: Resolved::default(),
        }
    }
}

impl Keyword for PointerRefKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        self.options.validate(context, schema, |context| {
            let resolved = self.resolved.get_or_try(|| {
                let info = schema.info();
                resolve_pointer(
                    context.loader(),
                    &self.pointer,
                    info.id_base_root(),
                    Some(info.path()),
                )
            })?;
            let Some(resolved) = resolved else {
                return Err(unresolved(self.pointer.to_string(), context, schema));
            };
            Ok((
                self.options
                    .validate_in_new_context(context, schema, &resolved),
                None,
            ))
        })
    }
}

/// `TemplateRefKeyword`.
#[derive(Debug)]
pub struct TemplateRefKeyword {
    options: RefOptions,
    template: UriTemplate,
    vars: Option<Arc<dyn Variables>>,
    cached: Mutex<Vec<(String, Option<SchemaRef>)>>,
    allow_relative_json_pointer_in_ref: bool,
}

impl TemplateRefKeyword {
    /// `new TemplateRefKeyword($template, $vars, $mapper, $globals,
    /// $slots, $keyword, $allowRelativeJsonPointerInRef)`.
    pub fn new(
        template: UriTemplate,
        vars: Option<Arc<dyn Variables>>,
        options: RefOptions,
        allow_relative_json_pointer_in_ref: bool,
    ) -> Self {
        Self {
            options,
            template,
            vars,
            cached: Mutex::new(Vec::new()),
            allow_relative_json_pointer_in_ref,
        }
    }

    /// `resolveRef($ref, $repo, $schema)`.
    fn resolve_ref(
        &self,
        reference: &str,
        repo: &SchemaLoader,
        schema: &SchemaRef,
    ) -> Result<Option<SchemaRef>, Error> {
        if reference.is_empty() {
            return Ok(None);
        }
        let base = schema.info().id_base_root();
        if reference == "#" {
            return base.map_or_else(|| Ok(None), |base| repo.load_schema_by_id(base));
        }
        if let Some(fragment) = reference.strip_prefix('#') {
            if let Some(pointer) = JsonPointer::parse(fragment, true)
                && pointer.is_absolute()
            {
                return resolve_pointer(repo, &pointer, base, None);
            }
        } else if self.allow_relative_json_pointer_in_ref
            && let Some(pointer) = JsonPointer::parse(reference, true)
            && pointer.is_relative()
        {
            return resolve_pointer(repo, &pointer, base, Some(schema.info().path()));
        }
        match uri::merge(reference, base, true) {
            Some(id) if id.is_absolute() => repo.load_schema_by_id(&id),
            _ => Ok(None),
        }
    }
}

/// What `UriTemplate::resolve()` throws.
fn template_error(error: &TemplateError) -> Error {
    let class = match error {
        TemplateError::Type(_) => "TypeError",
        TemplateError::Cast(_) => "Error",
        TemplateError::Unicode(e) => e.class(),
    };
    Error::Thrown(Thrown::new(class, error.message(), 0))
}

impl Keyword for TemplateRefKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        self.options.validate(context, schema, |context| {
            let vars = self.vars.as_ref().map_or_else(
                || context.globals().clone(),
                |vars| {
                    let mut resolved =
                        to_array(vars.resolve(context.root_data(), context.current_data_path()));
                    resolved.union(context.globals());
                    resolved
                },
            );
            let reference = self
                .template
                .resolve(&vars)
                .map_err(|e| template_error(&e))?;
            let cached = self.cached.lock().ok().and_then(|c| {
                c.iter()
                    .find(|(k, _)| *k == reference)
                    .map(|(_, s)| s.clone())
            });
            let resolved = if let Some(resolved) = cached {
                resolved
            } else {
                let resolved = self.resolve_ref(&reference, context.loader(), schema)?;
                if let Ok(mut cache) = self.cached.lock() {
                    cache.push((reference.clone(), resolved.clone()));
                }
                resolved
            };
            let Some(resolved) = resolved else {
                return Err(unresolved(reference, context, schema));
            };
            Ok((
                self.options
                    .validate_in_new_context(context, schema, &resolved),
                None,
            ))
        })
    }
}

/// `RecursiveRefKeyword` (`$recursiveRef` and `$dynamicRef`).
#[derive(Debug)]
pub struct RecursiveRefKeyword {
    options: RefOptions,
    uri: Uri,
    resolved: Resolved,
    anchor: String,
    anchor_value: Value,
}

impl RecursiveRefKeyword {
    /// `new RecursiveRefKeyword($uri, $mapper, $globals, $slots,
    /// $keyword, $anchor, $anchorValue)`.
    pub fn new(
        uri: Uri,
        options: RefOptions,
        anchor: impl Into<String>,
        anchor_value: Value,
    ) -> Self {
        Self {
            options,
            uri,
            resolved: Resolved::default(),
            anchor: anchor.into(),
            anchor_value,
        }
    }

    /// `hasRecursiveAnchor($schema)`.
    fn has_recursive_anchor(&self, schema: Option<&SchemaRef>) -> bool {
        let Some(schema) = schema else {
            return false;
        };
        let info = schema.info();
        if !info.is_object() {
            return false;
        }
        let data = info.data();
        if !php::has_property(data, &self.anchor) {
            return false;
        }
        php::get(data, &self.anchor).identical(&self.anchor_value)
    }

    /// `resolveSchema($context)`.
    fn resolve_schema(&self, context: &ValidationContext) -> Result<Option<SchemaRef>, Error> {
        let mut ok = None;
        let loader = context.loader();
        let mut depth = 0;
        while let Some(sender) = context.ancestor_sender(depth) {
            let Some(mut sender) = sender.cloned() else {
                break;
            };
            if !self.has_recursive_anchor(Some(&sender)) {
                if sender.info().id().is_some() {
                    // id without recursiveAnchor
                    break;
                }
                let root = match sender.info().root() {
                    Some(root) => loader.load_schema_by_id(root)?,
                    None => None,
                };
                match root {
                    Some(root) if self.has_recursive_anchor(Some(&root)) => sender = root,
                    // root without recursiveAnchor
                    _ => break,
                }
            }
            if sender.info().id().is_some() {
                // id with recursiveAnchor
                ok = Some(sender);
            } else {
                // root with recursiveAnchor
                ok = match sender.info().root() {
                    Some(root) => loader.load_schema_by_id(root)?,
                    None => None,
                };
            }
            depth += 1;
        }
        Ok(ok)
    }
}

impl Keyword for RecursiveRefKeyword {
    fn validate(&self, context: &mut ValidationContext, schema: &SchemaRef) -> Validation {
        self.options.validate(context, schema, |context| {
            let resolved = self
                .resolved
                .get_or_try(|| context.loader().load_schema_by_id(&self.uri))?;
            let Some(resolved) = resolved else {
                return Err(unresolved(self.uri.to_string(), context, schema));
            };
            let target = if self.has_recursive_anchor(Some(&resolved)) {
                self.resolve_schema(context)?.unwrap_or(resolved)
            } else {
                resolved
            };
            let uri = last_ref_uri(&target);
            Ok((
                self.options
                    .validate_in_new_context(context, schema, &target),
                uri,
            ))
        })
    }
}
