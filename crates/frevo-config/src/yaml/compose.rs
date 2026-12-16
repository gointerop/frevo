// Derived from snakeyaml/src/main/java/org/yaml/snakeyaml/composer/Composer.java
// at 558c81a4893726c3c03f5c433fed69e79001899e.
// Original work Copyright (c) 2008, SnakeYAML, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: nodes live in an arena per document and aliases are
// indices into it; comments are not collected (Spring does not process them).

//! The node graph of one YAML document: SnakeYAML's `Composer` with the
//! `LoaderOptions` Spring Boot's `OriginTrackedYamlLoader` sets (no alias limit, the
//! default nesting depth limit of 50, global tags refused by the default
//! `UnTrustedTagInspector`).

use std::collections::HashMap;

use super::error::{MarkedKind, MarkedYamlError, YamlError};
use super::events::{Event, EventKind, Style};
use super::resolve::{self, PREFIX};
use super::source::Source;

/// An index into [`Document::nodes`].
pub(crate) type NodeId = usize;

/// A key/value pair of a mapping node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tuple {
    pub(crate) key: NodeId,
    pub(crate) value: NodeId,
    /// Whether Spring's `OriginTrackingConstructor.replaceMappingNodeKeys` has replaced
    /// this tuple's scalar key by a `KeyScalarNode`, which is constructed without
    /// origin tracking.
    pub(crate) key_replaced: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NodeData {
    Scalar {
        value: String,
    },
    Sequence {
        items: Vec<NodeId>,
    },
    Mapping {
        tuples: Vec<Tuple>,
        /// Whether a key is a merge key (`MappingNode.isMerged`).
        merged: bool,
    },
}

/// SnakeYAML's `NodeId`, as its messages print it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NodeKind {
    Scalar,
    Sequence,
    Mapping,
}

impl NodeKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Scalar => "scalar",
            Self::Sequence => "sequence",
            Self::Mapping => "mapping",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) data: NodeData,
    /// The resolved or explicit tag.
    pub(crate) tag: String,
    /// SnakeYAML's start mark, as a code point index.
    pub(crate) start: usize,
}

impl Node {
    pub(crate) fn kind(&self) -> NodeKind {
        match self.data {
            NodeData::Scalar { .. } => NodeKind::Scalar,
            NodeData::Sequence { .. } => NodeKind::Sequence,
            NodeData::Mapping { .. } => NodeKind::Mapping,
        }
    }
}

/// One composed document.
#[derive(Debug)]
pub(crate) struct Document {
    pub(crate) nodes: Vec<Node>,
    pub(crate) root: NodeId,
}

/// `LoaderOptions.nestingDepthLimit`'s default.
const NESTING_DEPTH_LIMIT: usize = 50;

/// Composes documents from an event stream.
pub(crate) struct Composer<'s, I> {
    events: I,
    source: &'s Source,
}

impl<'s, I: Iterator<Item = Result<Event, YamlError>>> Composer<'s, I> {
    pub(crate) fn new(events: I, source: &'s Source) -> Self {
        Self { events, source }
    }

    fn next_event(&mut self) -> Result<Event, YamlError> {
        self.events.next().unwrap_or_else(|| {
            Err(YamlError::Other {
                class: "org.yaml.snakeyaml.error.YAMLException",
                message: "unexpected end of the event stream".to_owned(),
            })
        })
    }

    /// The next document, or `None` at the end of the stream.
    pub(crate) fn next_document(&mut self) -> Result<Option<Document>, YamlError> {
        loop {
            let event = self.next_event()?;
            match event.kind {
                EventKind::StreamStart => {}
                EventKind::StreamEnd => return Ok(None),
                EventKind::DocumentStart => break,
                _ => return Err(unexpected(&event)),
            }
        }
        let mut doc = DocumentBuilder {
            nodes: Vec::new(),
            anchors: HashMap::new(),
            depth: 0,
            source: self.source,
        };
        let first = self.next_event()?;
        let root = doc.compose(first, self)?;
        let end = self.next_event()?;
        if end.kind != EventKind::DocumentEnd {
            return Err(unexpected(&end));
        }
        Ok(Some(Document {
            nodes: doc.nodes,
            root,
        }))
    }
}

fn unexpected(event: &Event) -> YamlError {
    YamlError::Other {
        class: "org.yaml.snakeyaml.error.YAMLException",
        message: format!("unexpected event {:?}", event.kind),
    }
}

struct DocumentBuilder<'s> {
    nodes: Vec<Node>,
    anchors: HashMap<usize, NodeId>,
    depth: usize,
    source: &'s Source,
}

impl DocumentBuilder<'_> {
    fn push(&mut self, node: Node, anchor: usize) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(node);
        if anchor > 0 {
            self.anchors.insert(anchor, id);
        }
        id
    }

    /// The node's tag: resolved when absent or `!`, else checked by the tag inspector.
    fn tag(
        &self,
        explicit: Option<String>,
        resolved: impl FnOnce() -> &'static str,
        start: usize,
    ) -> Result<String, YamlError> {
        match explicit {
            None => Ok(resolved().to_owned()),
            Some(t) if t == "!" => Ok(resolved().to_owned()),
            Some(t) => {
                if t.starts_with(PREFIX) && !resolve::is_standard(&t) {
                    return Err(YamlError::Marked(MarkedYamlError {
                        kind: MarkedKind::Composer,
                        context: None,
                        context_mark: None,
                        problem: Some(format!("Global tag is not allowed: {t}")),
                        problem_mark: Some(self.source.mark(start)),
                    }));
                }
                Ok(t)
            }
        }
    }

    fn compose<I: Iterator<Item = Result<Event, YamlError>>>(
        &mut self,
        event: Event,
        composer: &mut Composer<'_, I>,
    ) -> Result<NodeId, YamlError> {
        if let EventKind::Alias { id } = event.kind {
            // yaml-rust2 refuses an undefined alias before it gets here.
            return self
                .anchors
                .get(&id)
                .copied()
                .ok_or_else(|| YamlError::Other {
                    class: "org.yaml.snakeyaml.composer.ComposerException",
                    message: "found undefined alias".to_owned(),
                });
        }
        if self.depth > NESTING_DEPTH_LIMIT {
            return Err(YamlError::Other {
                class: "org.yaml.snakeyaml.error.YAMLException",
                message: format!("Nesting Depth exceeded max {NESTING_DEPTH_LIMIT}"),
            });
        }
        self.depth += 1;
        let start = event.start;
        let id = match event.kind {
            EventKind::Scalar {
                value,
                style,
                anchor,
                tag,
            } => {
                // `ImplicitTuple.canOmitTagInPlainScalar`: plain and untagged, or `!`.
                let implicit =
                    (style == Style::Plain && tag.is_none()) || tag.as_deref() == Some("!");
                let tag = self.tag(tag, || resolve::resolve_scalar(&value, implicit), start)?;
                self.push(
                    Node {
                        data: NodeData::Scalar { value },
                        tag,
                        start,
                    },
                    anchor,
                )
            }
            EventKind::SequenceStart { anchor, tag } => {
                let tag = self.tag(tag, || resolve::SEQ, start)?;
                let id = self.push(
                    Node {
                        data: NodeData::Sequence { items: Vec::new() },
                        tag,
                        start,
                    },
                    anchor,
                );
                loop {
                    let next = composer.next_event()?;
                    if next.kind == EventKind::SequenceEnd {
                        break;
                    }
                    let item = self.compose(next, composer)?;
                    if let NodeData::Sequence { items } = &mut self.nodes[id].data {
                        items.push(item);
                    }
                }
                id
            }
            EventKind::MappingStart { anchor, tag } => {
                let tag = self.tag(tag, || resolve::MAP, start)?;
                let id = self.push(
                    Node {
                        data: NodeData::Mapping {
                            tuples: Vec::new(),
                            merged: false,
                        },
                        tag,
                        start,
                    },
                    anchor,
                );
                loop {
                    let next = composer.next_event()?;
                    if next.kind == EventKind::MappingEnd {
                        break;
                    }
                    let key = self.compose(next, composer)?;
                    let is_merge = self.nodes[key].tag == resolve::MERGE;
                    let value_event = composer.next_event()?;
                    let value = self.compose(value_event, composer)?;
                    if let NodeData::Mapping { tuples, merged } = &mut self.nodes[id].data {
                        *merged |= is_merge;
                        tuples.push(Tuple {
                            key,
                            value,
                            key_replaced: false,
                        });
                    }
                }
                id
            }
            _ => {
                self.depth -= 1;
                return Err(unexpected(&event));
            }
        };
        self.depth -= 1;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::super::events::Events;
    use super::*;

    fn documents(text: &str) -> Result<Vec<Document>, YamlError> {
        let source = Source::new(text.to_owned());
        let mut composer = Composer::new(Events::new(&source), &source);
        let mut docs = Vec::new();
        while let Some(doc) = composer.next_document()? {
            docs.push(doc);
        }
        Ok(docs)
    }

    #[test]
    fn aliases_share_their_anchor_node() {
        let docs = documents("a: &x 1\nb: *x\n").unwrap();
        let doc = &docs[0];
        let NodeData::Mapping { tuples, merged } = &doc.nodes[doc.root].data else {
            panic!("a mapping");
        };
        assert!(!merged);
        assert_eq!(tuples[0].value, tuples[1].value);
        assert_eq!(doc.nodes[tuples[0].value].tag, resolve::INT);
    }

    #[test]
    fn merge_keys_mark_the_mapping() {
        let docs = documents("b: &b {x: 1}\nm: {<<: *b}\n").unwrap();
        let doc = &docs[0];
        let NodeData::Mapping { tuples, .. } = &doc.nodes[doc.root].data else {
            panic!("a mapping");
        };
        let NodeData::Mapping { merged, .. } = &doc.nodes[tuples[1].value].data else {
            panic!("a mapping");
        };
        assert!(merged);
    }

    #[test]
    fn documents_split_at_separators() {
        let docs = documents("a: 1\n---\nb: 2\n---\n").unwrap();
        assert_eq!(docs.len(), 3);
        assert_eq!(docs[2].nodes[docs[2].root].tag, resolve::NULL);
    }

    #[test]
    fn tags_resolve_as_snakeyaml() {
        let docs = documents("- ! 010\n- !!str 010\n- '010'\n- !foo x\n").unwrap();
        let doc = &docs[0];
        let NodeData::Sequence { items } = &doc.nodes[doc.root].data else {
            panic!("a sequence");
        };
        let tags: Vec<_> = items.iter().map(|&i| doc.nodes[i].tag.as_str()).collect();
        assert_eq!(tags, [resolve::INT, resolve::STR, resolve::STR, "!foo"]);
    }

    #[test]
    fn unknown_global_tags_are_refused() {
        let e = documents("a: !!foo x\n").unwrap_err();
        assert_eq!(
            e.message(),
            "Global tag is not allowed: tag:yaml.org,2002:foo\n in 'reader', line 1, column 4:\n    a: !!foo x\n       ^\n"
        );
    }

    #[test]
    fn nesting_deeper_than_fifty_fails() {
        let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(documents(&deep(51)).is_ok());
        let e = documents(&deep(52)).unwrap_err();
        assert_eq!(e.message(), "Nesting Depth exceeded max 50");
    }
}
