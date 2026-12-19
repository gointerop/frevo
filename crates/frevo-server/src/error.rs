// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/ExceptionHandlingInterceptor.java
// (`handleException`: the OperationOutcome of an error) and
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/server/exceptions/{InvalidRequestException,ResourceNotFoundException,MethodNotAllowedException,InternalErrorException}.java
// (the statuses) at 7ab4c7c7c49281496faa1b3c2498a652457669ae.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: restated in Rust as one error value and one fixed JSON
// layout, taken from the differential record; no Java code is translated.

//! The FHIR server's error answers (design.md section 2, `error.rs`; server.error.*).
//!
//! This is the minimum the routing of task 11 needs to be graded: an error value with its
//! status, the issue it is answered with, and the exception's message (the access log's
//! `${exceptionMessage}`, task 19), written as HAPI writes it with the packaged configuration
//! (JSON, pretty, `application/fhir+json;charset=UTF-8`, never gzip). Task 12 owns the rest
//! of server.error.* (internal errors from panics, `_summary`/`_elements` removal, error
//! headers), task 13 the negotiation of the error's encoding and pretty mode, task 14 the
//! general response writer this layout becomes a case of.

use axum::body::Body;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;

/// The `Content-Type` HAPI writes for a JSON resource (`application/fhir+json` with Tomcat's
/// `;charset=UTF-8` spelling, server.negotiate.009).
pub const FHIR_JSON_UTF8: &str = "application/fhir+json;charset=UTF-8";

/// A `BaseServerResponseException` as the FHIR server answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FhirError {
    status: StatusCode,
    /// The issue's `code` (`processing`, or `not-supported` for server.route.011).
    code: &'static str,
    /// The issue's `diagnostics`; `None` writes no member (server.error.007).
    diagnostics: Option<String>,
    /// The exception's message, `HAPI-nnnn: ` prefix included (server.log.004).
    message: String,
}

impl FhirError {
    fn new(status: StatusCode, message: String) -> Self {
        Self {
            status,
            code: "processing",
            diagnostics: Some(message.clone()),
            message,
        }
    }

    /// `InvalidRequestException` (`400`).
    #[must_use]
    pub fn invalid_request(message: String) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    /// `ResourceNotFoundException` (`404`).
    #[must_use]
    pub fn not_found(message: String) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    /// `MethodNotAllowedException` (`405`), with no `Allow` header (server.route.007).
    #[must_use]
    pub fn method_not_allowed(message: String) -> Self {
        Self::new(StatusCode::METHOD_NOT_ALLOWED, message)
    }

    /// `InternalErrorException` wrapping an exception that is not a server response
    /// exception (`500`): the wrapped exception's message is the diagnostics
    /// (server.error.003).
    #[must_use]
    pub fn internal(message: String) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }

    /// `InvalidRequestException` carrying its own OperationOutcome (`400`), as
    /// `throwUnknownFhirOperationException` builds it (server.route.011): one issue with code
    /// `not-supported` and the message without the `HAPI-0303: ` prefix, which the exception's
    /// own message keeps.
    #[must_use]
    pub fn unknown_operation(message: String) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "not-supported",
            diagnostics: Some(message.clone()),
            message: format!("HAPI-0303: {message}"),
        }
    }

    /// The status.
    #[must_use]
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The exception's message (server.log.004).
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The OperationOutcome's diagnostics.
    #[must_use]
    pub fn diagnostics(&self) -> Option<&str> {
        self.diagnostics.as_deref()
    }

    /// The OperationOutcome in HAPI's pretty JSON layout (Jackson's, server.negotiate.012).
    #[must_use]
    pub fn operation_outcome(&self) -> String {
        let mut out = String::with_capacity(160 + self.diagnostics.as_ref().map_or(0, String::len));
        out.push_str("{\n  \"resourceType\": \"OperationOutcome\",\n  \"issue\": [ {\n    \"severity\": \"error\",\n    \"code\": \"");
        out.push_str(self.code);
        out.push('"');
        if let Some(d) = &self.diagnostics {
            out.push_str(",\n    \"diagnostics\": \"");
            push_json_escaped(&mut out, d);
            out.push('"');
        }
        out.push_str("\n  } ]\n}");
        out
    }

    /// The answer: the status, the OperationOutcome and its `Content-Type`. The pipeline adds
    /// `X-Powered-By` and `X-Request-ID`; a `HEAD` answer's body is not sent.
    #[must_use]
    pub fn respond(&self) -> Response {
        let mut response = Response::new(Body::from(self.operation_outcome()));
        *response.status_mut() = self.status;
        response
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static(FHIR_JSON_UTF8));
        response
    }
}

/// Jackson's string escaping: `"` and `\` escaped, control characters as `\b`, `\t`, `\n`,
/// `\f`, `\r` or `\u00XX`, everything else (non-ASCII included) as it is.
fn push_json_escaped(out: &mut String, s: &str) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if u32::from(c) < 0x20 => {
                let b = u8::try_from(u32::from(c)).unwrap_or(0);
                out.push_str("\\u00");
                out.push(char::from(HEX[usize::from(b >> 4)]));
                out.push(char::from(HEX[usize::from(b & 0xF)]));
            }
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: server.route.008
    #[test]
    fn the_operation_outcome_is_written_in_hapi_layout() {
        let e = FhirError::not_found(
            "HAPI-0302: Unknown resource type 'Foo' - Server knows how to handle: []".into(),
        );
        assert_eq!(
            e.operation_outcome(),
            "{\n  \"resourceType\": \"OperationOutcome\",\n  \"issue\": [ {\n    \"severity\": \"error\",\n    \"code\": \"processing\",\n    \"diagnostics\": \"HAPI-0302: Unknown resource type 'Foo' - Server knows how to handle: []\"\n  } ]\n}"
        );
        assert_eq!(e.status(), StatusCode::NOT_FOUND);
    }

    // covers: server.route.011
    #[test]
    fn an_unknown_operation_has_its_own_issue() {
        let e = FhirError::unknown_operation("Invalid request: x".into());
        assert!(
            e.operation_outcome()
                .contains("\"code\": \"not-supported\"")
        );
        assert!(
            e.operation_outcome()
                .contains("\"diagnostics\": \"Invalid request: x\"")
        );
        assert_eq!(e.message(), "HAPI-0303: Invalid request: x");
        assert_eq!(e.status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn strings_are_escaped_as_jackson_escapes_them() {
        let mut s = String::new();
        push_json_escaped(&mut s, "a\"b\\c\nd\u{1}e\u{feff}/");
        assert_eq!(s, "a\\\"b\\\\c\\nd\\u0001e\u{feff}/");
    }
}
