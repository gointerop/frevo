// Derived from jackson-core 2.21.6 src/main/java/com/fasterxml/jackson/core/json/ReaderBasedJsonParser.java,
// .../core/base/ParserBase.java, .../core/base/ParserMinimalBase.java, .../core/JsonLocation.java and
// .../core/StreamReadConstraints.java, and from jackson-databind 2.21.6
// src/main/java/com/fasterxml/jackson/databind/deser/std/{MapDeserializer,StdDeserializer,UntypedObjectDeserializerNR}.java
// (the versions in the pinned image's WEB-INF/lib; Maven Central sources jars), and from
// spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/env/SpringApplicationJsonEnvironmentPostProcessor.java
// and .../boot/json/{JacksonJsonParser,AbstractJsonParser}.java at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2007-, Tatu Saloranta (tatu.saloranta@iki.fi) (Jackson), and
// 2012-present the original author or authors (Spring Boot), licensed under the Apache
// License, Version 2.0.
// Modified by the Frevo authors: only the path `ObjectMapper.readValue(String, Map)` takes
// with default features is kept, over one in-memory buffer, as one recursive reader.

//! `SPRING_APPLICATION_JSON` (config.args.006-.009).
//!
//! Spring Boot's `SpringApplicationJsonEnvironmentPostProcessor` looks, in source order,
//! for the first source with a non-empty `String` under `spring.application.json` or
//! `SPRING_APPLICATION_JSON` (relaxed spellings of the first counting too), parses it with Jackson 2 (the image ships
//! `jackson-databind` 2.21.6) into a `Map<String, Object>`, and flattens it:
//!
//! - nested objects join their keys with `.`, arrays index `[i]`;
//! - an empty object or array stays a value (`java.util.LinkedHashMap` `{}`,
//!   `java.util.ArrayList` `[]`), unlike YAML;
//! - `null` stays as a name with no value, which every lookup skips;
//! - numbers are `Integer`, `Long` or `BigInteger` by size, or `Double`; `true`/`false`
//!   are `Boolean`; strings are `String` (config.args.006).
//!
//! Only that first value is read: a `SPRING_APPLICATION_JSON` beside a
//! `--spring.application.json` is ignored (config.args.008). An empty map adds no source.
//! The JSON source ranks below the command-line arguments and above the system
//! properties, wherever the value came from. Every value's origin is the holder's
//! (`"spring.application.json" from property source "commandLineArgs"`,
//! `System Environment Property "SPRING_APPLICATION_JSON"`).
//!
//! Failures are Jackson's, wrapped in `org.springframework.boot.json.JsonParseException:
//! Cannot parse JSON` (config.args.007): every message and location of the parser for
//! the default feature set (no comments, no single quotes, no leading zeros, no
//! `NaN`), the stream constraints (nesting depth 1000, number length 1000, name length
//! 50000), trailing content ignored after the root object, the root token checks of
//! `MapDeserializer` and, for a root `null`, the `NullPointerException` Spring then
//! throws.
//!
//! Known differences from Jackson, none reachable from the recorded corpus: a lone
//! surrogate escape (`\uD800`) becomes `?`, which is how HAPI prints it, since a Rust
//! string cannot hold it; for
//! characters above U+00FF, Java's `Character.isJavaIdentifierStart`/`Part` (which only
//! decide how much of an unrecognised token an error message quotes) are approximated by
//! Unicode's alphabetic and numeric properties; the length a name-length error reports
//! for a name with escapes is the exact length, where Jackson counts in buffer segments.

use crate::exception::JavaException;
use crate::value::JavaValue;

const SOURCE: &str = "REDACTED (`StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION` disabled)";
const VALID_VALUES: &str =
    "(JSON String, Number, Array, Object or token 'null', 'true' or 'false')";
const MAX_DEPTH: usize = 1000;
const MAX_NUMBER_LENGTH: i64 = 1000;
const MAX_NAME_LENGTH: usize = 50_000;
const MAX_ERROR_TOKEN_LENGTH: usize = 256;

const JSON_PARSE: &str = "com.fasterxml.jackson.core.JsonParseException";
const JSON_EOF: &str = "com.fasterxml.jackson.core.io.JsonEOFException";
const STREAM_CONSTRAINTS: &str = "com.fasterxml.jackson.core.exc.StreamConstraintsException";
const MISMATCHED_INPUT: &str = "com.fasterxml.jackson.databind.exc.MismatchedInputException";
const INVALID_FORMAT: &str = "com.fasterxml.jackson.databind.exc.InvalidFormatException";
const MAP_TYPE: &str = "`java.util.LinkedHashMap<java.lang.String,java.lang.Object>`";

/// A parsed JSON value, as Jackson's untyped deserializer builds it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Json {
    Null,
    Scalar(JavaValue),
    Map(Vec<(String, Json)>),
    List(Vec<Json>),
}

/// `LinkedHashMap.put`.
fn put(map: &mut Vec<(String, Json)>, key: String, value: Json) {
    if let Some(slot) = map.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
    } else {
        map.push((key, value));
    }
}

/// A Jackson `JsonLocation` as `toString()` prints it for redacted content.
#[derive(Clone, Copy, Debug)]
struct Location {
    line: u32,
    column: i64,
}

impl Location {
    fn render(self) -> String {
        // Redacted content is not "textual", so a column of 0 or less is not printed.
        if self.column > 0 {
            format!(
                "[Source: {SOURCE}; line: {}, column: {}]",
                self.line, self.column
            )
        } else {
            format!("[Source: {SOURCE}; line: {}]", self.line)
        }
    }
}

fn error(class: &str, message: &str, location: Option<Location>) -> JavaException {
    let message = match location {
        Some(location) => format!("{message}\n at {}", location.render()),
        None => message.to_owned(),
    };
    JavaException::new(class, message)
}

/// `ParserMinimalBase._getCharDesc`.
fn char_desc(ch: u16) -> String {
    let c = char::from_u32(u32::from(ch)).unwrap_or('\u{FFFD}');
    if ch < 0x20 || (0x7F..=0x9F).contains(&ch) {
        return format!("(CTRL-CHAR, code {ch})");
    }
    if ch > 255 {
        return format!("'{c}' (code {ch} / 0x{ch:x})");
    }
    format!("'{c}' (code {ch})")
}

/// `Character.isJavaIdentifierStart(char)`.
fn is_identifier_start(ch: u16) -> bool {
    match ch {
        0x24 | 0x5F => true,
        0x41..=0x5A | 0x61..=0x7A => true,
        0..=0x7F => false,
        0xA2..=0xA5 | 0x20A0..=0x20CF => true,
        0x203F | 0x2040 | 0x2054 | 0xFE33 | 0xFE34 | 0xFE4D..=0xFE4F | 0xFF3F => true,
        0xD800..=0xDFFF => false,
        _ => char::from_u32(u32::from(ch)).is_some_and(char::is_alphabetic),
    }
}

/// `Character.isJavaIdentifierPart(char)`.
fn is_identifier_part(ch: u16) -> bool {
    match ch {
        // Digits, and the "identifier-ignorable" controls.
        0x30..=0x39 | 0x00..=0x08 | 0x0E..=0x1B | 0x7F..=0x9F | 0xAD => true,
        0..=0x7E => is_identifier_start(ch),
        0xD800..=0xDFFF => false,
        _ => {
            is_identifier_start(ch)
                || char::from_u32(u32::from(ch)).is_some_and(char::is_numeric)
                || (0x300..=0x36F).contains(&ch)
                || (0x200B..=0x200F).contains(&ch)
                || (0x202A..=0x202E).contains(&ch)
                || (0x2060..=0x2064).contains(&ch)
                || ch == 0xFEFF
        }
    }
}

/// `CharTypes.charToHex`, which looks up the low byte only.
fn char_to_hex(ch: u16) -> Option<u16> {
    match ch & 0xFF {
        c @ 0x30..=0x39 => Some(c - 0x30),
        c @ 0x41..=0x46 => Some(c - 0x41 + 10),
        c @ 0x61..=0x66 => Some(c - 0x61 + 10),
        _ => None,
    }
}

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const SPACE: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;
const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;
const SLASH: u16 = b'/' as u16;
const HASH: u16 = b'#' as u16;
const COLON: u16 = b':' as u16;
const COMMA: u16 = b',' as u16;
const RCURLY: u16 = b'}' as u16;
const RBRACKET: u16 = b']' as u16;

fn is_digit(c: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&c)
}

/// `JsonReadContext`.
#[derive(Clone, Copy, Debug)]
struct Context {
    kind: ContextKind,
    line: u32,
    column: i64,
    index: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContextKind {
    Root,
    Array,
    Object,
}

impl Context {
    fn type_desc(self) -> &'static str {
        match self.kind {
            ContextKind::Root => "root",
            ContextKind::Array => "Array",
            ContextKind::Object => "Object",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    StartObject,
    EndObject,
    StartArray,
    EndArray,
    String,
    Int(String),
    Float(String),
    True,
    False,
    Null,
}

type R<T> = Result<T, JavaException>;

/// The parser state of `ReaderBasedJsonParser` over one buffer.
struct Parser {
    buf: Vec<u16>,
    ptr: usize,
    row: u32,
    row_start: usize,
    token_row: u32,
    token_col: i64,
    contexts: Vec<Context>,
    /// The value token read together with a field name (`_nextToken`).
    pending: Option<Token>,
}

impl Parser {
    fn new(text: &str) -> Self {
        Self {
            buf: text.encode_utf16().collect(),
            ptr: 0,
            row: 1,
            row_start: 0,
            token_row: 1,
            token_col: 0,
            contexts: vec![Context {
                kind: ContextKind::Root,
                line: 1,
                column: 0,
                index: -1,
            }],
            pending: None,
        }
    }

    fn end(&self) -> usize {
        self.buf.len()
    }

    fn context(&self) -> Context {
        *self.contexts.last().expect("a root context")
    }

    fn current_location(&self) -> Location {
        Location {
            line: self.row,
            column: self.ptr as i64 - self.row_start as i64 + 1,
        }
    }

    fn location_minus_one(&self) -> Location {
        Location {
            line: self.row,
            column: self.ptr as i64 - 1 - self.row_start as i64 + 1,
        }
    }

    fn token_location(&self) -> Location {
        Location {
            line: self.token_row,
            column: self.token_col,
        }
    }

    // ---- error reporting -------------------------------------------------------------

    fn unexpected_char(&self, ch: u16, comment: &str) -> JavaException {
        error(
            JSON_PARSE,
            &format!("Unexpected character ({}): {comment}", char_desc(ch)),
            Some(self.location_minus_one()),
        )
    }

    fn unexpected_number_char(&self, ch: u16, comment: &str) -> JavaException {
        error(
            JSON_PARSE,
            &format!(
                "Unexpected character ({}) in numeric value: {comment}",
                char_desc(ch)
            ),
            Some(self.location_minus_one()),
        )
    }

    fn invalid_eof(&self, message: &str) -> JavaException {
        error(
            JSON_EOF,
            &format!("Unexpected end-of-input{message}"),
            Some(self.current_location()),
        )
    }

    fn read_error(&self, message: &str) -> JavaException {
        error(JSON_PARSE, message, Some(self.current_location()))
    }

    fn invalid_space(&self, ch: u16) -> JavaException {
        self.read_error(&format!(
            "Illegal character ({}): only regular white space (\\r, \\n, \\t) is allowed between tokens",
            char_desc(ch)
        ))
    }

    fn unquoted_space(&self, ch: u16, desc: &str) -> JavaException {
        error(
            JSON_PARSE,
            &format!(
                "Illegal unquoted character ({}): has to be escaped using backslash to be included in {desc}",
                char_desc(ch)
            ),
            Some(self.location_minus_one()),
        )
    }

    fn start_location(context: Context) -> String {
        Location {
            line: context.line,
            column: context.column,
        }
        .render()
    }

    /// `_reportInvalidToken`: quotes the token and the identifier characters after it.
    fn invalid_token(&mut self, matched: &str) -> JavaException {
        let token_start = self.ptr - matched.encode_utf16().count();
        let location = Location {
            line: self.row,
            column: token_start as i64 - self.row_start as i64 + 1,
        };
        let mut token: Vec<u16> = matched.encode_utf16().collect();
        while self.ptr < self.end() {
            let c = self.buf[self.ptr];
            if !is_identifier_part(c) {
                break;
            }
            self.ptr += 1;
            token.push(c);
            if token.len() >= MAX_ERROR_TOKEN_LENGTH {
                token.extend("...".encode_utf16());
                break;
            }
        }
        error(
            JSON_PARSE,
            &format!(
                "Unrecognized token '{}': was expecting {VALID_VALUES}",
                String::from_utf16_lossy(&token)
            ),
            Some(location),
        )
    }

    // ---- white space ---------------------------------------------------------------

    fn skip_cr(&mut self) {
        if self.ptr < self.end() && self.buf[self.ptr] == LF {
            self.ptr += 1;
        }
        self.row += 1;
        self.row_start = self.ptr;
    }

    fn new_line(&mut self) {
        self.row += 1;
        self.row_start = self.ptr;
    }

    /// `_skipWSOrEnd`: the next significant character, or `None` at the end of the root.
    fn skip_ws_or_end(&mut self) -> R<Option<u16>> {
        while self.ptr < self.end() {
            let i = self.buf[self.ptr];
            self.ptr += 1;
            if i > SPACE {
                if i == SLASH || i == HASH {
                    self.ptr -= 1;
                    return self.skip_ws_or_end2();
                }
                return Ok(Some(i));
            }
            if i != SPACE {
                if i == LF {
                    self.new_line();
                } else if i == CR {
                    self.skip_cr();
                } else if i != TAB {
                    return Err(self.invalid_space(i));
                }
            }
        }
        self.eof_as_next_char()
    }

    fn skip_ws_or_end2(&mut self) -> R<Option<u16>> {
        loop {
            if self.ptr >= self.end() {
                return self.eof_as_next_char();
            }
            let i = self.buf[self.ptr];
            self.ptr += 1;
            if i > SPACE {
                if i == SLASH {
                    return Err(self.skip_comment());
                }
                return Ok(Some(i));
            } else if i != SPACE {
                if i == LF {
                    self.new_line();
                } else if i == CR {
                    self.skip_cr();
                } else if i != TAB {
                    return Err(self.invalid_space(i));
                }
            }
        }
    }

    /// `_skipComment` with comments disabled: always an error.
    fn skip_comment(&self) -> JavaException {
        self.unexpected_char(
            SLASH,
            "maybe a (non-standard) comment? (not recognized as one since Feature 'ALLOW_COMMENTS' not enabled for parser)",
        )
    }

    /// `_eofAsNextChar` / `_handleEOF`.
    fn eof_as_next_char(&self) -> R<Option<u16>> {
        let context = self.context();
        if context.kind != ContextKind::Root {
            let marker = if context.kind == ContextKind::Array {
                "Array"
            } else {
                "Object"
            };
            return Err(self.invalid_eof(&format!(
                ": expected close marker for {marker} (start marker at {})",
                Self::start_location(context)
            )));
        }
        Ok(None)
    }

    /// `_skipColon` and `_skipColon2`: the first character of the value.
    fn skip_colon(&mut self) -> R<u16> {
        if self.ptr + 4 >= self.end() {
            return self.skip_colon2(false);
        }
        let mut c = self.buf[self.ptr];
        if c == COLON {
            self.ptr += 1;
            let mut i = self.buf[self.ptr];
            if i > SPACE {
                if i == SLASH || i == HASH {
                    return self.skip_colon2(true);
                }
                self.ptr += 1;
                return Ok(i);
            }
            if i == SPACE || i == TAB {
                self.ptr += 1;
                i = self.buf[self.ptr];
                if i > SPACE {
                    if i == SLASH || i == HASH {
                        return self.skip_colon2(true);
                    }
                    self.ptr += 1;
                    return Ok(i);
                }
            }
            return self.skip_colon2(true);
        }
        if c == SPACE || c == TAB {
            self.ptr += 1;
            c = self.buf[self.ptr];
        }
        if c == COLON {
            self.ptr += 1;
            let mut i = self.buf[self.ptr];
            if i > SPACE {
                if i == SLASH || i == HASH {
                    return self.skip_colon2(true);
                }
                self.ptr += 1;
                return Ok(i);
            }
            if i == SPACE || i == TAB {
                self.ptr += 1;
                i = self.buf[self.ptr];
                if i > SPACE {
                    if i == SLASH || i == HASH {
                        return self.skip_colon2(true);
                    }
                    self.ptr += 1;
                    return Ok(i);
                }
            }
            return self.skip_colon2(true);
        }
        self.skip_colon2(false)
    }

    fn skip_colon2(&mut self, mut got_colon: bool) -> R<u16> {
        while self.ptr < self.end() {
            let i = self.buf[self.ptr];
            self.ptr += 1;
            if i > SPACE {
                if i == SLASH {
                    return Err(self.skip_comment());
                }
                if got_colon {
                    return Ok(i);
                }
                if i != COLON {
                    return Err(self.unexpected_char(
                        i,
                        "was expecting a colon to separate field name and value",
                    ));
                }
                got_colon = true;
                continue;
            }
            if i < SPACE {
                if i == LF {
                    self.new_line();
                } else if i == CR {
                    self.skip_cr();
                } else if i != TAB {
                    return Err(self.invalid_space(i));
                }
            }
        }
        Err(self.invalid_eof(&format!(
            " within/between {} entries",
            self.context().type_desc()
        )))
    }

    /// `_skipComma` and `_skipAfterComma2`.
    fn skip_comma(&mut self, i: u16) -> R<u16> {
        if i != COMMA {
            return Err(self.unexpected_char(
                i,
                &format!(
                    "was expecting comma to separate {} entries",
                    self.context().type_desc()
                ),
            ));
        }
        while self.ptr < self.end() {
            let i = self.buf[self.ptr];
            self.ptr += 1;
            if i > SPACE {
                if i == SLASH {
                    return Err(self.skip_comment());
                }
                return Ok(i);
            }
            if i < SPACE {
                if i == LF {
                    self.new_line();
                } else if i == CR {
                    self.skip_cr();
                } else if i != TAB {
                    return Err(self.invalid_space(i));
                }
            }
        }
        // `_constructError`: a plain JsonParseException.
        Err(self.read_error(&format!(
            "Unexpected end-of-input within/between {} entries",
            self.context().type_desc()
        )))
    }

    // ---- contexts --------------------------------------------------------------------

    /// `JsonReadContext.expectComma()`.
    fn expect_comma(&mut self) -> bool {
        let context = self.contexts.last_mut().expect("a context");
        context.index += 1;
        context.kind != ContextKind::Root && context.index > 0
    }

    fn update_location(&mut self) {
        self.token_row = self.row;
        self.token_col = self.ptr as i64 - self.row_start as i64;
    }

    fn create_child(&mut self, kind: ContextKind) -> R<()> {
        self.contexts.push(Context {
            kind,
            line: self.token_row,
            column: self.token_col,
            index: -1,
        });
        let depth = self.contexts.len() - 1;
        if depth > MAX_DEPTH {
            return Err(error(
                STREAM_CONSTRAINTS,
                &format!(
                    "Document nesting depth ({depth}) exceeds the maximum allowed ({MAX_DEPTH}, from `StreamReadConstraints.getMaxNestingDepth()`)"
                ),
                None,
            ));
        }
        Ok(())
    }

    /// `_closeScope`.
    fn close_scope(&mut self, i: u16) -> R<Token> {
        self.update_location();
        let context = self.context();
        let (want, token, expected) = if i == RBRACKET {
            (ContextKind::Array, Token::EndArray, '}')
        } else {
            (ContextKind::Object, Token::EndObject, ']')
        };
        if context.kind != want {
            if context.kind == ContextKind::Root {
                let scope = if i == RCURLY { "Object" } else { "Array" };
                return Err(error(
                    JSON_PARSE,
                    &format!(
                        "Unexpected close marker '{}': no open {scope} to close",
                        char::from(i as u8)
                    ),
                    Some(self.location_minus_one()),
                ));
            }
            return Err(error(
                JSON_PARSE,
                &format!(
                    "Unexpected close marker '{}': expected '{expected}' (for {} starting at {})",
                    char::from(i as u8),
                    context.type_desc(),
                    Self::start_location(context)
                ),
                Some(self.location_minus_one()),
            ));
        }
        self.contexts.pop();
        Ok(token)
    }

    // ---- tokens ----------------------------------------------------------------------

    /// `nextToken()`.
    fn next_token(&mut self) -> R<Option<Token>> {
        if let Some(token) = self.pending.take() {
            // `_nextAfterName`.
            match token {
                Token::StartArray => self.create_child(ContextKind::Array)?,
                Token::StartObject => self.create_child(ContextKind::Object)?,
                _ => {}
            }
            return Ok(Some(token));
        }
        let Some(mut i) = self.skip_ws_or_end()? else {
            return Ok(None);
        };
        if i | 0x20 == RCURLY {
            return self.close_scope(i).map(Some);
        }
        if self.expect_comma() {
            i = self.skip_comma(i)?;
        }
        debug_assert!(
            self.context().kind != ContextKind::Object,
            "names are read by next_field_name"
        );
        self.update_location();
        let token = match i {
            QUOTE => Token::String,
            0x5B => {
                self.create_child(ContextKind::Array)?;
                Token::StartArray
            }
            0x7B => {
                self.create_child(ContextKind::Object)?;
                Token::StartObject
            }
            RCURLY => return Err(self.unexpected_char(i, "expected a value")),
            _ => self.value_token(i)?,
        };
        Ok(Some(token))
    }

    /// `nextFieldName()`: the next name of the current object, or `None` at its end.
    fn next_field_name(&mut self) -> R<Option<String>> {
        let Some(mut i) = self.skip_ws_or_end()? else {
            return Ok(None);
        };
        if i | 0x20 == RCURLY {
            self.close_scope(i)?;
            return Ok(None);
        }
        if self.expect_comma() {
            i = self.skip_comma(i)?;
        }
        let name = if i == QUOTE {
            self.parse_name()?
        } else {
            return Err(self.unexpected_char(i, "was expecting double-quote to start field name"));
        };
        let i = self.skip_colon()?;
        self.update_location();
        self.pending = Some(match i {
            QUOTE => Token::String,
            0x5B => Token::StartArray,
            0x7B => Token::StartObject,
            _ => self.value_token(i)?,
        });
        Ok(Some(name))
    }

    /// The scalar tokens of `nextToken`'s and `nextFieldName`'s switch.
    fn value_token(&mut self, i: u16) -> R<Token> {
        match i {
            0x74 => {
                self.match_literal("true")?;
                Ok(Token::True)
            }
            0x66 => {
                self.match_literal("false")?;
                Ok(Token::False)
            }
            0x6E => {
                self.match_literal("null")?;
                Ok(Token::Null)
            }
            0x2D => self.parse_signed_number(true),
            0x30..=0x39 => self.parse_unsigned_number(i),
            _ => self.handle_odd_value(i),
        }
    }

    /// `_matchTrue`, `_matchFalse`, `_matchNull`: the fast path, then `_matchToken`.
    fn match_literal(&mut self, literal: &str) -> R<()> {
        let rest: Vec<u16> = literal[1..].encode_utf16().collect();
        let ptr = self.ptr;
        if ptr + rest.len() < self.end() && self.buf[ptr..ptr + rest.len()] == rest[..] {
            let c = self.buf[ptr + rest.len()];
            if c < u16::from(b'0') || c == RBRACKET || c == RCURLY {
                self.ptr = ptr + rest.len();
                return Ok(());
            }
        }
        self.match_token(literal, 1)
    }

    /// `_matchToken` and `_matchToken2`.
    fn match_token(&mut self, matched: &str, mut i: usize) -> R<()> {
        let chars: Vec<u16> = matched.encode_utf16().collect();
        let len = chars.len();
        while i < len {
            if self.ptr >= self.end() || self.buf[self.ptr] != chars[i] {
                return Err(self.invalid_token(&matched[..i]));
            }
            self.ptr += 1;
            i += 1;
        }
        if self.ptr >= self.end() {
            return Ok(());
        }
        let ch = self.buf[self.ptr];
        if ch >= u16::from(b'0') && ch != RBRACKET && ch != RCURLY && is_identifier_part(ch) {
            return Err(self.invalid_token(matched));
        }
        Ok(())
    }

    /// `_handleOddValue` with default features.
    fn handle_odd_value(&mut self, i: u16) -> R<Token> {
        match i {
            0x4E => {
                self.match_token("NaN", 1)?;
                return Err(self.read_error(
                    "Non-standard token 'NaN': enable `JsonReadFeature.ALLOW_NON_NUMERIC_NUMBERS` to allow",
                ));
            }
            0x49 => {
                self.match_token("Infinity", 1)?;
                return Err(self.read_error(
                    "Non-standard token 'Infinity': enable `JsonReadFeature.ALLOW_NON_NUMERIC_NUMBERS` to allow",
                ));
            }
            0x2B => {
                if self.ptr >= self.end() {
                    return Err(self.invalid_eof(" in a Number value"));
                }
                let ch = self.buf[self.ptr];
                self.ptr += 1;
                return Err(self.handle_invalid_number_start(ch, false, true));
            }
            _ => {}
        }
        if is_identifier_start(i) {
            let matched = String::from_utf16_lossy(&[i]);
            return Err(self.invalid_token(&matched));
        }
        Err(self.unexpected_char(i, &format!("expected a valid value {VALID_VALUES}")))
    }

    // ---- names and strings ---------------------------------------------------------

    /// `_parseName` / `_parseName2`.
    fn parse_name(&mut self) -> R<String> {
        let mut out = Vec::new();
        loop {
            if self.ptr >= self.end() {
                return Err(self.invalid_eof(" in field name"));
            }
            let c = self.buf[self.ptr];
            self.ptr += 1;
            let c = if c == BACKSLASH {
                self.decode_escaped()?
            } else if c == QUOTE {
                break;
            } else if c < SPACE {
                return Err(self.unquoted_space(c, "name"));
            } else {
                c
            };
            out.push(c);
        }
        if out.len() > MAX_NAME_LENGTH {
            return Err(error(
                STREAM_CONSTRAINTS,
                &format!(
                    "Name length ({}) exceeds the maximum allowed ({MAX_NAME_LENGTH}, from `StreamReadConstraints.getMaxNameLength()`)",
                    out.len()
                ),
                None,
            ));
        }
        Ok(java_string(&out))
    }

    /// `_finishString` / `_finishString2`.
    fn finish_string(&mut self) -> R<String> {
        let mut out = Vec::new();
        loop {
            if self.ptr >= self.end() {
                return Err(self.invalid_eof(": was expecting closing quote for a string value"));
            }
            let c = self.buf[self.ptr];
            self.ptr += 1;
            let c = if c == QUOTE {
                break;
            } else if c == BACKSLASH {
                self.decode_escaped()?
            } else if c < SPACE {
                return Err(self.unquoted_space(c, "string value"));
            } else {
                c
            };
            out.push(c);
        }
        Ok(java_string(&out))
    }

    /// `_decodeEscaped`.
    fn decode_escaped(&mut self) -> R<u16> {
        if self.ptr >= self.end() {
            return Err(self.invalid_eof(" in character escape sequence"));
        }
        let c = self.buf[self.ptr];
        self.ptr += 1;
        let simple = match c {
            0x62 => Some(0x08),
            0x74 => Some(0x09),
            0x6E => Some(0x0A),
            0x66 => Some(0x0C),
            0x72 => Some(0x0D),
            QUOTE | SLASH | BACKSLASH => Some(c),
            0x75 => None,
            _ => {
                return Err(error(
                    JSON_PARSE,
                    &format!("Unrecognized character escape {}", char_desc(c)),
                    Some(self.location_minus_one()),
                ));
            }
        };
        if let Some(s) = simple {
            return Ok(s);
        }
        let mut value: u16 = 0;
        for _ in 0..4 {
            if self.ptr >= self.end() {
                return Err(self.invalid_eof(" in character escape sequence"));
            }
            let ch = self.buf[self.ptr];
            self.ptr += 1;
            let Some(digit) = char_to_hex(ch) else {
                return Err(
                    self.unexpected_char(ch, "expected a hex-digit for character escape sequence")
                );
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    // ---- numbers ---------------------------------------------------------------------

    fn in_root(&self) -> bool {
        self.context().kind == ContextKind::Root
    }

    fn text(&self, from: usize, to: usize) -> String {
        String::from_utf16_lossy(&self.buf[from..to])
    }

    /// `_parseUnsignedNumber`.
    fn parse_unsigned_number(&mut self, first: u16) -> R<Token> {
        let mut ptr = self.ptr;
        let start = ptr - 1;
        if first == u16::from(b'0') {
            return self.parse_number2(false, start);
        }
        let mut int_len = 1;
        let ch = loop {
            if ptr >= self.end() {
                self.ptr = start;
                return self.parse_number2(false, start);
            }
            let ch = self.buf[ptr];
            ptr += 1;
            if !is_digit(ch) {
                break ch;
            }
            int_len += 1;
        };
        if ch == u16::from(b'.') || ch | 0x20 == u16::from(b'e') {
            self.ptr = ptr;
            return self.parse_float(ch, start, ptr, false, int_len);
        }
        ptr -= 1;
        self.ptr = ptr;
        if self.in_root() {
            self.verify_root_space(ch)?;
        }
        let text = self.text(start, ptr);
        Self::reset_int(int_len, text)
    }

    /// `_parseFloat`.
    fn parse_float(
        &mut self,
        mut ch: u16,
        start: usize,
        mut ptr: usize,
        neg: bool,
        int_len: i64,
    ) -> R<Token> {
        let end = self.end();
        let mut fract_len = 0;
        if ch == u16::from(b'.') {
            loop {
                if ptr >= end {
                    return self.parse_number2(neg, start);
                }
                ch = self.buf[ptr];
                ptr += 1;
                if !is_digit(ch) {
                    break;
                }
                fract_len += 1;
            }
            if fract_len == 0 {
                return Err(
                    self.unexpected_number_char(ch, "Decimal point not followed by a digit")
                );
            }
        }
        let mut exp_len = 0;
        if ch | 0x20 == u16::from(b'e') {
            if ptr >= end {
                self.ptr = start;
                return self.parse_number2(neg, start);
            }
            ch = self.buf[ptr];
            ptr += 1;
            if ch == u16::from(b'-') || ch == u16::from(b'+') {
                if ptr >= end {
                    self.ptr = start;
                    return self.parse_number2(neg, start);
                }
                ch = self.buf[ptr];
                ptr += 1;
            }
            while is_digit(ch) {
                exp_len += 1;
                if ptr >= end {
                    self.ptr = start;
                    return self.parse_number2(neg, start);
                }
                ch = self.buf[ptr];
                ptr += 1;
            }
            if exp_len == 0 {
                return Err(
                    self.unexpected_number_char(ch, "Exponent indicator not followed by a digit")
                );
            }
        }
        ptr -= 1;
        self.ptr = ptr;
        if self.in_root() {
            self.verify_root_space(ch)?;
        }
        let text = self.text(start, ptr);
        Self::reset_float(int_len, fract_len, exp_len, text)
    }

    /// `_parseSignedNumber`.
    fn parse_signed_number(&mut self, negative: bool) -> R<Token> {
        let mut ptr = self.ptr;
        let start = if negative { ptr - 1 } else { ptr };
        let end = self.end();
        if ptr >= end {
            return self.parse_number2(negative, start);
        }
        let mut ch = self.buf[ptr];
        ptr += 1;
        if !is_digit(ch) {
            self.ptr = ptr;
            if ch == u16::from(b'.') {
                // `_parseFloatThatStartsWithPeriod`, feature disabled.
                return self.handle_odd_value(u16::from(b'.'));
            }
            return Err(self.handle_invalid_number_start(ch, negative, true));
        }
        if ch == u16::from(b'0') {
            return self.parse_number2(negative, start);
        }
        let mut int_len = 1;
        loop {
            if ptr >= end {
                return self.parse_number2(negative, start);
            }
            ch = self.buf[ptr];
            ptr += 1;
            if !is_digit(ch) {
                break;
            }
            int_len += 1;
        }
        if ch == u16::from(b'.') || ch | 0x20 == u16::from(b'e') {
            self.ptr = ptr;
            return self.parse_float(ch, start, ptr, negative, int_len);
        }
        ptr -= 1;
        self.ptr = ptr;
        if self.in_root() {
            self.verify_root_space(ch)?;
        }
        let text = self.text(start, ptr);
        Self::reset_int(int_len, text)
    }

    /// `_parseNumber2`: the careful path, used at the end of the input and after a `0`.
    fn parse_number2(&mut self, neg: bool, start: usize) -> R<Token> {
        self.ptr = if neg { start + 1 } else { start };
        let mut out: Vec<u16> = Vec::new();
        if neg {
            out.push(u16::from(b'-'));
        }
        let mut int_len: i64 = 0;
        let mut c = if self.ptr < self.end() {
            let c = self.buf[self.ptr];
            self.ptr += 1;
            c
        } else {
            return Err(self.invalid_eof("No digit following sign"));
        };
        if c == u16::from(b'0') {
            c = self.verify_no_leading_zeroes()?;
        }
        let mut eof = false;
        while is_digit(c) {
            int_len += 1;
            out.push(c);
            if self.ptr >= self.end() {
                c = 0;
                eof = true;
                break;
            }
            c = self.buf[self.ptr];
            self.ptr += 1;
        }
        if int_len == 0 {
            return Err(self.handle_invalid_number_start(c, neg, false));
        }
        let mut fract_len: i64 = -1;
        if c == u16::from(b'.') {
            fract_len = 0;
            out.push(c);
            loop {
                if self.ptr >= self.end() {
                    eof = true;
                    break;
                }
                c = self.buf[self.ptr];
                self.ptr += 1;
                if !is_digit(c) {
                    break;
                }
                fract_len += 1;
                out.push(c);
            }
            if fract_len == 0 {
                return Err(self.unexpected_number_char(c, "Decimal point not followed by a digit"));
            }
        }
        let mut exp_len: i64 = -1;
        if c | 0x20 == u16::from(b'e') {
            exp_len = 0;
            out.push(c);
            c = self.next_char_or_eof("expected a digit for number exponent")?;
            if c == u16::from(b'-') || c == u16::from(b'+') {
                out.push(c);
                c = self.next_char_or_eof("expected a digit for number exponent")?;
            }
            while is_digit(c) {
                exp_len += 1;
                out.push(c);
                if self.ptr >= self.end() {
                    eof = true;
                    break;
                }
                c = self.buf[self.ptr];
                self.ptr += 1;
            }
            if exp_len == 0 {
                return Err(
                    self.unexpected_number_char(c, "Exponent indicator not followed by a digit")
                );
            }
        }
        if !eof {
            self.ptr -= 1;
            if self.in_root() {
                self.verify_root_space(c)?;
            }
        }
        let text = java_string(&out);
        if fract_len < 0 && exp_len < 0 {
            return Self::reset_int(int_len, text);
        }
        Self::reset_float(int_len, fract_len, exp_len, text)
    }

    /// `getNextChar(eofMsg)`.
    fn next_char_or_eof(&mut self, message: &str) -> R<u16> {
        if self.ptr >= self.end() {
            return Err(self.invalid_eof(message));
        }
        let c = self.buf[self.ptr];
        self.ptr += 1;
        Ok(c)
    }

    /// `_verifyNoLeadingZeroes` / `_verifyNLZ2` with leading zeros disallowed.
    fn verify_no_leading_zeroes(&self) -> R<u16> {
        if self.ptr >= self.end() || !is_digit(self.buf[self.ptr]) {
            return Ok(u16::from(b'0'));
        }
        Err(self.read_error("Invalid numeric value: Leading zeroes not allowed"))
    }

    /// `_handleInvalidNumberStart`.
    fn handle_invalid_number_start(
        &mut self,
        ch: u16,
        negative: bool,
        has_sign: bool,
    ) -> JavaException {
        if ch == u16::from(b'I') {
            if self.ptr >= self.end() {
                return self.invalid_eof(" in a Number value");
            }
            let next = self.buf[self.ptr];
            self.ptr += 1;
            let matched = match next {
                0x4E => Some(if negative { "-INF" } else { "+INF" }),
                0x6E => Some(if negative { "-Infinity" } else { "+Infinity" }),
                _ => None,
            };
            if let Some(matched) = matched {
                if let Err(e) = self.match_token(matched, 3) {
                    return e;
                }
                return self.read_error(&format!(
                    "Non-standard token '{matched}': enable `JsonReadFeature.ALLOW_NON_NUMERIC_NUMBERS` to allow"
                ));
            }
        }
        if has_sign && !negative {
            return self.unexpected_number_char(
                u16::from(b'+'),
                "JSON spec does not allow numbers to have plus signs: enable `JsonReadFeature.ALLOW_LEADING_PLUS_SIGN_FOR_NUMBERS` to allow",
            );
        }
        let message = if negative {
            "expected digit (0-9) to follow minus sign, for valid numeric value"
        } else {
            "expected digit (0-9) for valid numeric value"
        };
        self.unexpected_number_char(ch, message)
    }

    /// `_verifyRootSpace`: the pointer is at `ch`.
    fn verify_root_space(&mut self, ch: u16) -> R<()> {
        self.ptr += 1;
        match ch {
            SPACE | TAB => Ok(()),
            CR => {
                self.ptr -= 1;
                Ok(())
            }
            LF => {
                self.new_line();
                Ok(())
            }
            _ => Err(self.unexpected_char(ch, "Expected space separating root-level values")),
        }
    }

    fn number_length_error(length: i64) -> JavaException {
        error(
            STREAM_CONSTRAINTS,
            &format!(
                "Number value length ({length}) exceeds the maximum allowed ({MAX_NUMBER_LENGTH}, from `StreamReadConstraints.getMaxNumberLength()`)"
            ),
            None,
        )
    }

    /// `resetInt`.
    fn reset_int(int_len: i64, text: String) -> R<Token> {
        if int_len > MAX_NUMBER_LENGTH {
            return Err(Self::number_length_error(int_len));
        }
        Ok(Token::Int(text))
    }

    /// `resetFloat`.
    fn reset_float(int_len: i64, fract_len: i64, exp_len: i64, text: String) -> R<Token> {
        let length = int_len + fract_len + exp_len;
        if length > MAX_NUMBER_LENGTH {
            return Err(Self::number_length_error(length));
        }
        Ok(Token::Float(text))
    }

    // ---- databind --------------------------------------------------------------------

    /// One untyped value whose first token is `token`.
    fn read_value(&mut self, token: Token) -> R<Json> {
        Ok(match token {
            Token::StartObject => Json::Map(self.read_object()?),
            Token::StartArray => {
                let mut items = Vec::new();
                loop {
                    let token = self.next_token()?.expect("an array ends before the root");
                    if token == Token::EndArray {
                        break;
                    }
                    items.push(self.read_value(token)?);
                }
                Json::List(items)
            }
            Token::String => Json::Scalar(JavaValue::String(self.finish_string()?)),
            Token::Int(text) => Json::Scalar(int_value(&text)),
            Token::Float(text) => Json::Scalar(JavaValue::Double(text.parse().unwrap_or(f64::NAN))),
            Token::True => Json::Scalar(JavaValue::Boolean(true)),
            Token::False => Json::Scalar(JavaValue::Boolean(false)),
            Token::Null => Json::Null,
            Token::EndObject | Token::EndArray => unreachable!("close markers end a container"),
        })
    }

    /// The entries of the object whose `{` was the last token.
    fn read_object(&mut self) -> R<Vec<(String, Json)>> {
        let mut entries = Vec::new();
        while let Some(key) = self.next_field_name()? {
            let token = self.next_token()?.expect("a value after a name");
            let value = self.read_value(token)?;
            put(&mut entries, key, value);
        }
        Ok(entries)
    }

    /// `ObjectMapper.readValue(json, Map<String, Object>)`: `None` for a root `null`.
    fn read_root_map(&mut self) -> R<Option<Vec<(String, Json)>>> {
        let Some(token) = self.next_token()? else {
            return Err(error(
                MISMATCHED_INPUT,
                "No content to map due to end-of-input",
                Some(self.token_location()),
            ));
        };
        let mismatch = |p: &Self, shape: &str, token: &str| {
            error(
                MISMATCHED_INPUT,
                &format!(
                    "Cannot deserialize value of type {MAP_TYPE} from {shape} value (token `JsonToken.{token}`)"
                ),
                Some(p.token_location()),
            )
        };
        match token {
            Token::StartObject => self.read_object().map(Some),
            Token::Null => Ok(None),
            Token::String => {
                let text = self.finish_string()?;
                let trimmed = text.trim_matches(|c: char| c <= ' ');
                if trimmed.is_empty() {
                    return Err(error(
                        INVALID_FORMAT,
                        "Cannot coerce empty String (\"\") to element of `java.util.LinkedHashMap` (but could if coercion was enabled using `CoercionConfig`)",
                        Some(self.token_location()),
                    ));
                }
                Err(error(
                    MISMATCHED_INPUT,
                    &format!(
                        "Cannot construct instance of `java.util.LinkedHashMap` (although at least one Creator exists): no String-argument constructor/factory method to deserialize from String value ('{trimmed}')"
                    ),
                    Some(self.token_location()),
                ))
            }
            Token::StartArray => Err(mismatch(self, "Array", "START_ARRAY")),
            Token::Int(_) => Err(mismatch(self, "Integer", "VALUE_NUMBER_INT")),
            Token::Float(_) => Err(mismatch(self, "Floating-point", "VALUE_NUMBER_FLOAT")),
            Token::True => Err(mismatch(self, "Boolean", "VALUE_TRUE")),
            Token::False => Err(mismatch(self, "Boolean", "VALUE_FALSE")),
            Token::EndObject | Token::EndArray => unreachable!("a root close marker fails"),
        }
    }
}

/// A Java string with its UTF-16 code units: an unpaired surrogate, which a Rust string
/// cannot hold, becomes `?`, which is what HAPI prints for it (Java's UTF-8 encoder
/// replaces it so).
fn java_string(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|c| c.unwrap_or('?'))
        .collect()
}

/// `getNumberValue()` for an integer: `Integer`, `Long` or `BigInteger`, by size.
fn int_value(text: &str) -> JavaValue {
    if let Ok(i) = text.parse::<i32>() {
        return JavaValue::Integer(i);
    }
    if let Ok(l) = text.parse::<i64>() {
        return JavaValue::Long(l);
    }
    JavaValue::BigInteger(text.to_owned())
}

/// `JacksonJsonParser.parseMap(json)`: the map, or `None` for a JSON `null`.
///
/// # Errors
///
/// `org.springframework.boot.json.JsonParseException: Cannot parse JSON`, caused by
/// Jackson's exception.
pub(crate) fn parse_map(json: &str) -> Result<Option<Vec<(String, Json)>>, JavaException> {
    Parser::new(json).read_root_map().map_err(|e| {
        JavaException::new(
            "org.springframework.boot.json.JsonParseException",
            "Cannot parse JSON",
        )
        .caused_by(e)
    })
}

/// A flattened JSON value: `None` for `null`.
pub(crate) type FlatValue = Option<JavaValue>;

/// `SpringApplicationJsonEnvironmentPostProcessor.flatten`.
pub(crate) fn flatten(map: Vec<(String, Json)>) -> Vec<(String, FlatValue)> {
    let mut result: Vec<(String, FlatValue)> = Vec::new();
    flatten_into(None, &mut result, map);
    result
}

fn flatten_into(
    prefix: Option<&str>,
    result: &mut Vec<(String, FlatValue)>,
    map: Vec<(String, Json)>,
) {
    let name_prefix = prefix.map_or_else(String::new, |p| format!("{p}."));
    for (key, value) in map {
        extract(format!("{name_prefix}{key}"), result, value);
    }
}

fn extract(name: String, result: &mut Vec<(String, FlatValue)>, value: Json) {
    match value {
        Json::Map(map) if map.is_empty() => flat_put(result, name, Some(JavaValue::EmptyMap)),
        Json::Map(map) => flatten_into(Some(&name), result, map),
        Json::List(items) if items.is_empty() => {
            flat_put(result, name, Some(JavaValue::EmptyList));
        }
        Json::List(items) => {
            for (i, item) in items.into_iter().enumerate() {
                extract(format!("{name}[{i}]"), result, item);
            }
        }
        Json::Scalar(v) => flat_put(result, name, Some(v)),
        Json::Null => flat_put(result, name, None),
    }
}

fn flat_put(result: &mut Vec<(String, FlatValue)>, name: String, value: FlatValue) {
    if let Some(slot) = result.iter_mut().find(|(k, _)| *k == name) {
        slot.1 = value;
    } else {
        result.push((name, value));
    }
}

/// `processJson`: the flattened entries, `None` when the map is empty.
///
/// # Errors
///
/// The parse failure, or `NullPointerException` for a JSON `null`.
pub(crate) fn process(json: &str) -> Result<Option<Vec<(String, FlatValue)>>, JavaException> {
    let Some(map) = parse_map(json)? else {
        return Err(JavaException::new(
            "java.lang.NullPointerException",
            "Cannot invoke \"java.util.Map.isEmpty()\" because \"map\" is null",
        ));
    };
    if map.is_empty() {
        return Ok(None);
    }
    Ok(Some(flatten(map)))
}
