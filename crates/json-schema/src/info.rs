//! `Opis\JsonSchema\Info\DataInfo` (the data an error is about) and
//! `Opis\JsonSchema\Info\SchemaInfo` (a schema's data, id, base, root,
//! path and draft).
//!
//! Upstream: opis/json-schema src/Info/DataInfo.php
//! Upstream: opis/json-schema src/Info/SchemaInfo.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Value;

use crate::uri::Uri;

/// `DataInfo`.
#[derive(Debug, Clone)]
pub struct DataInfo {
    value: Value,
    type_: Option<String>,
    root: Value,
    path: Vec<Key>,
    parent: Option<Box<Self>>,
}

impl DataInfo {
    /// `new DataInfo($value, $type, $root, $path, $parent)`.
    pub const fn new(
        value: Value,
        type_: Option<String>,
        root: Value,
        path: Vec<Key>,
        parent: Option<Box<Self>>,
    ) -> Self {
        Self {
            value,
            type_,
            root,
            path,
            parent,
        }
    }

    /// `value()`.
    pub const fn value(&self) -> &Value {
        &self.value
    }

    /// `type()`.
    pub fn type_(&self) -> Option<&str> {
        self.type_.as_deref()
    }

    /// `root()`.
    pub const fn root(&self) -> &Value {
        &self.root
    }

    /// `path()`.
    pub fn path(&self) -> &[Key] {
        &self.path
    }

    /// `parent()`.
    pub fn parent(&self) -> Option<&Self> {
        self.parent.as_deref()
    }

    /// `fullPath()`.
    pub fn full_path(&self) -> Vec<Key> {
        self.parent.as_ref().map_or_else(
            || self.path.clone(),
            |parent| {
                let mut path = parent.full_path();
                path.extend(self.path.iter().cloned());
                path
            },
        )
    }
}

/// `SchemaInfo`.
#[derive(Debug, Clone)]
pub struct SchemaInfo {
    data: Value,
    id: Option<Uri>,
    root: Option<Uri>,
    base: Option<Uri>,
    path: Vec<Key>,
    draft: Option<String>,
}

impl SchemaInfo {
    /// `new SchemaInfo($data, $id, $base, $root, $path, $draft)`: a root
    /// equal to the id is dropped, and the base with it.
    pub fn new(
        data: Value,
        id: Option<Uri>,
        base: Option<Uri>,
        root: Option<Uri>,
        path: Vec<Key>,
        draft: Option<String>,
    ) -> Self {
        let same = match (&root, &id) {
            (None, None) => true,
            (Some(root), Some(id)) => root.to_string() == id.to_string(),
            // (string) null === ""
            (Some(root), None) => root.to_string().is_empty(),
            (None, Some(id)) => id.to_string().is_empty(),
        };
        let root = if same { None } else { root };
        let base = if root.is_none() { None } else { base };
        Self {
            data,
            id,
            root,
            base,
            path,
            draft,
        }
    }

    /// `id()`.
    pub const fn id(&self) -> Option<&Uri> {
        self.id.as_ref()
    }

    /// `root()`.
    pub const fn root(&self) -> Option<&Uri> {
        self.root.as_ref()
    }

    /// `base()`.
    pub const fn base(&self) -> Option<&Uri> {
        self.base.as_ref()
    }

    /// `draft()`.
    pub fn draft(&self) -> Option<&str> {
        self.draft.as_deref()
    }

    /// `data()`.
    pub const fn data(&self) -> &Value {
        &self.data
    }

    /// `path()`.
    pub fn path(&self) -> &[Key] {
        &self.path
    }

    /// `idBaseRoot()`.
    pub fn id_base_root(&self) -> Option<&Uri> {
        self.id
            .as_ref()
            .or(self.base.as_ref())
            .or(self.root.as_ref())
    }

    /// `isBoolean()`.
    pub const fn is_boolean(&self) -> bool {
        matches!(self.data, Value::Bool(_))
    }

    /// `isObject()`.
    pub const fn is_object(&self) -> bool {
        matches!(self.data, Value::Object(_))
    }

    /// `isDocumentRoot()`.
    pub const fn is_document_root(&self) -> bool {
        self.id.is_some() && self.root.is_none() && self.base.is_none()
    }
}
