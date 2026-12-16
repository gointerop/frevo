// Derived in part from snakeyaml/src/main/java/org/yaml/snakeyaml/parser/ParserImpl.java,
// snakeyaml/src/main/java/org/yaml/snakeyaml/scanner/ScannerImpl.java and
// snakeyaml/src/main/java/org/yaml/snakeyaml/tokens/Token.java
// at 558c81a4893726c3c03f5c433fed69e79001899e.
// Original work Copyright (c) 2008, SnakeYAML, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: SnakeYAML's event start marks and exception texts are
// reconstructed over the events and tokens of the yaml-rust2 parser (ADR 0007).

//! The event adapter over the ADR 0007 parser.
//!
//! This is the only module that names `yaml_rust2`; nothing else in Frevo sees one of
//! its types, and its `Yaml` value type (YAML 1.2 resolution) is never used. The
//! adapter turns the parser's events into Frevo's, with two corrections that make them
//! SnakeYAML 2.4's:
//!
//! - **Start marks.** SnakeYAML starts a node at its first property (`&anchor`,
//!   `!tag`), starts a block mapping at its first key, and starts an empty scalar at the
//!   end of the `:`, `-` or `?` before it. yaml-rust2 marks the content token instead,
//!   and a block mapping at its first `:`. The adapter walks the token stream
//!   (yaml-rust2's own scanner, run once more over the same text) alongside the events
//!   to recover SnakeYAML's positions.
//! - **Failures.** yaml-rust2's messages are mapped to SnakeYAML's context, problem and
//!   marks (`while parsing a flow sequence` ... `expected ',' or ']', but got {`,
//!   config.yaml.016), the context taken from the collections the adapter has seen
//!   open.
//!
//! Known residual differences, both scanners being of the libyaml family but
//! yaml-rust2 scanning YAML 1.2 and SnakeYAML YAML 1.1. None is in the
//! `config-roundtrip` record (every YAML file of its corpus loads alike, and its two
//! YAML failures, config.yaml.003 and .016, read alike); they are for the oracle to
//! confirm (ADR 0007, "What would make us revisit it"):
//!
//! - SnakeYAML skips only spaces between tokens, so a tab there fails
//!   (`found character '\t(TAB)' that cannot start any token`). yaml-rust2 also fails
//!   `key:<TAB>value` and tab indentation, and Frevo reports those with SnakeYAML's
//!   text, but it accepts a tab before the first key of a line at column 0
//!   (`<TAB>key: 1`) and after a quoted scalar or a flow indicator, which HAPI refuses.
//! - yaml-rust2 refuses a comment directly after a quoted scalar (`'a'#c`), which
//!   SnakeYAML accepts, and accepts the escape `"\/"`, which SnakeYAML refuses.
//! - `\u0085`, `\u2028` and `\u2029` break lines for SnakeYAML only; positions are
//!   SnakeYAML's (`Source`), but a scalar holding one is scanned by YAML 1.2's rules.
//! - A failure no mapping below covers is reported with yaml-rust2's text in
//!   SnakeYAML's layout.

use yaml_rust2::parser::{Event as YamlEvent, Parser};
use yaml_rust2::scanner::{ScanError, Scanner, TScalarStyle, TokenType};

use super::error::{MarkedKind, MarkedYamlError, YamlError};
use super::source::Source;

/// A scalar's presentation style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    Plain,
    SingleQuoted,
    DoubleQuoted,
    Literal,
    Folded,
}

/// One parse event, in Frevo's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EventKind {
    StreamStart,
    StreamEnd,
    DocumentStart,
    DocumentEnd,
    /// A reference to the node with this anchor id.
    Alias {
        id: usize,
    },
    Scalar {
        value: String,
        style: Style,
        /// The anchor id this node defines, 0 for none.
        anchor: usize,
        /// The full tag (`tag:yaml.org,2002:str`, `!foo`, `!`), if written.
        tag: Option<String>,
    },
    SequenceStart {
        anchor: usize,
        tag: Option<String>,
    },
    SequenceEnd,
    MappingStart {
        anchor: usize,
        tag: Option<String>,
    },
    MappingEnd,
}

/// An event and SnakeYAML's start mark for it, as a code point index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Event {
    pub(crate) kind: EventKind,
    pub(crate) start: usize,
}

/// A token of the parallel scan, with SnakeYAML's `Token.ID`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    StreamStart,
    StreamEnd,
    Directive,
    DocumentStart,
    DocumentEnd,
    BlockSequenceStart,
    BlockMappingStart,
    BlockEnd,
    FlowSequenceStart,
    FlowSequenceEnd,
    FlowMappingStart,
    FlowMappingEnd,
    BlockEntry,
    FlowEntry,
    Key,
    Value,
    Alias(String),
    Anchor,
    Tag(String),
    Scalar,
}

impl Tok {
    /// `Token.ID.toString()`.
    fn description(&self) -> &'static str {
        match self {
            Self::StreamStart => "<stream start>",
            Self::StreamEnd => "<stream end>",
            Self::Directive => "<directive>",
            Self::DocumentStart => "<document start>",
            Self::DocumentEnd => "<document end>",
            Self::BlockSequenceStart => "<block sequence start>",
            Self::BlockMappingStart => "<block mapping start>",
            Self::BlockEnd => "<block end>",
            Self::FlowSequenceStart => "[",
            Self::FlowSequenceEnd => "]",
            Self::FlowMappingStart => "{",
            Self::FlowMappingEnd => "}",
            Self::BlockEntry => "-",
            Self::FlowEntry => ",",
            Self::Key => "?",
            Self::Value => ":",
            Self::Alias(_) => "<alias>",
            Self::Anchor => "<anchor>",
            Self::Tag(_) => "<tag>",
            Self::Scalar => "<scalar>",
        }
    }

    fn is_property(&self) -> bool {
        matches!(self, Self::Anchor | Self::Tag(_))
    }
}

impl From<&TokenType> for Tok {
    fn from(t: &TokenType) -> Self {
        match t {
            TokenType::StreamStart(_) => Self::StreamStart,
            TokenType::StreamEnd => Self::StreamEnd,
            TokenType::VersionDirective(..) | TokenType::TagDirective(..) => Self::Directive,
            TokenType::DocumentStart => Self::DocumentStart,
            TokenType::DocumentEnd => Self::DocumentEnd,
            TokenType::BlockSequenceStart => Self::BlockSequenceStart,
            TokenType::BlockMappingStart => Self::BlockMappingStart,
            TokenType::BlockEnd => Self::BlockEnd,
            TokenType::FlowSequenceStart => Self::FlowSequenceStart,
            TokenType::FlowSequenceEnd => Self::FlowSequenceEnd,
            TokenType::FlowMappingStart => Self::FlowMappingStart,
            TokenType::FlowMappingEnd => Self::FlowMappingEnd,
            TokenType::BlockEntry => Self::BlockEntry,
            TokenType::FlowEntry => Self::FlowEntry,
            TokenType::Key => Self::Key,
            TokenType::Value => Self::Value,
            TokenType::Alias(name) => Self::Alias(name.clone()),
            TokenType::Anchor(_) => Self::Anchor,
            TokenType::Tag(handle, _) => Self::Tag(handle.clone()),
            TokenType::Scalar(..) => Self::Scalar,
        }
    }
}

/// A collection the parser has opened and not yet closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    BlockSequence,
    IndentlessSequence,
    FlowSequence,
    BlockMapping,
    FlowMapping,
    /// A single-pair mapping inside a flow sequence (`[a: 1]`).
    PairMapping,
}

impl Open {
    fn is_flow(self) -> bool {
        matches!(
            self,
            Self::FlowSequence | Self::FlowMapping | Self::PairMapping
        )
    }
}

/// The event stream of one YAML resource.
pub(crate) struct Events<'s> {
    source: &'s Source,
    parser: Parser<std::str::Chars<'s>>,
    tokens: Vec<(usize, Tok)>,
    cursor: usize,
    /// Open collections, with SnakeYAML's `marks` entry (the collection token's start).
    open: Vec<(Open, usize)>,
    /// The first code point `StreamReader` refuses, and the index from which its chunk
    /// has been read: an event or failure at or past it surfaces the reader's error.
    refused: Option<(usize, char, usize)>,
    finished: bool,
}

impl<'s> Events<'s> {
    pub(crate) fn new(source: &'s Source) -> Self {
        let tokens = Scanner::new(source.text().chars())
            .map(|t| (t.0.index(), Tok::from(&t.1)))
            .collect();
        Self {
            source,
            parser: Parser::new_from_str(source.text()),
            tokens,
            cursor: 0,
            open: Vec::new(),
            refused: source
                .non_printable()
                .map(|(at, c)| (source.chunk_start(at), c, at)),
            finished: false,
        }
    }

    /// `ReaderException`, if processing has reached the chunk holding the refused code
    /// point.
    fn refused_at(&self, index: usize) -> Option<YamlError> {
        self.refused
            .filter(|(chunk, _, _)| index >= *chunk)
            .map(|(_, code_point, position)| YamlError::Reader {
                code_point,
                position,
            })
    }

    fn tok(&self, i: usize) -> Option<&Tok> {
        self.tokens.get(i).map(|(_, t)| t)
    }

    /// Consumes `Anchor`/`Tag` tokens; returns the first one's start.
    fn take_properties(&mut self) -> Option<usize> {
        let mut first = None;
        while let Some((idx, t)) = self.tokens.get(self.cursor) {
            if !t.is_property() {
                break;
            }
            first.get_or_insert(*idx);
            self.cursor += 1;
        }
        first
    }

    /// The token after any properties starting at `i`.
    fn after_properties(&self, mut i: usize) -> Option<&Tok> {
        while self.tok(i).is_some_and(Tok::is_property) {
            i += 1;
        }
        self.tok(i)
    }

    /// Consumes the indicators before a collection start. A `-` is consumed only if
    /// the collection is a nested one it introduces (not an indentless sequence, whose
    /// entries consume their own `-`); a key indicator only before a sequence (a
    /// mapping that starts at a key token is a single-pair mapping in a flow sequence).
    fn skip_before_collection(&mut self, skip_key: bool) {
        loop {
            match self.tok(self.cursor) {
                Some(Tok::Value | Tok::FlowEntry) => self.cursor += 1,
                Some(Tok::Key) if skip_key => self.cursor += 1,
                Some(Tok::BlockEntry) => {
                    let next = self.after_properties(self.cursor + 1);
                    if matches!(
                        next,
                        Some(
                            Tok::BlockSequenceStart
                                | Tok::FlowSequenceStart
                                | Tok::BlockMappingStart
                                | Tok::FlowMappingStart
                        )
                    ) {
                        self.cursor += 1;
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
    }

    /// Consumes the indicators before a node. For an empty scalar, stops after the one
    /// `:`, `-` or `?` it follows, and returns SnakeYAML's mark for it: that token's end.
    fn skip_before_node(&mut self, empty: bool) -> Option<usize> {
        while let Some((idx, t)) = self.tokens.get(self.cursor) {
            match t {
                Tok::Key | Tok::Value | Tok::BlockEntry => {
                    let indicator = match t {
                        Tok::Key => '?',
                        Tok::Value => ':',
                        _ => '-',
                    };
                    let end = self.indicator_end(*idx, indicator);
                    self.cursor += 1;
                    if empty {
                        return end;
                    }
                }
                Tok::FlowEntry => self.cursor += 1,
                _ => break,
            }
        }
        None
    }

    /// The end of the indicator character a token stands for. yaml-rust2 marks `:` at
    /// the character, but `-` and `?` after the blanks that follow them; an implicit
    /// key token stands for no character at all.
    fn indicator_end(&self, token_at: usize, indicator: char) -> Option<usize> {
        if self.source.char_at(token_at) == Some(indicator) {
            return Some(token_at + 1);
        }
        let mut i = token_at;
        while i > 0 {
            i -= 1;
            match self.source.char_at(i) {
                Some(c) if c == indicator => return Some(i + 1),
                Some(' ' | '\t') => {}
                _ => return None,
            }
        }
        None
    }

    fn consume_if(&mut self, f: impl Fn(&Tok) -> bool) -> bool {
        if self.tok(self.cursor).is_some_and(f) {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    fn adapt(&mut self, event: YamlEvent, marker: usize) -> Event {
        let (kind, start) = match event {
            YamlEvent::Nothing | YamlEvent::StreamStart => {
                self.consume_if(|t| *t == Tok::StreamStart);
                (EventKind::StreamStart, 0)
            }
            YamlEvent::StreamEnd => (EventKind::StreamEnd, marker),
            YamlEvent::DocumentStart => {
                while self.consume_if(|t| matches!(t, Tok::Directive | Tok::DocumentEnd)) {}
                self.consume_if(|t| *t == Tok::DocumentStart);
                (EventKind::DocumentStart, marker)
            }
            YamlEvent::DocumentEnd => {
                self.consume_if(|t| *t == Tok::DocumentEnd);
                (EventKind::DocumentEnd, marker)
            }
            YamlEvent::Alias(id) => {
                self.skip_before_node(false);
                self.consume_if(|t| matches!(t, Tok::Alias(_)));
                (EventKind::Alias { id }, marker)
            }
            YamlEvent::Scalar(value, style, anchor, tag) => {
                // A plain scalar token is never empty: an empty plain scalar is one the
                // parser made up for a missing node.
                let empty = value.is_empty() && style == TScalarStyle::Plain;
                let after_indicator = self.skip_before_node(empty);
                let props = self.take_properties();
                if !empty {
                    self.consume_if(|t| *t == Tok::Scalar);
                }
                let start = props.or(after_indicator).unwrap_or(marker);
                let style = match style {
                    TScalarStyle::SingleQuoted => Style::SingleQuoted,
                    TScalarStyle::DoubleQuoted => Style::DoubleQuoted,
                    TScalarStyle::Literal => Style::Literal,
                    TScalarStyle::Folded => Style::Folded,
                    TScalarStyle::Plain => Style::Plain,
                };
                (
                    EventKind::Scalar {
                        value,
                        style,
                        anchor,
                        tag: tag.map(|t| t.handle + &t.suffix),
                    },
                    start,
                )
            }
            YamlEvent::SequenceStart(anchor, tag) => {
                self.skip_before_collection(true);
                let props = self.take_properties();
                let open = match self.tok(self.cursor) {
                    Some(Tok::FlowSequenceStart) => {
                        self.cursor += 1;
                        Open::FlowSequence
                    }
                    Some(Tok::BlockSequenceStart) => {
                        self.cursor += 1;
                        Open::BlockSequence
                    }
                    _ => Open::IndentlessSequence,
                };
                self.open.push((open, marker));
                (
                    EventKind::SequenceStart {
                        anchor,
                        tag: tag.map(|t| t.handle + &t.suffix),
                    },
                    props.unwrap_or(marker),
                )
            }
            YamlEvent::MappingStart(anchor, tag) => {
                self.skip_before_collection(false);
                let props = self.take_properties();
                let (open, raw) = match self.tok(self.cursor) {
                    Some(Tok::FlowMappingStart) => {
                        self.cursor += 1;
                        (Open::FlowMapping, marker)
                    }
                    Some(Tok::BlockMappingStart) => {
                        self.cursor += 1;
                        // yaml-rust2 marks a block mapping at its first `:`; SnakeYAML
                        // at its first key, where both scanners put the key token.
                        let first_key = match self.tokens.get(self.cursor) {
                            Some((idx, Tok::Key)) => *idx,
                            _ => marker,
                        };
                        (Open::BlockMapping, first_key)
                    }
                    _ => (Open::PairMapping, marker),
                };
                self.open.push((open, raw));
                (
                    EventKind::MappingStart {
                        anchor,
                        tag: tag.map(|t| t.handle + &t.suffix),
                    },
                    props.unwrap_or(raw),
                )
            }
            YamlEvent::SequenceEnd | YamlEvent::MappingEnd => {
                let is_sequence = matches!(event, YamlEvent::SequenceEnd);
                match self.open.pop().map(|(o, _)| o) {
                    Some(Open::BlockSequence | Open::BlockMapping) => {
                        self.consume_if(|t| *t == Tok::BlockEnd);
                    }
                    Some(Open::FlowSequence) => {
                        while self.consume_if(|t| *t == Tok::FlowEntry) {}
                        self.consume_if(|t| *t == Tok::FlowSequenceEnd);
                    }
                    Some(Open::FlowMapping) => {
                        while self.consume_if(|t| *t == Tok::FlowEntry) {}
                        self.consume_if(|t| *t == Tok::FlowMappingEnd);
                    }
                    _ => {}
                }
                let kind = if is_sequence {
                    EventKind::SequenceEnd
                } else {
                    EventKind::MappingEnd
                };
                (kind, marker)
            }
        };
        Event { kind, start }
    }

    /// The innermost open collection of a kind.
    fn innermost(&self, kind: Open) -> Option<usize> {
        self.open
            .iter()
            .rev()
            .find(|(o, _)| *o == kind)
            .map(|(_, raw)| *raw)
    }

    /// The first token at code point `index`, from the cursor on, else anywhere.
    fn token_at(&self, index: usize) -> Option<&Tok> {
        let from = self.cursor.min(self.tokens.len());
        self.tokens[from..]
            .iter()
            .chain(self.tokens.iter())
            .find(|(idx, _)| *idx == index)
            .map(|(_, t)| t)
    }

    fn marked(
        &self,
        kind: MarkedKind,
        context: Option<(&str, Option<usize>)>,
        problem: String,
        problem_at: usize,
    ) -> YamlError {
        YamlError::Marked(MarkedYamlError {
            kind,
            context: context.map(|(c, _)| c.to_owned()),
            context_mark: context
                .and_then(|(_, at)| at)
                .map(|at| self.source.mark(at)),
            problem: Some(problem),
            problem_mark: Some(self.source.mark(problem_at)),
        })
    }

    /// SnakeYAML's exception for a yaml-rust2 failure.
    fn translate(&self, e: &ScanError) -> YamlError {
        let at = e.marker().index();
        let found = self.token_at(at).map_or("<stream end>", Tok::description);
        let info = e.info();
        let parser = MarkedKind::Parser;
        let scanner = MarkedKind::Scanner;
        let in_context = |context: &'static str, kind: Open| {
            Some((context, Some(self.innermost(kind).unwrap_or(at))))
        };
        match info {
            "while parsing a flow sequence, expected ',' or ']'" => self.marked(
                parser,
                in_context("while parsing a flow sequence", Open::FlowSequence),
                format!("expected ',' or ']', but got {found}"),
                at,
            ),
            "while parsing a flow mapping, did not find expected ',' or '}'" => self.marked(
                parser,
                in_context("while parsing a flow mapping", Open::FlowMapping),
                format!("expected ',' or '}}', but got {found}"),
                at,
            ),
            "while parsing a block mapping, did not find expected key" => self.marked(
                parser,
                in_context("while parsing a block mapping", Open::BlockMapping),
                format!("expected <block end>, but found '{found}'"),
                at,
            ),
            "while parsing a block collection, did not find expected '-' indicator" => self.marked(
                parser,
                in_context("while parsing a block collection", Open::BlockSequence),
                format!("expected <block end>, but found '{found}'"),
                at,
            ),
            "while parsing a node, did not find expected node content" => {
                let flow = self.open.last().is_some_and(|(o, _)| o.is_flow());
                let context = if flow {
                    "while parsing a flow node"
                } else {
                    "while parsing a block node"
                };
                self.marked(
                    parser,
                    Some((context, Some(self.pending_properties().unwrap_or(at)))),
                    format!("expected the node content, but found '{found}'"),
                    at,
                )
            }
            "while parsing node, found unknown anchor" => {
                let name = match self.token_at(at) {
                    Some(Tok::Alias(name)) => name.clone(),
                    _ => String::new(),
                };
                self.marked(
                    MarkedKind::Composer,
                    None,
                    format!("found undefined alias {name}"),
                    at,
                )
            }
            "the handle wasn't declared" => {
                let from = self.cursor.min(self.tokens.len());
                let tag = self.tokens[from..]
                    .iter()
                    .find(|(idx, t)| *idx >= at && matches!(t, Tok::Tag(_)));
                let (tag_at, handle) = match tag {
                    Some((idx, Tok::Tag(h))) => (*idx, h.clone()),
                    _ => (at, String::new()),
                };
                self.marked(
                    parser,
                    Some((
                        "while parsing a node",
                        Some(self.pending_properties().unwrap_or(at)),
                    )),
                    format!("found undefined tag handle {handle}"),
                    tag_at,
                )
            }
            "did not find expected <document start>" => self.marked(
                parser,
                None,
                format!("expected '<document start>', but found '{found}'"),
                at,
            ),
            "duplicate version directive" => {
                self.marked(parser, None, "found duplicate YAML directive".into(), at)
            }
            "mapping values are not allowed in this context" => self.marked(
                scanner,
                None,
                "mapping values are not allowed here".into(),
                at,
            ),
            "block sequence entries are not allowed in this context" => self.marked(
                scanner,
                None,
                "sequence entries are not allowed here".into(),
                at,
            ),
            "mapping keys are not allowed in this context" => self.marked(
                scanner,
                None,
                "mapping keys are not allowed here".into(),
                at,
            ),
            "simple key expect ':'" | "simple key expected" => self.marked(
                scanner,
                Some((
                    "while scanning a simple key",
                    Some(self.simple_key_start(at)),
                )),
                "could not find expected ':'".into(),
                at,
            ),
            "while scanning a quoted scalar, found unexpected end of stream" => self.marked(
                scanner,
                Some(("while scanning a quoted scalar", Some(at))),
                "found unexpected end of stream".into(),
                self.source.len(),
            ),
            "while scanning a quoted scalar, found unexpected document indicator" => self.marked(
                scanner,
                Some(("while scanning a quoted scalar", Some(at))),
                "found unexpected document separator".into(),
                self.document_separator_after(at).unwrap_or(at),
            ),
            _ => {
                let next_token = "while scanning for the next token";
                if let Some(tab) = self.offending_tab(info, at) {
                    return self.marked(
                        scanner,
                        Some((next_token, None)),
                        "found character '\\t(TAB)' that cannot start any token. (Do not use \\t(TAB) for indentation)".into(),
                        tab,
                    );
                }
                if let Some(c) = info
                    .strip_prefix("unexpected character: `")
                    .and_then(|r| r.strip_suffix('\''))
                {
                    return self.marked(
                        scanner,
                        Some((next_token, None)),
                        format!(
                            "found character '{c}' that cannot start any token. (Do not use {c} for indentation)"
                        ),
                        at,
                    );
                }
                self.marked(scanner, None, info.to_owned(), at)
            }
        }
    }

    /// The first property of the node the parser was reading, if it had any.
    fn pending_properties(&self) -> Option<usize> {
        let mut i = self.cursor;
        while matches!(
            self.tok(i),
            Some(Tok::Key | Tok::Value | Tok::BlockEntry | Tok::FlowEntry)
        ) {
            i += 1;
        }
        match self.tokens.get(i) {
            Some((idx, t)) if t.is_property() => Some(*idx),
            _ => None,
        }
    }

    /// The start of the possible simple key that never found its `:`: the first
    /// character of the nearest earlier line with content.
    fn simple_key_start(&self, at: usize) -> usize {
        let (err_line, _) = self.source.position(at);
        let is_break = |c: Option<char>| {
            matches!(
                c,
                Some(' ' | '\r' | '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
            )
        };
        // Walking backwards, `candidate` is the first non-space character seen so far
        // on the line being walked.
        let mut candidate: Option<(u32, usize)> = None;
        let mut i = at;
        while i > 0 {
            i -= 1;
            let (line, _) = self.source.position(i);
            if line >= err_line {
                continue;
            }
            if let Some((l, j)) = candidate {
                if l != line {
                    if self.source.char_at(j) != Some('#') {
                        return j;
                    }
                    candidate = None;
                }
            }
            if !is_break(self.source.char_at(i)) {
                candidate = Some((line, i));
            }
        }
        match candidate {
            Some((_, j)) if self.source.char_at(j) != Some('#') => j,
            _ => at,
        }
    }

    /// The `---` or `...` line after a quoted scalar's start.
    fn document_separator_after(&self, from: usize) -> Option<usize> {
        let chars: Vec<char> = (from..self.source.len())
            .filter_map(|i| self.source.char_at(i))
            .collect();
        (1..chars.len()).find_map(|k| {
            let at_line_start = matches!(chars[k - 1], '\n' | '\r');
            let rest: String = chars[k..].iter().take(4).collect();
            let sep = rest.starts_with("---") || rest.starts_with("...");
            let ends = rest
                .chars()
                .nth(3)
                .is_none_or(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
            (at_line_start && sep && ends).then_some(from + k)
        })
    }

    /// For a yaml-rust2 failure about a tab or about missing whitespace, the tab
    /// SnakeYAML stops at: its scanner skips only spaces between tokens.
    fn offending_tab(&self, info: &str, at: usize) -> Option<usize> {
        if !(info.contains("tab") || info.contains("valid YAML whitespace")) {
            return None;
        }
        let (line, _) = self.source.position(at);
        let mut i = at.min(self.source.len());
        loop {
            if self.source.char_at(i) == Some('\t') {
                return Some(i);
            }
            if i == 0 || self.source.position(i - 1).0 != line {
                return None;
            }
            i -= 1;
        }
    }
}

impl Iterator for Events<'_> {
    type Item = Result<Event, YamlError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        match self.parser.next_token() {
            Err(e) => {
                self.finished = true;
                let refused = self.refused_at(e.marker().index());
                Some(Err(refused.unwrap_or_else(|| self.translate(&e))))
            }
            Ok((event, marker)) => {
                if let Some(refused) = self.refused_at(marker.index()) {
                    self.finished = true;
                    return Some(Err(refused));
                }
                let event = self.adapt(event, marker.index());
                if event.kind == EventKind::StreamEnd {
                    self.finished = true;
                }
                Some(Ok(event))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(text: &str) -> Vec<(EventKind, (u32, u32))> {
        let source = Source::new(text.to_owned());
        Events::new(&source)
            .map(|e| {
                let e = e.unwrap();
                (e.kind, source.position(e.start))
            })
            .collect()
    }

    fn error(text: &str) -> String {
        let source = Source::new(text.to_owned());
        Events::new(&source)
            .find_map(Result::err)
            .expect("an error")
            .message()
    }

    fn is_empty_plain(k: &EventKind) -> bool {
        matches!(k, EventKind::Scalar { value, style: Style::Plain, .. } if value.is_empty())
    }

    #[test]
    fn block_mappings_start_at_their_first_key() {
        let evs = events("hapi:\n  fhir:\n    a: 1\n");
        let starts: Vec<_> = evs
            .iter()
            .filter(|(k, _)| matches!(k, EventKind::MappingStart { .. }))
            .map(|(_, p)| *p)
            .collect();
        assert_eq!(starts, [(0, 0), (1, 2), (2, 4)]);
    }

    #[test]
    fn empty_values_start_after_their_indicator() {
        let evs = events("a:\nb:   \nc:\n- \n- x\n");
        let empties: Vec<_> = evs
            .iter()
            .filter(|(k, _)| is_empty_plain(k))
            .map(|(_, p)| *p)
            .collect();
        assert_eq!(empties, [(0, 2), (1, 2), (3, 1)]);
    }

    #[test]
    fn properties_start_a_node() {
        let evs = events("a: &x !!str v\nb: &y\nc: !!int\n");
        let starts: Vec<_> = evs
            .iter()
            .filter_map(|(k, p)| match k {
                EventKind::Scalar { anchor, tag, .. } if *anchor > 0 || tag.is_some() => Some(*p),
                _ => None,
            })
            .collect();
        assert_eq!(starts, [(0, 3), (1, 3), (2, 3)]);
        assert!(evs.iter().any(|(k, _)| matches!(
            k,
            EventKind::Scalar { tag: Some(t), .. } if t == "tag:yaml.org,2002:int"
        )));
    }

    #[test]
    fn anchored_collections_start_at_the_anchor() {
        let evs = events("base: &b { x: 1 }\nseq: &s [1]\nm: &m\n  k: v\nl:\n- 1\n");
        let starts: Vec<_> = evs
            .iter()
            .filter(|(k, _)| {
                matches!(
                    k,
                    EventKind::MappingStart { anchor, .. } | EventKind::SequenceStart { anchor, .. }
                        if *anchor > 0
                )
            })
            .map(|(_, p)| *p)
            .collect();
        assert_eq!(starts, [(0, 6), (1, 5), (2, 3)]);
        // The indentless sequence still yields its entry.
        assert!(evs.iter().any(|(k, p)| *k
            == EventKind::Scalar {
                value: "1".into(),
                style: Style::Plain,
                anchor: 0,
                tag: None
            }
            && *p == (5, 2)));
    }

    // covers: config.yaml.016
    #[test]
    fn a_flow_sequence_error_reads_as_snakeyaml() {
        let text = "hapi:\n  fhir:\n    server_address: http://x/fhir\n    upliftedRefchains_enabled: false\n    supported_resource_types: [${nope3}]\n";
        assert_eq!(
            error(text),
            "while parsing a flow sequence\n in 'reader', line 5, column 31:\n        supported_resource_types: [${nope3}]\n                                  ^\nexpected ',' or ']', but got {\n in 'reader', line 5, column 33:\n        supported_resource_types: [${nope3}]\n                                    ^\n"
        );
    }

    #[test]
    fn undefined_aliases_name_the_anchor() {
        assert_eq!(
            error("a: *zz\n"),
            "found undefined alias zz\n in 'reader', line 1, column 4:\n    a: *zz\n       ^\n"
        );
    }

    #[test]
    fn scanner_errors_use_snakeyaml_words() {
        assert!(
            error("a: 1\n b: 2\n").starts_with(
                "mapping values are not allowed here\n in 'reader', line 2, column 3:"
            )
        );
        assert!(error("a: b\nc\nd: e\n").starts_with(
            "while scanning a simple key\n in 'reader', line 2, column 1:\n    c\n    ^\ncould not find expected ':'\n in 'reader', line 3, column 1:"
        ));
        let quoted = error("a: \"x\n");
        assert!(
            quoted.starts_with("while scanning a quoted scalar\n in 'reader', line 1, column 4:")
        );
        assert!(quoted.contains("found unexpected end of stream\n in 'reader', line 2, column 1:"));
        assert!(error("a:\tb\n").starts_with(
            "while scanning for the next token\nfound character '\\t(TAB)' that cannot start any token. (Do not use \\t(TAB) for indentation)\n in 'reader', line 1, column 3:"
        ));
    }

    #[test]
    fn flow_mapping_errors_name_the_mapping() {
        let e = error("a: {b: 1 ]}\n");
        assert!(
            e.starts_with("while parsing a flow mapping\n in 'reader', line 1, column 4:"),
            "{e}"
        );
        assert!(
            e.contains("expected ',' or '}', but got ]\n in 'reader', line 1, column 10:"),
            "{e}"
        );
    }
}
