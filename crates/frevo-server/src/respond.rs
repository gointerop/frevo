// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServerUtils.java
// (`streamResponseAsResource`: the content type, the pretty mode and gzip of a resource
// answer), hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/servlet/ServletRestfulResponse.java
// (`getResponseOutputStream`: `Content-Encoding: gzip` and the `GZIPOutputStream`) and
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/parser/json/jackson/JacksonWriter.java
// (Jackson's `DefaultPrettyPrinter` as HAPI configures it) at
// 7ab4c7c7c49281496faa1b3c2498a652457669ae.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: the pretty printer is restated as a byte-level re-indentation
// of compact JSON, taken from the differential record; gzip uses `flate2` (ADR 0008); no Java
// code is translated.

//! Writing a FHIR answer (design.md section 7, `respond.rs`; server.negotiate.009, .012-.014).
//!
//! A body is produced once in compact JSON (by `frevo-model`'s encoder, or a fixed layout for
//! the OperationOutcome of an error) and written as the request negotiated it
//! ([`crate::negotiate::Negotiated`]):
//!
//! - **`Content-Type`** (server.negotiate.009): [`Negotiated::content_type`], spelled exactly
//!   as Tomcat writes it, `application/fhir+json;charset=UTF-8` or, for a legacy deciding type,
//!   `application/json+fhir;charset=UTF-8`.
//! - **Compact** (server.negotiate.013): the encoder's bytes as they are, never parsed or
//!   re-serialised (constitution section 6, principle 1).
//! - **Pretty** (server.negotiate.012): [`pretty`] re-indents the compact bytes into the layout
//!   HAPI's Jackson pretty printer writes: an object's members one per line, indented two
//!   spaces per object level, as `"name": value`; arrays inline as `[ v1, v2 ]`; `{ }` and
//!   `[ ]` when empty; no trailing newline. Arrays add no indentation level (Jackson's
//!   `FixedSpaceIndenter` is inline), so an array of objects reads `[ {` … `}, {` … `} ]`.
//! - **gzip** (server.negotiate.014): a successful answer to a request whose
//!   `Accept-Encoding` lists `gzip` ([`crate::pipeline::respond_gzip`]) carries
//!   `Content-Encoding: gzip` and the gzip compression of the bytes it would otherwise send, at
//!   `flate2`'s default level; byte equality with Java's `GZIPOutputStream` is not required.
//!   An error answer is never compressed ([`crate::error::FhirError::respond_as`]).
//!
//! A body served many times (the CapabilityStatement, task 17) is held as [`Encoded`]: its
//! compact and pretty forms made once, their gzip forms made on first use, so a cached answer
//! encodes and compresses nothing per request (server.perf.003).

use std::io::Write as _;
use std::sync::OnceLock;

use axum::body::{Body, Bytes};
use axum::http::header::{CONTENT_ENCODING, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use flate2::Compression;
use flate2::write::GzEncoder;

use crate::negotiate::Negotiated;

/// The `Content-Encoding` of a compressed answer.
pub const GZIP: &str = "gzip";

/// Counters of the JSON work done on the calling thread (server.perf.003): the `server-pipeline`
/// bench reads them around the requests it measures, so "no JSON is parsed or serialised per
/// request" is a count and not a claim.
///
/// Every JSON encoder of this crate counts one encode per document it writes: a
/// CapabilityStatement generation ([`crate::capability::Generator`]), a re-indentation into
/// the pretty layout ([`pretty`]), an OperationOutcome ([`crate::error::FhirError`]) and the
/// Whitelabel JSON error body ([`crate::listen`]). The crate has no JSON parser on a request
/// path; one added must call [`work::parsed`]. The counters are thread-local, so counting
/// costs a request no shared write.
pub mod work {
    use std::cell::Cell;

    thread_local! {
        static ENCODES: Cell<u64> = const { Cell::new(0) };
        static PARSES: Cell<u64> = const { Cell::new(0) };
    }

    /// The JSON documents encoded on this thread so far.
    #[must_use]
    pub fn encodes() -> u64 {
        ENCODES.with(Cell::get)
    }

    /// The JSON documents parsed on this thread so far.
    #[must_use]
    pub fn parses() -> u64 {
        PARSES.with(Cell::get)
    }

    /// Counts one JSON document encoded on this thread.
    pub fn encoded() {
        ENCODES.with(|c| c.set(c.get() + 1));
    }

    /// Counts one JSON document parsed on this thread.
    pub fn parsed() {
        PARSES.with(|c| c.set(c.get() + 1));
    }
}

/// Writes a FHIR answer from its compact JSON body: `status`, the negotiated `Content-Type`,
/// the body compact or pretty as negotiated, and gzip when `gzip` is set and the status is a
/// success (server.negotiate.014). The pipeline adds `X-Powered-By` and `X-Request-ID`.
#[must_use]
pub fn write(
    status: StatusCode,
    compact: impl Into<Bytes>,
    negotiated: &Negotiated,
    gzip: bool,
) -> Response {
    let compact = compact.into();
    let gzip = gzip && status.is_success();
    let body = match (negotiated.pretty, gzip) {
        (false, false) => compact,
        (true, false) => Bytes::from(pretty(&compact)),
        (false, true) => Bytes::from(compress(&compact)),
        (true, true) => Bytes::from(compress(&pretty(&compact))),
    };
    answer(status, body, negotiated, gzip)
}

/// Writes a FHIR answer from an [`Encoded`] body, as [`write`] does, without encoding or
/// compressing anything a previous answer already did.
#[must_use]
pub fn write_encoded(
    status: StatusCode,
    encoded: &Encoded,
    negotiated: &Negotiated,
    gzip: bool,
) -> Response {
    let gzip = gzip && status.is_success();
    let body = encoded.body(negotiated.pretty, gzip).clone();
    answer(status, body, negotiated, gzip)
}

fn answer(status: StatusCode, body: Bytes, negotiated: &Negotiated, gzip: bool) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    if gzip {
        headers.insert(CONTENT_ENCODING, HeaderValue::from_static(GZIP));
    }
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static(negotiated.content_type()),
    );
    response
}

/// A body in every form an answer may send: compact and pretty, made once, and the gzip
/// compression of each, made on first use.
#[derive(Debug)]
pub struct Encoded {
    compact: Bytes,
    pretty: Bytes,
    compact_gzip: OnceLock<Bytes>,
    pretty_gzip: OnceLock<Bytes>,
}

impl Encoded {
    /// The forms of the compact JSON `compact`.
    #[must_use]
    pub fn new(compact: impl Into<Bytes>) -> Self {
        let compact = compact.into();
        let pretty = Bytes::from(pretty(&compact));
        Self {
            compact,
            pretty,
            compact_gzip: OnceLock::new(),
            pretty_gzip: OnceLock::new(),
        }
    }

    /// The compact form (server.negotiate.013).
    #[must_use]
    pub fn compact(&self) -> &Bytes {
        &self.compact
    }

    /// The pretty form (server.negotiate.012).
    #[must_use]
    pub fn pretty(&self) -> &Bytes {
        &self.pretty
    }

    /// The bytes an answer sends: pretty or compact, compressed or not.
    #[must_use]
    pub fn body(&self, pretty: bool, gzip: bool) -> &Bytes {
        match (pretty, gzip) {
            (false, false) => &self.compact,
            (true, false) => &self.pretty,
            (false, true) => self
                .compact_gzip
                .get_or_init(|| Bytes::from(compress(&self.compact))),
            (true, true) => self
                .pretty_gzip
                .get_or_init(|| Bytes::from(compress(&self.pretty))),
        }
    }
}

/// The gzip compression of `bytes` at `flate2`'s default level (server.negotiate.014).
#[must_use]
pub fn compress(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(
        Vec::with_capacity(bytes.len() / 4 + 64),
        Compression::default(),
    );
    // writing to a `Vec` cannot fail
    let _ = encoder.write_all(bytes);
    encoder.finish().unwrap_or_default()
}

/// Re-indents compact JSON into HAPI's pretty layout (server.negotiate.012). The input is one
/// JSON value; whitespace outside strings is dropped, strings are copied byte for byte.
#[must_use]
pub fn pretty(compact: &[u8]) -> Vec<u8> {
    work::encoded();
    let mut out = Vec::with_capacity(compact.len() + compact.len() / 2 + 16);
    let mut kinds = Kinds::default();
    // the object nesting level: arrays are inline and add none
    let mut level = 0_usize;
    let mut i = 0;
    while i < compact.len() {
        let b = compact[i];
        match b {
            b'"' => {
                let end = string_end(compact, i);
                out.extend_from_slice(&compact[i..end]);
                i = end;
                continue;
            }
            b'{' => {
                if let Some(next) = next_significant(compact, i + 1)
                    && compact[next] == b'}'
                {
                    out.extend_from_slice(b"{ }");
                    i = next + 1;
                    continue;
                }
                kinds.push(true);
                level += 1;
                out.push(b'{');
                newline(&mut out, level);
            }
            b'[' => {
                if let Some(next) = next_significant(compact, i + 1)
                    && compact[next] == b']'
                {
                    out.extend_from_slice(b"[ ]");
                    i = next + 1;
                    continue;
                }
                kinds.push(false);
                out.extend_from_slice(b"[ ");
            }
            b'}' => {
                kinds.pop();
                level = level.saturating_sub(1);
                newline(&mut out, level);
                out.push(b'}');
            }
            b']' => {
                kinds.pop();
                out.extend_from_slice(b" ]");
            }
            b',' => {
                out.push(b',');
                if kinds.top_is_object() {
                    newline(&mut out, level);
                } else {
                    out.push(b' ');
                }
            }
            b':' => out.extend_from_slice(b": "),
            b' ' | b'\t' | b'\n' | b'\r' => {}
            _ => out.push(b),
        }
        i += 1;
    }
    out
}

/// [`pretty`] of a string: the re-indentation inserts and drops ASCII bytes only, between
/// tokens, so the result is UTF-8 when the input is.
#[must_use]
pub fn pretty_string(compact: &str) -> String {
    match String::from_utf8(pretty(compact.as_bytes())) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    }
}

fn newline(out: &mut Vec<u8>, level: usize) {
    out.push(b'\n');
    out.resize(out.len() + 2 * level, b' ');
}

/// The index after the string opening at `start` (its closing quote included), or the end of
/// the input for an unterminated string.
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut j = start + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b'"' => return j + 1,
            _ => j += 1,
        }
    }
    bytes.len()
}

fn next_significant(bytes: &[u8], from: usize) -> Option<usize> {
    (from..bytes.len()).find(|&j| !matches!(bytes[j], b' ' | b'\t' | b'\n' | b'\r'))
}

/// The kinds of the open containers (object or array), as bits: no allocation below 64 levels.
#[derive(Default)]
struct Kinds {
    bits: u64,
    depth: usize,
    deeper: Vec<bool>,
}

impl Kinds {
    fn push(&mut self, object: bool) {
        if self.depth < 64 {
            self.bits = (self.bits << 1) | u64::from(object);
        } else {
            self.deeper.push(object);
        }
        self.depth += 1;
    }

    fn pop(&mut self) {
        if self.depth == 0 {
            return;
        }
        self.depth -= 1;
        if self.depth < 64 {
            self.bits >>= 1;
        } else {
            self.deeper.pop();
        }
    }

    fn top_is_object(&self) -> bool {
        match self.depth {
            0 => false,
            d if d <= 64 => self.bits & 1 == 1,
            _ => self.deeper.last().copied().unwrap_or(false),
        }
    }
}

#[cfg(test)]
mod tests;
