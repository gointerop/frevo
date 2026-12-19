// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{IncomingRequestAddressStrategy,ApacheProxyAddressStrategy,HardcodedServerAddressStrategy}.java
// and RestfulServer.java (`getServerBaseForRequest`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae,
// hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java
// (the choice of strategy) at 377e6eba316920082e6a90551b488e4599a71eb8,
// spring-framework/spring-web/src/main/java/org/springframework/web/util/{ForwardedHeaderUtils,UriComponentsBuilder}.java,
// spring-framework/spring-web/src/main/java/org/springframework/http/server/ServletServerHttpRequest.java
// (`getURI`, `getHeaders`) and spring-framework/spring-core/src/main/java/org/springframework/util/StringUtils.java
// (`hasText`, `tokenizeToStringArray`) at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522, and
// spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/embedded/TomcatWebServerFactoryCustomizer.java
// (`customizeRemoteIpValve`, `getOrDeduceUseForwardHeaders`) at
// 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4. Tomcat 10.1.54's `RemoteIpValve.invoke`,
// `StringUtils.splitCommaSeparated` and `Request.getRequestURL` (not in `reference/`) are
// restated from the upstream tag and the differential record (cases `server.address.007-*`
// to `.009-*`).
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., and Copyright 2002-present and
// 2012-present the original author or authors, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the servlet request is a value computed once per request;
// the three strategies are one enum; no Java code is translated.

//! The server base of a request (server.address.*; design.md section 3, "The
//! forwarded-header valve").
//!
//! Two pieces, in the order a request meets them:
//!
//! 1. **The forwarded-header valve** ([`RemoteIpValve`], server.address.007-.009): Tomcat's
//!    `RemoteIpValve` as Spring Boot installs it. [`RemoteIpValve::configured`] decides
//!    whether it is active (a `server.tomcat.remoteip.*` header key with text,
//!    `server.forward-headers-strategy: native`, or that strategy unset and a cloud platform
//!    that uses forward headers, the platform being `frevo-config`'s
//!    [`CloudPlatform::active`] over the whole environment). The listener applies it before
//!    the FHIR server sees the request ([`crate::listen`]): for a client in
//!    `internal-proxies` or `trusted-proxies` it rewrites the remote address, the scheme, the
//!    server port, the server name and the remote-IP and `X-Forwarded-By` headers.
//! 2. **The address strategy** ([`AddressStrategy`], server.address.001-.006), chosen as
//!    `StarterJpaConfig` chooses it: `hapi.fhir.server_address` when non-empty, else the
//!    forwarded-header strategy when `use_apache_address_strategy`, else the incoming request.
//!    The pipeline runs it after path parsing (stage 4); its failure is an internal error.
//!
//! [`ServletRequest`] is what the servlet container reports about the request after the
//! valve: scheme, server name and port, remote address, and so the request URL.

use std::net::{IpAddr, SocketAddr};
use std::sync::OnceLock;

use axum::http::{HeaderMap, HeaderName, HeaderValue, Uri};
use frevo_config::binder::{BeanValue, Bound};
use frevo_config::config::app as keys;
use frevo_config::config_data::profiles::CloudPlatform;
use frevo_config::convert::Converted;
use regex::Regex;

use crate::start::ServerSettings;

/// The FHIR servlet's path, `RestfulServer`'s `getServletPath()` under the starter's
/// `/fhir/*` mapping.
const SERVLET_PATH: &str = "/fhir";

/// The two ends of a connection, as the listener accepted it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Connection {
    /// The client's address.
    pub remote: SocketAddr,
    /// The listener's address the client connected to.
    pub local: SocketAddr,
}

impl
    axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, tokio::net::TcpListener>>
    for Connection
{
    fn connect_info(stream: axum::serve::IncomingStream<'_, tokio::net::TcpListener>) -> Self {
        let remote = *stream.remote_addr();
        Self {
            remote,
            local: stream.io().local_addr().unwrap_or(remote),
        }
    }
}

/// What the servlet container reports about a request, after the valve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServletRequest {
    /// `getScheme()`: `http`, or what the valve set.
    pub scheme: &'static str,
    /// `isSecure()`.
    pub secure: bool,
    /// `getServerName()`: the `Host` header's host (an IPv6 literal with its brackets), else
    /// the listener's address.
    pub server_name: String,
    /// `getServerPort()`: the `Host` header's port, else the scheme's default; the
    /// listener's port when there is no `Host`.
    pub server_port: i32,
    /// `getRemoteAddr()`, in `InetAddress.getHostAddress()` form.
    pub remote_addr: String,
    /// `getRequestURI()`: the raw request path, the context path included, path parameters
    /// and escapes as the client sent them.
    pub request_uri: String,
    /// `ServletContext.getContextPath()`: the configured context path, empty for the root.
    pub context_path: String,
}

impl ServletRequest {
    /// The request as the connector parses it: plain `http`, the server name and port from
    /// `Host` (or an absolute-form target's authority, or `localhost` and the connector's local
    /// port), the remote
    /// address of `connection` (the loopback address when the request did not come through a
    /// listener, as in-process tests send it).
    #[must_use]
    pub fn new(headers: &HeaderMap, uri: &Uri, connection: Option<&Connection>) -> Self {
        let authority = headers
            .get(axum::http::header::HOST)
            .map(|h| latin1(h.as_bytes()))
            .or_else(|| uri.authority().map(|a| a.as_str().to_owned()));
        let (server_name, server_port) = match authority {
            Some(a) => {
                let (name, port) = split_authority(&a);
                (name.to_owned(), port.unwrap_or(80))
            }
            None => match connection {
                // Tomcat's local name, `localhost`, and the connector's local port, not the
                // bound address (server.address.001, record `server.address.001-i`)
                Some(c) => ("localhost".to_owned(), i32::from(c.local.port())),
                None => ("localhost".to_owned(), 80),
            },
        };
        Self {
            scheme: "http",
            secure: false,
            server_name,
            server_port,
            remote_addr: connection
                .map_or_else(|| "127.0.0.1".to_owned(), |c| host_address(c.remote.ip())),
            request_uri: uri.path().to_owned(),
            context_path: String::new(),
        }
    }

    /// The request path beneath the context, as `RestfulServer.getRequestPath` cuts it: the
    /// raw request path without as many characters as `escapedLength` gives the context path,
    /// its length with each space counted as three (`RestfulServer.java:2105-2114`), so a path
    /// parameter after the context path's last segment stays (server.address.001) and a
    /// context path holding a space is cut after its raw `%20` (server.route.018, record
    /// `server.route.018-d`).
    #[must_use]
    pub fn path_within_context(&self) -> &str {
        if self.context_path.is_empty() {
            return &self.request_uri;
        }
        let length = self.context_path.encode_utf16().count()
            + 2 * self.context_path.chars().filter(|&c| c == ' ').count();
        self.request_uri
            .char_indices()
            .nth(length)
            .map_or("", |(at, _)| &self.request_uri[at..])
    }

    /// `Request.getRequestURL()`: scheme, `://`, the server name, `:port` unless it is the
    /// scheme's default (a negative port counting as `80`), then the raw request path.
    #[must_use]
    pub fn request_url(&self) -> String {
        let mut url = String::with_capacity(
            self.scheme.len() + self.server_name.len() + self.request_uri.len() + 10,
        );
        self.write_request_url(&mut url);
        url
    }

    /// [`ServletRequest::request_url`], appended to `out`.
    pub fn write_request_url(&self, out: &mut String) {
        use std::fmt::Write as _;
        let port = if self.server_port < 0 {
            80
        } else {
            self.server_port
        };
        let default =
            (self.scheme == "http" && port == 80) || (self.scheme == "https" && port == 443);
        out.push_str(self.scheme);
        out.push_str("://");
        out.push_str(&self.server_name);
        if !default {
            let _ = write!(out, ":{port}");
        }
        out.push_str(&self.request_uri);
    }
}

/// `host[:port]` of a `Host` value: the host (an IPv6 literal keeps its brackets) and the
/// port when one parses.
fn split_authority(authority: &str) -> (&str, Option<i32>) {
    let colon = match authority.rfind(':') {
        Some(i) if !authority[i..].contains(']') => Some(i),
        _ => None,
    };
    match colon {
        Some(i) => (&authority[..i], authority[i + 1..].parse().ok()),
        None => (authority, None),
    }
}

/// `InetAddress.getHostAddress()`: an IPv4 address dotted; an IPv4-mapped IPv6 address as the
/// IPv4 address it maps (Java accepts it as an `Inet4Address`); any other IPv6 address as
/// eight groups of lower-case hexadecimal without leading zeros and without `::`
/// compression (`0:0:0:0:0:0:0:1`).
#[must_use]
pub fn host_address(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => v6
                .segments()
                .iter()
                .map(|s| format!("{s:x}"))
                .collect::<Vec<_>>()
                .join(":"),
        },
    }
}

/// A header value as Tomcat reads it: its bytes as ISO-8859-1.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// `String.trim()`: every character up to U+0020 removed from both ends.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `StringUtils.hasText` (Spring): a character that is not `Character.isWhitespace`.
fn has_text(s: &str) -> bool {
    s.chars().any(|c| !is_java_whitespace(c))
}

/// `Character.isWhitespace`.
fn is_java_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}'
    ) || (c.is_whitespace() && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}'))
}

// ---------------------------------------------------------------- the forwarded-header valve

/// `RemoteIpValve.proxiesHeader`'s default, which Spring Boot does not change.
const PROXIES_HEADER: HeaderName = HeaderName::from_static("x-forwarded-by");

/// Tomcat's `RemoteIpValve` as `TomcatWebServerFactoryCustomizer.customizeRemoteIpValve`
/// configures it (server.address.007, .008).
#[derive(Clone, Debug)]
pub struct RemoteIpValve {
    /// `remoteIpHeader`: `server.tomcat.remoteip.remote-ip-header` when it has length, else
    /// Tomcat's `X-Forwarded-For`. `None` when the name cannot be a header's, so no request
    /// carries it.
    remote_ip_header: Option<HeaderName>,
    /// `protocolHeader`: `protocol-header` when it has length, else `X-Forwarded-Proto`.
    protocol_header: Option<HeaderName>,
    /// `protocolHeaderHttpsValue` (`protocol-header-https-value`, default `https`).
    protocol_header_https_value: Option<String>,
    /// `hostHeader` (`host-header`, default `X-Forwarded-Host`; `null` turns it off).
    host_header: Option<HeaderName>,
    /// `portHeader` (`port-header`, default `X-Forwarded-Port`; `null` turns it off).
    port_header: Option<HeaderName>,
    /// `internalProxies` (`internal-proxies`; empty or `null` matches nothing).
    internal_proxies: Option<Proxies>,
    /// `trustedProxies` (`trusted-proxies`, default none).
    trusted_proxies: Option<Proxies>,
}

impl RemoteIpValve {
    /// The valve `server.*` and the active cloud platform install, or `None` when none is
    /// installed (server.address.007): installed when `server.tomcat.remoteip.protocol-header`
    /// or `remote-ip-header` has text, or `getOrDeduceUseForwardHeaders()` holds: with
    /// `server.forward-headers-strategy` unset, `platform()` is a platform that uses forward
    /// headers; with it set, it is `native`. `platform` is called only when the decision
    /// needs it, as Spring Boot evaluates the condition.
    ///
    /// # Errors
    ///
    /// The error of `platform`.
    pub fn configured<E>(
        server: &ServerSettings,
        platform: impl FnOnce() -> Result<Option<CloudPlatform>, E>,
    ) -> Result<Option<Self>, E> {
        let remoteip = server
            .bean()
            .get("tomcat")
            .and_then(Bound::as_bean)
            .and_then(|t| t.get("remoteip"))
            .and_then(Bound::as_bean);
        let text = |name: &str| -> Option<String> {
            match remoteip?.get(name)? {
                Bound::Value(Converted::String(s)) => Some(s.clone()),
                _ => None,
            }
        };
        let protocol_header = text("protocol-header");
        let remote_ip_header = text("remote-ip-header");
        let on = protocol_header.as_deref().is_some_and(has_text)
            || remote_ip_header.as_deref().is_some_and(has_text)
            || match server.bean().get("forward-headers-strategy") {
                Some(Bound::Value(Converted::Enum(strategy))) => *strategy == "NATIVE",
                _ => platform()?.is_some_and(CloudPlatform::is_using_forward_headers),
            };
        if !on {
            return Ok(None);
        }
        let header = |name: Option<String>| name.and_then(|n| HeaderName::try_from(n).ok());
        let with_length = |name: Option<String>, default: &'static str| {
            header(Some(
                name.filter(|n| !n.is_empty())
                    .unwrap_or_else(|| default.to_owned()),
            ))
        };
        Ok(Some(Self {
            remote_ip_header: with_length(remote_ip_header, "X-Forwarded-For"),
            protocol_header: with_length(protocol_header, "X-Forwarded-Proto"),
            protocol_header_https_value: text("protocol-header-https-value"),
            host_header: header(text("host-header")),
            port_header: header(text("port-header")),
            internal_proxies: text("internal-proxies").and_then(|p| proxies_pattern(&p)),
            trusted_proxies: text("trusted-proxies").and_then(|p| proxies_pattern(&p)),
        }))
    }

    /// `RemoteIpValve.invoke` before it calls the next valve: for a client that matches
    /// `internalProxies` or `trustedProxies`, the request and its headers rewritten
    /// (server.address.008); for any other client nothing (server.address.009).
    pub fn apply(&self, request: &mut ServletRequest, headers: &mut HeaderMap) {
        let matches = |pattern: &Option<Proxies>, address: &str| {
            pattern.as_ref().is_some_and(|p| p.is_match(address))
        };
        let original = request.remote_addr.clone();
        let internal = matches(&self.internal_proxies, &original);
        if !internal && !matches(&self.trusted_proxies, &original) {
            return;
        }
        if let Some(remote_ip_header) = &self.remote_ip_header {
            let joined = headers
                .get_all(remote_ip_header)
                .iter()
                .map(|v| latin1(v.as_bytes()))
                .collect::<Vec<_>>()
                .join(", ");
            let values = split_comma_separated(&joined);
            let mut proxies: Vec<&str> = Vec::new();
            if !internal {
                proxies.push(&original);
            }
            let mut remote_ip = None;
            // right to left: internal proxies skipped, trusted proxies collected, the first
            // other address is the client; `idx` ends on the last address left of it
            let mut idx = isize::try_from(values.len()).unwrap_or(isize::MAX) - 1;
            while let Ok(i) = usize::try_from(idx) {
                let current = values[i];
                remote_ip = Some(current);
                if matches(&self.internal_proxies, current) {
                    // an internal proxy is not recorded
                } else if matches(&self.trusted_proxies, current) {
                    proxies.insert(0, current);
                } else {
                    idx -= 1;
                    break;
                }
                idx -= 1;
            }
            let left = &values[..usize::try_from(idx + 1).unwrap_or(0)];
            if let Some(remote_ip) = remote_ip {
                request.remote_addr = remote_ip.to_owned();
                let proxies = proxies.join(",");
                let left = left.join(",");
                set_or_remove(headers, &PROXIES_HEADER, &proxies);
                set_or_remove(headers, remote_ip_header, &left);
            }
        }
        if let Some(protocol_header) = &self.protocol_header {
            if let Some(value) = headers.get(protocol_header).map(|v| latin1(v.as_bytes())) {
                let (secure, scheme, default_port) = if self.is_secure_protocol(&value) {
                    (true, "https", 443)
                } else {
                    (false, "http", 80)
                };
                request.secure = secure;
                request.scheme = scheme;
                // `setPorts`: the port header's value when present and an integer
                request.server_port = self
                    .port_header
                    .as_ref()
                    .and_then(|h| headers.get(h))
                    .and_then(|v| java_parse_int(&latin1(v.as_bytes())))
                    .unwrap_or(default_port);
            }
        }
        if let Some(host_header) = &self.host_header {
            if let Some(value) = headers.get(host_header).map(|v| latin1(v.as_bytes())) {
                if let Some(port_index) = parse_host(&value) {
                    request.server_name = match port_index {
                        Some(i) => value[..i].to_owned(),
                        None => value,
                    };
                }
            }
        }
    }

    /// `isForwardedProtoHeaderValueSecure`: the value equals `protocolHeaderHttpsValue`
    /// ignoring case; a comma-separated value when every part does.
    fn is_secure_protocol(&self, value: &str) -> bool {
        let Some(https) = self.protocol_header_https_value.as_deref() else {
            return false;
        };
        if !value.contains(',') {
            return java_equals_ignore_case(https, value);
        }
        let parts = split_comma_separated(value);
        !parts.is_empty() && parts.iter().all(|p| java_equals_ignore_case(https, p))
    }
}

/// `MimeHeaders.setValue(name).setString(value)` (the first header of that name keeps its
/// place and takes the value, any other of that name is removed; a new header goes last), or
/// `removeHeader(name)` for an empty `value`.
fn set_or_remove(headers: &mut HeaderMap, name: &HeaderName, value: &str) {
    let replacement = if value.is_empty() {
        None
    } else {
        HeaderValue::from_bytes(
            &value
                .chars()
                .map(|c| u8::try_from(c).unwrap_or(b'?'))
                .collect::<Vec<u8>>(),
        )
        .ok()
    };
    if !headers.contains_key(name) {
        if let Some(v) = replacement {
            headers.append(name.clone(), v);
        }
        return;
    }
    // rebuilt in order: `HeaderMap::remove` would move another header into the hole
    let old = std::mem::take(headers);
    let mut replacement = replacement;
    let mut current: Option<HeaderName> = None;
    for (n, v) in old {
        if let Some(n) = n {
            current = Some(n);
        }
        let Some(n) = current.clone() else { continue };
        if n == name {
            if let Some(v) = replacement.take() {
                headers.append(n, v);
            }
        } else {
            headers.append(n, v);
        }
    }
}

/// `StringUtils.splitCommaSeparated` (Tomcat): `split(",")`, which drops trailing empty
/// strings, then each part trimmed; nothing for an empty string.
fn split_comma_separated(s: &str) -> Vec<&str> {
    if s.is_empty() {
        return Vec::new();
    }
    let mut parts: Vec<&str> = s.split(',').collect();
    while parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    parts.into_iter().map(java_trim).collect()
}

/// `Integer.parseInt`: an optional sign and decimal digits within `int`'s range.
fn java_parse_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok()
}

/// `String.equalsIgnoreCase` for the protocol values: equal, or equal case-folded.
fn java_equals_ignore_case(a: &str, b: &str) -> bool {
    a.chars().count() == b.chars().count()
        && a.chars().zip(b.chars()).all(|(x, y)| {
            x == y || x.to_uppercase().eq(y.to_uppercase()) || x.to_lowercase().eq(y.to_lowercase())
        })
}

/// `org.apache.tomcat.util.http.parser.Host.parse`: `None` when the value is not a valid
/// host (the valve then leaves the server name), else the index of the `:` that starts a
/// port, if any. A bracketed IPv6 literal; otherwise a domain name of letters, digits, `-`
/// and `.` (a label starts with a letter or digit, `-` does not end one) or an IPv4 address.
fn parse_host(value: &str) -> Option<Option<usize>> {
    let bytes = value.as_bytes();
    if bytes.first() == Some(&b'[') {
        let close = value.find(']')?;
        let inner = &value[1..close];
        if inner.is_empty()
            || !inner
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || b == b':' || b == b'.' || b == b'%')
        {
            return None;
        }
        return match bytes.get(close + 1) {
            None => Some(None),
            Some(b':') => Some(Some(close + 1)),
            Some(_) => None,
        };
    }
    #[derive(PartialEq)]
    enum State {
        New,
        Alpha,
        Hyphen,
        Period,
    }
    let mut state = State::New;
    for (i, &b) in bytes.iter().enumerate() {
        state = match (b, &state) {
            (b, _) if b.is_ascii_alphanumeric() => State::Alpha,
            (b'-', State::Alpha | State::Hyphen) => State::Hyphen,
            (b'.', State::Alpha) => State::Period,
            (b':', State::Alpha | State::Period) => return Some(Some(i)),
            _ => return None,
        };
    }
    matches!(state, State::Alpha | State::Period).then_some(None)
}

/// A compiled proxies expression: the `regex` crate's when it compiles the pattern, else the
/// backtracking matcher's (lookaround, backreferences; record `server.address.008-j`).
#[derive(Debug, Clone)]
enum Proxies {
    Fast(Regex),
    Java(crate::backtrack::JavaPattern),
}

impl Proxies {
    fn is_match(&self, address: &str) -> bool {
        match self {
            Self::Fast(regex) => regex.is_match(address),
            Self::Java(pattern) => pattern.is_match(address),
        }
    }
}

/// `Pattern.compile(pattern)` of a `RemoteIpValve` proxies expression, matched with
/// `matcher(address).matches()`: `None` for an empty pattern, as Tomcat keeps `null`. Java's
/// syntax is mapped to the `regex` crate's ([`java_regex`]); a pattern that does not compile
/// there goes to the backtracking matcher ([`crate::backtrack`]), and one neither covers
/// matches nothing.
fn proxies_pattern(pattern: &str) -> Option<Proxies> {
    if pattern.is_empty() {
        return None;
    }
    Regex::new(&format!(r"\A(?:{})\z", java_regex(pattern)))
        .map(Proxies::Fast)
        .ok()
        .or_else(|| crate::backtrack::JavaPattern::new(pattern).map(Proxies::Java))
}

/// A Java regular expression in the `regex` crate's syntax, for the constructs the proxies
/// expressions use: `\p{XDigit}` and the other POSIX classes Java names with `\p{…}`, and
/// possessive quantifiers (`{2}+`, `*+`, `++`, `?+`), which match as their greedy forms here
/// (the same strings, for the addresses these expressions match).
fn java_regex(pattern: &str) -> String {
    let posix = |name: &str| -> Option<&'static str> {
        Some(match name {
            "XDigit" => "[0-9a-fA-F]",
            "Digit" => "[0-9]",
            "Alpha" => "[a-zA-Z]",
            "Alnum" => "[a-zA-Z0-9]",
            "Upper" => "[A-Z]",
            "Lower" => "[a-z]",
            "Punct" => r##"[!"#$%&'()*+,\-./:;<=>?@\[\\\]^_`{|}~]"##,
            "Space" => r"[ \t\n\x0B\f\r]",
            "Blank" => r"[ \t]",
            "Cntrl" => r"[\x00-\x1F\x7F]",
            "ASCII" => r"[\x00-\x7F]",
            _ => return None,
        })
    };
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut i = 0;
    let mut in_class = 0usize;
    let mut after_quantifier = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            let next = chars[i + 1];
            if (next == 'p' || next == 'P') && chars.get(i + 2) == Some(&'{') {
                if let Some(end) = chars[i + 3..].iter().position(|&c| c == '}') {
                    let name: String = chars[i + 3..i + 3 + end].iter().collect();
                    if let Some(class) = posix(&name) {
                        let class = if in_class > 0 {
                            // inside a class: the members only
                            &class[1..class.len() - 1]
                        } else {
                            class
                        };
                        if next == 'P' && in_class == 0 {
                            out.push_str("[^");
                            out.push_str(&class[1..class.len() - 1]);
                            out.push(']');
                        } else {
                            out.push_str(class);
                        }
                        i += 4 + end;
                        after_quantifier = false;
                        continue;
                    }
                }
            }
            out.push(c);
            out.push(next);
            i += 2;
            after_quantifier = false;
            continue;
        }
        if in_class > 0 {
            match c {
                '[' => in_class += 1,
                ']' => in_class -= 1,
                _ => {}
            }
            out.push(c);
            i += 1;
            continue;
        }
        match c {
            '[' => {
                in_class = 1;
                out.push(c);
                // a `]` first in a class is a member
                if chars.get(i + 1) == Some(&'^') {
                    out.push('^');
                    i += 1;
                }
                if chars.get(i + 1) == Some(&']') {
                    out.push_str(r"\]");
                    i += 1;
                }
                after_quantifier = false;
            }
            '+' if after_quantifier => {
                // possessive: matched as greedy
                after_quantifier = false;
            }
            '*' | '+' | '?' | '}' => {
                out.push(c);
                after_quantifier = true;
            }
            _ => {
                out.push(c);
                after_quantifier = false;
            }
        }
        i += 1;
    }
    out
}

// ------------------------------------------------------------------- the address strategies

/// The server-address strategy `StarterJpaConfig` sets on the `RestfulServer`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AddressStrategy {
    /// `HardcodedServerAddressStrategy(server_address)` (server.address.002, .005).
    Hardcoded(String),
    /// `ApacheProxyAddressStrategy(use_apache_address_strategy_https)` (server.address.003,
    /// .004, .006).
    ApacheProxy {
        /// The scheme when `X-Forwarded-Host` comes without `X-Forwarded-Proto`.
        https: bool,
    },
    /// `IncomingRequestAddressStrategy` (server.address.001).
    #[default]
    IncomingRequest,
}

/// A failure of a strategy: Spring's `IllegalArgumentException` or `IllegalStateException`,
/// which `RestfulServer.handleRequest` answers as an internal error with its message
/// (server.address.006, server.error.003).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressError(pub String);

impl AddressStrategy {
    /// The strategy `hapi.fhir.*` selects: `server_address` when it is not null or empty
    /// (`Strings.isNullOrEmpty`), else the forwarded-header strategy when
    /// `use_apache_address_strategy` is `true`, else the incoming request. A `null` flag
    /// counts as `false`.
    #[must_use]
    pub fn from_app(app: Option<&BeanValue>) -> Self {
        let Some(app) = app else {
            return Self::default();
        };
        if let Some(address) = app.read(keys::SERVER_ADDRESS).filter(|a| !a.is_empty()) {
            return Self::Hardcoded(address.to_owned());
        }
        if app.read(keys::USE_APACHE_ADDRESS_STRATEGY) == Some(true) {
            return Self::ApacheProxy {
                https: app.read(keys::USE_APACHE_ADDRESS_STRATEGY_HTTPS) == Some(true),
            };
        }
        Self::IncomingRequest
    }

    /// `determineServerBase(servletContext, request)` for a request with raw query `query`
    /// and `headers`, as `servlet` reports it.
    ///
    /// # Errors
    ///
    /// The forwarded-header strategy's failures: an unreadable forwarded port, an invalid
    /// forwarded host, a request URL `java.net.URI` refuses.
    pub fn determine(
        &self,
        servlet: &ServletRequest,
        query: Option<&str>,
        headers: &HeaderMap,
    ) -> Result<String, AddressError> {
        match self {
            Self::Hardcoded(address) => Ok(address.clone()),
            Self::IncomingRequest => Ok(incoming_request(&servlet.request_url())),
            Self::ApacheProxy { https } => apache_proxy(*https, servlet, query, headers),
        }
    }
}

/// `RestfulServer.getServerBaseForRequest`'s adjustment of a strategy's answer: one trailing
/// `/` removed.
#[must_use]
pub fn server_base_for_request(determined: &str) -> &str {
    determined.strip_suffix('/').unwrap_or(determined)
}

/// `IncomingRequestAddressStrategy.determineServerBase` with the servlet path `/fhir`: the
/// request URL cut after the first `/fhir/` (or else `/fhir`) following the authority.
fn incoming_request(request_url: &str) -> String {
    let mut start_of_path = request_url.find("//");
    if let Some(s) = start_of_path {
        if s + 2 < request_url.len() {
            start_of_path = request_url[s + 2..].find('/').map(|i| i + s + 2);
        }
    }
    let start_of_path = start_of_path.unwrap_or(0);
    let tail = &request_url[start_of_path..];
    let context_index = tail
        .find("/fhir/")
        .or_else(|| tail.find(SERVLET_PATH))
        .map(|i| i + start_of_path);
    // `indexOf` gives -1 when the servlet path is not in the URL (it is decoded in the
    // mapping, raw here), and Java then cuts at `-1 + 5`
    let length = match context_index {
        Some(i) => i + SERVLET_PATH.len(),
        None => SERVLET_PATH.len() - 1,
    };
    let end = length.min(request_url.len());
    // the URL is ASCII (the listener refused any other byte), so the cut is on a boundary
    request_url.get(..end).unwrap_or(request_url).to_owned()
}

/// The `Forwarded` header's patterns (`ForwardedHeaderUtils`).
fn forwarded_pattern(cell: &'static OnceLock<Regex>, name: &str) -> &'static Regex {
    cell.get_or_init(|| {
        Regex::new(&format!(r#"(?i:{name})="?([^;,"]+)"?"#)).expect("a valid pattern")
    })
}

/// The URI being adapted (`UriComponentsBuilder`'s fields that matter here).
struct UriParts {
    scheme: String,
    host: String,
    /// `None` is no port (`-1`).
    port: Option<i32>,
}

impl UriParts {
    /// `port(int)`.
    fn set_port(&mut self, port: i32) -> Result<(), AddressError> {
        if port < -1 {
            return Err(AddressError("Port must be >= -1".to_owned()));
        }
        self.port = (port > -1).then_some(port);
        Ok(())
    }

    /// `adaptForwardedHost`.
    fn adapt_forwarded_host(&mut self, raw: &str) -> Result<(), PortError> {
        let port_separator = raw.rfind(':');
        let bracket = raw.rfind(']');
        match port_separator {
            Some(p) if bracket.is_none_or(|b| p > b) => {
                if bracket.is_none() && raw.find(':') != Some(p) {
                    return Err(PortError::Other(AddressError(format!(
                        "Invalid IPv4 address: {raw}"
                    ))));
                }
                raw[..p].clone_into(&mut self.host);
                let port = java_parse_int(&raw[p + 1..]).ok_or(PortError::Number)?;
                self.set_port(port).map_err(PortError::Other)
            }
            _ => {
                raw.clone_into(&mut self.host);
                self.port = None;
                Ok(())
            }
        }
    }
}

/// What `adaptFromForwardedHeaders` throws: a `NumberFormatException`, which it rewraps, or
/// another exception, which escapes as it is.
enum PortError {
    Number,
    Other(AddressError),
}

/// `ApacheProxyAddressStrategy.determineServerBase`.
fn apache_proxy(
    https: bool,
    servlet: &ServletRequest,
    query: Option<&str>,
    headers: &HeaderMap,
) -> Result<String, AddressError> {
    let request_url = servlet.request_url();
    let server_base = incoming_request(&request_url);
    let headers = ServerHttpHeaders::of(headers);
    // `ServletServerHttpRequest.getURI()`
    if !is_java_uri(&request_url) {
        let url = match query.filter(|q| has_text(q)) {
            Some(q) => format!("{request_url}?{q}"),
            None => request_url,
        };
        return Err(AddressError(format!(
            "Could not resolve HttpServletRequest as URI: {url}"
        )));
    }
    let port = match servlet.server_port {
        p if p < 0 => None,
        p if (servlet.scheme == "http" && p == 80) || (servlet.scheme == "https" && p == 443) => {
            None
        }
        p => Some(p),
    };
    let mut uri = UriParts {
        scheme: servlet.scheme.to_owned(),
        host: servlet.server_name.clone(),
        port,
    };
    match adapt_from_forwarded_headers(&mut uri, &headers) {
        Ok(()) => {}
        Err(PortError::Number) => {
            return Err(AddressError(format!(
                "Failed to parse a port from \"forwarded\"-type headers. If not behind a trusted proxy, consider using ForwardedHeaderFilter with removeOnly=true. Request headers: {}",
                headers.format()
            )));
        }
        Err(PortError::Other(e)) => return Err(e),
    }
    // `resetPortIfDefaultForScheme`
    if (uri.scheme == "http" || uri.scheme == "ws") && uri.port == Some(80)
        || (uri.scheme == "https" || uri.scheme == "wss") && uri.port == Some(443)
    {
        uri.port = None;
    }
    // `adjustSchemeWithDefault`
    if headers.first("x-forwarded-host").is_some() && headers.first("x-forwarded-proto").is_none() {
        uri.scheme = if https { "https" } else { "http" }.to_owned();
    }
    // `forwardedServerBase`: the prefix, or the path of the incoming base
    let path = match headers.first("x-forwarded-prefix") {
        Some(prefix) => prefix.to_owned(),
        None => {
            let p = uri_path(&server_base);
            if has_text(p) {
                p.to_owned()
            } else {
                String::new()
            }
        }
    };
    // `replacePath` keeps a path with text, `//` collapsed; `toUriString` adds a leading `/`
    let path = if has_text(&path) {
        let mut p = path;
        while let Some(i) = p.find("//") {
            p.remove(i);
        }
        p
    } else {
        String::new()
    };
    let mut out = format!("{}://{}", uri.scheme, uri.host);
    if let Some(port) = uri.port {
        out.push(':');
        out.push_str(&port.to_string());
    }
    if !path.is_empty() {
        if !path.starts_with('/') {
            out.push('/');
        }
        out.push_str(&path);
    }
    Ok(out)
}

/// `ForwardedHeaderUtils.adaptFromForwardedHeaders`, the port reset excluded.
fn adapt_from_forwarded_headers(
    uri: &mut UriParts,
    headers: &ServerHttpHeaders,
) -> Result<(), PortError> {
    static HOST: OnceLock<Regex> = OnceLock::new();
    static PROTO: OnceLock<Regex> = OnceLock::new();
    let ssl_on = || {
        headers
            .first("x-forwarded-ssl")
            .is_some_and(|v| has_text(v) && v.eq_ignore_ascii_case("on"))
    };
    if let Some(forwarded) = headers.first("forwarded").filter(|v| has_text(v)) {
        if let Some(m) = forwarded_pattern(&PROTO, "proto").captures(forwarded) {
            java_trim(&m[1]).clone_into(&mut uri.scheme);
            uri.port = None;
        } else if ssl_on() {
            "https".clone_into(&mut uri.scheme);
            uri.port = None;
        }
        if let Some(m) = forwarded_pattern(&HOST, "host").captures(forwarded) {
            uri.adapt_forwarded_host(java_trim(&m[1]))?;
        }
    } else {
        if let Some(proto) = headers.first("x-forwarded-proto").filter(|v| has_text(v)) {
            uri.scheme = first_token(proto)?.to_owned();
            uri.port = None;
        } else if ssl_on() {
            "https".clone_into(&mut uri.scheme);
            uri.port = None;
        }
        if let Some(host) = headers.first("x-forwarded-host").filter(|v| has_text(v)) {
            uri.adapt_forwarded_host(first_token(host)?)?;
        }
        if let Some(port) = headers.first("x-forwarded-port").filter(|v| has_text(v)) {
            let port = java_parse_int(first_token(port)?).ok_or(PortError::Number)?;
            uri.set_port(port).map_err(PortError::Other)?;
        }
    }
    Ok(())
}

/// `StringUtils.tokenizeToStringArray(value, ",")[0]`: the first token, trimmed, empty tokens
/// skipped; a value of separators only has none, and the index fails.
fn first_token(value: &str) -> Result<&str, PortError> {
    value
        .split(',')
        .map(java_trim)
        .find(|t| !t.is_empty())
        .ok_or_else(|| {
            PortError::Other(AddressError(
                "Index 0 out of bounds for length 0".to_owned(),
            ))
        })
}

/// The path of an `http` URL as `UriComponentsBuilder` parses it: what follows the
/// authority, up to a `?` or `#`; the whole string when it has no `//`.
fn uri_path(url: &str) -> &str {
    let rest = match url.find("://") {
        Some(i) => {
            let after = &url[i + 3..];
            let end = after.find(['/', '?', '#']).unwrap_or(after.len());
            &after[end..]
        }
        None => url,
    };
    let end = rest.find(['?', '#']).unwrap_or(rest.len());
    &rest[..end]
}

/// Whether `java.net.URI` parses a request URL without the query: every path character is
/// unreserved, punctuation, an escape or `;/:@&=+$,`, and every `%` starts an escape.
fn is_java_uri(request_url: &str) -> bool {
    let path = match request_url.find("://") {
        Some(i) => {
            let after = &request_url[i + 3..];
            &after[after.find('/').unwrap_or(after.len())..]
        }
        None => request_url,
    };
    let bytes = path.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            if !(bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
                && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit))
            {
                return false;
            }
            i += 3;
            continue;
        }
        if !(b.is_ascii_alphanumeric() || b"-_.!~*'();/:@&=+$,".contains(&b) || b >= 0x80) {
            return false;
        }
        i += 1;
    }
    true
}

/// `ServletServerHttpRequest.getHeaders()`: the request's headers in the container's order
/// (each name once, at its first occurrence, with all its values), and the content type
/// given the request's character encoding (`UTF-8`, which Spring Boot's character-encoding
/// filter sets on every request) when it names no charset, which moves it last as
/// `Content-Type`.
struct ServerHttpHeaders {
    entries: Vec<(String, Vec<String>)>,
}

impl ServerHttpHeaders {
    fn of(headers: &HeaderMap) -> Self {
        let mut entries: Vec<(String, Vec<String>)> = Vec::new();
        for name in headers.keys() {
            let values = headers
                .get_all(name)
                .iter()
                .map(|v| latin1(v.as_bytes()))
                .collect();
            entries.push((name.as_str().to_owned(), values));
        }
        if let Some(i) = entries.iter().position(|(n, _)| n == "content-type") {
            if let Some(with_charset) = entries[i].1.first().and_then(|v| with_utf8_charset(v)) {
                entries.remove(i);
                entries.push(("Content-Type".to_owned(), vec![with_charset]));
            }
        }
        Self { entries }
    }

    /// `getFirst(name)`, ignoring case.
    fn first(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .and_then(|(_, v)| v.first())
            .map(String::as_str)
    }

    /// `HttpHeaders.formatHeaders`: `[name:"value", name:"v1", "v2"]`.
    fn format(&self) -> String {
        let mut out = String::from("[");
        for (i, (name, values)) in self.entries.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(name);
            out.push(':');
            for (j, v) in values.iter().enumerate() {
                if j > 0 {
                    out.push_str(", ");
                }
                out.push('"');
                out.push_str(v);
                out.push('"');
            }
        }
        out.push(']');
        out
    }
}

/// A media type with no `charset` parameter written as `MimeType.toString` writes it with
/// `charset=UTF-8` added last; `None` when it has a charset or does not parse.
fn with_utf8_charset(value: &str) -> Option<String> {
    let mut parts = value.split(';');
    let full = java_trim(parts.next()?);
    let (ty, sub) = full.split_once('/')?;
    let token = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_graphic() && !b"()<>@,;:\\\"/[]?={}".contains(&b))
    };
    if !token(ty) || !token(sub) {
        return None;
    }
    let mut out = format!("{}/{}", ty.to_ascii_lowercase(), sub.to_ascii_lowercase());
    for p in parts {
        let p = java_trim(p);
        if p.is_empty() {
            continue;
        }
        let (k, v) = p.split_once('=')?;
        if k.eq_ignore_ascii_case("charset") {
            return None;
        }
        out.push(';');
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }
    out.push_str(";charset=UTF-8");
    Some(out)
}

#[cfg(test)]
mod tests;
