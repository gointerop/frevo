// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServer.java
// (`getRequestPath`, `escapedLength`, `populateRequestDetailsFromRequestPath`, `partIsOperation`,
// `determineResourceMethod`, `throwUnknownFhirOperationException`,
// `throwUnknownResourceTypeException`),
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/util/UrlPathTokenizer.java,
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/ResourceBinding.java
// (`getMethod`),
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/method/ConformanceMethodBinding.java,
// .../method/PageMethodBinding.java, .../method/ReadMethodBinding.java
// (`incomingServerRequestMatchesMethod`, the invalid read parameters of `invokeServer`) and
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/provider/ServerCapabilityStatementProvider.java
// (`readOperationDefinition`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: restated in Rust over this change's fixed wiring (the
// conformance binding, the paging binding with no paging provider, the conformance provider's
// `OperationDefinition` read and no resource provider); no Java code is translated.

//! Routing (design.md section 6; server.route.*): the path beneath the FHIR servlet is cut
//! into tokens ([`parse`], stage 4 of the pipeline) and a handler is selected for it
//! ([`select`], stage 8), in `RestfulServer`'s order of checks (server.route.012).
//!
//! The wiring is this change's (`harness/server-probe/wiring.yaml`): the conformance
//! binding (`/metadata` and `OPTIONS` on the root), the server-level paging binding with no
//! paging provider (server.route.016), and the `OperationDefinition` read of the
//! conformance provider, which is a binding but not a resource provider (server.route.008,
//! .010). There is no global binding.

use axum::http::Method;

use crate::error::FhirError;
use crate::params::Params;
use crate::params::decode::{is_blank, sanitize_url_part, unescape};

/// The FHIR servlet's path (`/fhir/*`), the `servletPath` `getRequestPath` cuts.
pub const SERVLET_PATH: &str = "/fhir";

/// `Constants.PARAM_PAGINGACTION`.
pub const GETPAGES: &str = "_getpages";

/// `Constants.PARAM_HISTORY`.
const HISTORY: &str = "_history";

/// `Constants.URL_TOKEN_METADATA`.
const METADATA: &str = "metadata";

/// The resource type of the conformance provider's read binding.
const OPERATION_DEFINITION: &str = "OperationDefinition";

/// The parameters `ReadMethodBinding.invokeServer` refuses, matched as lower-case prefixes.
const INVALID_READ_PARAMS: [&str; 6] = [
    "_contained",
    "_count",
    "_include",
    "_revinclude",
    "_sort",
    "_total",
];

/// `RestfulServer.getRequestPath` with its leading `/` removed once: the raw (undecoded)
/// request path cut after as many characters as the servlet path has (`escapedLength`; the
/// servlet path has no space), so a path parameter or an escape inside the servlet's own
/// segment stays in the FHIR path (server.route.018). `path` is the request path beneath the
/// context path.
#[must_use]
pub fn request_path(path: &str) -> &str {
    let within = path.get(SERVLET_PATH.len()..).unwrap_or("");
    within.strip_prefix('/').unwrap_or(within)
}

/// What `populateRequestDetailsFromRequestPath` reads from the path (server.route.002).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestPath {
    /// The resource type, when the first token is not an operation token.
    pub resource_name: Option<String>,
    /// The id's id part, decoded a second time (server.route.017).
    pub id: Option<String>,
    /// The id's version part, decoded a second time (server.route.017).
    pub version: Option<String>,
    /// The operation (`metadata`, `_history`, `$op`, or a later token).
    pub operation: Option<String>,
    /// The secondary operation (`…/_tags/_delete`).
    pub secondary_operation: Option<String>,
    /// The compartment.
    pub compartment: Option<String>,
    /// A `PUT`'s `Content-Location` header, which `RestfulServer.handleRequest` sets as the
    /// request's id after the path and the server base (`id.setValue`,
    /// `RestfulServer.java:1137-1144`): the id the access log prints (server.log.002, record
    /// `server.log.002-j`).
    pub content_location: Option<String>,
}

/// `RestfulServer.partIsOperation`.
fn is_operation(token: &str) -> bool {
    token.starts_with('_') || token.starts_with('$') || token == METADATA
}

/// `UrlPathTokenizer`: the segments between `/`, blank ones dropped, each decoded
/// (`UrlUtil.unescape`) then sanitised (`UrlUtil.sanitizeUrlPart`). A malformed escape is an
/// internal error (the decoder's `IllegalArgumentException`).
fn tokens(request_path: &str) -> Result<Vec<String>, FhirError> {
    request_path
        .split('/')
        .filter(|s| !is_blank(s))
        .map(|s| {
            let decoded = unescape(s).map_err(FhirError::internal)?;
            Ok(sanitize_url_part(&decoded).into_owned())
        })
        .collect()
}

/// The resource name `populateRequestDetailsFromRequestPath` sets from the first token
/// before any later token is read, so a request whose path is then refused still has it:
/// `None` when the first token is an operation, absent, or cannot be decoded. Content
/// negotiation reads it (`Binary` makes its tables strict, [`crate::negotiate`]).
#[must_use]
pub fn resource_name(request_path: &str) -> Option<String> {
    let first = request_path.split('/').find(|s| !is_blank(s))?;
    let decoded = unescape(first).ok()?;
    let name = sanitize_url_part(&decoded);
    (!is_operation(&name)).then(|| name.into_owned())
}

/// `UrlUtil.unescape` of an id or version token, which the tokenizer has decoded once already
/// (server.route.017).
fn decode_again(token: &str) -> Result<String, FhirError> {
    unescape(token)
        .map(std::borrow::Cow::into_owned)
        .map_err(FhirError::internal)
}

/// `RestfulServer.populateRequestDetailsFromRequestPath` (stage 4; server.route.002-.005,
/// .017): the tokens, then the resource type, id, version, operation, secondary operation and
/// compartment, with HAPI-0298, -0299 and -0300 quoting `request_path` raw.
pub fn parse(request_path: &str) -> Result<RequestPath, FhirError> {
    let tokens = tokens(request_path)?;
    let mut tok = tokens.into_iter();
    let mut out = RequestPath::default();
    if let Some(first) = tok.next() {
        if is_operation(&first) {
            out.operation = Some(first);
        } else {
            out.resource_name = Some(first);
        }
    }
    if let Some(second) = tok.next() {
        if is_operation(&second) {
            out.operation = Some(second);
        } else {
            out.id = Some(decode_again(&second)?);
        }
    }
    if let Some(third) = tok.next() {
        if third == HISTORY {
            if let Some(version) = tok.next() {
                if out.id.is_none() {
                    return Err(FhirError::invalid_request(format!(
                        "HAPI-0298: Don't know how to handle request path: {request_path}"
                    )));
                }
                let version = decode_again(&version)?;
                // `IdType.setParts(null, resourceName, idPart, version)`: a version with no
                // resource type (an operation token first) fails `Validate.notBlank`'s
                // `NullPointerException`, an internal error (server.route.003, record
                // `server.route.003-b`)
                if out.resource_name.is_none() && !is_blank(&version) {
                    return Err(FhirError::internal(
                        "If theVersionIdPart is populated, theResourceType and theIdPart must be populated"
                            .to_owned(),
                    ));
                }
                out.version = Some(version);
            } else {
                out.operation = Some(HISTORY.to_owned());
            }
        } else if is_operation(&third) {
            if out.operation.is_some() {
                return Err(FhirError::invalid_request(format!(
                    "HAPI-0299: URL Path contains two operations: {request_path}"
                )));
            }
            out.operation = Some(third);
        } else {
            out.compartment = Some(third);
        }
    }
    for next in tok {
        if out.operation.is_none() {
            out.operation = Some(next);
        } else if out.secondary_operation.is_none() {
            out.secondary_operation = Some(next);
        } else {
            return Err(FhirError::invalid_request(format!(
                "HAPI-0300: URL path has unexpected token '{next}' at the end: {request_path}"
            )));
        }
    }
    Ok(out)
}

/// The binding handler selection chose (stage 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The conformance binding: the CapabilityStatement (server.route.006, .007).
    Conformance,
    /// The paging binding (server.route.016).
    Paging,
    /// The conformance provider's `OperationDefinition` read (server.route.010).
    OperationDefinitionRead,
}

impl Route {
    /// `IMethodBinding.getRestOperationType`'s code (`RestOperationTypeEnum`), which the
    /// access log's `${operationType}` prints (server.log.002): `metadata` for the
    /// conformance binding, `get-page` for the paging binding, `read` for a read without
    /// version support.
    #[must_use]
    pub fn operation_type(self) -> &'static str {
        match self {
            Self::Conformance => "metadata",
            Self::Paging => "get-page",
            Self::OperationDefinitionRead => "read",
        }
    }
}

/// `RestfulServer.determineResourceMethod` over this change's wiring (stage 8;
/// server.route.001, .006-.011, .016): the conformance binding, then the server binding (no
/// resource type) or the resource type's binding, else the routing errors in HAPI's order.
pub fn select(
    method: &Method,
    path: &RequestPath,
    request_path: &str,
    params: &Params,
) -> Result<Route, FhirError> {
    if conformance_matches(method, path)? {
        return Ok(Route::Conformance);
    }
    let matched = match &path.resource_name {
        // the server binding: the paging binding alone
        None => paging_matches(method, params).then_some(Route::Paging),
        Some(name) if name == OPERATION_DEFINITION => {
            read_matches(method, path, params).then_some(Route::OperationDefinitionRead)
        }
        // `throwUnknownResourceTypeException`: no resource provider is wired
        Some(name) => {
            return Err(FhirError::not_found(format!(
                "HAPI-0302: Unknown resource type '{name}' - Server knows how to handle: []"
            )));
        }
    };
    // no global binding
    if let Some(route) = matched {
        return Ok(route);
    }
    if params.get(GETPAGES).is_some() || !is_blank(request_path) {
        return Err(unknown_operation(method, request_path, params));
    }
    Err(FhirError::invalid_request(
        "HAPI-0287: This is the base URL of FHIR server. Unable to handle this request, as it does not contain a resource type or operation name."
            .to_owned(),
    ))
}

/// `ConformanceMethodBinding.incomingServerRequestMatchesMethod`: `OPTIONS` on the root, or
/// `metadata` with no resource type, which only `GET` and `HEAD` may use (HAPI-0388).
fn conformance_matches(method: &Method, path: &RequestPath) -> Result<bool, FhirError> {
    if *method == Method::OPTIONS && path.operation.is_none() && path.resource_name.is_none() {
        return Ok(true);
    }
    if path.resource_name.is_some() {
        return Ok(false);
    }
    if path.operation.as_deref() == Some(METADATA) {
        if *method == Method::GET || *method == Method::HEAD {
            return Ok(true);
        }
        return Err(FhirError::method_not_allowed(
            "HAPI-0388: /metadata request must use HTTP GET or HTTP HEAD".to_owned(),
        ));
    }
    Ok(false)
}

/// `PageMethodBinding.incomingServerRequestMatchesMethod`: a non-blank first `_getpages`
/// value on a `GET` or `POST`.
fn paging_matches(method: &Method, params: &Params) -> bool {
    let present = params
        .get(GETPAGES)
        .and_then(<[String]>::first)
        .is_some_and(|v| !is_blank(v));
    present && (*method == Method::GET || *method == Method::POST)
}

/// `ReadMethodBinding.incomingServerRequestMatchesMethod` for a read without version support:
/// only `_` parameters, an id with no version, no compartment, `GET` or `HEAD`, and no
/// operation.
fn read_matches(method: &Method, path: &RequestPath, params: &Params) -> bool {
    params.names().all(|n| n.starts_with('_'))
        && path.id.is_some()
        && path.version.is_none()
        && path.compartment.as_deref().is_none_or(is_blank)
        && (*method == Method::GET || *method == Method::HEAD)
        && path.operation.as_deref().is_none_or(is_blank)
}

/// `RestfulServer.throwUnknownFhirOperationException` (server.route.011).
fn unknown_operation(method: &Method, request_path: &str, params: &Params) -> FhirError {
    FhirError::unknown_operation(format!(
        "Invalid request: The FHIR endpoint on this server does not know how to handle {} operation[{request_path}] with parameters [{}]",
        method.as_str(),
        params.key_set_string()
    ))
}

/// The paging binding with no paging provider (server.route.016).
#[must_use]
pub fn paging() -> FhirError {
    FhirError::invalid_request("HAPI-0416: This server does not support paging".to_owned())
}

/// `ReadMethodBinding.invokeServer` then the conformance provider's `readOperationDefinition`
/// (server.route.010): the refused parameters (HAPI-0384), else, with no operation and no
/// named query wired, HAPI-2249 naming the id (`IdType.toString()` of the type and id part),
/// or HAPI-2245 for an id with no id part.
#[must_use]
pub fn read_operation_definition(path: &RequestPath, params: &Params) -> FhirError {
    let invalid: Vec<&str> = params
        .names()
        .filter(|n| {
            let lower = n.to_lowercase();
            INVALID_READ_PARAMS.iter().any(|p| lower.starts_with(p))
        })
        .collect();
    if !invalid.is_empty() {
        return FhirError::invalid_request(format!(
            "HAPI-0384: Invalid query parameter(s) for this request: \"[{}]\"",
            invalid.join(", ")
        ));
    }
    let id = path.id.as_deref().unwrap_or_default();
    if is_blank(id) {
        // `IdType.toString()` of an id with no id part is the resource type alone
        // (record `server.route.010-g`: `HAPI-2245: OperationDefinition`)
        return FhirError::not_found(format!("HAPI-2245: {OPERATION_DEFINITION}"));
    }
    FhirError::not_found(format!("HAPI-2249: {OPERATION_DEFINITION}/{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(p: &str) -> RequestPath {
        parse(p).unwrap()
    }

    fn message(p: &str) -> String {
        parse(p).unwrap_err().message().to_owned()
    }

    // covers: server.route.018
    #[test]
    fn the_request_path_is_cut_after_the_servlet_path() {
        assert_eq!(request_path("/fhir"), "");
        assert_eq!(request_path("/fhir/"), "");
        assert_eq!(request_path("/fhir/metadata"), "metadata");
        assert_eq!(request_path("/fhir//metadata"), "/metadata");
        assert_eq!(request_path("/fhir;x=1/metadata"), ";x=1/metadata");
        assert_eq!(request_path("/fhir/metadata;x=1"), "metadata;x=1");
    }

    // covers: server.route.002
    #[test]
    fn tokens_are_decoded_and_sanitised() {
        assert_eq!(parsed("F%6Fo").resource_name.as_deref(), Some("Foo"));
        assert_eq!(
            parsed("%3Cb%3E").resource_name.as_deref(),
            Some("&lt;b&gt;")
        );
        assert_eq!(
            parsed("%27x%22%0Ay%0D%01z").resource_name.as_deref(),
            Some("&apos;x&quot;&#10;y&#13;z")
        );
        assert_eq!(parsed("/metadata").operation.as_deref(), Some("metadata"));
        assert_eq!(parsed("a+b").resource_name.as_deref(), Some("a b"));
        let p = parsed("Foo/1/_history/2");
        assert_eq!(
            (p.id.as_deref(), p.version.as_deref()),
            (Some("1"), Some("2"))
        );
        let p = parsed("Patient/1/Observation");
        assert_eq!(p.compartment.as_deref(), Some("Observation"));
        let p = parsed("Foo/1/_history");
        assert_eq!(p.operation.as_deref(), Some("_history"));
        let p = parsed("Foo/1/_tags/_delete");
        assert_eq!(
            (p.operation.as_deref(), p.secondary_operation.as_deref()),
            (Some("_tags"), Some("_delete"))
        );
    }

    // covers: server.route.003, server.route.004, server.route.005
    #[test]
    fn path_errors_quote_the_raw_path() {
        assert_eq!(
            message("Foo/$op/_history/1"),
            "HAPI-0298: Don't know how to handle request path: Foo/$op/_history/1"
        );
        assert_eq!(
            message("Foo/$a/$b"),
            "HAPI-0299: URL Path contains two operations: Foo/$a/$b"
        );
        assert_eq!(
            message("Foo/1/_history/2/x/y/z"),
            "HAPI-0300: URL path has unexpected token 'z' at the end: Foo/1/_history/2/x/y/z"
        );
        assert_eq!(
            parse("Foo/$a/$b").unwrap_err().status(),
            axum::http::StatusCode::BAD_REQUEST
        );
    }

    // covers: server.route.017
    #[test]
    fn ids_and_versions_are_decoded_twice() {
        assert_eq!(parsed("Foo/a%2525b").id.as_deref(), Some("a%b"));
        for p in ["Foo/a%25zz", "Foo/1/_history/a%25zz"] {
            let e = parse(p).unwrap_err();
            assert_eq!(e.status(), axum::http::StatusCode::INTERNAL_SERVER_ERROR);
            assert_eq!(
                e.message(),
                "URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 0 in: \"zz\""
            );
        }
    }

    fn route(method: Method, p: &str) -> Result<Route, String> {
        select(&method, &parsed(p), p, &Params::default()).map_err(|e| e.message().to_owned())
    }

    // covers: server.route.001, server.route.006, server.route.007, server.route.008,
    // server.route.009, server.route.010, server.route.011, server.route.013
    #[test]
    fn handler_selection_follows_hapi() {
        assert_eq!(route(Method::GET, "metadata"), Ok(Route::Conformance));
        assert_eq!(route(Method::HEAD, "metadata/x"), Ok(Route::Conformance));
        assert_eq!(route(Method::OPTIONS, ""), Ok(Route::Conformance));
        for m in [Method::POST, Method::OPTIONS, Method::DELETE] {
            assert_eq!(
                route(m, "metadata"),
                Err("HAPI-0388: /metadata request must use HTTP GET or HTTP HEAD".into())
            );
        }
        let track = Method::from_bytes(b"TRACK").unwrap();
        assert!(
            route(track.clone(), "")
                .unwrap_err()
                .starts_with("HAPI-0287: ")
        );
        assert!(route(track, "Foo").unwrap_err().starts_with("HAPI-0302: "));
        assert_eq!(
            route(Method::GET, "patient"),
            Err(
                "HAPI-0302: Unknown resource type 'patient' - Server knows how to handle: []"
                    .into()
            )
        );
        assert_eq!(
            route(Method::GET, "OperationDefinition/x"),
            Ok(Route::OperationDefinitionRead)
        );
        for (m, p) in [
            (Method::GET, "OperationDefinition"),
            (Method::DELETE, "OperationDefinition/x"),
            (Method::GET, "OperationDefinition/x/_history/1"),
            (Method::GET, "OperationDefinition/x/y"),
            (Method::GET, "OperationDefinition/$x"),
        ] {
            assert_eq!(
                route(m.clone(), p),
                Err(format!(
                    "HAPI-0303: Invalid request: The FHIR endpoint on this server does not know how to handle {} operation[{p}] with parameters [[]]",
                    m.as_str()
                ))
            );
        }
        assert!(
            route(Method::GET, "$foo")
                .unwrap_err()
                .starts_with("HAPI-0303: ")
        );
        assert_eq!(
            route(Method::GET, "/"),
            Err("HAPI-0303: Invalid request: The FHIR endpoint on this server does not know how to handle GET operation[/] with parameters [[]]".into()),
            "`/fhir//` is not blank"
        );
    }

    // covers: server.route.010
    #[test]
    fn the_operation_definition_read() {
        let p = parsed("OperationDefinition/a%2525b");
        assert_eq!(
            read_operation_definition(&p, &Params::default()).message(),
            "HAPI-2249: OperationDefinition/a%b"
        );
    }
}
