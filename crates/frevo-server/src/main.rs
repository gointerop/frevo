//! Frevo server binary.
//!
//! Phase 0 placeholder. It serves exactly one real endpoint, `/fhir/metadata`,
//! so that the container image, release pipeline and deployment manifests can be
//! proven end to end before any FHIR behaviour exists. Every further endpoint
//! arrives through an OpenSpec change.
#![forbid(unsafe_code)]

use axum::{Json, Router, http::StatusCode, routing::get};
use serde_json::{Value, json};

/// Software version reported in the CapabilityStatement.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Minimal, deliberately honest CapabilityStatement: it advertises no resources,
/// because none are implemented yet.
fn capability_statement() -> Value {
    json!({
        "resourceType": "CapabilityStatement",
        "status": "active",
        "date": "2026-11-08",
        "publisher": "The Frevo authors",
        "kind": "instance",
        "software": { "name": "Frevo", "version": VERSION },
        "implementation": {
            "description": "Frevo - a high-performance HL7 FHIR server in Rust (bootstrap build, no FHIR capabilities enabled)"
        },
        "fhirVersion": "4.0.1",
        "format": ["application/fhir+json"],
        "rest": [{ "mode": "server", "resource": [] }]
    })
}

async fn metadata() -> (StatusCode, [(&'static str, &'static str); 1], Json<Value>) {
    (
        StatusCode::OK,
        [("content-type", "application/fhir+json; charset=utf-8")],
        Json(capability_statement()),
    )
}

async fn healthz() -> &'static str {
    "ok"
}

fn app() -> Router {
    Router::new()
        .route("/fhir/metadata", get(metadata))
        .route("/healthz", get(healthz))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let port: u16 = std::env::var("FREVO_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));

    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, version = VERSION, "frevo listening");
    axum::serve(listener, app())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// covers: server.metadata.001
    #[test]
    fn capability_statement_is_a_capability_statement() {
        let cs = capability_statement();
        assert_eq!(cs["resourceType"], "CapabilityStatement");
        assert_eq!(cs["status"], "active");
        assert_eq!(cs["fhirVersion"], "4.0.1");
        assert_eq!(cs["software"]["name"], "Frevo");
    }

    /// covers: server.metadata.002
    ///
    /// Rewritten for the MODIFIED scenario (add-server-skeleton): with this change's wiring
    /// `rest[0].resource` holds exactly the `OperationDefinition` entry with `read` that HAPI's
    /// conformance provider contributes, and nothing else is advertised. The same is graded
    /// against the binary in `tests/metadata.rs` and in full by the probe corpus.
    #[test]
    fn only_the_operation_definition_read_is_advertised() {
        let cs = capability_statement();
        assert_eq!(cs["rest"][0]["mode"], "server");
        let resources = cs["rest"][0]["resource"]
            .as_array()
            .expect("rest[0].resource");
        assert_eq!(
            resources.len(),
            1,
            "exactly one entry: OperationDefinition (server.metadata.014)"
        );
        assert_eq!(resources[0]["type"], "OperationDefinition");
        assert_eq!(resources[0]["interaction"], json!([{"code": "read"}]));
        assert!(
            cs["rest"][0].get("interaction").is_none(),
            "no system interaction"
        );
        assert!(cs["rest"][0].get("operation").is_none(), "no operation");
    }
    /// covers: server.error.007
    ///
    /// The in-process test of an internal error whose exception has no message (as an escaped
    /// `StackOverflowError` has none in HAPI). The injected failing handler panics with a
    /// payload that is not a string, the Rust counterpart of a message-less throwable; it is
    /// mounted on the server's own router (`app()`), so the answer is whatever the server's
    /// error handling makes of it. Expected: `500`, an OperationOutcome whose one issue has
    /// `severity` `error`, `code` `processing` and no `diagnostics`. If task 12 gives internal
    /// errors another seam than a panic, it moves this test to that seam with the same
    /// assertions.
    #[tokio::test]
    async fn an_internal_error_with_no_message_has_no_diagnostics() {
        use std::io::{Read, Write};
        let router = app().route(
            "/fhir/frevo-test-internal-error",
            get(|| async {
                if true {
                    std::panic::panic_any(());
                }
                ""
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("address");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        let buf = tokio::task::spawn_blocking(move || {
            let mut s = std::net::TcpStream::connect(addr).expect("connect");
            s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .expect("timeout");
            s.write_all(
                b"GET /fhir/frevo-test-internal-error HTTP/1.1\r\nHost: localhost\r\n\
                  Accept: application/fhir+json\r\nConnection: close\r\n\r\n",
            )
            .expect("write");
            let mut buf = Vec::new();
            let _ = s.read_to_end(&mut buf);
            buf
        })
        .await
        .expect("client");
        let text = String::from_utf8_lossy(&buf).into_owned();
        assert!(
            text.starts_with("HTTP/1.1 500 "),
            "an internal error is answered 500 (server.error.007); got {:?}",
            text.lines()
                .next()
                .unwrap_or("<connection closed with no answer>")
        );
        let (head, body) = text.split_once("\r\n\r\n").expect("head and body");
        let body = if head
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked")
        {
            let mut out = String::new();
            let mut rest = body;
            while let Some((size, tail)) = rest.split_once("\r\n") {
                let n = usize::from_str_radix(size.trim(), 16).expect("chunk size");
                if n == 0 {
                    break;
                }
                out.push_str(&tail[..n]);
                rest = &tail[n + 2..];
            }
            out
        } else {
            body.to_string()
        };
        let oo: Value = serde_json::from_str(&body).expect("an OperationOutcome body");
        assert_eq!(oo["resourceType"], "OperationOutcome");
        let issues = oo["issue"].as_array().expect("issue");
        assert_eq!(issues.len(), 1, "exactly one issue: {oo}");
        assert_eq!(issues[0]["severity"], "error");
        assert_eq!(issues[0]["code"], "processing");
        assert!(
            issues[0].get("diagnostics").is_none(),
            "no diagnostics when the error has no message: {oo}"
        );
    }
}
