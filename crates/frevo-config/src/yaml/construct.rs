// Derived from snakeyaml/src/main/java/org/yaml/snakeyaml/constructor/{BaseConstructor,SafeConstructor}.java
// at 558c81a4893726c3c03f5c433fed69e79001899e, and from the OriginTrackingConstructor and
// KeyScalarNode of spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/env/OriginTrackedYamlLoader.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright (c) 2008, SnakeYAML, and Copyright 2012-present the original
// author or authors (Spring Boot), licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: Java objects are a closed enum with Java's `equals`;
// recursive structures are refused instead of built.

//! Construction of a composed document into Java objects, as Spring Boot's
//! `OriginTrackingConstructor` (a `SafeConstructor`) does it.
//!
//! What matters for configuration, and is kept exactly:
//!
//! - **Origins.** A non-key scalar becomes an `OriginTrackedValue` at the node's start
//!   (`null` becomes a tracked `""`, config.yaml.008); an empty sequence becomes a
//!   tracked `""` whatever its tag (config.yaml.010). A mapping's scalar keys are first
//!   replaced by `KeyScalarNode`s and constructed untracked.
//! - **Duplicate keys** are refused with both positions (config.yaml.003), comparing
//!   the constructed keys with Java's `equals` (so `no` and `false` are the same key,
//!   and `1` and `"1"` are not).
//! - **Merge keys** (`<<`) are expanded by `SafeConstructor.mergeNode`: a mapping's own
//!   keys win over merged ones, earlier merge sources over later ones
//!   (config.yaml.009). A merged-in key that was never replaced by a `KeyScalarNode` is
//!   an `OriginTrackedValue`, which Java's `equals` never finds equal to a plain
//!   `String` key; both entries are then kept, as in HAPI.

use std::collections::HashMap;

use super::compose::{Document, NodeData, NodeId, NodeKind};
use super::error::{MarkedKind, MarkedYamlError, YamlError};
use super::number::{self, NumberError};
use super::resolve;
use super::source::Source;
use crate::value::JavaValue;

/// A constructed Java object.
#[derive(Clone, Debug)]
pub(crate) enum CValue {
    /// Java `null`.
    Null,
    /// An untracked object (a key, or a set element).
    Raw(JavaValue),
    /// An `OriginTrackedValue` (an `OriginTrackedCharSequence` when a `String`), with
    /// its node's start as a code point index.
    Tracked(JavaValue, usize),
    /// `ArrayList`.
    List(Vec<CValue>),
    /// `LinkedHashSet`.
    Set(Vec<CValue>),
    /// `LinkedHashMap`.
    Map(Vec<(CValue, CValue)>),
    /// `List<Object[]>` (`!!pairs`).
    Pairs(Vec<(CValue, CValue)>),
}

impl CValue {
    /// Java's `a.equals(b)`.
    pub(crate) fn java_equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Raw(a), Self::Raw(b)) => value_equals(a, b),
            // `OriginTrackedValue.equals` compares classes first: a tracked string is an
            // `OriginTrackedCharSequence`, anything else an `OriginTrackedValue`.
            (Self::Tracked(a, _), Self::Tracked(b, _)) => {
                a.as_str().is_some() == b.as_str().is_some() && value_equals(a, b)
            }
            (Self::List(a), Self::List(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.java_equals(y))
            }
            (Self::Set(a), Self::Set(b)) => {
                a.len() == b.len() && a.iter().all(|x| b.iter().any(|y| x.java_equals(y)))
            }
            (Self::Map(a), Self::Map(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(k, v)| {
                        b.iter()
                            .any(|(k2, v2)| k.java_equals(k2) && v.java_equals(v2))
                    })
            }
            // `Object[]` elements compare by identity.
            (Self::Pairs(a), Self::Pairs(b)) => a.is_empty() && b.is_empty(),
            _ => false,
        }
    }

    /// `String.valueOf(object)`.
    pub(crate) fn java_string(&self) -> String {
        let join = |items: &mut dyn Iterator<Item = String>| items.collect::<Vec<_>>().join(", ");
        match self {
            Self::Null => "null".to_owned(),
            Self::Raw(v) | Self::Tracked(v, _) => v.to_java_string(),
            Self::List(items) | Self::Set(items) => {
                format!("[{}]", join(&mut items.iter().map(Self::java_string)))
            }
            Self::Map(entries) => format!(
                "{{{}}}",
                join(&mut entries.iter().map(|(k, v)| format!(
                    "{}={}",
                    k.java_string(),
                    v.java_string()
                )))
            ),
            Self::Pairs(entries) => format!(
                "[{}]",
                join(&mut entries.iter().map(|_| "[Ljava.lang.Object;@0".to_owned()))
            ),
        }
    }

    /// Whether the object is a `java.lang.String` (not a tracked one).
    pub(crate) fn is_plain_string(&self) -> bool {
        matches!(self, Self::Raw(JavaValue::String(_)))
    }

    /// Whether the object is a `CharSequence`.
    pub(crate) fn is_char_sequence(&self) -> bool {
        matches!(
            self,
            Self::Raw(JavaValue::String(_)) | Self::Tracked(JavaValue::String(_), _)
        )
    }

    /// The Java class name, for a `ClassCastException`.
    pub(crate) fn java_class(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Raw(v) => v.java_class(),
            Self::Tracked(JavaValue::String(_), _) => {
                "org.springframework.boot.origin.OriginTrackedValue$OriginTrackedCharSequence"
            }
            Self::Tracked(..) => "org.springframework.boot.origin.OriginTrackedValue",
            Self::List(_) | Self::Pairs(_) => "java.util.ArrayList",
            Self::Set(_) => "java.util.LinkedHashSet",
            Self::Map(_) => "java.util.LinkedHashMap",
        }
    }
}

/// `equals` between two Java objects of the closed set.
fn value_equals(a: &JavaValue, b: &JavaValue) -> bool {
    match (a, b) {
        // `Double.equals`: bit patterns, with every NaN equal.
        (JavaValue::Double(x), JavaValue::Double(y)) => {
            (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits()
        }
        // Arrays compare by identity.
        (JavaValue::Bytes(_), _) | (JavaValue::ObjectArray(_), _) => false,
        _ => a == b,
    }
}

/// `LinkedHashMap.put`.
fn map_put(map: &mut Vec<(CValue, CValue)>, key: CValue, value: CValue) {
    if let Some(slot) = map.iter_mut().find(|(k, _)| k.java_equals(&key)) {
        slot.1 = value;
    } else {
        map.push((key, value));
    }
}

/// Constructs one document.
pub(crate) struct Constructor<'a> {
    doc: &'a mut Document,
    source: &'a Source,
    /// `constructedObjects`: the result of `BaseConstructor.constructObject` per node.
    constructed: HashMap<NodeId, CValue>,
    /// `recursiveObjects`.
    in_progress: Vec<NodeId>,
}

impl<'a> Constructor<'a> {
    pub(crate) fn new(doc: &'a mut Document, source: &'a Source) -> Self {
        Self {
            doc,
            source,
            constructed: HashMap::new(),
            in_progress: Vec::new(),
        }
    }

    /// `BaseConstructor.constructDocument(root)`.
    pub(crate) fn construct_document(&mut self) -> Result<CValue, YamlError> {
        let root = self.doc.root;
        self.construct_object(root, false)
    }

    fn start(&self, id: NodeId) -> usize {
        self.doc.nodes[id].start
    }

    fn marked(
        &self,
        kind: MarkedKind,
        context: Option<(&str, usize)>,
        problem: String,
        problem_at: usize,
    ) -> YamlError {
        YamlError::Marked(MarkedYamlError {
            kind,
            context: context.map(|(c, _)| c.to_owned()),
            context_mark: context.map(|(_, at)| self.source.mark(at)),
            problem: Some(problem),
            problem_mark: Some(self.source.mark(problem_at)),
        })
    }

    /// `OriginTrackingConstructor.constructObject(node)`. `key_node` is whether the node
    /// is a `KeyScalarNode` (a replaced scalar key).
    fn construct_object(&mut self, id: NodeId, key_node: bool) -> Result<CValue, YamlError> {
        let start = self.start(id);
        match &mut self.doc.nodes[id].data {
            NodeData::Sequence { items } if items.is_empty() => {
                return Ok(CValue::Tracked(JavaValue::String(String::new()), start));
            }
            NodeData::Scalar { .. } if !key_node => {
                let value = self.base_construct(id)?;
                return Ok(match value {
                    CValue::Null => CValue::Tracked(JavaValue::String(String::new()), start),
                    CValue::Raw(v) | CValue::Tracked(v, _) => CValue::Tracked(v, start),
                    other => other,
                });
            }
            NodeData::Mapping { tuples, .. } => {
                // `replaceMappingNodeKeys`: a scalar key becomes a `KeyScalarNode`.
                for t in tuples.iter_mut() {
                    t.key_replaced = true;
                }
            }
            _ => {}
        }
        self.base_construct(id)
    }

    fn key_node(&self, key: NodeId, replaced: bool) -> bool {
        replaced && self.doc.nodes[key].kind() == NodeKind::Scalar
    }

    /// `BaseConstructor.constructObject` / `constructObjectNoCheck`.
    fn base_construct(&mut self, id: NodeId) -> Result<CValue, YamlError> {
        if let Some(v) = self.constructed.get(&id) {
            return Ok(v.clone());
        }
        if self.in_progress.contains(&id) {
            // SnakeYAML builds a recursive collection in two steps; Spring's
            // flattening then recurses without end.
            return Err(YamlError::Other {
                class: "java.lang.StackOverflowError",
                message: String::new(),
            });
        }
        self.in_progress.push(id);
        let result = self.construct_by_tag(id);
        self.in_progress.retain(|&n| n != id);
        let value = result?;
        self.constructed.insert(id, value.clone());
        Ok(value)
    }

    fn class_cast(&self, id: NodeId, to: &str) -> YamlError {
        let from = match self.doc.nodes[id].kind() {
            NodeKind::Scalar => "org.yaml.snakeyaml.nodes.ScalarNode",
            NodeKind::Sequence => "org.yaml.snakeyaml.nodes.SequenceNode",
            NodeKind::Mapping => "org.yaml.snakeyaml.nodes.MappingNode",
        };
        YamlError::Other {
            class: "java.lang.ClassCastException",
            message: format!("class {from} cannot be cast to class org.yaml.snakeyaml.nodes.{to}"),
        }
    }

    fn number_error(&self, id: NodeId, e: NumberError, what: &str) -> YamlError {
        let start = self.start(id);
        match e {
            NumberError::Empty => self.marked(
                MarkedKind::Constructor,
                Some((&format!("while constructing {what}"), start)),
                "found empty value".to_owned(),
                start,
            ),
            NumberError::Java { class, message } => YamlError::Other { class, message },
        }
    }

    /// `getConstructor(node).construct(node)` for `SafeConstructor`'s table.
    fn construct_by_tag(&mut self, id: NodeId) -> Result<CValue, YamlError> {
        let node = &self.doc.nodes[id];
        let tag = node.tag.clone();
        let scalar = match &node.data {
            NodeData::Scalar { value } => Some(value.clone()),
            _ => None,
        };
        let kind = node.kind();
        let need_scalar = |c: &Self| scalar.clone().ok_or_else(|| c.class_cast(id, "ScalarNode"));
        match tag.as_str() {
            resolve::STR => Ok(CValue::Raw(JavaValue::String(need_scalar(self)?))),
            resolve::NULL => {
                need_scalar(self)?;
                Ok(CValue::Null)
            }
            resolve::BOOL => Ok(number::construct_bool(&need_scalar(self)?)
                .map_or(CValue::Null, |b| CValue::Raw(JavaValue::Boolean(b)))),
            resolve::INT => number::construct_int(&need_scalar(self)?)
                .map(CValue::Raw)
                .map_err(|e| self.number_error(id, e, "an int")),
            resolve::FLOAT => number::construct_float(&need_scalar(self)?)
                .map(CValue::Raw)
                .map_err(|e| self.number_error(id, e, "a float")),
            resolve::BINARY => number::construct_binary(&need_scalar(self)?)
                .map(CValue::Raw)
                .map_err(|e| self.number_error(id, e, "a binary")),
            resolve::TIMESTAMP => number::construct_timestamp(&need_scalar(self)?)
                .map(CValue::Raw)
                .map_err(|e| self.number_error(id, e, "a timestamp")),
            resolve::SEQ => match kind {
                NodeKind::Sequence => self.construct_sequence(id),
                _ => Err(self.class_cast(id, "SequenceNode")),
            },
            resolve::MAP => match kind {
                NodeKind::Mapping => self.construct_mapping(id),
                _ => Err(self.class_cast(id, "MappingNode")),
            },
            resolve::SET => match kind {
                NodeKind::Mapping => self.construct_set(id),
                _ => Err(self.class_cast(id, "MappingNode")),
            },
            resolve::OMAP => self.construct_pairs(id, true),
            resolve::PAIRS => self.construct_pairs(id, false),
            _ => {
                let start = self.start(id);
                Err(self.marked(
                    MarkedKind::Constructor,
                    None,
                    format!("could not determine a constructor for the tag {tag}"),
                    start,
                ))
            }
        }
    }

    fn construct_sequence(&mut self, id: NodeId) -> Result<CValue, YamlError> {
        let NodeData::Sequence { items } = &self.doc.nodes[id].data else {
            return Err(self.class_cast(id, "SequenceNode"));
        };
        let items = items.clone();
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(self.construct_object(item, false)?);
        }
        Ok(CValue::List(out))
    }

    fn tuples(&self, id: NodeId) -> Vec<super::compose::Tuple> {
        match &self.doc.nodes[id].data {
            NodeData::Mapping { tuples, .. } => tuples.clone(),
            _ => Vec::new(),
        }
    }

    fn set_tuples(&mut self, id: NodeId, new: Vec<super::compose::Tuple>) {
        if let NodeData::Mapping { tuples, .. } = &mut self.doc.nodes[id].data {
            *tuples = new;
        }
    }

    fn is_merge_key(&self, key: NodeId) -> bool {
        self.doc.nodes[key].tag == resolve::MERGE
    }

    /// `constructMapping2ndStep`, after `SafeConstructor.flattenMapping`.
    fn construct_mapping(&mut self, id: NodeId) -> Result<CValue, YamlError> {
        self.flatten_mapping(id)?;
        let mut map = Vec::new();
        for t in self.tuples(id) {
            let key = self.construct_object(t.key, self.key_node(t.key, t.key_replaced))?;
            let value = self.construct_object(t.value, false)?;
            map_put(&mut map, key, value);
        }
        Ok(CValue::Map(map))
    }

    /// `constructSet2ndStep`, after `flattenMapping`: the keys.
    fn construct_set(&mut self, id: NodeId) -> Result<CValue, YamlError> {
        self.flatten_mapping(id)?;
        let mut set: Vec<CValue> = Vec::new();
        for t in self.tuples(id) {
            let key = self.construct_object(t.key, self.key_node(t.key, t.key_replaced))?;
            if !set.iter().any(|k| k.java_equals(&key)) {
                set.push(key);
            }
        }
        Ok(CValue::Set(set))
    }

    /// `ConstructYamlOmap` (`omap`) and `ConstructYamlPairs`: a sequence of one-pair
    /// mappings, constructed without merging or duplicate checks.
    fn construct_pairs(&mut self, id: NodeId, omap: bool) -> Result<CValue, YamlError> {
        let start = self.start(id);
        let (context, context_for_kind) = if omap {
            (
                "while constructing an ordered map",
                "while constructing an ordered map",
            )
        } else {
            ("while constructing pairs", "while constructingpairs")
        };
        let items = match &self.doc.nodes[id].data {
            NodeData::Sequence { items } => items.clone(),
            other => {
                let found = match other {
                    NodeData::Scalar { .. } => NodeKind::Scalar,
                    _ => NodeKind::Mapping,
                };
                return Err(self.marked(
                    MarkedKind::Constructor,
                    Some((context, start)),
                    format!("expected a sequence, but found {}", found.name()),
                    start,
                ));
            }
        };
        let mut entries = Vec::new();
        for item in items {
            let item_start = self.start(item);
            let kind = self.doc.nodes[item].kind();
            if kind != NodeKind::Mapping {
                return Err(self.marked(
                    MarkedKind::Constructor,
                    Some((context_for_kind, start)),
                    format!("expected a mapping of length 1, but found {}", kind.name()),
                    item_start,
                ));
            }
            let tuples = self.tuples(item);
            if tuples.len() != 1 {
                return Err(self.marked(
                    MarkedKind::Constructor,
                    Some((context, start)),
                    format!(
                        "expected a single mapping item, but found {} items",
                        tuples.len()
                    ),
                    item_start,
                ));
            }
            let t = tuples[0];
            let key = self.construct_object(t.key, self.key_node(t.key, t.key_replaced))?;
            let value = self.construct_object(t.value, false)?;
            if omap {
                map_put(&mut entries, key, value);
            } else {
                entries.push((key, value));
            }
        }
        Ok(if omap {
            CValue::Map(entries)
        } else {
            CValue::Pairs(entries)
        })
    }

    /// `SafeConstructor.flattenMapping`.
    fn flatten_mapping(&mut self, id: NodeId) -> Result<(), YamlError> {
        self.process_duplicate_keys(id)?;
        let merged = matches!(
            self.doc.nodes[id].data,
            NodeData::Mapping { merged: true, .. }
        );
        if merged {
            let mut key_index: Vec<(CValue, usize)> = Vec::new();
            let mut values = Vec::new();
            self.merge_node(id, true, &mut key_index, &mut values)?;
            self.set_tuples(id, values);
        }
        Ok(())
    }

    /// `SafeConstructor.processDuplicateKeys`, with duplicates refused
    /// (`setAllowDuplicateKeys(false)`).
    fn process_duplicate_keys(&mut self, id: NodeId) -> Result<(), YamlError> {
        let mut keys: Vec<CValue> = Vec::new();
        for t in self.tuples(id) {
            if self.is_merge_key(t.key) {
                continue;
            }
            let key = self.construct_object(t.key, self.key_node(t.key, t.key_replaced))?;
            if keys.iter().any(|k| k.java_equals(&key)) {
                let (node_start, key_start) = (self.start(id), self.start(t.key));
                return Err(self.marked(
                    MarkedKind::DuplicateKey,
                    Some(("while constructing a mapping", node_start)),
                    format!("found duplicate key {}", key.java_string()),
                    key_start,
                ));
            }
            keys.push(key);
        }
        Ok(())
    }

    /// `SafeConstructor.mergeNode`.
    fn merge_node(
        &mut self,
        id: NodeId,
        preferred: bool,
        key_index: &mut Vec<(CValue, usize)>,
        values: &mut Vec<super::compose::Tuple>,
    ) -> Result<(), YamlError> {
        let node_start = self.start(id);
        let tuples = self.tuples(id);
        // `iter.remove()` of every merge tuple: the node keeps only its own keys.
        let own: Vec<_> = tuples
            .iter()
            .copied()
            .filter(|t| !self.is_merge_key(t.key))
            .collect();
        self.set_tuples(id, own);
        for t in tuples {
            if self.is_merge_key(t.key) {
                let value = &self.doc.nodes[t.value];
                match &value.data {
                    NodeData::Mapping { .. } => {
                        self.merge_node(t.value, false, key_index, values)?;
                    }
                    NodeData::Sequence { items } => {
                        for sub in items.clone() {
                            let sub_kind = self.doc.nodes[sub].kind();
                            if sub_kind != NodeKind::Mapping {
                                let sub_start = self.start(sub);
                                return Err(self.marked(
                                    MarkedKind::Constructor,
                                    Some(("while constructing a mapping", node_start)),
                                    format!(
                                        "expected a mapping for merging, but found {}",
                                        sub_kind.name()
                                    ),
                                    sub_start,
                                ));
                            }
                            self.merge_node(sub, false, key_index, values)?;
                        }
                    }
                    NodeData::Scalar { .. } => {
                        let value_start = value.start;
                        return Err(self.marked(
                            MarkedKind::Constructor,
                            Some(("while constructing a mapping", node_start)),
                            "expected a mapping or list of mappings for merging, but found scalar"
                                .to_owned(),
                            value_start,
                        ));
                    }
                }
            } else {
                let key = self.construct_object(t.key, self.key_node(t.key, t.key_replaced))?;
                match key_index.iter().find(|(k, _)| k.java_equals(&key)) {
                    None => {
                        values.push(t);
                        key_index.push((key, values.len() - 1));
                    }
                    Some(&(_, i)) if preferred => values[i] = t,
                    Some(_) => {}
                }
            }
        }
        Ok(())
    }
}
