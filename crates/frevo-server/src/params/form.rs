// Reproduced from the config-roundtrip records `server.params.005-l` to `-p` of HAPI FHIR JPA
// Server Starter 8.12.0 (server.params.005). Spring's `FormContentFilter` and
// `FormHttpMessageConverter` are in `reference/spring-framework` at the pinned SHA; no Spring
// code is translated.

//! The form body of a `PUT`, `PATCH` or `DELETE` with gate `tester` off (server.params.005,
//! task 10b): the servlet container leaves it unread, and Spring's form filter, which the
//! application then has, parses it before the FHIR servlet and adds its parameters after the
//! query's.
//!
//! As the records show: the body is read whole as UTF-8 (the container's 2 MB and
//! 10000-parameter limits do not apply, `-n`, `-o`), split on `&`, each piece trimmed and an
//! empty one dropped, the name before the first `=` kept as it then stands and a piece with
//! no `=` a name (`-p`); names and values are decoded as `URLDecoder.decode` decodes, and a
//! malformed escape fails the whole request before the FHIR server (`-m`).

use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, Method};

/// The parameters the form filter adds, in the body's order: a name and its value (`None`
/// for a piece with no `=`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormParams(pub Vec<(String, Option<String>)>);

/// `Could not decode HTTP form payload`: a malformed escape in the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undecodable;

/// Whether the form filter parses the body: a `PUT`, `PATCH` or `DELETE` whose
/// `Content-Type` names `application/x-www-form-urlencoded`, in any case, with any
/// parameters.
#[must_use]
pub fn applies(method: &Method, headers: &HeaderMap) -> bool {
    if !(method == Method::PUT || method == Method::PATCH || method == Method::DELETE) {
        return false;
    }
    headers.get(CONTENT_TYPE).is_some_and(|v| {
        let bytes = v.as_bytes();
        let media = bytes.split(|&b| b == b';').next().unwrap_or_default();
        media
            .trim_ascii()
            .eq_ignore_ascii_case(super::FORM_URLENCODED.as_bytes())
    })
}

/// Parses the body as the filter does.
///
/// # Errors
///
/// [`Undecodable`] when a name or a value holds a malformed escape.
pub fn parse(body: &[u8]) -> Result<FormParams, Undecodable> {
    let text = String::from_utf8_lossy(body);
    let mut out = Vec::new();
    for piece in text.split('&') {
        // `String.trim`: every character up to U+0020
        let piece = piece.trim_matches(|c: char| c <= ' ');
        if piece.is_empty() {
            continue;
        }
        match piece.find('=') {
            Some(eq) => out.push((
                url_decode(&piece[..eq])?,
                Some(url_decode(&piece[eq + 1..])?),
            )),
            None => out.push((url_decode(piece)?, None)),
        }
    }
    Ok(FormParams(out))
}

/// `URLDecoder.decode(s, UTF-8)`: `+` is a space; a run of `%xx` escapes is decoded as UTF-8
/// bytes (a malformed sequence replaced); an escape whose two characters are not a hexadecimal
/// number (`Integer.parseInt(…, 16)`, which takes a sign) or is negative, or a `%` with fewer
/// than two characters after it, is an error.
fn url_decode(s: &str) -> Result<String, Undecodable> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '+' => {
                out.push(' ');
                i += 1;
            }
            '%' => {
                let mut bytes = Vec::new();
                while i + 2 < chars.len() && chars[i] == '%' {
                    let value = parse_hex(chars[i + 1], chars[i + 2]).ok_or(Undecodable)?;
                    bytes.push(value);
                    i += 3;
                }
                if i < chars.len() && chars[i] == '%' {
                    return Err(Undecodable);
                }
                out.push_str(&String::from_utf8_lossy(&bytes));
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    Ok(out)
}

/// `Integer.parseInt` of two characters in radix 16, `None` for a malformed or negative one.
fn parse_hex(a: char, b: char) -> Option<u8> {
    let digit = |c: char| c.to_digit(16);
    match a {
        '+' => digit(b).and_then(|d| u8::try_from(d).ok()),
        // `-0` is zero; any other negative value is refused
        '-' => digit(b).filter(|&d| d == 0).map(|_| 0),
        _ => u8::try_from(digit(a)? * 16 + digit(b)?).ok(),
    }
}
