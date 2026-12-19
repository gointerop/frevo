// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/web/embedded/tomcat/TomcatServletWebServerFactory.java
// (`customizeConnector`: the `server` property), spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/embedded/TomcatWebServerFactoryCustomizer.java
// (relaxed characters, `redirect-context-root`, `use-relative-redirects`),
// .../autoconfigure/web/servlet/error/{BasicErrorController,ErrorMvcAutoConfiguration}.java
// (the JSON error document and the Whitelabel page) and
// spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/web/servlet/error/DefaultErrorAttributes.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4, and
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServer.java
// (`service`, `getRequestPath`) and
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/api/RequestTypeEnum.java (the method
// names) at 7ab4c7c7c49281496faa1b3c2498a652457669ae; Tomcat 10.1's request-line checks, URI
// decoding and normalisation, context mapping and error pages are reproduced from the
// differential record (cases `server.listen.*`, `server.start.005-d`).
// Original work Copyright 2012-present the original author or authors and Copyright (C) 2014 -
// 2026 Smile CDR, Inc., licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: what the servlet container and Spring Boot's error handling
// answer before a request reaches the FHIR servlet is restated as one function of the raw
// request target and the bound `server.*` values; no Java code is translated.

//! The listener: what HAPI's embedded Tomcat and Spring Boot answer before (or instead of)
//! the FHIR servlet (design.md section 3; server.listen.*).
//!
//! Every request passes [`gate`] first. It applies, in Tomcat's order:
//!
//! 1. the request-target characters (server.listen.006, .007): a path byte must be a `pchar`
//!    or `/`, a query byte a `pchar`, `/` or `?`, unless `server.tomcat.relaxed-path-chars` or
//!    `relaxed-query-chars` lists it; otherwise Tomcat's `400` page;
//! 2. path parameters (`;…`) removed, `%`-decoding (an encoded `/` or `\`, `%00` or a
//!    malformed escape is a `400`), and normalisation (`//`, `.` and `..`; above the root is a
//!    `400`) (server.listen.008);
//! 3. the context path (server.start.005): outside it, Tomcat's `404` page; exactly the
//!    context path, the context-root redirect (server.listen.014);
//! 4. the servlet mapping `/fhir/*` (server.listen.001, .002): beneath it the FHIR server
//!    answers; elsewhere Spring Boot's error document (server.listen.003).
//!
//! Then the methods (server.route.013): `CONNECT` is refused by Tomcat's HTTP processor
//! (`501` page) once the request line has passed step 1; `TRACE` (upper case: method names
//! are case-sensitive) is refused by Tomcat (`405` with the servlet's `Allow`) on the FHIR
//! servlet and on Spring's dispatcher; on the FHIR servlet a method that is not a
//! `RequestTypeEnum` name goes to `HttpServlet.service`, whose `501` Spring Boot's error
//! handling answers. Neither reaches the FHIR server, so neither has its headers or an access
//! line.
//!
//! `server.server-header` adds `Server` to every answer (server.listen.013).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{
    ALLOW, CONNECTION, CONTENT_LANGUAGE, CONTENT_TYPE, HOST, LOCATION, SERVER, VARY,
};
use axum::http::{HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};

use crate::address::{Connection, RemoteIpValve, ServletRequest};
use crate::start::ServerSettings;

/// Tomcat's error page for a rejected request (`ErrorReportValve`, status `400`), as recorded.
const TOMCAT_400: &str = "<!doctype html><html lang=\"en\"><head><title>HTTP Status 400 \u{2013} Bad Request</title><style type=\"text/css\">body {font-family:Tahoma,Arial,sans-serif;} h1, h2, h3, b {color:white;background-color:#525D76;} h1 {font-size:22px;} h2 {font-size:16px;} h3 {font-size:14px;} p {font-size:12px;} a {color:black;} .line {height:1px;background-color:#525D76;border:none;}</style></head><body><h1>HTTP Status 400 \u{2013} Bad Request</h1></body></html>";

/// Tomcat's error page for a path outside the context (status `404`), as recorded.
const TOMCAT_404: &str = "<!doctype html><html lang=\"en\"><head><title>HTTP Status 404 \u{2013} Not Found</title><style type=\"text/css\">body {font-family:Tahoma,Arial,sans-serif;} h1, h2, h3, b {color:white;background-color:#525D76;} h1 {font-size:22px;} h2 {font-size:16px;} h3 {font-size:14px;} p {font-size:12px;} a {color:black;} .line {height:1px;background-color:#525D76;border:none;}</style></head><body><h1>HTTP Status 404 \u{2013} Not Found</h1></body></html>";

/// Tomcat's error page for a `CONNECT` request (status `501`), as recorded
/// (server.route.013, case `server.route.013-c`).
const TOMCAT_501: &str = "<!doctype html><html lang=\"en\"><head><title>HTTP Status 501 \u{2013} Not Implemented</title><style type=\"text/css\">body {font-family:Tahoma,Arial,sans-serif;} h1, h2, h3, b {color:white;background-color:#525D76;} h1 {font-size:22px;} h2 {font-size:16px;} h3 {font-size:14px;} p {font-size:12px;} a {color:black;} .line {height:1px;background-color:#525D76;border:none;}</style></head><body><h1>HTTP Status 501 \u{2013} Not Implemented</h1></body></html>";

/// The `Allow` header of Tomcat's refusal of `TRACE`: the methods the mapped servlet class
/// overrides, in the order `StandardWrapper.getServletMethods` gives them, the same for the
/// FHIR servlet and Spring's dispatcher, as recorded (server.route.013, cases
/// `server.route.013-d`, `-h`).
const SERVLET_ALLOW: &str = "HEAD, DELETE, POST, GET, OPTIONS, PUT";

/// The `Allow` header of the connector's answer to `OPTIONS *`, as recorded
/// (server.listen.011, case `server.listen.011-c`).
const SERVER_ALLOW: &str = "GET, HEAD, POST, PUT, DELETE, OPTIONS";

/// The names of HAPI's `RequestTypeEnum`, which `RestfulServer.service` sends to the FHIR
/// server (server.route.013); `valueOf` is case-sensitive.
const REQUEST_TYPES: [&str; 10] = [
    "CONNECT", "DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT", "TRACE", "TRACK",
];

/// The FHIR servlet's mapping (`/fhir/*`) beneath the context path.
const FHIR_SERVLET: &str = "/fhir";

/// The characters Tomcat lets a relaxed-characters property exempt (`HttpParser`).
const RELAXABLE: &[u8] = b"\"<>[\\]^`{|}";

/// The listener's settings, from the bound `server.*`.
#[derive(Clone, Debug)]
pub struct Listener {
    context_path: String,
    server_header: Option<HeaderValue>,
    relaxed_path: Vec<u8>,
    relaxed_query: Vec<u8>,
    redirect_context_root: bool,
    use_relative_redirects: bool,
}

/// The mark the gate leaves on a request when the application has Spring Boot's web MVC
/// auto-configuration ([`mount_application`]): Spring Boot's error document then
/// writes its `timestamp` in ISO-8601 (server.params.005).
#[derive(Debug, Clone, Copy)]
pub struct WebMvcAuto;

impl Listener {
    /// The listener `server.*` configures.
    #[must_use]
    pub fn new(server: &ServerSettings) -> Self {
        let relaxable = |chars: Vec<char>| -> Vec<u8> {
            chars
                .into_iter()
                .filter_map(|c| u8::try_from(c).ok())
                .filter(|b| RELAXABLE.contains(b))
                .collect()
        };
        Self {
            context_path: server.context_path().unwrap_or_default(),
            server_header: server
                .server_header()
                .and_then(|v| HeaderValue::from_str(v).ok()),
            relaxed_path: relaxable(server.relaxed_path_chars()),
            relaxed_query: relaxable(server.relaxed_query_chars()),
            redirect_context_root: server.redirect_context_root(),
            use_relative_redirects: server.use_relative_redirects(),
        }
    }

    /// The context path as Tomcat's context has it: empty, or `/x` with no trailing `/`.
    #[must_use]
    pub fn context_path(&self) -> &str {
        &self.context_path
    }
}

/// `fhir` (the FHIR servlet beneath `/fhir`, which answers every path the gate passes it:
/// [`crate::pipeline::Pipeline::router`]) behind [`gate`], with no forwarded-header valve.
/// The gate passes the FHIR servlet only the requests beneath the context path; the servlet
/// cuts the context path from the raw path by its length, as `RestfulServer.getRequestPath`
/// does ([`ServletRequest::path_within_context`]), so a path parameter on the context path's
/// segment (`/ctx;x=1/fhir/metadata`) reaches it (server.address.001).
pub fn mount(fhir: Router, listener: Listener) -> Router {
    mount_with_valve(fhir, listener, None)
}

/// [`mount`] with the forwarded-header valve `server.*` installs, if any
/// ([`RemoteIpValve::configured`], server.address.007): the gate applies it to every request
/// it passes to the FHIR servlet, before the servlet sees it (server.address.008, .009).
pub fn mount_with_valve(fhir: Router, listener: Listener, valve: Option<RemoteIpValve>) -> Router {
    mount_application(fhir, listener, valve, false)
}

/// [`mount_with_valve`] for an application that has Spring Boot's web MVC
/// auto-configuration when `web_mvc_auto` is set, which gate `tester` off leaves in place
/// (config.gate.016; records `server.params.005-l` to `-p`): Spring's form filter parses the
/// form body of a `PUT`, `PATCH` or `DELETE` before the FHIR servlet
/// ([`crate::params::form`]), Spring Boot's error document writes an ISO-8601 `timestamp`,
/// and the dispatcher's `404` carries the three CORS `Vary` headers. With gate `tester` on
/// (the packaged file) none of this applies.
pub fn mount_application(
    fhir: Router,
    listener: Listener,
    valve: Option<RemoteIpValve>,
    web_mvc_auto: bool,
) -> Router {
    let gate_state = Arc::new(Gate {
        listener,
        valve,
        web_mvc_auto,
    });
    fhir.layer(middleware::from_fn_with_state(gate_state, gate))
}

/// What the gate holds: the listener's settings, the valve and whether the application has
/// Spring Boot's web MVC auto-configuration.
#[derive(Debug)]
pub struct Gate {
    listener: Listener,
    valve: Option<RemoteIpValve>,
    web_mvc_auto: bool,
}

/// The listener's decision for a request target.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// Tomcat rejects the request (`400`, connection closed).
    Reject,
    /// No context serves the path: Tomcat's `404`.
    OutsideContext,
    /// The context root without its slash: the redirect to this location path (decoded,
    /// with the slash).
    RedirectContextRoot(String),
    /// The FHIR servlet serves it.
    Fhir,
    /// Spring Boot's dispatcher serves it: its error document.
    Spring,
    /// The connector answers it itself (`OPTIONS *`).
    Server,
}

/// What the listener does with a raw request path and query (server.listen.003, .006-.008,
/// .014).
#[must_use]
pub fn decide(listener: &Listener, path: &str, query: Option<&str>) -> Decision {
    if !path
        .bytes()
        .all(|b| is_path_byte(b, &listener.relaxed_path))
    {
        return Decision::Reject;
    }
    if let Some(q) = query {
        if !q.bytes().all(|b| is_query_byte(b, &listener.relaxed_query)) {
            return Decision::Reject;
        }
    }
    let Some(decoded) = decode(&strip_path_parameters(path)) else {
        return Decision::Reject;
    };
    let Some(normalized) = normalize(&decoded) else {
        return Decision::Reject;
    };
    let ctx = listener.context_path.as_str();
    let within = if ctx.is_empty() {
        normalized.as_str()
    } else if normalized == ctx {
        if listener.redirect_context_root {
            return Decision::RedirectContextRoot(format!("{normalized}/"));
        }
        ""
    } else if let Some(rest) = normalized
        .strip_prefix(ctx)
        .filter(|rest| rest.starts_with('/'))
    {
        rest
    } else {
        return Decision::OutsideContext;
    };
    if within == FHIR_SERVLET
        || within
            .strip_prefix(FHIR_SERVLET)
            .is_some_and(|rest| rest.starts_with('/'))
    {
        Decision::Fhir
    } else {
        Decision::Spring
    }
}

/// RFC 3986 `pchar` without `pct-encoded`'s digits (Tomcat checks escapes when it decodes).
fn is_pchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-._~%!$&'()*+,;=:@".contains(&b)
}

/// `HttpParser.isAbsolutePathRelaxed`.
fn is_path_byte(b: u8, relaxed: &[u8]) -> bool {
    is_pchar(b) || b == b'/' || relaxed.contains(&b)
}

/// `HttpParser.isQueryRelaxed`.
fn is_query_byte(b: u8, relaxed: &[u8]) -> bool {
    is_pchar(b) || b == b'/' || b == b'?' || relaxed.contains(&b)
}

/// `CoyoteAdapter.parsePathParameters`: each `;…` up to the next `/` removed.
fn strip_path_parameters(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut skipping = false;
    for c in path.chars() {
        match c {
            ';' => skipping = true,
            '/' => {
                skipping = false;
                out.push(c);
            }
            _ if !skipping => out.push(c),
            _ => {}
        }
    }
    out
}

/// `UDecoder.convert(…, query = false, encodedSolidusHandling = REJECT)` with the URI
/// charset UTF-8: `None` for a malformed escape, bytes that are not UTF-8 (case
/// `server.start.023-c-live`: `/fhir/F%E9o/...` is Tomcat's `400`), an encoded
/// `/`, an encoded `\` or a `NUL`.
fn decode(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            let hex = |x: u8| (x as char).to_digit(16);
            let hi = bytes.get(i + 1).copied().and_then(hex)?;
            let lo = bytes.get(i + 2).copied().and_then(hex)?;
            let d = u8::try_from(hi * 16 + lo).ok()?;
            if d == b'/' || d == b'\\' {
                return None;
            }
            out.push(d);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    if out.contains(&0) {
        return None;
    }
    String::from_utf8(out).ok()
}

/// `CoyoteAdapter.normalize`: `None` for a path that does not start with `/`, holds a `\`, or
/// climbs above the root.
fn normalize(path: &str) -> Option<String> {
    if !path.starts_with('/') || path.contains('\\') {
        return None;
    }
    let mut segments: Vec<&str> = Vec::new();
    let parts: Vec<&str> = path[1..].split('/').collect();
    let last = parts.len() - 1;
    let mut trailing_slash = false;
    for (i, part) in parts.iter().enumerate() {
        match *part {
            "" => {
                // `//` collapses; a final empty segment is a trailing slash
                if i == last {
                    trailing_slash = true;
                }
            }
            "." => {
                if i == last {
                    trailing_slash = true;
                }
            }
            ".." => {
                segments.pop()?;
                if i == last {
                    trailing_slash = true;
                }
            }
            other => segments.push(other),
        }
    }
    let mut out = String::with_capacity(path.len());
    for s in &segments {
        out.push('/');
        out.push_str(s);
    }
    if trailing_slash || out.is_empty() {
        out.push('/');
    }
    Some(out)
}

/// `Http11Processor.prepareRequest` with `allowHostHeaderMismatch` off (Tomcat 10.1's
/// default): an absolute-form request target whose authority is not the `Host` header's value,
/// byte for byte, is rejected (server.listen.011, record `server.listen.011-b`).
fn host_mismatch(request: &Request) -> bool {
    if request.method() == Method::CONNECT {
        return false;
    }
    let Some(authority) = request.uri().authority() else {
        return false;
    };
    // the user information is not part of the compared host
    let host = authority
        .as_str()
        .rsplit_once('@')
        .map_or(authority.as_str(), |(_, h)| h);
    request
        .headers()
        .get(HOST)
        .is_some_and(|h| h.as_bytes() != host.as_bytes())
}

/// `Http11Processor.parseHost`: a `Host` header whose host holds a character that is never
/// valid in a domain name (`HttpParser.readHostDomainName`: letters, digits, `-` and `.`; a
/// bracketed IPv6 literal is not checked here) is rejected before the request reaches a
/// servlet (server.address.003, record `server.address.003-h`, `Host: a_b`). Tomcat's other
/// refusals of a `Host` value are not modelled.
fn invalid_host(request: &Request) -> bool {
    let Some(host) = request.headers().get(HOST) else {
        return false;
    };
    let host = host.as_bytes();
    if host.first() == Some(&b'[') {
        return false;
    }
    let name = match host.iter().rposition(|&b| b == b':') {
        Some(i) => &host[..i],
        None => host,
    };
    name.iter()
        .any(|&b| !(b.is_ascii_alphanumeric() || b == b'-' || b == b'.'))
}

/// The listener's gate (see the module documentation), then the `Server` header.
pub async fn gate(State(gate): State<Arc<Gate>>, mut request: Request, next: Next) -> Response {
    let listener = &gate.listener;
    if gate.web_mvc_auto {
        request.extensions_mut().insert(WebMvcAuto);
    }
    let uri = request.uri().clone();
    let path = uri.path();
    let query = uri.query();
    let decision = if request.method() == Method::OPTIONS && path == "*" && query.is_none() {
        Decision::Server
    } else if host_mismatch(&request) || invalid_host(&request) {
        Decision::Reject
    } else {
        decide(listener, path, query)
    };
    let mut response = match decision {
        Decision::Reject => tomcat_page(StatusCode::BAD_REQUEST, TOMCAT_400, true),
        Decision::Server => {
            // `CoyoteAdapter.postParseRequest`: `OPTIONS *` is answered by the connector
            // (record `server.listen.011-c`)
            let mut response = StatusCode::OK.into_response();
            response
                .headers_mut()
                .insert(ALLOW, HeaderValue::from_static(SERVER_ALLOW));
            response
        }
        _ if request.method() == Method::CONNECT => {
            tomcat_page(StatusCode::NOT_IMPLEMENTED, TOMCAT_501, true)
        }
        Decision::OutsideContext => tomcat_page(StatusCode::NOT_FOUND, TOMCAT_404, false),
        Decision::RedirectContextRoot(location) => redirect(listener, &request, &location, query),
        // `CoyoteAdapter.postParseRequest` with `allowTrace` off: `TRACE` (the method name is
        // case-sensitive) is `405` with the mapped servlet's `Allow`, which the FHIR servlet
        // and Spring's dispatcher share (records `server.route.013-d`, `-h`)
        Decision::Fhir | Decision::Spring if request.method().as_str() == "TRACE" => {
            let mut response = StatusCode::METHOD_NOT_ALLOWED.into_response();
            response
                .headers_mut()
                .insert(ALLOW, HeaderValue::from_static(SERVLET_ALLOW));
            response
        }
        Decision::Spring => {
            let mut response = spring_error(&request, path, StatusCode::NOT_FOUND);
            if gate.web_mvc_auto {
                // the dispatcher's CORS processing (record `server.params.005-l`, `GET /nope`)
                let headers = response.headers_mut();
                for vary in [
                    "Origin",
                    "Access-Control-Request-Method",
                    "Access-Control-Request-Headers",
                ] {
                    headers.append(VARY, HeaderValue::from_static(vary));
                }
            }
            response
        }
        Decision::Fhir if !REQUEST_TYPES.contains(&request.method().as_str()) => {
            spring_error(&request, path, StatusCode::NOT_IMPLEMENTED)
        }
        Decision::Fhir
            if gate.web_mvc_auto
                && crate::params::form::applies(request.method(), request.headers()) =>
        {
            // Spring's form filter reads the body before the FHIR servlet; a malformed escape
            // escapes it (record `server.params.005-m`)
            let (parts, body) = request.into_parts();
            let bytes = axum::body::to_bytes(body, usize::MAX)
                .await
                .unwrap_or_default();
            let request = Request::from_parts(parts, Body::empty());
            match crate::params::form::parse(&bytes) {
                Ok(added) => {
                    let mut request = servlet_request(listener, gate.valve.as_ref(), request);
                    request.extensions_mut().insert(added);
                    next.run(request).await
                }
                Err(_) => container_error(&request, path, StatusCode::INTERNAL_SERVER_ERROR),
            }
        }
        Decision::Fhir => {
            next.run(servlet_request(listener, gate.valve.as_ref(), request))
                .await
        }
    };
    if let Some(server) = &listener.server_header {
        response.headers_mut().insert(SERVER, server.clone());
    }
    response
}

/// The request as the FHIR servlet receives it: what the container reports about it
/// ([`ServletRequest`], an extension of the request), after the forwarded-header valve when one
/// is installed, which may also rewrite the remote-IP and `X-Forwarded-By` headers
/// (server.address.008). Tomcat's context-root redirect is decided before the valve runs, so
/// it is not rewritten.
fn servlet_request(
    listener: &Listener,
    valve: Option<&RemoteIpValve>,
    mut request: Request,
) -> Request {
    let connection = request
        .extensions()
        .get::<ConnectInfo<Connection>>()
        .map(|c| c.0);
    let mut servlet = ServletRequest::new(request.headers(), request.uri(), connection.as_ref());
    listener.context_path.clone_into(&mut servlet.context_path);
    if let Some(valve) = valve {
        valve.apply(&mut servlet, request.headers_mut());
    }
    request.extensions_mut().insert(servlet);
    request
}

fn tomcat_page(status: StatusCode, page: &'static str, close: bool) -> Response {
    let mut response = (status, page).into_response();
    let headers = response.headers_mut();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html;charset=utf-8"),
    );
    headers.insert(CONTENT_LANGUAGE, HeaderValue::from_static("en"));
    if close {
        headers.insert(CONNECTION, HeaderValue::from_static("close"));
    }
    response
}

/// The characters `URLEncoder.DEFAULT` leaves as they are.
fn is_url_safe(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/".contains(&b)
}

/// Tomcat's context-root redirect: `302` to the context path with its slash, re-encoded, the
/// query string appended; absolute unless `use-relative-redirects` (server.listen.014).
fn redirect(
    listener: &Listener,
    request: &Request,
    location: &str,
    query: Option<&str>,
) -> Response {
    let mut target = String::with_capacity(location.len() + 16);
    for b in location.bytes() {
        if is_url_safe(b) {
            target.push(b as char);
        } else {
            target.push_str(&format!("%{b:02X}"));
        }
    }
    if let Some(q) = query {
        target.push('?');
        target.push_str(q);
    }
    let location = if listener.use_relative_redirects {
        target
    } else {
        let scheme = request.uri().scheme_str().unwrap_or("http");
        let authority = request
            .headers()
            .get(HOST)
            .and_then(|h| h.to_str().ok())
            .map(str::to_owned)
            .or_else(|| request.uri().authority().map(|a| a.as_str().to_owned()))
            .unwrap_or_else(|| {
                // no `Host`: the connector's local name and port (record
                // `server.listen.014-g`: `http://localhost:8080/ctx/`)
                match request.extensions().get::<ConnectInfo<Connection>>() {
                    Some(c) => format!("localhost:{}", c.0.local.port()),
                    None => "localhost".to_owned(),
                }
            });
        format!(
            "{scheme}://{}{target}",
            without_default_port(&authority, scheme)
        )
    };
    let mut response = StatusCode::FOUND.into_response();
    if let Ok(v) = HeaderValue::from_str(&location) {
        response.headers_mut().insert(LOCATION, v);
    }
    response
}

/// `host[:port]` with the port dropped when it is the scheme's default (`Response.toAbsolute`).
fn without_default_port(authority: &str, scheme: &str) -> String {
    let default = if scheme.eq_ignore_ascii_case("https") {
        "443"
    } else {
        "80"
    };
    // an IPv6 literal keeps its brackets; the port follows the closing one
    let split = match authority.rfind(':') {
        Some(i) if !authority[i..].contains(']') => Some(i),
        _ => None,
    };
    match split {
        Some(i) if &authority[i + 1..] == default => authority[..i].to_owned(),
        _ => authority.to_owned(),
    }
}

/// [`spring_error`] for an exception that escaped the FHIR servlet (server.log.004): the
/// container closes the connection after it.
pub(crate) fn container_error(request: &Request, path: &str, status: StatusCode) -> Response {
    let mut response = spring_error(request, path, status);
    response
        .headers_mut()
        .insert(CONNECTION, HeaderValue::from_static("close"));
    response
}

/// Spring Boot's answer to an error status of the servlet (server.listen.003: a path no
/// component serves, `404`; server.route.013: a method `HttpServlet` does not implement,
/// `501`): `BasicErrorController` with `DefaultErrorAttributes`, as JSON, or the Whitelabel
/// page when the client prefers `text/html`.
fn spring_error(request: &Request, path: &str, status: StatusCode) -> Response {
    let reason = status.canonical_reason().unwrap_or("");
    let code = status.as_u16();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let html = request
        .headers()
        .get_all(axum::http::header::ACCEPT)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    if prefers_html(&html) {
        let page = format!(
            "<html><body><h1>Whitelabel Error Page</h1><p>This application has no explicit mapping for /error, so you are seeing this as a fallback.</p><div id='created'>{}</div><div>There was an unexpected error (type={reason}, status={code}).</div></body></html>",
            java_date(now.as_secs())
        );
        let mut response = (status, page).into_response();
        let headers = response.headers_mut();
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/html;charset=UTF-8"),
        );
        headers.insert(CONTENT_LANGUAGE, HeaderValue::from_static("en"));
        return response;
    }
    crate::respond::work::encoded();
    let timestamp = if request.extensions().get::<WebMvcAuto>().is_some() {
        // Spring Boot's `ObjectMapper`: `yyyy-MM-dd'T'HH:mm:ss.SSSXXX` in UTC, quoted
        let millis = i64::try_from(now.as_millis()).unwrap_or(i64::MAX);
        format!(
            "\"{}\"",
            crate::accesslog::iso_timestamp(millis).replace('Z', "+00:00")
        )
    } else {
        now.as_millis().to_string()
    };
    let body = format!(
        "{{\"timestamp\":{timestamp},\"status\":{code},\"error\":\"{reason}\",\"path\":{}}}",
        serde_json::to_string(path).unwrap_or_else(|_| "\"\"".to_owned())
    );
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

/// Whether Spring MVC selects `BasicErrorController.errorHtml` (`produces = text/html`) over
/// `error` (no `produces`): the accepted media types, sorted by quality then specificity,
/// decide at the first that names `text/html` or `text/*` (HTML) or `*/*` (JSON); no
/// `Accept` is `*/*`.
#[must_use]
pub fn prefers_html(accept: &str) -> bool {
    let mut types: Vec<(f32, u8, String)> = Vec::new();
    for range in accept.split(',') {
        let mut parts = range.split(';');
        let media = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        if media.is_empty() {
            continue;
        }
        let mut q = 1.0_f32;
        for p in parts {
            if let Some((k, v)) = p.split_once('=') {
                if k.trim().eq_ignore_ascii_case("q") {
                    q = v.trim().parse().unwrap_or(1.0);
                }
            }
        }
        if q <= 0.0 {
            continue;
        }
        let specificity = match media.as_str() {
            "*/*" => 0,
            m if m.ends_with("/*") => 1,
            _ => 2,
        };
        types.push((q, specificity, media));
    }
    types.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.cmp(&a.1))
    });
    for (_, _, media) in &types {
        match media.as_str() {
            "text/html" | "text/*" => return true,
            "*/*" => return false,
            _ => {}
        }
    }
    false
}

/// `java.util.Date.toString()` in GMT, the image's time zone: `EEE MMM dd HH:mm:ss zzz yyyy`.
fn java_date(epoch_seconds: u64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = epoch_seconds / 86_400;
    let rem = epoch_seconds % 86_400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil from days (Howard Hinnant)
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let weekday = DAYS[usize::try_from(days % 7).unwrap_or(0)];
    let month_name = MONTHS[usize::try_from(month - 1).unwrap_or(0)];
    format!("{weekday} {month_name} {d:02} {h:02}:{m:02}:{s:02} GMT {year}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener(ctx: &str) -> Listener {
        Listener {
            context_path: ctx.to_owned(),
            server_header: None,
            relaxed_path: Vec::new(),
            relaxed_query: b"|".to_vec(),
            redirect_context_root: true,
            use_relative_redirects: false,
        }
    }

    // covers: server.listen.006, server.listen.007
    #[test]
    fn request_target_characters_follow_tomcat() {
        let l = listener("");
        assert_eq!(decide(&l, "/fhir/metadata", Some("x=a|b")), Decision::Fhir);
        assert_eq!(
            decide(&l, "/fhir/metadata", Some("x=a{b")),
            Decision::Reject
        );
        assert_eq!(
            decide(&l, "/fhir/metadata", Some("x=a^b")),
            Decision::Reject
        );
        assert_eq!(decide(&l, "/fhir/Fo{o", None), Decision::Reject);
        let mut relaxed = listener("");
        relaxed.relaxed_path = b"{".to_vec();
        assert_eq!(decide(&relaxed, "/fhir/Fo{o", None), Decision::Fhir);
        assert_eq!(decide(&relaxed, "/fhir/F^o", None), Decision::Reject);
    }

    // covers: server.listen.008
    #[test]
    fn encoded_and_malformed_paths_follow_tomcat() {
        let l = listener("");
        for p in [
            "/fhir/Foo%2Fbar",
            "/fhir/Foo%5Cbar",
            "/fhir/Foo%00bar",
            "/fhir/Foo%zz",
            "/..",
        ] {
            assert_eq!(decide(&l, p, None), Decision::Reject, "{p}");
        }
        assert_eq!(decide(&l, "/fhir/a/../metadata", None), Decision::Fhir);
        assert_eq!(decide(&l, "/fhir/Foo;x=1", None), Decision::Fhir);
        assert_eq!(decide(&l, "/fhir/../nope", None), Decision::Spring);
    }

    // covers: server.listen.001, server.listen.003, server.listen.014
    #[test]
    fn the_context_path_and_the_servlet_mapping() {
        let l = listener("");
        assert_eq!(decide(&l, "/fhir", None), Decision::Fhir);
        assert_eq!(decide(&l, "/fhir/", None), Decision::Fhir);
        assert_eq!(decide(&l, "/fhirx/metadata", None), Decision::Spring);
        assert_eq!(decide(&l, "/healthz", None), Decision::Spring);
        let x = listener("/x");
        assert_eq!(decide(&x, "/x/fhir/metadata", None), Decision::Fhir);
        assert_eq!(decide(&x, "/fhir/metadata", None), Decision::OutsideContext);
        assert_eq!(decide(&x, "/xy/fhir", None), Decision::OutsideContext);
        assert_eq!(
            decide(&x, "/x", Some("a=1")),
            Decision::RedirectContextRoot("/x/".to_owned())
        );
        assert_eq!(decide(&x, "/x/", None), Decision::Spring);
        let mut no_redirect = listener("/x");
        no_redirect.redirect_context_root = false;
        assert_eq!(decide(&no_redirect, "/x", None), Decision::Spring);
    }

    // covers: server.listen.014
    #[test]
    fn the_default_port_is_dropped_from_the_redirect() {
        assert_eq!(
            without_default_port("example.org:80", "http"),
            "example.org"
        );
        assert_eq!(
            without_default_port("example.org:8443", "http"),
            "example.org:8443"
        );
        assert_eq!(without_default_port("[::1]:80", "http"), "[::1]");
        assert_eq!(without_default_port("[::1]", "http"), "[::1]");
    }

    // covers: server.listen.003
    #[test]
    fn spring_chooses_the_whitelabel_page_for_html() {
        assert!(prefers_html("text/html"));
        assert!(prefers_html("application/json, text/html"));
        assert!(!prefers_html(""));
        assert!(!prefers_html("*/*"));
        assert!(!prefers_html("application/fhir+json"));
        assert!(!prefers_html("*/*, text/html;q=0.5"));
        assert_eq!(java_date(1_797_635_327), "Fri Dec 18 23:08:47 GMT 2026");
    }
}
