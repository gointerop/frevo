// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/env/OriginTrackedPropertiesLoader.java
// and .../boot/env/PropertiesPropertySourceLoader.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the reader works over the resource's bytes with an emulation
// of the JDK's `LineNumberReader`, line continuation is a loop instead of recursion, and the
// `.xml` branch of `PropertiesPropertySourceLoader` is not ported (`DEV-0031`).

//! `.properties` documents as Spring Boot 3.5.14 loads them
//! (`OriginTrackedPropertiesLoader.load()`, which `PropertiesPropertySourceLoader` calls
//! with list expansion on).
//!
//! The syntax (config.properties.001-.007):
//!
//! - a line's leading spaces, tabs and form feeds are skipped;
//! - a line whose first character is `#` or `!` is a comment, except that `#---` or
//!   `!---` alone at column 0 (trailing whitespace allowed) separates documents, unless
//!   the line before was a comment with the same prefix character;
//! - the key ends at the first unescaped `=` or `:`, or at the first non-whitespace
//!   character after whitespace; it is trimmed as Java's `String.trim` does;
//! - the value starts after the separator and any whitespace, and runs to the end of the
//!   line, trailing whitespace kept;
//! - `\t`, `\r`, `\n`, `\f` and `\uXXXX` are escapes, any other escaped character stands
//!   for itself, and a backslash before a line break continues the value on the next
//!   line, whose leading whitespace is skipped;
//! - a key ending `[]` is expanded: its value is split at unescaped commas into
//!   `key[0]`, `key[1]`, and so on;
//! - an empty key is dropped; a repeated key keeps its first position and its last value.
//!
//! The resource is decoded as ISO-8859-1, as Spring reads it: every byte is one
//! character, so a UTF-8 encoded non-ASCII character reads as two or more Latin-1
//! characters. Every value is a `String` (config.properties.006) whose origin is the
//! position of its first character, in Spring's own column count (an escape sequence
//! counts as one column, the four digits of a `\uXXXX` escape as none).

use std::fmt;
use std::sync::Arc;

use crate::origin::{Location, TextResourceOrigin};
use crate::value::{JavaValue, OriginTrackedMap, OriginTrackedValue};

/// End of stream, as `Reader.read()` returns it.
const EOF: i32 = -1;
const LF: i32 = b'\n' as i32;
const CR: i32 = b'\r' as i32;

/// A `.properties` resource that cannot be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertiesError {
    message: &'static str,
}

impl PropertiesError {
    /// The Java class of the exception: `java.lang.IllegalStateException`.
    #[must_use]
    pub fn java_class(&self) -> &'static str {
        "java.lang.IllegalStateException"
    }

    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> &'static str {
        self.message
    }

    /// `toString()`: `<class>: <message>`.
    #[must_use]
    pub fn to_java_string(&self) -> String {
        format!("{}: {}", self.java_class(), self.message)
    }
}

impl fmt::Display for PropertiesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_java_string())
    }
}

impl std::error::Error for PropertiesError {}

/// Loads one `.properties` resource: `OriginTrackedPropertiesLoader.load()`.
///
/// `resource` is the resource's description as origins print it (for example
/// `URL [file:./application.properties]`). Empty documents are not returned, so the
/// result's indices are Spring's document numbers (`<name> (document #i)` when there
/// are several).
///
/// # Errors
///
/// `IllegalStateException: Malformed \uxxxx encoding.` when a `\u` escape is not
/// followed by four hexadecimal digits, wherever it occurs.
pub fn load(bytes: &[u8], resource: &Arc<str>) -> Result<Vec<OriginTrackedMap>, PropertiesError> {
    let mut documents: Vec<OriginTrackedMap> = Vec::new();
    let mut document = OriginTrackedMap::new();
    let mut buffer: Vec<u16> = Vec::new();
    let mut reader = CharacterReader::new(bytes);
    while reader.read()? {
        if reader.is_comment_prefix_character() {
            let comment_prefix_character = reader.character;
            if is_new_document(&mut reader)? {
                if !document.is_empty() {
                    documents.push(document);
                }
                document = OriginTrackedMap::new();
            } else {
                // A comment right after a separator reopens the document before it.
                if document.is_empty() {
                    if let Some(previous) = documents.pop() {
                        document = previous;
                    }
                }
                reader.last_line_comment_prefix_character = comment_prefix_character;
                reader.skip_comment();
            }
        } else {
            reader.last_line_comment_prefix_character = -1;
            load_key_and_value(&mut document, &mut reader, &mut buffer, resource)?;
        }
    }
    if !document.is_empty() {
        documents.push(document);
    }
    Ok(documents)
}

fn load_key_and_value(
    document: &mut OriginTrackedMap,
    reader: &mut CharacterReader<'_>,
    buffer: &mut Vec<u16>,
    resource: &Arc<str>,
) -> Result<(), PropertiesError> {
    load_key(buffer, reader)?;
    let mut key = java_trim(buffer).to_vec();
    if key.ends_with(&[u16::from(b'['), u16::from(b']')]) {
        key.truncate(key.len() - 2);
        let key = String::from_utf16_lossy(&key);
        let mut index = 0usize;
        loop {
            let value = load_value(buffer, reader, true, resource)?;
            put(document, format!("{key}[{index}]"), value);
            index += 1;
            if !reader.is_end_of_line() {
                reader.read()?;
            }
            if reader.is_end_of_line() {
                break;
            }
        }
    } else {
        let value = load_value(buffer, reader, false, resource)?;
        put(document, String::from_utf16_lossy(&key), value);
    }
    Ok(())
}

/// `Document.put`: an empty key is dropped.
fn put(document: &mut OriginTrackedMap, key: String, value: OriginTrackedValue) {
    if !key.is_empty() {
        document.put(key, value);
    }
}

fn load_key(
    buffer: &mut Vec<u16>,
    reader: &mut CharacterReader<'_>,
) -> Result<(), PropertiesError> {
    buffer.clear();
    let mut previous_whitespace = false;
    while !reader.is_end_of_line() {
        if reader.is_property_delimiter() {
            reader.read()?;
            return Ok(());
        }
        if !reader.is_white_space() && previous_whitespace {
            return Ok(());
        }
        previous_whitespace = reader.is_white_space();
        buffer.push(reader.character_unit());
        reader.read()?;
    }
    Ok(())
}

fn load_value(
    buffer: &mut Vec<u16>,
    reader: &mut CharacterReader<'_>,
    split_lists: bool,
    resource: &Arc<str>,
) -> Result<OriginTrackedValue, PropertiesError> {
    buffer.clear();
    while reader.is_white_space() && !reader.is_end_of_line() {
        reader.read()?;
    }
    let location = reader.location();
    while !reader.is_end_of_line() && !(split_lists && reader.is_list_delimiter()) {
        buffer.push(reader.character_unit());
        reader.read()?;
    }
    Ok(OriginTrackedValue {
        // A lone surrogate from a `\uXXXX` escape, which a Java string may hold, becomes
        // U+FFFD.
        value: JavaValue::String(String::from_utf16_lossy(buffer)),
        origin: Some(TextResourceOrigin::new(
            Arc::clone(resource),
            Some(location),
        )),
    })
}

fn is_new_document(reader: &mut CharacterReader<'_>) -> Result<bool, PropertiesError> {
    if reader.is_same_last_line_comment_prefix() {
        return Ok(false);
    }
    let mut result = reader.column_number == 0;
    for _ in 0..3 {
        if result {
            reader.read()?;
            result = reader.is_hyphen_character();
        }
    }
    if !reader.is_end_of_line() {
        reader.read()?;
        reader.skip_whitespace();
    }
    Ok(result && reader.is_end_of_line())
}

/// `String.trim()`: code units up to U+0020 removed from both ends.
fn java_trim(units: &[u16]) -> &[u16] {
    let start = units.iter().position(|&u| u > 0x20).unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|&u| u > 0x20)
        .map_or(start, |i| i + 1);
    &units[start..end]
}

/// The JDK's `LineNumberReader` over an ISO-8859-1 `InputStreamReader`: `\r\n` and a
/// lone `\r` read as one `\n`, and the line number counts line terminators, plus one
/// at the end of a stream whose last character is not a terminator (JDK 16 onwards).
struct LineNumberReader<'a> {
    bytes: &'a [u8],
    position: usize,
    line_number: u32,
    skip_lf: bool,
    previous: Previous,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Previous {
    None,
    Char,
    Eol,
    Eof,
}

impl<'a> LineNumberReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            position: 0,
            line_number: 0,
            skip_lf: false,
            previous: Previous::None,
        }
    }

    /// One ISO-8859-1 character: the byte itself.
    fn raw(&mut self) -> i32 {
        match self.bytes.get(self.position) {
            Some(&b) => {
                self.position += 1;
                i32::from(b)
            }
            None => EOF,
        }
    }

    fn read(&mut self) -> i32 {
        let mut c = self.raw();
        if self.skip_lf {
            if c == LF {
                c = self.raw();
            }
            self.skip_lf = false;
        }
        match c {
            CR | LF => {
                self.skip_lf = c == CR;
                self.line_number += 1;
                self.previous = Previous::Eol;
                LF
            }
            EOF => {
                if self.previous == Previous::Char {
                    self.line_number += 1;
                }
                self.previous = Previous::Eof;
                EOF
            }
            _ => {
                self.previous = Previous::Char;
                c
            }
        }
    }
}

/// `OriginTrackedPropertiesLoader.CharacterReader`.
struct CharacterReader<'a> {
    reader: LineNumberReader<'a>,
    column_number: i32,
    escaped: bool,
    character: i32,
    last_line_comment_prefix_character: i32,
}

impl<'a> CharacterReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            reader: LineNumberReader::new(bytes),
            column_number: -1,
            escaped: false,
            character: 0,
            last_line_comment_prefix_character: 0,
        }
    }

    /// `read()`. Spring's `readEscaped` calls `read()` again after a line
    /// continuation; that tail call is the loop here.
    fn read(&mut self) -> Result<bool, PropertiesError> {
        loop {
            self.escaped = false;
            self.character = self.reader.read();
            self.column_number += 1;
            if self.column_number == 0 {
                self.skip_whitespace();
            }
            if self.character == i32::from(b'\\') {
                self.escaped = true;
                self.character = self.reader.read();
                if let Some(escape) = unescape(self.character) {
                    self.character = escape;
                } else if self.character == LF {
                    self.column_number = -1;
                    continue;
                } else if self.character == i32::from(b'u') {
                    self.read_unicode()?;
                }
            } else if self.character == LF {
                self.column_number = -1;
            }
            return Ok(!self.is_end_of_file());
        }
    }

    fn skip_whitespace(&mut self) {
        while self.is_white_space() {
            self.character = self.reader.read();
            self.column_number += 1;
        }
    }

    fn skip_comment(&mut self) {
        while self.character != LF && self.character != EOF {
            self.character = self.reader.read();
        }
        self.column_number = -1;
    }

    fn read_unicode(&mut self) -> Result<(), PropertiesError> {
        self.character = 0;
        for _ in 0..4 {
            let digit = self.reader.read();
            let value = u8::try_from(digit)
                .ok()
                .and_then(|d| char::from(d).to_digit(16))
                .ok_or(PropertiesError {
                    message: "Malformed \\uxxxx encoding.",
                })?;
            // `to_digit(16)` accepts exactly `0-9`, `a-f` and `A-F`, as Spring does.
            self.character = (self.character << 4) + i32::try_from(value).unwrap_or(0);
        }
        Ok(())
    }

    fn is_white_space(&self) -> bool {
        !self.escaped && matches!(self.character, 0x20 | 0x09 | 0x0C)
    }

    fn is_end_of_file(&self) -> bool {
        self.character == EOF
    }

    fn is_end_of_line(&self) -> bool {
        self.character == EOF || (!self.escaped && self.character == LF)
    }

    fn is_list_delimiter(&self) -> bool {
        !self.escaped && self.character == i32::from(b',')
    }

    fn is_property_delimiter(&self) -> bool {
        !self.escaped && (self.character == i32::from(b'=') || self.character == i32::from(b':'))
    }

    /// `(char) character`.
    fn character_unit(&self) -> u16 {
        // Every character here is a byte or a four-digit escape, so it fits.
        u16::try_from(self.character).unwrap_or(0xFFFD)
    }

    fn location(&self) -> Location {
        Location {
            line: self.reader.line_number,
            column: self.column_number,
        }
    }

    fn is_same_last_line_comment_prefix(&self) -> bool {
        self.last_line_comment_prefix_character == self.character
    }

    fn is_comment_prefix_character(&self) -> bool {
        self.character == i32::from(b'#') || self.character == i32::from(b'!')
    }

    fn is_hyphen_character(&self) -> bool {
        self.character == i32::from(b'-')
    }
}

/// `ESCAPES`: `t`, `r`, `n`, `f` to tab, carriage return, line feed, form feed.
fn unescape(character: i32) -> Option<i32> {
    match u8::try_from(character).ok()? {
        b't' => Some(0x09),
        b'r' => Some(0x0D),
        b'n' => Some(0x0A),
        b'f' => Some(0x0C),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource() -> Arc<str> {
        Arc::from("URL [file:./application.properties]")
    }

    fn docs(text: &[u8]) -> Vec<OriginTrackedMap> {
        load(text, &resource()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn one(text: &[u8]) -> OriginTrackedMap {
        let mut d = docs(text);
        assert_eq!(d.len(), 1, "{d:?}");
        d.remove(0)
    }

    /// The entries as `name=value`.
    fn flat(map: &OriginTrackedMap) -> Vec<String> {
        map.iter()
            .map(|(k, v)| format!("{k}={}", v.value.to_java_string()))
            .collect()
    }

    fn origin(map: &OriginTrackedMap, name: &str) -> String {
        map.get(name)
            .and_then(|v| v.origin.as_ref())
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    // covers: config.properties.001
    #[test]
    fn the_three_separators() {
        let map = one(b"hapi.fhir.server_address = http://a\n\
              hapi.fhir.mdm_rules_json_location: x\n\
              hapi.fhir.custom_content_path abc\n");
        assert_eq!(
            flat(&map),
            [
                "hapi.fhir.server_address=http://a",
                "hapi.fhir.mdm_rules_json_location=x",
                "hapi.fhir.custom_content_path=abc",
            ]
        );
        // Only the first separator ends the key; a later one is part of the value.
        assert_eq!(flat(&one(b"a=b=c:d")), ["a=b=c:d"]);
        assert_eq!(flat(&one(b"a:=b")), ["a==b"]);
        assert_eq!(flat(&one(b"a b = c")), ["a=b = c"]);
        assert_eq!(flat(&one(b"a\t\x0c:\tb")), ["a=b"]);
        // An escaped separator or space belongs to the key.
        assert_eq!(flat(&one(b"a\\=b\\:c\\ d=e")), ["a=b:c d=e"]);
        // A key with no value.
        assert_eq!(flat(&one(b"lonely\n")), ["lonely="]);
    }

    // covers: config.properties.001
    #[test]
    fn the_case_file_of_config_properties_001() {
        let map = one(
            b"hapi.fhir.server_address = http://a\nhapi.fhir.mdm_rules_json_location: x\nhapi.fhir.custom_content_path abc\n",
        );
        assert_eq!(
            origin(&map, "hapi.fhir.server_address"),
            "URL [file:./application.properties] - 1:28"
        );
        assert_eq!(
            origin(&map, "hapi.fhir.mdm_rules_json_location"),
            "URL [file:./application.properties] - 2:36"
        );
        assert_eq!(
            origin(&map, "hapi.fhir.custom_content_path"),
            "URL [file:./application.properties] - 3:31"
        );
    }

    // covers: config.properties.002
    #[test]
    fn comments_contribute_nothing() {
        let map = one(b"# hapi.fhir.default_page_size=1\n\
              ! hapi.fhir.max_page_size=1\n\
              #hapi.fhir.server_address=x\n\
              !x=y\n\
              hapi.fhir.expunge_thread_count=3\n");
        assert_eq!(flat(&map), ["hapi.fhir.expunge_thread_count=3"]);
        // Indented comments, and blank and whitespace-only lines.
        assert_eq!(flat(&one(b"\n   # c\n\t! c\n \t \na=1\n\n")), ["a=1"]);
        // A `#` after the start of a line is text.
        assert_eq!(flat(&one(b"a=1 # not a comment")), ["a=1 # not a comment"]);
        assert!(docs(b"# only\n! comments\n").is_empty());
        assert!(docs(b"").is_empty());
    }

    // covers: config.properties.003
    #[test]
    fn trailing_whitespace_is_kept_leading_whitespace_is_not() {
        let map = one(b"hapi.fhir.server_address = http://a   \n");
        assert_eq!(
            map.get("hapi.fhir.server_address").unwrap().value,
            JavaValue::String("http://a   ".into())
        );
        assert_eq!(flat(&one(b"   \t a =  \t b \t")), ["a=b \t"]);
        // Trailing whitespace of a key is trimmed.
        assert_eq!(flat(&one(b"a   =b")), ["a=b"]);
        // An escaped leading space is kept.
        assert_eq!(flat(&one(b"a=\\  b")), ["a=  b"]);
    }

    // covers: config.properties.004
    #[test]
    fn unicode_escapes_character_escapes_and_line_continuation() {
        let fixture = include_bytes!(
            "../../../openspec/changes/archive/2026-12-18-add-config-application-yaml/probe/fixtures/config.properties.004.properties"
        );
        let map = one(fixture);
        assert_eq!(
            flat(&map),
            [
                "hapi.fhir.custom_content_path=Abc",
                "hapi.fhir.mdm_rules_json_location=ab",
                "hapi.fhir.server_address=x\ty",
            ]
        );
        // The continued value's origin is its first character, on the first line.
        assert_eq!(
            origin(&map, "hapi.fhir.mdm_rules_json_location"),
            "URL [file:./application.properties] - 2:37"
        );
        // The line after the continuation is the fourth.
        assert_eq!(
            origin(&map, "hapi.fhir.server_address"),
            "URL [file:./application.properties] - 4:28"
        );
        // An escape counts as one column, a \uXXXX escape's digits as none.
        assert_eq!(
            origin(&one(b"a[]=\\u0041\\t,x"), "a[1]"),
            "URL [file:./application.properties] - 1:8"
        );
        assert_eq!(
            flat(&one(b"a=\\t\\r\\n\\f\\\\\\q\\#")),
            ["a=\t\r\n\u{c}\\q#"]
        );
        assert_eq!(flat(&one(b"a=\\u00e9\\u00C9")), ["a=\u{e9}\u{c9}"]);
        // A surrogate pair of escapes is one character.
        assert_eq!(flat(&one(b"a=\\uD83D\\uDE00")), ["a=\u{1F600}"]);
        // An escaped line feed is text, not a line end.
        assert_eq!(flat(&one(b"a=x\\u000Ay\nb=2")), ["a=x\ny", "b=2"]);
        // Continuations over CRLF, CR, several lines and a blank continuation line.
        assert_eq!(flat(&one(b"a=1\\\r\n  2\\\r 3\\\n\t\x0c4")), ["a=1234"]);
        assert_eq!(flat(&one(b"a=1\\\n\nb=2")), ["a=1", "b=2"]);
        // A continued key.
        assert_eq!(flat(&one(b"hapi.\\\n  fhir.x=1")), ["hapi.fhir.x=1"]);
        // A backslash at the end of the stream.
        assert_eq!(flat(&one(b"a=b\\")), ["a=b"]);
    }

    // covers: config.properties.004
    #[test]
    fn a_malformed_unicode_escape_fails() {
        for text in [
            &b"a=\\u00g1"[..],
            b"a=\\u12",
            b"a\\uZ=1",
            b"a=1\n#-\\uxyzw",
            b"# \\uxyzw",
        ] {
            let e = load(text, &resource()).expect_err("a failure");
            assert_eq!(
                e.to_java_string(),
                "java.lang.IllegalStateException: Malformed \\uxxxx encoding."
            );
        }
        // Spring reads a comment's first characters through its escape-aware reader
        // (`isNewDocument`), the second after the prefix and any whitespace included
        // (so `# \uxyzw` above fails); the rest of the line is skipped unread.
        assert_eq!(flat(&one(b"#  x \\uxyzw\na=1")), ["a=1"]);
        assert_eq!(flat(&one(b"#  \\uxyzw\na=1")), ["a=1"]);
    }

    // covers: config.properties.005
    #[test]
    fn hash_dash_dash_dash_separates_documents() {
        let d = docs(
            b"hapi.fhir.default_page_size=5\n#---\n\
              spring.config.activate.on-profile=p\nhapi.fhir.default_page_size=6\n",
        );
        assert_eq!(d.len(), 2);
        assert_eq!(flat(&d[0]), ["hapi.fhir.default_page_size=5"]);
        assert_eq!(
            flat(&d[1]),
            [
                "spring.config.activate.on-profile=p",
                "hapi.fhir.default_page_size=6"
            ]
        );
        assert_eq!(
            origin(&d[1], "hapi.fhir.default_page_size"),
            "URL [file:./application.properties] - 4:29"
        );
    }

    // covers: config.properties.005
    #[test]
    fn document_separator_rules() {
        // `!---` separates too, trailing whitespace is allowed, CRLF works.
        assert_eq!(docs(b"a=1\n!---\nb=2").len(), 2);
        assert_eq!(docs(b"a=1\r\n#---  \t\r\nb=2").len(), 2);
        // Indented, longer, or followed by text: a comment.
        for sep in ["  #---", "#----", "#--- x", "#--", "#---x"] {
            let text = format!("a=1\n{sep}\nb=2");
            assert_eq!(flat(&one(text.as_bytes())), ["a=1", "b=2"], "{sep:?}");
        }
        // Empty documents are dropped.
        let d = docs(b"#---\na=1\n#---\n#---\nb=2\n#---\n");
        assert_eq!(d.iter().map(flat).collect::<Vec<_>>(), [["a=1"], ["b=2"]]);
        // Right after a comment with the same prefix it is a comment; after another
        // prefix it separates.
        assert_eq!(docs(b"a=1\n# c\n#---\nb=2").len(), 1);
        assert_eq!(docs(b"a=1\n! c\n#---\nb=2").len(), 2);
        // A comment right after a separator reopens the document before it.
        let d = docs(b"a=1\n#---\n# c\nb=2\n");
        assert_eq!(d.iter().map(flat).collect::<Vec<_>>(), [vec!["a=1", "b=2"]]);
        // A separator at the end of the stream.
        assert_eq!(docs(b"a=1\n#---").len(), 1);
    }

    // covers: config.properties.006
    #[test]
    fn every_value_is_text() {
        let map = one(b"hapi.fhir.graphql_enabled=1\nb=true\nc=2.5\n");
        for (name, text) in [
            ("hapi.fhir.graphql_enabled", "1"),
            ("b", "true"),
            ("c", "2.5"),
        ] {
            assert_eq!(map.get(name).unwrap().value, JavaValue::String(text.into()));
        }
    }

    // covers: config.properties.007
    #[test]
    fn an_empty_value_is_the_empty_string() {
        let map = one(b"hapi.fhir.app_content_path=\nb:\nc =   \n");
        assert_eq!(flat(&map), ["hapi.fhir.app_content_path=", "b=", "c="]);
        // Spring's origin of a value that starts at the line break: the next line,
        // column -1, printed 1-based.
        assert_eq!(
            origin(&map, "hapi.fhir.app_content_path"),
            "URL [file:./application.properties] - 2:0"
        );
        // At the end of a stream with no final line break, the JDK's LineNumberReader
        // has counted one more line.
        let map = one(b"a=");
        assert_eq!(
            origin(&map, "a"),
            "URL [file:./application.properties] - 2:3"
        );
    }

    #[test]
    fn list_keys_expand() {
        assert_eq!(
            flat(&one(b"a[]=x, y ,z\\,w,,\nb[]=\nc[]=1,")),
            ["a[0]=x", "a[1]=y ", "a[2]=z,w", "a[3]=", "b[0]=", "c[0]=1"]
        );
        assert_eq!(
            origin(&one(b"a[]=x,  y"), "a[1]"),
            "URL [file:./application.properties] - 1:9"
        );
    }

    #[test]
    fn keys_repeat_and_empty_keys_drop() {
        assert_eq!(flat(&one(b"a=1\nb=2\na=3\n=4\n:5")), ["a=3", "b=2"]);
    }

    #[test]
    fn bytes_are_latin_1() {
        // UTF-8 `é` (C3 A9) reads as two characters, as Spring reads it.
        assert_eq!(flat(&one(b"a=\xc3\xa9")), ["a=\u{c3}\u{a9}"]);
    }
}
