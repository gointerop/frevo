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
//! An error is a value with its status, the issue it is answered with, and the exception's
//! message (the access log's `${exceptionMessage}`, task 19), written as HAPI writes it with
//! the packaged configuration (JSON, pretty, `application/fhir+json;charset=UTF-8`).
//!
//! - **The OperationOutcome** (server.error.001): one issue, `severity` `error`, `code`
//!   `processing`, `diagnostics` the exception's message with its `HAPI-nnnn: ` prefix; no
//!   `id`, `meta`, `text` or `details`. server.route.011's error carries its own issue
//!   ([`FhirError::unknown_operation`]).
//! - **Statuses** (server.error.002): one constructor per exception class.
//! - **Internal errors** (server.error.003, .007): an error that is not a HAPI request error
//!   becomes `InternalErrorException`, `500`, whose diagnostics is the cause's message, or
//!   absent when it has none. In Rust such an error is a panic in a pipeline stage or a
//!   handler; [`FhirError::from_panic`] converts its payload (`ExceptionHandlingInterceptor
//!   .preProcessOutgoingException` and `populateDetails`).
//! - **Headers** (server.error.004): the answer is written afresh, so nothing a failed handler
//!   set (in particular no `Content-Encoding`, `resetOutputStreamIfPossible`) survives; the
//!   pipeline adds `X-Powered-By` and `X-Request-ID`. The body is never compressed.
//! - **`_summary` and `_elements`** (server.error.005): `ExceptionHandlingInterceptor` streams
//!   the OperationOutcome with `SUMMARY_MODE` `{FALSE}` and no element filter, so the layout
//!   here takes neither into account: the OperationOutcome is always written whole.
//! - **No narrative** (server.error.006): with `narrative_enabled: false` (the packaged value)
//!   HAPI adds no `text`; Frevo never does until `add-narrative` (`DEV-0045`).
//!
//! - **Negotiation** (server.negotiate.017): the OperationOutcome's content type and pretty
//!   mode are the request's ([`FhirError::respond_as`], [`crate::negotiate`]); an encoding
//!   other than JSON is answered in JSON (`DEV-0039`). Task 14 makes these layouts a case of
//!   the general response writer.

use std::any::Any;

use axum::body::Body;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;

pub use crate::negotiate::FHIR_JSON_UTF8;
use crate::negotiate::Negotiated;

/// A `BaseServerResponseException` as the FHIR server answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FhirError {
    status: StatusCode,
    /// The issue's `code` (`processing`, or `not-supported` for server.route.011).
    code: &'static str,
    /// The issue's `diagnostics`; `None` writes no member (server.error.007).
    diagnostics: Option<String>,
    /// The exception's message, `HAPI-nnnn: ` prefix included (server.log.004); `None` for
    /// an internal error whose cause has no message (server.error.007).
    message: Option<String>,
}

impl FhirError {
    fn new(status: StatusCode, message: String) -> Self {
        Self {
            status,
            code: "processing",
            diagnostics: Some(message.clone()),
            message: Some(message),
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

    /// `InternalErrorException` wrapping an exception with no message (`500`): the issue has
    /// no diagnostics (server.error.007), as for an escaped `StackOverflowError`.
    #[must_use]
    pub fn internal_without_message() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "processing",
            diagnostics: None,
            message: None,
        }
    }

    /// The internal error of a panic (server.error.003, .007): a `&str` or `String` payload is
    /// the cause's message, written unchanged as the diagnostics; any other payload is a cause
    /// with no message.
    #[must_use]
    pub fn from_panic(payload: &(dyn Any + Send)) -> Self {
        if let Some(s) = payload.downcast_ref::<&'static str>() {
            Self::internal((*s).to_owned())
        } else if let Some(s) = payload.downcast_ref::<String>() {
            Self::internal(s.clone())
        } else {
            Self::internal_without_message()
        }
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
            message: Some(format!("HAPI-0303: {message}")),
        }
    }

    /// The status.
    #[must_use]
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The exception's message (server.log.004), empty when it has none (server.error.007).
    #[must_use]
    pub fn message(&self) -> &str {
        self.message.as_deref().unwrap_or_default()
    }

    /// The exception's message, `None` when it has none (server.error.007): Java's `null`
    /// `getMessage()`, which the access log's `${exceptionMessage}` (task 19) tells apart from
    /// an empty message.
    #[must_use]
    pub fn exception_message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The OperationOutcome's diagnostics.
    #[must_use]
    pub fn diagnostics(&self) -> Option<&str> {
        self.diagnostics.as_deref()
    }

    /// The OperationOutcome in HAPI's compact JSON layout (server.negotiate.013): no
    /// whitespace outside strings.
    #[must_use]
    pub fn operation_outcome_compact(&self) -> String {
        let mut out = String::with_capacity(120 + self.diagnostics.as_ref().map_or(0, String::len));
        out.push_str(
            "{\"resourceType\":\"OperationOutcome\",\"issue\":[{\"severity\":\"error\",\"code\":\"",
        );
        out.push_str(self.code);
        out.push('"');
        if let Some(d) = &self.diagnostics {
            out.push_str(",\"diagnostics\":\"");
            push_json_escaped(&mut out, d);
            out.push('"');
        }
        out.push_str("}]}");
        out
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

    /// The answer with the class defaults' negotiation (JSON, pretty,
    /// `application/fhir+json;charset=UTF-8`): [`FhirError::respond_as`] with
    /// [`Negotiated::default`].
    #[must_use]
    pub fn respond(&self) -> Response {
        self.respond_as(&Negotiated::default())
    }

    /// The answer as `negotiated` writes it (server.negotiate.017): the status, the
    /// OperationOutcome in the negotiated pretty mode and its `Content-Type`. The pipeline
    /// adds `X-Powered-By` and `X-Request-ID`; a `HEAD` answer's body is not sent.
    #[must_use]
    pub fn respond_as(&self, negotiated: &Negotiated) -> Response {
        let body = if negotiated.pretty {
            self.operation_outcome()
        } else {
            self.operation_outcome_compact()
        };
        let mut response = Response::new(Body::from(body));
        *response.status_mut() = self.status;
        response.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_static(negotiated.content_type()),
        );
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

    // covers: server.error.001, server.error.002
    #[test]
    fn every_error_has_one_processing_issue_and_its_status() {
        for (e, status) in [
            (FhirError::invalid_request("HAPI-0299: m".into()), 400),
            (FhirError::not_found("HAPI-0302: m".into()), 404),
            (FhirError::method_not_allowed("HAPI-0388: m".into()), 405),
            (FhirError::internal("m".into()), 500),
        ] {
            assert_eq!(e.status().as_u16(), status);
            let oo: serde_json::Value = serde_json::from_str(&e.operation_outcome()).expect("JSON");
            let keys: Vec<&String> = oo.as_object().expect("object").keys().collect();
            assert_eq!(keys, ["issue", "resourceType"], "no id, meta or text: {oo}");
            let issue = &oo["issue"];
            assert_eq!(issue.as_array().map(Vec::len), Some(1));
            assert_eq!(issue[0]["severity"], "error");
            assert_eq!(issue[0]["code"], "processing");
            assert_eq!(issue[0]["diagnostics"].as_str(), e.exception_message());
            assert!(issue[0].get("details").is_none());
        }
    }

    // covers: server.error.003, server.error.007
    #[test]
    fn a_panic_is_an_internal_error_with_its_message() {
        let e = FhirError::from_panic(&"boom");
        assert_eq!(e.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(e.diagnostics(), Some("boom"));
        assert_eq!(e.exception_message(), Some("boom"));
        let e = FhirError::from_panic(&String::from("index out of bounds"));
        assert_eq!(e.diagnostics(), Some("index out of bounds"));
        let e = FhirError::from_panic(&42_u8);
        assert_eq!(e.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(e.diagnostics(), None);
        assert_eq!(e.exception_message(), None);
        assert_eq!(e.message(), "");
        assert_eq!(
            e.operation_outcome(),
            "{\n  \"resourceType\": \"OperationOutcome\",\n  \"issue\": [ {\n    \"severity\": \"error\",\n    \"code\": \"processing\"\n  } ]\n}"
        );
    }

    // covers: server.negotiate.013, server.negotiate.017
    #[test]
    fn the_compact_layout_and_the_negotiated_content_type() {
        let e = FhirError::invalid_request("HAPI-0299: a\"b".into());
        assert_eq!(
            e.operation_outcome_compact(),
            "{\"resourceType\":\"OperationOutcome\",\"issue\":[{\"severity\":\"error\",\"code\":\"processing\",\"diagnostics\":\"HAPI-0299: a\\\"b\"}]}"
        );
        let compact = serde_json::from_str::<serde_json::Value>(&e.operation_outcome_compact());
        let pretty = serde_json::from_str::<serde_json::Value>(&e.operation_outcome());
        assert_eq!(compact.ok(), pretty.ok());
        let legacy = Negotiated {
            legacy: true,
            pretty: false,
            ..Negotiated::default()
        };
        let r = e.respond_as(&legacy);
        assert_eq!(
            r.headers()[CONTENT_TYPE],
            "application/json+fhir;charset=UTF-8"
        );
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        assert_eq!(e.respond().headers()[CONTENT_TYPE], FHIR_JSON_UTF8);
    }

    #[test]
    fn strings_are_escaped_as_jackson_escapes_them() {
        let mut s = String::new();
        push_json_escaped(&mut s, "a\"b\\c\nd\u{1}e\u{feff}/");
        assert_eq!(s, "a\\\"b\\\\c\\nd\\u0001e\u{feff}/");
    }
}
