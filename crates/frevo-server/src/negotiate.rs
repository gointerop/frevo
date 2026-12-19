// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServerUtils.java
// (`determineResponseEncodingNoDefault`, `determineRequestEncodingNoDefaultReturnRE`,
// `determineResponseEncodingWithDefault`, `getEncodingForContentType`, `prettyPrintResponse`,
// `ResponseEncoding`) and hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/api/EncodingEnum.java
// (`forContentType`, `forContentTypeStrict`, `getTypeWithoutCharset`, `isLegacy`) at
// 7ab4c7c7c49281496faa1b3c2498a652457669ae, and
// hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java
// (`restfulServer`: `setDefaultPrettyPrint`, `setDefaultResponseEncoding`) at
// 377e6eba316920082e6a90551b488e4599a71eb8.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., and Copyright 2014-present University
// Health Network, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: restated in Rust as allocation-free functions over the
// parameter map and the request headers; the content-type tables are a `match`-free slice
// scan; Java's `Float.parseFloat` is restated for the `q` parameter; the answer for an
// encoding other than JSON is Frevo's (DEV-0039); no Java code is translated.

//! Content negotiation (design.md section 7; server.negotiate.001-.011, .015-.017).
//!
//! [`negotiate`] decides, for one request, what HAPI's `RestfulServerUtils` decides when it
//! writes a resource or an OperationOutcome: the encoding, whether the deciding content type
//! was a legacy FHIR type, and the pretty mode. It reads the parameter map and the headers
//! only, and allocates nothing (server.perf.004).
//!
//! - **The encoding** (`determineResponseEncodingNoDefault`): the first `_format` value
//!   [`EncodingEnum.forContentType`](for_content_type) recognises (server.negotiate.001, .002);
//!   else the `Accept` media type with the greatest `q`, the server's default encoding winning
//!   ties (server.negotiate.004, .005), `q=0` included (server.negotiate.006, `DEV-0046`);
//!   else the first recognised request `Content-Type` piece (server.negotiate.007); else the
//!   default encoding (server.negotiate.008). For a request whose resource name is `Binary`
//!   the `Accept` and `Content-Type` tables are the strict ones, as HAPI's are.
//! - **Legacy** (`ResponseEncoding`): the deciding text is a legacy FHIR content type
//!   (`application/json+fhir`, `application/xml+fhir`, `text/turtle`,
//!   `application/fhir+ndjson`, or a space form of the first two); `json`, `xml` and the
//!   default are not (server.negotiate.009).
//! - **Pretty** (`prettyPrintResponse`): the first `_pretty` value is exactly `true`; with no
//!   `_pretty`, the server's default or any `Accept` value containing `pretty=true`
//!   (server.negotiate.010, .011).
//! - **Interim answers** (`DEV-0039`): an encoding other than JSON is written as JSON with the
//!   non-legacy JSON content type ([`Negotiated::content_type`], server.negotiate.015); the
//!   negotiated encoding is kept, as the access log prints it (server.log.002). HAPI's
//!   response highlighter is not wired, so a browser request is negotiated as if its HTML
//!   media types were absent (server.negotiate.016): HAPI's own tables recognise none of
//!   `text/html`, `html/json`, `html/xml`, `html/turtle` or `html`, so no step here sees them.
//! - **Errors** (server.negotiate.017) are negotiated as successes: the pipeline answers an
//!   error with [`crate::error::FhirError::respond_as`] and the request's [`Negotiated`].

use axum::http::HeaderMap;
use axum::http::header::{ACCEPT, CONTENT_TYPE};

use frevo_config::binder::BeanValue;
use frevo_config::config::app as keys;

use crate::params::Params;

/// `Constants.PARAM_FORMAT`.
pub const FORMAT: &str = "_format";

/// `Constants.PARAM_PRETTY`.
pub const PRETTY: &str = "_pretty";

/// The `Content-Type` HAPI writes for a JSON resource (`application/fhir+json` with Tomcat's
/// `;charset=UTF-8` spelling, server.negotiate.009).
pub const FHIR_JSON_UTF8: &str = "application/fhir+json;charset=UTF-8";

/// The legacy JSON `Content-Type` (`application/json+fhir`, server.negotiate.009).
pub const LEGACY_JSON_UTF8: &str = "application/json+fhir;charset=UTF-8";

/// `EncodingEnum`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// `JSON`.
    Json,
    /// `XML`.
    Xml,
    /// `RDF` (Turtle).
    Rdf,
    /// `NDJSON`.
    Ndjson,
}

impl Encoding {
    /// The constant of `name` (`hapi.fhir.default_encoding` binds the constant's name).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "JSON" => Some(Self::Json),
            "XML" => Some(Self::Xml),
            "RDF" => Some(Self::Rdf),
            "NDJSON" => Some(Self::Ndjson),
            _ => None,
        }
    }

    /// The constant's name (`${responseEncodingNoDefault}`, server.log.002).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Xml => "XML",
            Self::Rdf => "RDF",
            Self::Ndjson => "NDJSON",
        }
    }
}

/// What the server is configured with (`StarterJpaConfig`: `setDefaultResponseEncoding`,
/// `setDefaultPrettyPrint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Defaults {
    /// `hapi.fhir.default_encoding` (class default and packaged value `JSON`).
    pub encoding: Encoding,
    /// `hapi.fhir.default_pretty_print` (class default `true`).
    pub pretty: bool,
}

impl Defaults {
    /// The defaults `StarterJpaConfig` sets from `AppProperties` (`hapi.fhir.*`); a property
    /// that is `null`, or no bean, keeps the class default.
    #[must_use]
    pub fn from_app(app: Option<&BeanValue>) -> Self {
        let class = Self::default();
        let Some(app) = app else {
            return class;
        };
        Self {
            encoding: app
                .read(keys::DEFAULT_ENCODING)
                .and_then(Encoding::from_name)
                .unwrap_or(class.encoding),
            pretty: app.read(keys::DEFAULT_PRETTY_PRINT).unwrap_or(class.pretty),
        }
    }
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            encoding: Encoding::Json,
            pretty: true,
        }
    }
}

/// How one response is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Negotiated {
    /// `determineResponseEncodingNoDefault`: what the request asked for, `None` when nothing
    /// in it decided (`${responseEncodingNoDefault}`, server.log.002).
    pub requested: Option<Encoding>,
    /// The encoding with the default applied.
    pub encoding: Encoding,
    /// Whether the deciding content type was a legacy FHIR type.
    pub legacy: bool,
    /// Whether the body is pretty-printed.
    pub pretty: bool,
}

impl Default for Negotiated {
    /// What a request with no parameters and no negotiation headers gets with the class
    /// defaults: JSON, not legacy, pretty.
    fn default() -> Self {
        Self {
            requested: None,
            encoding: Encoding::Json,
            legacy: false,
            pretty: true,
        }
    }
}

impl Negotiated {
    /// The response `Content-Type`: `application/json+fhir;charset=UTF-8` for JSON decided by
    /// a legacy type, `application/fhir+json;charset=UTF-8` otherwise, every encoding other
    /// than JSON included until its writer exists (`DEV-0039`, server.negotiate.015).
    #[must_use]
    pub fn content_type(&self) -> &'static str {
        if self.encoding == Encoding::Json && self.legacy {
            LEGACY_JSON_UTF8
        } else {
            FHIR_JSON_UTF8
        }
    }
}

/// Negotiates one response from the parameter map and the headers (`RestfulServerUtils`).
/// `binary` is whether the request's resource name is `Binary`, which makes the `Accept` and
/// `Content-Type` tables strict.
#[must_use]
pub fn negotiate(
    params: &Params,
    headers: &HeaderMap,
    binary: bool,
    defaults: &Defaults,
) -> Negotiated {
    let requested = response_encoding(params, headers, binary, defaults.encoding);
    let (encoding, legacy) = match requested {
        Some((encoding, legacy)) => (encoding, legacy),
        // `determineResponseEncodingWithDefault`: no content type, so not legacy (R4)
        None => (defaults.encoding, false),
    };
    Negotiated {
        requested: requested.map(|(e, _)| e),
        encoding,
        legacy,
        pretty: pretty(params, headers, defaults.pretty),
    }
}

/// `determineResponseEncodingNoDefault`: the encoding the request asks for and whether the
/// text that decided it is a legacy FHIR content type, `None` when nothing decides.
#[must_use]
pub fn response_encoding(
    params: &Params,
    headers: &HeaderMap,
    strict: bool,
    prefer: Encoding,
) -> Option<(Encoding, bool)> {
    // `_format`: the first value recognised, always by the lenient table
    if let Some(formats) = params.get(FORMAT) {
        if let Some(found) = formats
            .iter()
            .find_map(|f| for_content_type(f.as_bytes(), false))
        {
            return Some(found);
        }
    }
    accept(headers, strict, prefer).or_else(|| request_encoding(headers, strict))
}

/// The `Accept` step: every header, each split by `StringTokenizer` on `,`; the media type
/// runs from the first non-space to the first space or `;`, and `q` is read from the
/// `;`-separated qualifiers after it. The greatest `q` wins; an equal `q` replaces the best
/// so far only with the preferred (default) encoding. `bestQ` starts at `-1`, so `q=0` is
/// selected (`DEV-0046`); a `NaN` `q` never compares, so it is never selected.
fn accept(headers: &HeaderMap, strict: bool, prefer: Encoding) -> Option<(Encoding, bool)> {
    let mut best_q = -1.0_f32;
    let mut best = None;
    for value in headers.get_all(ACCEPT) {
        for token in value.as_bytes().split(|&b| b == b',') {
            // `StringTokenizer` returns no empty token
            if token.is_empty() {
                continue;
            }
            let Some(start) = token.iter().position(|&b| b != b' ') else {
                continue;
            };
            let rest = &token[start..];
            let end = rest.iter().position(|&b| b == b' ' || b == b';');
            let media = end.map_or(rest, |e| &rest[..e]);
            let mut q = 1.0_f32;
            if let Some(e) = end {
                for qualifier in rest[e + 1..].split(|&b| b == b';') {
                    let Some(eq) = qualifier.iter().position(|&b| b == b'=') else {
                        continue;
                    };
                    if java_trim(&qualifier[..eq]) == b"q" {
                        if let Some(parsed) = java_parse_float(java_trim(&qualifier[eq + 1..])) {
                            // `Math.max(q, 0.0f)`: NaN stays NaN
                            q = if parsed.is_nan() {
                                parsed
                            } else {
                                parsed.max(0.0)
                            };
                        }
                    }
                }
            }
            if let Some((encoding, legacy)) = for_content_type(media, strict) {
                #[allow(clippy::float_cmp)] // Java's `q == bestQ`
                let tie = q == best_q && encoding == prefer;
                if q > best_q || tie {
                    best = Some((encoding, legacy));
                    best_q = q;
                }
            }
        }
    }
    best
}

/// `determineRequestEncodingNoDefaultReturnRE`: the request's `Content-Type` headers, each
/// split on `,`; a piece starting with `;` is skipped, the rest is cut at `;` and trimmed;
/// the first recognised piece decides.
fn request_encoding(headers: &HeaderMap, strict: bool) -> Option<(Encoding, bool)> {
    for value in headers.get_all(CONTENT_TYPE) {
        let bytes = value.as_bytes();
        if java_trim(bytes).is_empty() {
            continue;
        }
        for part in bytes.split(|&b| b == b',') {
            let part = match part.iter().position(|&b| b == b';') {
                Some(0) => continue,
                Some(i) => &part[..i],
                None => part,
            };
            if let Some(found) = for_content_type(java_trim(part), strict) {
                return Some(found);
            }
        }
    }
    None
}

/// `prettyPrintResponse`: the first `_pretty` value is exactly `true`; with no `_pretty`, the
/// default or an `Accept` value containing `pretty=true`.
#[must_use]
pub fn pretty(params: &Params, headers: &HeaderMap, default: bool) -> bool {
    if let Some(first) = params.get(PRETTY).and_then(<[String]>::first) {
        return first == "true";
    }
    default
        || headers
            .get_all(ACCEPT)
            .iter()
            .any(|v| v.as_bytes().windows(11).any(|w| w == b"pretty=true"))
}

/// One row of `EncodingEnum`'s content-type maps: the key, its encoding, whether the strict
/// map holds it, whether the legacy map does.
struct Row {
    key: &'static [u8],
    encoding: Encoding,
    strict: bool,
    legacy: bool,
}

const fn row(key: &'static [u8], encoding: Encoding, strict: bool, legacy: bool) -> Row {
    Row {
        key,
        encoding,
        strict,
        legacy,
    }
}

/// `ourContentTypeToEncoding` (every row), `ourContentTypeToEncodingStrict` (`strict`) and
/// `ourContentTypeToEncodingLegacy` (`legacy`). The maps' space forms of each content type
/// are never looked up, as `getTypeWithoutCharset` replaces every space by `+` first.
const TABLE: &[Row] = &[
    row(b"application/fhir+json", Encoding::Json, true, false),
    row(b"application/json+fhir", Encoding::Json, true, true),
    row(b"application/fhir+xml", Encoding::Xml, true, false),
    row(b"application/xml+fhir", Encoding::Xml, true, true),
    row(b"application/x-turtle", Encoding::Rdf, true, false),
    row(b"text/turtle", Encoding::Rdf, true, true),
    row(b"application/fhir+ndjson", Encoding::Ndjson, true, true),
    row(b"application/json", Encoding::Json, false, false),
    row(b"application/xml", Encoding::Xml, false, false),
    row(b"application/fhir+turtle", Encoding::Rdf, false, false),
    row(b"application/ndjson", Encoding::Ndjson, false, false),
    row(b"text/json", Encoding::Json, false, false),
    row(b"text/ndjson", Encoding::Ndjson, false, false),
    row(b"text/xml", Encoding::Xml, false, false),
    row(b"json", Encoding::Json, false, false),
    row(b"xml", Encoding::Xml, false, false),
    row(b"rdf", Encoding::Rdf, false, false),
    row(b"ndjson", Encoding::Ndjson, false, false),
    row(b"ttl", Encoding::Rdf, false, false),
];

/// `EncodingEnum.forContentType` (`strict`: `forContentTypeStrict`) with `isLegacy`: the text
/// from the first non-space to the first `;`, trailing spaces removed and every space read as
/// `+` (`getTypeWithoutCharset`), looked up exactly and case-sensitively.
#[must_use]
pub fn for_content_type(content_type: &[u8], strict: bool) -> Option<(Encoding, bool)> {
    let start = content_type
        .iter()
        .position(|&b| b != b' ')
        .unwrap_or(content_type.len());
    let rest = &content_type[start..];
    let mut end = rest.iter().position(|&b| b == b';').unwrap_or(rest.len());
    while end > 0 && rest[end - 1] == b' ' {
        end -= 1;
    }
    let text = &rest[..end];
    TABLE
        .iter()
        .find(|r| {
            (!strict || r.strict)
                && r.key.len() == text.len()
                && r.key
                    .iter()
                    .zip(text)
                    .all(|(&k, &t)| k == if t == b' ' { b'+' } else { t })
        })
        .map(|r| (r.encoding, r.legacy))
}

/// `String.trim`: every character up to U+0020 removed from both ends (a header's bytes are
/// its ISO-8859-1 characters).
fn java_trim(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&b| b > b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&b| b > b' ').map_or(start, |e| e + 1);
    &s[start..end]
}

/// `Float.parseFloat` (`FloatingDecimal.readJavaFormatString`): an optional sign, then `NaN`,
/// `Infinity`, a hexadecimal significand with a binary exponent, or a decimal number with an
/// optional exponent, either of the last two with an optional `f`, `F`, `d` or `D` suffix.
/// `None` is a `NumberFormatException`.
#[must_use]
pub fn java_parse_float(s: &[u8]) -> Option<f32> {
    let s = java_trim(s);
    let (negative, body) = match s.first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let value = if body == b"NaN" {
        f32::NAN
    } else if body == b"Infinity" {
        f32::INFINITY
    } else {
        let body = match body.last() {
            Some(b'f' | b'F' | b'd' | b'D') => &body[..body.len() - 1],
            _ => body,
        };
        if body.len() > 2 && body[0] == b'0' && (body[1] | 0x20) == b'x' {
            parse_hex(&body[2..])?
        } else {
            parse_decimal(body)?
        }
    };
    Some(if negative { -value } else { value })
}

/// A decimal float: digits with at most one `.` and at least one digit, then an optional
/// `e`/`E` exponent with an optional sign and at least one digit; correctly rounded.
fn parse_decimal(body: &[u8]) -> Option<f32> {
    let exp = body.iter().position(|&b| b == b'e' || b == b'E');
    let (mantissa, exponent) = match exp {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let dots = mantissa.iter().filter(|&&b| b == b'.').count();
    let digits = mantissa.iter().filter(|b| b.is_ascii_digit()).count();
    if dots > 1 || digits == 0 || digits + dots != mantissa.len() {
        return None;
    }
    if let Some(e) = exponent {
        let e = match e.first() {
            Some(b'+' | b'-') => &e[1..],
            _ => e,
        };
        if e.is_empty() || !e.iter().all(u8::is_ascii_digit) {
            return None;
        }
    }
    std::str::from_utf8(body).ok()?.parse::<f32>().ok()
}

/// A hexadecimal float after `0x`: hexadecimal digits with at most one `.` and at least one
/// digit, then a mandatory `p`/`P` binary exponent.
fn parse_hex(body: &[u8]) -> Option<f32> {
    let p = body.iter().position(|&b| b == b'p' || b == b'P')?;
    let (significand, exponent) = (&body[..p], &body[p + 1..]);
    let (exp_negative, exp_digits) = match exponent.first() {
        Some(b'-') => (true, &exponent[1..]),
        Some(b'+') => (false, &exponent[1..]),
        _ => (false, exponent),
    };
    if exp_digits.is_empty() || !exp_digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut exp: i64 = 0;
    for &d in exp_digits {
        exp = (exp * 10 + i64::from(d - b'0')).min(100_000);
    }
    if exp_negative {
        exp = -exp;
    }
    let mut mantissa: u64 = 0;
    let mut seen_dot = false;
    let mut digits = 0;
    let mut sticky = false;
    for &b in significand {
        if b == b'.' {
            if seen_dot {
                return None;
            }
            seen_dot = true;
            continue;
        }
        let d = char::from(b).to_digit(16)?;
        digits += 1;
        if mantissa >> 56 == 0 {
            mantissa = (mantissa << 4) | u64::from(d);
            if seen_dot {
                exp -= 4;
            }
        } else {
            sticky |= d != 0;
            if !seen_dot {
                exp += 4;
            }
        }
    }
    if digits == 0 {
        return None;
    }
    // the sticky bit keeps a value just above a rounding midpoint above it
    mantissa |= u64::from(sticky);
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let value = (mantissa as f64) * 2f64.powi(i32::try_from(exp.clamp(-2000, 2000)).ok()?);
    #[allow(clippy::cast_possible_truncation)]
    Some(value as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderName, HeaderValue};

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (n, v) in pairs {
            h.append(
                HeaderName::from_bytes(n.as_bytes()).unwrap(),
                HeaderValue::from_str(v).unwrap(),
            );
        }
        h
    }

    fn params(query: &str) -> Params {
        crate::params::build(
            &axum::http::Method::GET,
            Some(query),
            &HeaderMap::new(),
            None,
        )
        .expect("parameters")
        .params
    }

    fn json() -> Defaults {
        Defaults::default()
    }

    fn neg(query: &str, h: &[(&str, &str)]) -> Negotiated {
        negotiate(&params(query), &headers(h), false, &json())
    }

    // covers: server.negotiate.001
    #[test]
    fn format_recognises_the_json_forms_exactly() {
        for (format, legacy) in [
            ("json", false),
            ("application/json", false),
            ("application/fhir%2Bjson", false),
            ("application/json%2Bfhir", true),
            ("text/json", false),
            ("application/json%2Bfhir;charset=utf-8", true),
            ("application/fhir+json", false),
            ("application/json+fhir", true),
        ] {
            let n = neg(&format!("_format={format}"), &[]);
            assert_eq!(n.requested, Some(Encoding::Json), "{format}");
            assert_eq!(n.legacy, legacy, "{format}");
        }
        for format in ["JSON", "Application/json", "foo", "html/json", "text/html"] {
            assert_eq!(neg(&format!("_format={format}"), &[]).requested, None);
        }
    }

    // covers: server.negotiate.002, server.negotiate.003
    #[test]
    fn the_first_recognised_format_wins_and_beats_accept() {
        let n = neg("_format=foo&_format=application/json%2Bfhir", &[]);
        assert!(n.legacy);
        let n = neg("_format=foo", &[("Accept", "application/json+fhir")]);
        assert!(n.legacy, "Accept decides");
        let n = neg("_format=json", &[("Accept", "application/json+fhir")]);
        assert!(!n.legacy, "_format decides");
    }

    // covers: server.negotiate.004, server.negotiate.005, server.negotiate.006
    #[test]
    fn accept_is_read_as_hapi_reads_it() {
        let legacy = |h: &[(&str, &str)]| neg("", h).legacy;
        assert!(legacy(&[(
            "Accept",
            "text/plain,   application/json+fhir;q=0.5"
        )]));
        assert!(legacy(&[(
            "Accept",
            "application/json+fhir ;q=0.8;level=1, application/fhir+json;q=0.7"
        )]));
        assert!(legacy(&[
            ("Accept", "application/fhir+json;q=0.5"),
            ("Accept", "application/json+fhir;q=0.9")
        ]));
        // an unreadable q leaves 1.0
        assert!(!legacy(&[(
            "Accept",
            "application/fhir+json;q=abc, application/json+fhir;q=0.9"
        )]));
        assert_eq!(neg("", &[("Accept", "application/*, */*")]).requested, None);
        let n = neg(
            "",
            &[(
                "Accept",
                "application/fhir+xml;q=NaN, application/fhir+json;q=0.1",
            )],
        );
        assert_eq!(n.requested, Some(Encoding::Json));
        // ties: the default encoding replaces an earlier equal q
        let n = neg(
            "",
            &[("Accept", "application/fhir+xml, application/fhir+json")],
        );
        assert_eq!(n.encoding, Encoding::Json);
        let xml = Defaults {
            encoding: Encoding::Xml,
            pretty: true,
        };
        let n = negotiate(
            &Params::default(),
            &headers(&[("Accept", "application/fhir+xml, application/fhir+json")]),
            false,
            &xml,
        );
        assert_eq!(n.encoding, Encoding::Xml);
        assert!(!legacy(&[(
            "Accept",
            "application/json+fhir, application/fhir+json"
        )]));
        assert!(legacy(&[("Accept", "application/json+fhir;q=0")]));
        assert_eq!(n.content_type(), FHIR_JSON_UTF8, "DEV-0039");
    }

    // covers: server.negotiate.007, server.negotiate.008, server.negotiate.009
    #[test]
    fn content_type_then_the_default() {
        assert!(neg("", &[("Content-Type", "application/json+fhir")]).legacy);
        assert!(
            neg(
                "",
                &[
                    ("Accept", "text/plain"),
                    ("Content-Type", "application/json+fhir; charset=UTF-8")
                ]
            )
            .legacy
        );
        assert!(
            neg(
                "",
                &[("Content-Type", ";x, text/plain, application/json+fhir")]
            )
            .legacy
        );
        for h in [&[][..], &[("Accept", "text/plain")], &[("Accept", "*/*")]] {
            let n = neg("", h);
            assert_eq!(
                (n.requested, n.encoding, n.legacy),
                (None, Encoding::Json, false)
            );
            assert_eq!(n.content_type(), FHIR_JSON_UTF8);
        }
        assert_eq!(
            neg("_format=application/json%2Bfhir", &[]).content_type(),
            LEGACY_JSON_UTF8
        );
    }

    #[test]
    fn binary_uses_the_strict_tables() {
        let h = headers(&[("Accept", "application/json, application/json+fhir;q=0.5")]);
        let p = Params::default();
        assert!(!negotiate(&p, &h, false, &json()).legacy);
        assert!(negotiate(&p, &h, true, &json()).legacy);
        // _format stays lenient
        assert_eq!(
            negotiate(&params("_format=json"), &HeaderMap::new(), true, &json()).requested,
            Some(Encoding::Json)
        );
    }

    // covers: server.negotiate.010, server.negotiate.011
    #[test]
    fn pretty_mode() {
        for (q, want) in [
            ("_pretty=false", false),
            ("_pretty=TRUE", false),
            ("_pretty=1", false),
            ("_pretty=true", true),
        ] {
            assert_eq!(neg(q, &[]).pretty, want, "{q}");
        }
        assert!(
            !neg(
                "_pretty=&_pretty=true",
                &[("Accept", "application/fhir+json; pretty=true")]
            )
            .pretty
        );
        assert!(neg("", &[]).pretty);
        let compact = Defaults {
            encoding: Encoding::Json,
            pretty: false,
        };
        let p = Params::default();
        assert!(!negotiate(&p, &HeaderMap::new(), false, &compact).pretty);
        let h = headers(&[("Accept", "text/plain; pretty=true")]);
        assert!(negotiate(&p, &h, false, &compact).pretty);
    }

    // covers: server.negotiate.015
    #[test]
    fn other_encodings_are_labelled_json() {
        for q in [
            "_format=xml",
            "_format=ttl",
            "_format=ndjson",
            "_format=application/xml%2Bfhir",
        ] {
            let n = neg(q, &[]);
            assert_ne!(n.encoding, Encoding::Json, "{q}");
            assert_eq!(n.content_type(), FHIR_JSON_UTF8, "{q}");
        }
    }

    // covers: server.negotiate.016
    #[test]
    fn html_types_are_not_recognised() {
        let n = neg(
            "",
            &[(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )],
        );
        assert_eq!(n.requested, Some(Encoding::Xml));
        assert_eq!(n.content_type(), FHIR_JSON_UTF8);
        for f in ["html/json", "html/xml", "html/turtle", "html", "text/html"] {
            assert_eq!(neg(&format!("_format={f}"), &[]).requested, None, "{f}");
        }
    }

    #[test]
    fn floats_are_read_as_java_reads_them() {
        let f = |s: &str| java_parse_float(s.as_bytes());
        assert_eq!(f("0.5"), Some(0.5));
        assert_eq!(f(" 1 "), Some(1.0));
        assert_eq!(f("1."), Some(1.0));
        assert_eq!(f(".5f"), Some(0.5));
        assert_eq!(f("5e-1D"), Some(0.5));
        assert_eq!(f("-2"), Some(-2.0));
        assert_eq!(f("+0x1p-1"), Some(0.5));
        assert_eq!(f("0x.8p0f"), Some(0.5));
        assert_eq!(f("1e99"), Some(f32::INFINITY));
        assert_eq!(f("Infinity"), Some(f32::INFINITY));
        assert!(f("NaN").is_some_and(f32::is_nan));
        for bad in [
            "", "abc", "nan", "inf", "infinity", "NaNf", "1e", ".", "+-1", "1..2", "0x1", "e5",
            "1 2", "0x", "1f5",
        ] {
            assert_eq!(f(bad), None, "{bad}");
        }
    }
}
