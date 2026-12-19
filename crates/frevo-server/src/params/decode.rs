// Derived from hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/util/UrlUtil.java
// (`unescape`, `isNeedsSanitization`, `sanitizeUrlPart`) at
// 7ab4c7c7c49281496faa1b3c2498a652457669ae.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: restated in Rust. The decoding `unescape` delegates to
// (`java.net.URLDecoder`), the servlet container's decoding of parameters, `Integer.parseInt`'s
// and `Character.isWhitespace`'s rules are reproduced from their documented and recorded
// behaviour; no JDK or Tomcat code is translated.

//! Decoding of parameter names and values (server.params.002, .003, .005) and the
//! sanitising of names (server.params.009).

use std::borrow::Cow;

/// `UrlUtil.unescape` (server.params.002): a string holding `%`, or `+` when it does not start
/// with `application/`, is URL-decoded as UTF-8; any other string is kept as it is. `Err` is
/// the decoder's `IllegalArgumentException` message (server.params.003).
pub fn unescape(s: &str) -> Result<Cow<'_, str>, String> {
    let plus_is_space = !s.starts_with("application/");
    if s.bytes().any(|b| b == b'%' || (b == b'+' && plus_is_space)) {
        url_decode(s).map(Cow::Owned)
    } else {
        Ok(Cow::Borrowed(s))
    }
}

const ILLEGAL_HEX: &str = "URLDecoder: Illegal hex characters in escape (%) pattern - ";

/// `URLDecoder.decode(s, UTF_8)`: `+` is a space; each run of `%XX` escapes is a byte
/// sequence decoded as UTF-8 (malformed sequences replaced); `XX` is read as `Integer.parseInt`
/// reads two characters in radix 16, a sign included. Works on UTF-16 code units, as the JVM's
/// indexes do.
pub fn url_decode(s: &str) -> Result<String, String> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let n = units.len();
    let mut out: Vec<u16> = Vec::with_capacity(n);
    let mut bytes: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < n {
        match units[i] {
            0x2B => {
                out.push(u16::from(b' '));
                i += 1;
            }
            0x25 => {
                bytes.clear();
                let mut c = units[i];
                while i + 2 < n && c == 0x25 {
                    let v = parse_hex_pair(&units[i + 1..i + 3])
                        .map_err(|e| format!("{ILLEGAL_HEX}{e}"))?;
                    if v < 0 {
                        return Err(format!("{ILLEGAL_HEX}negative value"));
                    }
                    bytes.push(u8::try_from(v).unwrap_or(0));
                    i += 3;
                    if i < n {
                        c = units[i];
                    }
                }
                if i < n && c == 0x25 {
                    return Err("URLDecoder: Incomplete trailing escape (%) pattern".to_owned());
                }
                out.extend(String::from_utf8_lossy(&bytes).encode_utf16());
            }
            u => {
                out.push(u);
                i += 1;
            }
        }
    }
    Ok(String::from_utf16_lossy(&out))
}

/// `Integer.parseInt(s, begin, begin + 2, 16)` over two UTF-16 units. `Err` is the
/// `NumberFormatException` message.
fn parse_hex_pair(units: &[u16]) -> Result<i32, String> {
    let error = |at: usize| {
        format!(
            "Error at index {at} in: \"{}\"",
            String::from_utf16_lossy(units)
        )
    };
    let mut i = 0;
    let mut negative = false;
    if units[0] < u16::from(b'0') {
        match units[0] {
            0x2D => negative = true,
            0x2B => {}
            _ => return Err(error(0)),
        }
        i = 1;
    }
    let mut value = 0i32;
    while i < units.len() {
        let d = java_hex_digit(units[i]).ok_or_else(|| error(i))?;
        value = value * 16 + i32::from(d);
        i += 1;
    }
    Ok(if negative { -value } else { value })
}

/// The first code point of each run of ten decimal digits (`Nd`) in the Basic Multilingual
/// Plane, whose digits `Character.digit` reads.
const DECIMAL_ZEROS: [u16; 37] = [
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
    0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
    0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
    0xFF10,
];

/// `Character.digit(c, 16)` for one UTF-16 unit: a decimal digit of any script, or a Latin
/// letter `A`-`F`/`a`-`f` in its ASCII or full-width form.
fn java_hex_digit(u: u16) -> Option<u8> {
    for zero in DECIMAL_ZEROS {
        if (zero..zero + 10).contains(&u) {
            return u8::try_from(u - zero).ok();
        }
    }
    let letter = match u {
        0x41..=0x46 => u - 0x41,
        0x61..=0x66 => u - 0x61,
        0xFF21..=0xFF26 => u - 0xFF21,
        0xFF41..=0xFF46 => u - 0xFF41,
        _ => return None,
    };
    u8::try_from(letter + 10).ok()
}

/// The servlet container's decoding of a query or form name or value, given as its raw bytes:
/// `+` is a space and `%XX` (two ASCII hex digits) a byte, the result read as UTF-8 (malformed
/// sequences replaced). `None` for a malformed escape: the container drops that parameter
/// (server.params.005).
#[must_use]
pub fn container_decode(raw: &[u8]) -> Option<String> {
    if !raw.iter().any(|&b| b == b'%' || b == b'+') {
        return Some(String::from_utf8_lossy(raw).into_owned());
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                let hi = raw.get(i + 1).and_then(|&b| char::from(b).to_digit(16))?;
                let lo = raw.get(i + 2).and_then(|&b| char::from(b).to_digit(16))?;
                out.push(u8::try_from(hi * 16 + lo).ok()?);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// `Character.isWhitespace`.
#[must_use]
pub fn is_java_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{b}'
            | '\u{c}'
            | '\r'
            | '\u{1c}'..='\u{1f}'
            | ' '
            | '\u{1680}'
            | '\u{2000}'..='\u{2006}'
            | '\u{2008}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// `StringUtils.isBlank` of a non-null string.
#[must_use]
pub fn is_blank(s: &str) -> bool {
    s.chars().all(is_java_whitespace)
}

/// `UrlUtil.isNeedsSanitization` (server.params.009): `'`, `"`, `<`, `>` or a character below
/// U+0020.
#[must_use]
pub fn needs_sanitization(s: &str) -> bool {
    s.bytes()
        .any(|b| matches!(b, b'\'' | b'"' | b'<' | b'>') || b < 0x20)
}

/// `UrlUtil.sanitizeUrlPart` (server.route.002, server.params.009): `'`, `"`, `<`, `>`, line
/// feed and carriage return become `&apos;`, `&quot;`, `&lt;`, `&gt;`, `&#10;`, `&#13;`; other
/// characters below U+0020 are dropped.
#[must_use]
pub fn sanitize_url_part(s: &str) -> Cow<'_, str> {
    if !needs_sanitization(s) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 10);
    for c in s.chars() {
        match c {
            '\'' => out.push_str("&apos;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c if c < ' ' => {}
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: server.params.002
    #[test]
    fn unescape_follows_url_util() {
        assert_eq!(unescape("abc").unwrap(), "abc");
        assert_eq!(unescape("a+b").unwrap(), "a b");
        assert_eq!(unescape("a%20b").unwrap(), "a b");
        assert_eq!(
            unescape("application/fhir+json").unwrap(),
            "application/fhir+json"
        );
        // with a `%`, an `application/` string is decoded, its `+` included
        assert_eq!(
            unescape("application/json+fhir%3B").unwrap(),
            "application/json fhir;"
        );
        assert_eq!(
            unescape("application%2Fjson%2Bfhir").unwrap(),
            "application/json+fhir"
        );
        assert_eq!(unescape("%C3%A9").unwrap(), "\u{e9}");
        // a malformed UTF-8 sequence is replaced
        assert_eq!(unescape("%C3x").unwrap(), "\u{fffd}x");
        // each run of escapes is one byte sequence
        assert_eq!(unescape("%E2%82%AC%41").unwrap(), "\u{20ac}A");
    }

    // covers: server.params.003
    #[test]
    fn malformed_escapes_are_the_decoder_s_messages() {
        assert_eq!(
            unescape("%zz").unwrap_err(),
            "URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 0 in: \"zz\""
        );
        assert_eq!(
            unescape("%2").unwrap_err(),
            "URLDecoder: Incomplete trailing escape (%) pattern"
        );
        assert_eq!(
            unescape("a%1z").unwrap_err(),
            "URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 1 in: \"1z\""
        );
        assert_eq!(
            unescape("%41%").unwrap_err(),
            "URLDecoder: Incomplete trailing escape (%) pattern"
        );
        assert_eq!(
            unescape("%-1").unwrap_err(),
            "URLDecoder: Illegal hex characters in escape (%) pattern - negative value"
        );
        // `parseInt` accepts a sign
        assert_eq!(unescape("%+41").unwrap(), "\u{4}1");
        assert_eq!(unescape("%-0").unwrap(), "\u{0}");
    }

    // covers: server.params.005
    #[test]
    fn the_container_drops_a_malformed_parameter() {
        assert_eq!(container_decode(b"%41+c").as_deref(), Some("A c"));
        assert_eq!(
            container_decode(b"application/fhir+json").as_deref(),
            Some("application/fhir json")
        );
        assert_eq!(container_decode(b"%zz"), None);
        assert_eq!(container_decode(b"%2"), None);
        assert_eq!(container_decode(b"%+4"), None);
        assert_eq!(container_decode(b"plain").as_deref(), Some("plain"));
    }

    // covers: server.params.009
    #[test]
    fn names_are_sanitised_as_url_parts() {
        assert_eq!(sanitize_url_part("abc"), "abc");
        assert_eq!(sanitize_url_part("a<b"), "a&lt;b");
        assert_eq!(sanitize_url_part("a\nb"), "a&#10;b");
        assert_eq!(sanitize_url_part("a\"c"), "a&quot;c");
        assert_eq!(sanitize_url_part("a'b>\r\tc"), "a&apos;b&gt;&#13;c");
        assert!(!needs_sanitization("a&lt;"));
        assert!(needs_sanitization("\u{1f}"));
    }

    #[test]
    fn java_whitespace() {
        assert!(is_blank(""));
        assert!(is_blank(" \t\u{1c}\u{3000}"));
        assert!(!is_blank("\u{a0}"));
        assert!(!is_blank(" a"));
    }
}
