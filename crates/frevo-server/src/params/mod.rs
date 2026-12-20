// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServer.java
// (`handleRequest`, the parameter map; `validateRequest`),
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/util/UrlUtil.java (`parseQueryString`,
// `parseQueryStrings`, `toQueryStringMap`),
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/api/server/RequestDetails.java
// (`setParameters`) and
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/servlet/ServletRequestDetails.java
// (`getByteStreamRequestContents`) and
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/util/StringUtil.java (`toUtf8String`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: restated in Rust over an ordered list of names; the servlet
// container's map is reproduced from the differential record (server.params.005); no Java
// code is translated.

//! The request's parameter map (design.md section 6; server.params.*).
//!
//! Which parser builds the map follows `RestfulServer.handleRequest`:
//!
//! 1. a `GET` or `POST` with a non-blank query string: HAPI's own parser
//!    (`UrlUtil.parseQueryString`, server.params.001, .002), and for a `POST` whose
//!    `Content-Type` starts with `application/x-www-form-urlencoded` the request contents too
//!    (`parseQueryStrings`, server.params.006), read as HAPI reads them: gunzipped when
//!    `Content-Encoding` is exactly `gzip`;
//! 2. else, with a non-blank `Content-Encoding`, the query alone by HAPI's parser, or nothing
//!    (server.params.007);
//! 3. else a copy of the servlet container's map (server.params.005).
//!
//! The names are then sanitised when any needs it (`RequestDetails.setParameters`,
//! server.params.009). [`Params`] holds the names in the iteration order of the Java
//! `HashMap` HAPI ends up with (server.params.004), which is the order every place that shows
//! the map uses.

pub mod decode;
pub mod form;
pub mod gzip;
pub mod java_map;
pub mod swallow;

use std::collections::HashMap;

use axum::body::Bytes;
use axum::http::header::{CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::{HeaderMap, Method, StatusCode};

use decode::{container_decode, is_blank, needs_sanitization, sanitize_url_part, unescape};
use java_map::JavaHashMap;

/// `Constants.CT_X_FORM_URLENCODED`.
pub const FORM_URLENCODED: &str = "application/x-www-form-urlencoded";

/// The servlet container's limit on a form body it parses (Spring Boot's
/// `server.tomcat.max-http-form-post-size` default, 2 MB; `DEV-0047`, proposed).
pub const MAX_FORM_POST_SIZE: usize = 2 * 1024 * 1024;

/// The servlet container's limit on the parameters it parses (Spring Boot's
/// `server.tomcat.max-parameter-count` default; `DEV-0047`, proposed). Parameters past it
/// are not parsed; the request is answered as usual.
pub const MAX_PARAMETER_COUNT: usize = 10_000;

/// `Constants.PARAM_ELEMENTS`.
pub const ELEMENTS: &str = "_elements";

/// `Constants.PARAM_ELEMENTS` with `Constants.PARAM_ELEMENTS_EXCLUDE_MODIFIER`.
pub const ELEMENTS_EXCLUDE: &str = "_elements:exclude";

/// The parameter map: names with their values, in Java `HashMap` iteration order
/// (server.params.004).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Params {
    entries: Vec<(String, Vec<String>)>,
}

impl Params {
    /// The number of names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The values of `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&[String]> {
        self.entries
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_slice())
    }

    /// The names, in iteration order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(n, _)| n.as_str())
    }

    /// The names and their values, in iteration order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.entries.iter().map(|(n, v)| (n.as_str(), v.as_slice()))
    }

    /// The key set as Java's `Set.toString()` prints it: `[]`, `[a]`, `[a, b]`
    /// (server.route.011's `<names>`).
    #[must_use]
    pub fn key_set_string(&self) -> String {
        let mut s = String::from("[");
        for (i, n) in self.names().enumerate() {
            if i > 0 {
                s.push_str(", ");
            }
            s.push_str(n);
        }
        s.push(']');
        s
    }

    /// Removes `name` (`RequestDetails.removeParameter`; the map's order is otherwise kept).
    pub fn remove(&mut self, name: &str) {
        self.entries.retain(|(n, _)| n != name);
    }
}

/// An error of the parameter stages, before handler selection. Its OperationOutcome is task
/// 12's (server.error.*); its status and message are fixed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamError {
    /// The URL decoder's `IllegalArgumentException` (server.params.003): an internal error.
    Decode(String),
    /// `HAPI-0308`: the request contents could not be read (server.params.006).
    Contents(String),
    /// Two names sanitised to one (server.params.009): the `IllegalStateException` of
    /// `Collectors.toMap`, an internal error.
    DuplicateKey(String),
    /// `HAPI-0295` or `HAPI-0296` (server.params.008).
    Elements(String),
}

impl ParamError {
    /// The response status.
    #[must_use]
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Decode(_) | Self::DuplicateKey(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Contents(_) | Self::Elements(_) => StatusCode::BAD_REQUEST,
        }
    }

    /// The exception's message, the OperationOutcome's diagnostics.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::Decode(m) | Self::Contents(m) | Self::DuplicateKey(m) | Self::Elements(m) => m,
        }
    }
}

/// What the parameter stage reads of the request body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyUse {
    /// Nothing.
    None,
    /// HAPI's request contents (`loadRequestContents`): a form `POST` with a query
    /// (server.params.006).
    Contents,
    /// The servlet container's form parsing: a form `POST` without a query and without
    /// `Content-Encoding` (server.params.005).
    ContainerForm,
}

/// The body as the parameter stage read it.
#[derive(Debug, Clone)]
pub enum Body {
    /// For [`BodyUse::Contents`]: the raw bytes, or the read's failure message.
    Contents(Result<Bytes, String>),
    /// For [`BodyUse::ContainerForm`]: the raw bytes, or `None` when the container parsed
    /// no body parameters (over [`MAX_FORM_POST_SIZE`], or the read failed).
    ContainerForm(Option<Bytes>),
}

/// The parameter stage's result.
#[derive(Debug, Clone, Default)]
pub struct Built {
    /// The map.
    pub params: Params,
    /// HAPI's request contents when the stage loaded them (decompressed), for later readers.
    pub contents: Option<Bytes>,
}

/// The first value of a header, its bytes read as ISO-8859-1 (`getHeader`).
fn header(headers: &HeaderMap, name: &axum::http::HeaderName) -> Option<String> {
    headers
        .get(name)
        .map(|v| v.as_bytes().iter().map(|&b| char::from(b)).collect())
}

fn non_blank(s: Option<&str>) -> bool {
    s.is_some_and(|s| !is_blank(s))
}

fn hapi_parses_query(method: &Method, query: Option<&str>) -> bool {
    non_blank(query) && (method == Method::GET || method == Method::POST)
}

/// The media type of a `Content-Type` as the container compares it: before any `;`, trimmed.
fn container_media_type(content_type: &str) -> &str {
    content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim_matches(|c: char| c <= ' ')
}

/// What the parameter stage needs of the body of a request.
#[must_use]
pub fn body_use(method: &Method, query: Option<&str>, headers: &HeaderMap) -> BodyUse {
    if method != Method::POST {
        return BodyUse::None;
    }
    let content_type = header(headers, &CONTENT_TYPE);
    if hapi_parses_query(method, query) {
        let form = content_type
            .as_deref()
            .is_some_and(|ct| !is_blank(ct) && ct.starts_with(FORM_URLENCODED));
        return if form {
            BodyUse::Contents
        } else {
            BodyUse::None
        };
    }
    if non_blank(header(headers, &CONTENT_ENCODING).as_deref()) {
        return BodyUse::None;
    }
    if content_type
        .as_deref()
        .is_some_and(|ct| container_media_type(ct) == FORM_URLENCODED)
    {
        BodyUse::ContainerForm
    } else {
        BodyUse::None
    }
}

/// Whether the container reads a form body of this declared length at all: one declared
/// larger than [`MAX_FORM_POST_SIZE`] is left unread.
#[must_use]
pub fn container_reads_form(headers: &HeaderMap) -> bool {
    header(headers, &CONTENT_LENGTH)
        .and_then(|l| l.trim().parse::<u64>().ok())
        .is_none_or(|l| l <= MAX_FORM_POST_SIZE as u64)
}

/// Builds the parameter map (stage 2). `body` is what [`body_use`] asked to be read; a body
/// it asked for that is absent is taken as empty.
pub fn build(
    method: &Method,
    query: Option<&str>,
    headers: &HeaderMap,
    body: Option<&Body>,
) -> Result<Built, ParamError> {
    build_with_form(method, query, headers, body, None)
}

/// [`build`] with the parameters Spring's form filter added to the container's map (gate
/// `tester` off, [`form`]), which a copy of that map holds after the query's.
pub fn build_with_form(
    method: &Method,
    query: Option<&str>,
    headers: &HeaderMap,
    body: Option<&Body>,
    added: Option<&form::FormParams>,
) -> Result<Built, ParamError> {
    let mut built = Built::default();
    let use_ = body_use(method, query, headers);
    let map = if hapi_parses_query(method, query) {
        let query = query.unwrap_or_default();
        if use_ == BodyUse::Contents {
            let raw = match body {
                Some(Body::Contents(Err(e))) => {
                    return Err(ParamError::Contents(contents_message(e)));
                }
                Some(Body::Contents(Ok(b))) => b.clone(),
                _ => Bytes::new(),
            };
            let contents = request_contents(headers, raw)?;
            // `StringUtil.toUtf8String`: a UTF-8 byte-order mark is dropped
            let text = contents.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&contents);
            let text = String::from_utf8_lossy(text).into_owned();
            built.contents = Some(contents);
            hapi_parse(&[query, &text])?
        } else {
            hapi_parse(&[query])?
        }
    } else if non_blank(header(headers, &CONTENT_ENCODING).as_deref()) {
        if non_blank(query) {
            hapi_parse(&[query.unwrap_or_default()])?
        } else {
            Params::default()
        }
    } else {
        let form = match body {
            Some(Body::ContainerForm(b)) if use_ == BodyUse::ContainerForm => b.as_deref(),
            _ => None,
        };
        container_copy(query, form, added)
    };
    built.params = sanitize(map)?;
    Ok(built)
}

/// `HAPI-0308: Could not load request resource: <message>`.
fn contents_message(e: &str) -> String {
    format!("HAPI-0308: Could not load request resource: {e}")
}

/// `ServletRequestDetails.getByteStreamRequestContents`: the raw body, gunzipped when
/// `Content-Encoding` is exactly `gzip` and the body is not empty (server.params.006).
pub fn request_contents(headers: &HeaderMap, raw: Bytes) -> Result<Bytes, ParamError> {
    if !raw.is_empty() && header(headers, &CONTENT_ENCODING).as_deref() == Some("gzip") {
        gzip::gunzip(&raw)
            .map(Bytes::from)
            .map_err(|e| ParamError::Contents(contents_message(&e)))
    } else {
        Ok(raw)
    }
}

/// HAPI's parser over one or more query strings (`UrlUtil.parseQueryStrings`): each split on
/// `&`, blank pieces skipped, a piece without `=` a name with the value `""`, names and
/// values decoded by `unescape`. The names enter a `HashMap` by `computeIfAbsent`, which is
/// then copied into another by `put` (`toQueryStringMap`), whose order is the map's.
fn hapi_parse(strings: &[&str]) -> Result<Params, ParamError> {
    let mut first = JavaHashMap::new();
    let mut entries: Vec<(String, Vec<String>)> = Vec::new();
    for s in strings {
        let s = s.strip_prefix('?').unwrap_or(s);
        for piece in s.split('&') {
            if piece.is_empty() || is_blank(piece) {
                continue;
            }
            let (name, value) = piece.split_once('=').unwrap_or((piece, ""));
            let name = unescape(name).map_err(ParamError::Decode)?;
            let value = unescape(value).map_err(ParamError::Decode)?;
            let id = entries.len();
            match first.compute_if_absent(&name, id) {
                Some(existing) => entries[existing].1.push(value.into_owned()),
                None => entries.push((name.into_owned(), vec![value.into_owned()])),
            }
        }
    }
    let mut second = JavaHashMap::new();
    for id in first.iteration_order() {
        second.put(&entries[id].0, id);
    }
    Ok(ordered(entries, &second.iteration_order()))
}

/// The entries in the order of `ids`.
fn ordered(entries: Vec<(String, Vec<String>)>, ids: &[usize]) -> Params {
    let mut slots: Vec<Option<(String, Vec<String>)>> = entries.into_iter().map(Some).collect();
    Params {
        entries: ids.iter().filter_map(|&i| slots[i].take()).collect(),
    }
}

/// The container's parameters (server.params.005): the query's, then a form body's, in order
/// of first appearance, each name and value decoded as UTF-8 with `+` a space and a malformed
/// one dropped, at most [`MAX_PARAMETER_COUNT`] values; then those the form filter added,
/// with no limit (records `server.params.005-l` to `-p`); then `new HashMap<>(map)`.
fn container_copy(
    query: Option<&str>,
    form: Option<&[u8]>,
    added: Option<&form::FormParams>,
) -> Params {
    let mut entries: Vec<(String, Vec<String>)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut count = 0;
    for raw in [query.map(str::as_bytes), form].into_iter().flatten() {
        for piece in raw.split(|&b| b == b'&') {
            if count >= MAX_PARAMETER_COUNT {
                break;
            }
            let (name, value) = match piece.iter().position(|&b| b == b'=') {
                Some(eq) => (&piece[..eq], &piece[eq + 1..]),
                None => (piece, &b""[..]),
            };
            if name.is_empty() {
                continue;
            }
            let (Some(name), Some(value)) = (container_decode(name), container_decode(value))
            else {
                continue;
            };
            count += 1;
            match index.get(&name) {
                Some(&i) => entries[i].1.push(value),
                None => {
                    index.insert(name.clone(), entries.len());
                    entries.push((name, vec![value]));
                }
            }
        }
    }
    for (name, value) in added.map(|a| a.0.as_slice()).unwrap_or_default() {
        // a piece with no `=` is a `null` value, which only the map's names show
        let value = value.clone().unwrap_or_default();
        match index.get(name) {
            Some(&i) => entries[i].1.push(value),
            None => {
                index.insert(name.clone(), entries.len());
                entries.push((name.clone(), vec![value]));
            }
        }
    }
    let mut copy = JavaHashMap::presized_copy(entries.len());
    for (id, (name, _)) in entries.iter().enumerate() {
        copy.put(name, id);
    }
    let order = copy.iteration_order();
    ordered(entries, &order)
}

/// `RequestDetails.setParameters` (server.params.009): when any name needs sanitising, every
/// name is sanitised and the map rebuilt from them by `putIfAbsent` in iteration order
/// (`Collectors.toMap`); two names sanitised to one are its `IllegalStateException`.
fn sanitize(map: Params) -> Result<Params, ParamError> {
    if !map.names().any(needs_sanitization) {
        return Ok(map);
    }
    let mut rebuilt = JavaHashMap::new();
    let mut entries: Vec<(String, Vec<String>)> = Vec::with_capacity(map.len());
    for (name, values) in map.entries {
        let name = sanitize_url_part(&name).into_owned();
        if let Some(existing) = rebuilt.put(&name, entries.len()) {
            return Err(ParamError::DuplicateKey(format!(
                "Duplicate key {name} (attempted merging values {} and {})",
                java_array_identity(&entries[existing].1),
                java_array_identity(&values)
            )));
        }
        entries.push((name, values));
    }
    let order = rebuilt.iteration_order();
    Ok(ordered(entries, &order))
}

/// `String[].toString()`: `[Ljava.lang.String;@<identity hash>`. The identity hash is the
/// JVM's own and never reproducible; the oracle masks it.
fn java_array_identity(values: &[String]) -> String {
    let id = values.as_ptr().addr();
    format!("[Ljava.lang.String;@{:x}", (id >> 3) & 0x7fff_ffff)
}

/// `RestfulServer.validateRequest` (stage 7, server.params.008): no value of `_elements`, then
/// of `_elements:exclude`, may contain `:`.
pub fn validate(params: &Params) -> Result<(), ParamError> {
    for (name, code) in [(ELEMENTS, "HAPI-0295"), (ELEMENTS_EXCLUDE, "HAPI-0296")] {
        if let Some(values) = params.get(name) {
            if let Some(bad) = values.iter().find(|v| v.contains(':')) {
                return Err(ParamError::Elements(format!(
                    "{code}: Invalid _elements value: \"{bad}\""
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
