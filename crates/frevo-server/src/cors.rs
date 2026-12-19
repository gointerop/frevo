// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/CorsInterceptor.java
// (`incomingRequestPreProcessed`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae,
// hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java
// (`corsInterceptor`) and .../starter/AppProperties.java (`Cors`) at
// 377e6eba316920082e6a90551b488e4599a71eb8, and
// spring-framework/spring-web/src/main/java/org/springframework/web/cors/{CorsConfiguration,DefaultCorsProcessor,CorsUtils}.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522 (tag v6.2.19).
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., Copyright 2014-present University
// Health Network, and Copyright 2002-present the original author or authors, licensed under
// the Apache License, Version 2.0.
// Modified by the Frevo authors: the configuration the starter builds is resolved once at
// start-up into precomputed header values and compiled origin patterns, and a request's
// processing returns what the pipeline does next; no Java code is translated.

//! CORS (server.cors.*): HAPI's `CorsInterceptor` at `SERVER_INCOMING_REQUEST_PRE_PROCESSED`
//! (pipeline stage 3), with the `CorsConfiguration` `StarterJpaConfig.corsInterceptor` builds
//! from `hapi.fhir.cors.*`, evaluated as Spring Framework 6.2.19's `DefaultCorsProcessor`
//! evaluates it.
//!
//! [`Cors::from_app`] is built once at start-up, only when gate `cors` is on (the `cors` bean
//! is not null, `OnCorsPresent`; server.cors.001). [`Cors::process`] then decides each
//! request:
//!
//! - no `Origin`, or one naming the request's own scheme, host and port: not a CORS request,
//!   nothing is added (server.cors.002);
//! - an `Origin` Spring's URI parser refuses: `CorsUtils.isCorsRequest` throws before any
//!   header is written, and the request ends in an internal error (server.cors.013);
//! - a rejected request: `403` with `Invalid CORS request` and the three `Vary` lines
//!   (server.cors.005);
//! - an allowed preflight: `200` with the CORS headers and no body (server.cors.004);
//! - an allowed actual request: the CORS headers are kept on whatever the FHIR server answers
//!   next, its errors included (server.cors.003, .012).

mod uri;

use axum::body::{Body, Bytes};
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_CREDENTIALS, ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS,
    ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_EXPOSE_HEADERS, ACCESS_CONTROL_REQUEST_HEADERS,
    ACCESS_CONTROL_REQUEST_METHOD, ORIGIN, VARY,
};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::Response;
use frevo_config::binder::BeanValue;
use frevo_config::config::{Collection, Key, OptBool, app as keys};
use frevo_config::convert::Converted;
use frevo_config::descriptor::app_properties::CORS;
use regex::Regex;

use crate::address::ServletRequest;

/// `hapi.fhir.cors.allowed-origin`.
const ALLOWED_ORIGIN: Key<Collection> = Key::new(&CORS, "allowed-origin");
/// `hapi.fhir.cors.allowed-headers`.
const ALLOWED_HEADERS: Key<Collection> = Key::new(&CORS, "allowed-headers");
/// `hapi.fhir.cors.exposed-headers`.
const EXPOSED_HEADERS: Key<Collection> = Key::new(&CORS, "exposed-headers");
/// `hapi.fhir.cors.allowed-methods`.
const ALLOWED_METHODS: Key<Collection> = Key::new(&CORS, "allowed-methods");
/// `hapi.fhir.cors.allow-credentials` (`allow_Credentials`).
const ALLOW_CREDENTIALS: Key<OptBool> = Key::new(&CORS, "allow-credentials");

/// `AppProperties.Cors.DEFAULT_ALLOWED_HEADERS`.
const DEFAULT_ALLOWED_HEADERS: [&str; 10] = [
    "Origin",
    "Accept",
    "Content-Type",
    "Authorization",
    "Cache-Control",
    "If-Match",
    "If-None-Match",
    "x-fhir-starter",
    "X-Requested-With",
    "Prefer",
];
/// `AppProperties.Cors.DEFAULT_EXPOSED_HEADERS`.
const DEFAULT_EXPOSED_HEADERS: [&str; 8] = [
    "Location",
    "Content-Location",
    "ETag",
    "Date",
    "Retry-After",
    "X-Correlation-Id",
    "X-Progress",
    "X-Request-Id",
];
/// `AppProperties.Cors.DEFAULT_ALLOWED_METHODS`.
const DEFAULT_ALLOWED_METHODS: [&str; 7] =
    ["GET", "POST", "PUT", "DELETE", "OPTIONS", "PATCH", "HEAD"];
/// `CorsConfiguration.DEFAULT_METHODS`: what an empty `allowed_methods` resolves to.
const DEFAULT_METHODS: [&str; 2] = ["GET", "HEAD"];

/// `CorsConfiguration.ALL`.
const ALL: &str = "*";

/// `DefaultCorsProcessor.rejectRequest`'s body.
const INVALID_CORS_REQUEST: &[u8] = b"Invalid CORS request";

/// The three `Vary` values `DefaultCorsProcessor.processRequest` adds, in its order.
const VARY_VALUES: [HeaderValue; 3] = [
    HeaderValue::from_static("Origin"),
    HeaderValue::from_static("Access-Control-Request-Method"),
    HeaderValue::from_static("Access-Control-Request-Headers"),
];

/// The headers an allowed actual request keeps on the FHIR server's answer, in the order
/// they were written.
pub type CorsHeaders = Vec<(HeaderName, HeaderValue)>;

/// What stage 3 does with a request.
#[derive(Debug)]
pub enum Outcome {
    /// Not a CORS request: nothing is added (server.cors.002).
    NotCors,
    /// An allowed actual request: processing goes on, and these headers go on its answer
    /// (server.cors.003, .012).
    Allowed(CorsHeaders),
    /// A preflight or a rejection, answered here: processing stops (server.cors.004, .005;
    /// server.pipeline.002).
    Answered(Response),
    /// `CorsUtils.isCorsRequest` threw (an `Origin` that is not a URI, or a port that is not
    /// an integer): `RestfulServer` answers the exception's message as an internal error
    /// (server.cors.013).
    Failed(String),
}

/// One `CorsConfiguration` origin pattern (`CorsConfiguration.OriginPattern`).
#[derive(Debug, Clone)]
struct OriginPattern {
    /// The pattern as declared, after `trimTrailingSlash`.
    declared: String,
    /// The pattern `initPattern` compiles, anchored at both ends (`matches`).
    regex: Regex,
}

/// The allowed methods `setAllowedMethods` resolves.
#[derive(Debug, Clone)]
enum Methods {
    /// `*`: every method, answered as the request's own (`resolvedMethods == null`).
    Any,
    /// The listed methods, by name, compared case-sensitively, and their
    /// `Access-Control-Allow-Methods` value (the names joined by `,`).
    Listed(Vec<String>, HeaderValue),
}

/// The CORS configuration of the starter's `corsInterceptor` bean, resolved at start-up.
#[derive(Debug, Clone)]
pub struct Cors {
    origins: Vec<OriginPattern>,
    methods: Methods,
    /// `allowedHeaders`; a `null` element is kept and equals nothing.
    headers: Vec<Option<String>>,
    any_header: bool,
    /// `Access-Control-Expose-Headers`, when `exposedHeaders` is not empty.
    exposed: Option<HeaderValue>,
    credentials: bool,
    /// The `PatternSyntaxException` message of the first origin pattern Java's
    /// `Pattern.compile` refuses (server.cors.008): the bean cannot be created.
    invalid: Option<String>,
}

impl Cors {
    /// The message of the `PatternSyntaxException` that `corsInterceptor`'s creation throws
    /// for an origin pattern Java's `Pattern.compile` refuses (server.cors.008); the server
    /// does not start.
    #[must_use]
    pub fn pattern_syntax_error(&self) -> Option<&str> {
        self.invalid.as_deref()
    }

    /// The configuration `StarterJpaConfig.corsInterceptor` builds from `hapi.fhir.cors`, or
    /// `None` when gate `cors` is off (the bean is `null`, `OnCorsPresent`; server.cors.001).
    /// Each list takes its default when it is `null` (the getters' `defaultIfNull`) and stays
    /// empty when bound empty (server.cors.010).
    #[must_use]
    pub fn from_app(app: Option<&BeanValue>) -> Option<Self> {
        let cors = app?.read(keys::CORS)?;
        let list = |key: Key<Collection>, default: &[&str]| -> Vec<Option<String>> {
            match cors.read(key) {
                Some(elements) => elements.iter().map(element).collect(),
                None => default.iter().map(|s| Some((*s).to_owned())).collect(),
            }
        };
        let origins = list(ALLOWED_ORIGIN, &[ALL]);
        let headers = list(ALLOWED_HEADERS, &DEFAULT_ALLOWED_HEADERS);
        let exposed = list(EXPOSED_HEADERS, &DEFAULT_EXPOSED_HEADERS);
        let methods = list(ALLOWED_METHODS, &DEFAULT_ALLOWED_METHODS);
        Some(Self::new(
            &origins,
            &headers,
            &exposed,
            &methods,
            cors.read(ALLOW_CREDENTIALS) == Some(true),
        ))
    }

    /// The configuration of the given lists, as `StarterJpaConfig.corsInterceptor` applies
    /// them: `addAllowedHeader` for each header, `addAllowedOriginPattern` for each origin
    /// (a `null` skipped), `addExposedHeader` for each exposed header, `setAllowedMethods`
    /// and `setAllowCredentials`.
    #[must_use]
    pub fn new(
        origins: &[Option<String>],
        headers: &[Option<String>],
        exposed: &[Option<String>],
        methods: &[Option<String>],
        credentials: bool,
    ) -> Self {
        let mut patterns = Vec::new();
        let mut invalid = None;
        for origin in origins.iter().flatten() {
            parse_comma_delimited_origin(origin, |value| {
                match OriginPattern::new(trim_trailing_slash(value)) {
                    Ok(p) => patterns.push(p),
                    Err(message) => {
                        invalid.get_or_insert(message);
                    }
                }
            });
        }
        Self {
            invalid,
            origins: patterns,
            methods: resolve_methods(methods),
            any_header: headers.iter().any(|h| h.as_deref() == Some(ALL)),
            headers: headers.to_vec(),
            // `HttpHeaders.toCommaDelimitedString` joins the non-null values with `, `
            exposed: (!exposed.is_empty()).then(|| {
                header_value(
                    &exposed
                        .iter()
                        .flatten()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            }),
            credentials,
        }
    }

    /// Stage 3 for one request (`CorsInterceptor.incomingRequestPreProcessed`), its method,
    /// headers and what the servlet container reports about it.
    #[must_use]
    pub fn process(
        &self,
        method: &Method,
        headers: &HeaderMap,
        servlet: &ServletRequest,
    ) -> Outcome {
        let Some(origin_value) = headers.get(ORIGIN) else {
            return Outcome::NotCors;
        };
        let origin = latin1(origin_value.as_bytes());
        match is_cors_request(&origin, servlet) {
            Ok(false) => return Outcome::NotCors,
            Ok(true) => {}
            Err(message) => return Outcome::Failed(message),
        }
        // `DefaultCorsProcessor.processRequest`: the three `Vary` lines, then `handleInternal`
        let mut out: CorsHeaders = VARY_VALUES.iter().map(|v| (VARY, v.clone())).collect();
        let preflight =
            method.as_str() == "OPTIONS" && headers.contains_key(ACCESS_CONTROL_REQUEST_METHOD);
        if !self.check_origin(&origin) {
            return Outcome::Answered(reject(out));
        }
        let request_method = if preflight {
            headers
                .get(ACCESS_CONTROL_REQUEST_METHOD)
                .map(|v| latin1(v.as_bytes()))
                .unwrap_or_default()
        } else {
            method.as_str().to_owned()
        };
        let allow_methods = match &self.methods {
            Methods::Any => Some(header_value(&request_method)),
            Methods::Listed(names, value) => names.contains(&request_method).then(|| value.clone()),
        };
        let Some(allow_methods) = allow_methods else {
            return Outcome::Answered(reject(out));
        };
        let allow_headers = if preflight {
            match self.check_headers(&request_headers(headers)) {
                Some(allowed) => Some(allowed),
                None => return Outcome::Answered(reject(out)),
            }
        } else {
            // an actual request is never rejected for its headers (server.cors.007)
            None
        };
        out.push((ACCESS_CONTROL_ALLOW_ORIGIN, origin_value.clone()));
        if preflight {
            out.push((ACCESS_CONTROL_ALLOW_METHODS, allow_methods));
            if let Some(allowed) = allow_headers.filter(|a| !a.is_empty()) {
                out.push((
                    ACCESS_CONTROL_ALLOW_HEADERS,
                    header_value(&allowed.join(", ")),
                ));
            }
        }
        if let Some(exposed) = &self.exposed {
            out.push((ACCESS_CONTROL_EXPOSE_HEADERS, exposed.clone()));
        }
        if self.credentials {
            out.push((
                ACCESS_CONTROL_ALLOW_CREDENTIALS,
                HeaderValue::from_static("true"),
            ));
        }
        if preflight {
            // `CorsInterceptor`: a preflight ends here, its answer an empty 200
            Outcome::Answered(answer(StatusCode::OK, out, Bytes::new()))
        } else {
            Outcome::Allowed(out)
        }
    }

    /// `CorsConfiguration.checkOrigin` with origin patterns only (the starter adds no plain
    /// origin): a blank origin is refused; otherwise the origin with one trailing `/` removed
    /// must match a pattern, `*` matching every origin. The allowed origin is echoed as the
    /// request sent it (server.cors.008).
    fn check_origin(&self, origin: &str) -> bool {
        if !has_text(origin) {
            return false;
        }
        let to_check = trim_trailing_slash(origin);
        self.origins
            .iter()
            .any(|p| p.declared == ALL || p.regex.is_match(to_check))
    }

    /// `CorsConfiguration.checkHeaders` for a preflight's requested headers: `None` refuses
    /// the request (none allowed, or no allowed header configured); the allowed ones are
    /// returned trimmed, in the request's spelling and order (server.cors.007).
    fn check_headers(&self, requested: &[String]) -> Option<Vec<String>> {
        if requested.is_empty() {
            return Some(Vec::new());
        }
        if self.headers.is_empty() {
            return None;
        }
        let mut result = Vec::new();
        for header in requested {
            if !has_text(header) {
                continue;
            }
            let header = java_trim(header);
            if self.any_header
                || self
                    .headers
                    .iter()
                    .flatten()
                    .any(|allowed| java_equals_ignore_case(header, allowed))
            {
                result.push(header.to_owned());
            }
        }
        (!result.is_empty()).then_some(result)
    }
}

/// A list element as a `String` (`null` stays `None`).
fn element(e: &Option<Converted>) -> Option<String> {
    match e {
        Some(Converted::String(s)) => Some(s.clone()),
        Some(other) => Some(format!("{other:?}")),
        None => None,
    }
}

/// `CorsConfiguration.setAllowedMethods`: an empty list allows `GET` and `HEAD`; `*` allows
/// every method; any other name is kept as given (`HttpMethod.valueOf`). A `null` element,
/// which makes HAPI's start fail, is skipped.
fn resolve_methods(methods: &[Option<String>]) -> Methods {
    let names: Vec<&str> = methods.iter().flatten().map(String::as_str).collect();
    if methods.is_empty() {
        return listed(DEFAULT_METHODS.to_vec());
    }
    if names.contains(&ALL) {
        return Methods::Any;
    }
    listed(names)
}

fn listed(names: Vec<&str>) -> Methods {
    let value = header_value(&names.join(","));
    Methods::Listed(names.into_iter().map(str::to_owned).collect(), value)
}

/// `DefaultCorsProcessor.rejectRequest`: `403`, the bytes `Invalid CORS request`, no
/// `Content-Type`; of the CORS headers only the `Vary` lines were written.
fn reject(vary: CorsHeaders) -> Response {
    answer(
        StatusCode::FORBIDDEN,
        vary,
        Bytes::from_static(INVALID_CORS_REQUEST),
    )
}

fn answer(status: StatusCode, headers: CorsHeaders, body: Bytes) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let map = response.headers_mut();
    for (name, value) in headers {
        map.append(name, value);
    }
    response
}

/// `CorsUtils.isCorsRequest` for a request with an `Origin`: whether the origin's scheme,
/// host and port (a missing port being the scheme's default) differ from the request's.
///
/// # Errors
///
/// `UriComponentsBuilder.fromUriString`'s refusal of the origin, or
/// `UriComponents.getPort`'s of its port (read only when scheme and host are the request's).
fn is_cors_request(origin: &str, servlet: &ServletRequest) -> Result<bool, String> {
    let record = if origin.is_empty() {
        // `fromUriString("")`: an empty builder
        uri::UriRecord::default()
    } else {
        uri::parse(origin)?
    };
    let (host, port) = if record.opaque {
        (None, None)
    } else {
        (record.host, record.port)
    };
    if record.scheme.as_deref() != Some(servlet.scheme)
        || host.as_deref() != Some(&servlet.server_name)
    {
        return Ok(true);
    }
    let origin_port = match port {
        None => -1,
        Some(p) if p.contains('{') => {
            return Err(format!(
                "The port contains a URI variable but has not been expanded yet: {p}"
            ));
        }
        Some(p) => p
            .parse::<i32>()
            .map_err(|_| format!("The port must be an integer: {p}"))?,
    };
    Ok(default_port(servlet.scheme, servlet.server_port)
        != default_port(record.scheme.as_deref().unwrap_or(""), origin_port))
}

/// `CorsUtils.getPort`: `-1` is `80` for `http` and `ws`, `443` for `https` and `wss`.
fn default_port(scheme: &str, port: i32) -> i32 {
    match (port, scheme) {
        (-1, "http" | "ws") => 80,
        (-1, "https" | "wss") => 443,
        _ => port,
    }
}

/// `HttpHeaders.getAccessControlRequestHeaders`: every `Access-Control-Request-Headers` line,
/// split at `,`, each piece trimmed, a piece enclosed in double quotes taken without them, empty
/// pieces dropped (record `server.cors.004-d`: `"accept"` is `accept`).
fn request_headers(headers: &HeaderMap) -> Vec<String> {
    let mut out = Vec::new();
    for value in headers.get_all(ACCESS_CONTROL_REQUEST_HEADERS) {
        for piece in latin1(value.as_bytes()).split(',') {
            let mut piece = java_trim(piece);
            if piece.len() >= 2 && piece.starts_with('"') && piece.ends_with('"') {
                piece = &piece[1..piece.len() - 1];
            }
            if !piece.is_empty() {
                out.push(piece.to_owned());
            }
        }
    }
    out
}

impl OriginPattern {
    /// `OriginPattern.initPattern`: an optional port list `:[8080,8081]` or `:[*]` at the end,
    /// the rest quoted with each `*` standing for any characters but a line terminator.
    ///
    /// # Errors
    ///
    /// A pattern holding `\E` ends the quoting early and its remainder is Java regular
    /// expression syntax ([`java_origin_regex`]): the message of the `PatternSyntaxException`
    /// `Pattern.compile` throws for it.
    fn new(declared: &str) -> Result<Self, String> {
        static PORTS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let ports = PORTS.get_or_init(|| {
            Regex::new(&format!(r"^({JAVA_DOT}*):\[(\*|[0-9]+(?:,[0-9]+)*)\]$"))
                .unwrap_or_else(|e| unreachable!("a fixed pattern: {e}"))
        });
        let (body, port_list) = match ports.captures(declared) {
            Some(c) => (
                c.get(1).map_or("", |m| m.as_str()),
                c.get(2).map(|m| m.as_str()),
            ),
            None => (declared, None),
        };
        if body.contains("\\E") {
            let pattern = java_origin_regex(body, port_list)?;
            return Ok(Self {
                declared: declared.to_owned(),
                regex: Regex::new(&pattern).unwrap_or_else(|_| never()),
            });
        }
        let mut pattern = String::from("^(?:");
        let mut first = true;
        for piece in body.split('*') {
            if !first {
                pattern.push_str(JAVA_DOT);
                pattern.push('*');
            }
            first = false;
            pattern.push_str(&regex::escape(piece));
        }
        match port_list {
            Some(ALL) => pattern.push_str("(?::[0-9]+)?"),
            Some(list) => {
                pattern.push_str(":(?:");
                pattern.push_str(&list.replace(',', "|"));
                pattern.push(')');
            }
            None => {}
        }
        pattern.push_str(")$");
        Ok(Self {
            declared: declared.to_owned(),
            // escaped literals and fixed syntax always compile; a pattern too large for the
            // regex engine matches nothing
            regex: Regex::new(&pattern).unwrap_or_else(|_| never()),
        })
    }
}

/// A regular expression that matches nothing.
fn never() -> Regex {
    Regex::new(r"[^\s\S]").unwrap_or_else(|e| unreachable!("{e}"))
}

/// The letters Java's `Pattern` refuses after a `\` (`Illegal/unsupported escape sequence`):
/// those its documentation lists no construct for.
const JAVA_ILLEGAL_ESCAPES: &[char] = &[
    'C', 'E', 'F', 'I', 'J', 'K', 'L', 'M', 'O', 'T', 'U', 'Y', 'g', 'i', 'j', 'l', 'm', 'o', 'q',
    'y',
];

/// `Pattern.compile` of `initPattern`'s expression for a `body` holding `\E`: `\Q<body>\E`
/// with each `*` replaced by `\E.*\Q`, then the port list's group. Java's `Pattern` is not in
/// `reference/`; its behaviour is reconstructed from the record and from compiling such
/// expressions with Java 21: the quoting is rewritten as escapes before the expression is
/// parsed (a quoted ASCII character that is neither a letter nor a digit gains a `\`, a quoted
/// digit right after `\Q` is written `\x3<d>`), and an escape Java refuses fails with its
/// message, the index counted in that rewritten expression, the pattern and a caret line
/// (record `server.cors.008-d`). An
/// expression Java accepts becomes the matching anchored Rust expression; Java syntax beyond
/// escapes, `.` and what both engines read alike (classes, groups, quantifiers) is not
/// modelled, and a Rust expression that does not compile matches nothing.
fn java_origin_regex(body: &str, port_list: Option<&str>) -> Result<String, String> {
    let mut java = format!("\\Q{body}\\E").replace('*', "\\E.*\\Q");
    match port_list {
        Some(ALL) => java.push_str("(:\\d+)?"),
        Some(list) => {
            java.push_str(":(");
            java.push_str(&list.replace(',', "|"));
            java.push(')');
        }
        None => {}
    }
    let unquoted = remove_qe_quoting(&java.chars().collect::<Vec<_>>());
    let mut out = String::from("^(?:");
    let mut i = 0;
    while i < unquoted.len() {
        let c = unquoted[i];
        if c != '\\' {
            if c == '.' {
                out.push_str(JAVA_DOT);
            } else {
                out.push(c);
            }
            i += 1;
            continue;
        }
        let Some(&e) = unquoted.get(i + 1) else {
            return Err(pattern_syntax(
                "Unexpected internal error",
                &java,
                unquoted.len(),
            ));
        };
        if JAVA_ILLEGAL_ESCAPES.contains(&e) {
            return Err(pattern_syntax(
                "Illegal/unsupported escape sequence",
                &java,
                i + 1,
            ));
        }
        match e {
            _ if !e.is_ascii_alphanumeric() => out.push_str(&regex::escape(&e.to_string())),
            // `Pattern`'s predefined classes without `UNICODE_CHARACTER_CLASS`: ASCII
            'd' => out.push_str("[0-9]"),
            'D' => out.push_str("[^0-9]"),
            's' => out.push_str("[\\t\\n\\x0B\\x0C\\r ]"),
            'S' => out.push_str("[^\\t\\n\\x0B\\x0C\\r ]"),
            'w' => out.push_str("[a-zA-Z_0-9]"),
            'W' => out.push_str("[^a-zA-Z_0-9]"),
            'a' => out.push_str("\\x07"),
            'e' => out.push_str("\\x1B"),
            _ => {
                out.push('\\');
                out.push(e);
            }
        }
        i += 2;
    }
    out.push_str(")$");
    Ok(out)
}

/// The expression with its `\Q…\E` quoting replaced by escapes, as Java's `Pattern` rewrites
/// it before parsing (see [`java_origin_regex`]).
fn remove_qe_quoting(temp: &[char]) -> Vec<char> {
    let len = temp.len();
    let mut i = 0;
    while i + 1 < len {
        if temp[i] != '\\' {
            i += 1;
        } else if temp[i + 1] != 'Q' {
            i += 2;
        } else {
            break;
        }
    }
    if i + 1 >= len {
        return temp.to_vec();
    }
    let mut out: Vec<char> = temp[..i].to_vec();
    i += 2;
    let mut in_quote = true;
    let mut begin_quote = true;
    while i < len {
        let c = temp[i];
        i += 1;
        if !c.is_ascii() || c.is_ascii_alphabetic() {
            out.push(c);
        } else if c.is_ascii_digit() {
            if begin_quote {
                out.extend(['\\', 'x', '3']);
            }
            out.push(c);
        } else if c != '\\' {
            if in_quote {
                out.push('\\');
            }
            out.push(c);
        } else if in_quote {
            // `\E` ends the quoting; any other quoted `\` is a literal backslash
            if temp.get(i) == Some(&'E') {
                i += 1;
                in_quote = false;
            } else {
                out.extend(['\\', '\\']);
            }
        } else if temp.get(i) == Some(&'Q') {
            i += 1;
            in_quote = true;
            begin_quote = true;
            continue;
        } else {
            out.push(c);
            if i != len {
                out.push(temp[i]);
                i += 1;
            }
        }
        begin_quote = false;
    }
    out
}

/// `PatternSyntaxException.getMessage`: the description, ` near index <i>`, the pattern, and a
/// caret under the index when it falls within the pattern.
fn pattern_syntax(description: &str, pattern: &str, index: usize) -> String {
    let mut message = format!("{description} near index {index}\n{pattern}");
    if index < pattern.chars().count() {
        message.push('\n');
        message.push_str(&" ".repeat(index));
        message.push('^');
    }
    message
}

/// Java's `.` without `DOTALL`: any character but a line terminator.
const JAVA_DOT: &str = r"[^\n\r\u{85}\u{2028}\u{2029}]";

/// `CorsConfiguration.parseCommaDelimitedOrigin`: a value with no `,` as it is; otherwise the
/// pieces between commas outside a `[...]` port list, each trimmed (a last empty piece
/// dropped).
fn parse_comma_delimited_origin(raw: &str, mut accept: impl FnMut(&str)) {
    if !raw.contains(',') {
        accept(raw);
        return;
    }
    let chars: Vec<(usize, char)> = raw.char_indices().collect();
    let mut start = 0;
    let mut within_port_range = false;
    for &(at, c) in &chars {
        match c {
            '[' => within_port_range = true,
            ']' => within_port_range = false,
            ',' if !within_port_range => {
                accept(java_trim(&raw[start..at]));
                start = at + 1;
            }
            _ => {}
        }
    }
    if start < raw.len() {
        accept(java_trim(&raw[start..]));
    }
}

/// `CorsConfiguration.trimTrailingSlash`: one trailing `/` removed.
fn trim_trailing_slash(origin: &str) -> &str {
    origin.strip_suffix('/').unwrap_or(origin)
}

/// `String.trim`: leading and trailing characters up to U+0020 removed.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `StringUtils.hasText`: a character that is not `Character.isWhitespace`.
fn has_text(s: &str) -> bool {
    s.chars().any(|c| !is_java_whitespace(c))
}

/// `Character.isWhitespace`: `\t`, `\n`, `\u{b}`, `\f`, `\r`, `\u{1c}`-`\u{1f}` and the
/// Unicode space, line and paragraph separators but the no-break ones (U+0085 is not one).
fn is_java_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}'
    ) || (c.is_whitespace() && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}'))
}

/// `String.equalsIgnoreCase`: equal lengths and, character by character, equal, or equal
/// upper-cased, or equal lower-cased after upper-casing (single-character mappings only, as
/// `Character.toUpperCase` maps).
fn java_equals_ignore_case(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    a.len() == b.len()
        && a.iter().zip(&b).all(|(&x, &y)| {
            if x == y {
                return true;
            }
            let (ux, uy) = (to_upper(x), to_upper(y));
            ux == uy || to_lower(ux) == to_lower(uy)
        })
}

fn to_upper(c: char) -> char {
    let mut u = c.to_uppercase();
    match (u.next(), u.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

fn to_lower(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// A header's bytes read as ISO-8859-1, as Tomcat reads them.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// A header value written as Tomcat writes one: each character as its ISO-8859-1 byte (a
/// character beyond U+00FF as `?`); a value with a control character is left empty.
fn header_value(s: &str) -> HeaderValue {
    HeaderValue::from_bytes(&crate::pipeline::latin1(s))
        .unwrap_or_else(|_| HeaderValue::from_static(""))
}

#[cfg(test)]
mod tests;
