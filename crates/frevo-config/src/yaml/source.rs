// Derived from snakeyaml/src/main/java/org/yaml/snakeyaml/reader/{StreamReader,UnicodeReader}.java
// and snakeyaml/src/main/java/org/yaml/snakeyaml/error/Mark.java
// at 558c81a4893726c3c03f5c433fed69e79001899e.
// Original work Copyright (c) 2008, SnakeYAML, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the whole document is decoded up front instead of through a
// moving 1024-character window, and marks are computed from code-point offsets.

//! The decoded text of one YAML resource, and SnakeYAML's positions within it.
//!
//! SnakeYAML counts lines and columns in code points, breaks lines at `\n`, `\u0085`,
//! ` `, ` ` and a `\r` not followed by `\n`, and does not advance the column
//! for a byte-order mark. The parser's own markers are converted through this table so
//! that every position Frevo reports is SnakeYAML's.
//!
//! One known difference: SnakeYAML's `Mark` holds the reader's window (the text read
//! since its last 1023-character refill), so on a longer file the snippet of a line
//! that straddles a refill is cut at the window's edge. Frevo's snippet is always the
//! whole line, elided only by `get_snippet`'s 75-character rule. The point at which
//! `StreamReader.update` raises its error for a refused code point is likewise
//! approximated (`Source::chunk_start`).

use super::error::{Mark, YamlError};

/// SnakeYAML's `Constant.LINEBR` plus the `\r` rule of `StreamReader.forward`.
fn is_linebr(c: char) -> bool {
    matches!(c, '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `Constant.NULL_OR_LINEBR`, where a snippet stops.
fn is_null_or_linebr(c: char) -> bool {
    matches!(c, '\0' | '\r' | '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `StreamReader.isPrintable(int)`.
fn is_printable(c: char) -> bool {
    let c = u32::from(c);
    (0x20..=0x7E).contains(&c)
        || c == 0x9
        || c == 0xA
        || c == 0xD
        || c == 0x85
        || (0xA0..=0xD7FF).contains(&c)
        || (0xE000..=0xFFFD).contains(&c)
        || (0x10000..=0x10_FFFF).contains(&c)
}

/// One decoded YAML resource.
#[derive(Debug)]
pub(crate) struct Source {
    text: String,
    chars: Vec<char>,
    /// `(line, column)` of every code point index, plus one past the end.
    positions: Vec<(u32, u32)>,
    /// The first code point `StreamReader` refuses, with its index.
    non_printable: Option<(usize, char)>,
}

impl Source {
    /// Decodes `bytes` as SnakeYAML's `UnicodeReader` does: a UTF-8 or UTF-16 byte-order
    /// mark selects the encoding and is dropped; otherwise UTF-8. Malformed input fails
    /// as the JDK decoder does.
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, YamlError> {
        let text = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            decode_utf8(rest)?
        } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
            decode_utf16(rest, u16::from_be_bytes)?
        } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            decode_utf16(rest, u16::from_le_bytes)?
        } else {
            decode_utf8(bytes)?
        };
        Ok(Self::new(text))
    }

    /// A source over already decoded text.
    pub(crate) fn new(text: String) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let mut positions = Vec::with_capacity(chars.len() + 1);
        let (mut line, mut column) = (0u32, 0u32);
        for (i, &c) in chars.iter().enumerate() {
            positions.push((line, column));
            if is_linebr(c) || (c == '\r' && chars.get(i + 1) != Some(&'\n')) {
                line += 1;
                column = 0;
            } else if c != '\u{FEFF}' {
                column += 1;
            }
        }
        positions.push((line, column));
        let non_printable = chars
            .iter()
            .enumerate()
            .find(|(_, c)| !is_printable(**c))
            .map(|(i, c)| (i, *c));
        Self {
            text,
            chars,
            positions,
            non_printable,
        }
    }

    /// The decoded text.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The number of code points.
    pub(crate) fn len(&self) -> usize {
        self.chars.len()
    }

    /// The code point at `index`, if any.
    pub(crate) fn char_at(&self, index: usize) -> Option<char> {
        self.chars.get(index).copied()
    }

    /// The 0-based line and column of a code point index.
    pub(crate) fn position(&self, index: usize) -> (u32, u32) {
        let i = index.min(self.positions.len() - 1);
        self.positions[i]
    }

    /// The first non-printable code point, which `StreamReader` rejects when it reads
    /// the chunk holding it.
    pub(crate) fn non_printable(&self) -> Option<(usize, char)> {
        self.non_printable
    }

    /// The first code point index of the 1023-character chunk `StreamReader` reads
    /// that holds `index`, less the scanner's look-ahead: once processing reaches it,
    /// the chunk has been read.
    pub(crate) fn chunk_start(&self, index: usize) -> usize {
        // StreamReader reads 1023 UTF-16 units per call.
        const CHUNK: usize = 1023;
        let mut units = 0usize;
        let mut first_of_chunk = 0usize;
        for (i, c) in self.chars.iter().enumerate().take(index + 1) {
            if units % CHUNK == 0 || units / CHUNK != (units + c.len_utf16() - 1) / CHUNK {
                first_of_chunk = i;
            }
            units += c.len_utf16();
        }
        first_of_chunk.saturating_sub(4)
    }

    /// SnakeYAML's `Mark` at a code point index, with its snippet.
    pub(crate) fn mark(&self, index: usize) -> Mark {
        let index = index.min(self.chars.len());
        let (line, column) = self.position(index);
        Mark {
            line,
            column,
            snippet: self.snippet(index),
        }
    }

    /// `Mark.get_snippet(4, 75)` over the whole document.
    fn snippet(&self, pointer: usize) -> String {
        const INDENT: usize = 4;
        const HALF: f32 = 75.0 / 2.0 - 1.0;
        let buffer = &self.chars;
        let mut start = pointer;
        let mut head = "";
        while start > 0 && !is_null_or_linebr(buffer[start - 1]) {
            start -= 1;
            if (pointer - start) as f32 > HALF {
                head = " ... ";
                start += 5;
                break;
            }
        }
        let mut tail = "";
        let mut end = pointer;
        while end < buffer.len() && !is_null_or_linebr(buffer[end]) {
            end += 1;
            if (end - pointer) as f32 > HALF {
                tail = " ... ";
                end -= 5;
                break;
            }
        }
        let mut result = String::new();
        result.extend(std::iter::repeat_n(' ', INDENT));
        result.push_str(head);
        result.extend(&buffer[start..end]);
        result.push_str(tail);
        result.push('\n');
        result.extend(std::iter::repeat_n(
            ' ',
            INDENT + pointer - start + head.len(),
        ));
        result.push('^');
        result
    }
}

fn decode_utf8(bytes: &[u8]) -> Result<String, YamlError> {
    String::from_utf8(bytes.to_vec())
        .map_err(|e| malformed(e.utf8_error().error_len().unwrap_or(1)))
}

fn decode_utf16(bytes: &[u8], word: fn([u8; 2]) -> u16) -> Result<String, YamlError> {
    if bytes.len() % 2 != 0 {
        return Err(malformed(1));
    }
    let units = bytes.chunks_exact(2).map(|b| word([b[0], b[1]]));
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|_| malformed(2))
}

/// The JDK decoder's `MalformedInputException`, which SnakeYAML wraps in a
/// `YAMLException`.
fn malformed(length: usize) -> YamlError {
    YamlError::Other {
        class: "org.yaml.snakeyaml.error.YAMLException",
        message: format!("java.nio.charset.MalformedInputException: Input length = {length}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_columns_follow_snakeyaml() {
        let s = Source::new("a\r\nb\rc\u{2028}d\u{feff}e".to_owned());
        assert_eq!(s.position(0), (0, 0));
        assert_eq!(s.position(3), (1, 0)); // b
        assert_eq!(s.position(5), (2, 0)); // c
        assert_eq!(s.position(7), (3, 0)); // d
        assert_eq!(s.position(9), (3, 1)); // e: the BOM does not advance the column
    }

    #[test]
    fn snippets_indent_four_and_point_with_a_caret() {
        let s = Source::new("hapi:\n  fhir: [x\n".to_owned());
        let m = s.mark(14);
        assert_eq!((m.line, m.column), (1, 8));
        assert_eq!(m.snippet, "      fhir: [x\n            ^");
    }

    #[test]
    fn long_lines_are_elided() {
        let line = format!("k: {}", "x".repeat(100));
        let s = Source::new(line);
        let m = s.mark(60);
        let (first, caret) = m.snippet.split_once('\n').unwrap();
        assert!(first.starts_with("     ... "));
        assert!(first.ends_with(" ... "));
        assert_eq!(caret.len(), caret.trim_start().len() + caret.len() - 1);
        assert!(caret.ends_with('^'));
    }

    #[test]
    fn byte_order_marks_select_the_encoding() {
        let s = Source::decode(&[0xEF, 0xBB, 0xBF, b'a']).unwrap();
        assert_eq!(s.text(), "a");
        let s = Source::decode(&[0xFF, 0xFE, b'a', 0]).unwrap();
        assert_eq!(s.text(), "a");
        let s = Source::decode(&[0xFE, 0xFF, 0, b'a']).unwrap();
        assert_eq!(s.text(), "a");
        let e = Source::decode(&[b'a', 0xFF]).unwrap_err();
        assert!(e.message().contains("MalformedInputException"));
    }

    #[test]
    fn non_printable_code_points_are_found() {
        let s = Source::new("a: \u{7}".to_owned());
        assert_eq!(s.non_printable(), Some((3, '\u{7}')));
        assert_eq!(s.chunk_start(3), 0);
    }
}
