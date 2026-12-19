//! server.metadata.001 and .002 against the `frevo` binary (the MODIFIED scenarios; the
//! bodies are graded in full by the probe corpus, `differential.rs`).

mod common;

use common::{Frevo, Launch, free_port};
use serde_json::{Value, json};

fn metadata() -> (u16, Option<String>, Value) {
    let f = Frevo::listening(&Launch {
        port: Some(free_port()),
        ..Default::default()
    });
    let (resp, _) = f.exchange(&json!({"method": "GET", "target": "/fhir/metadata"}));
    let body = serde_json::from_slice(&resp.compared_body()).unwrap_or(Value::Null);
    (
        resp.status,
        resp.header("content-type").map(str::to_string),
        body,
    )
}

// covers: server.metadata.001
#[test]
fn metadata_answers_a_capability_statement_with_the_packaged_configuration() {
    let (status, ct, cs) = metadata();
    assert_eq!(status, 200);
    assert!(
        ct.as_deref()
            .unwrap_or("")
            .starts_with("application/fhir+json"),
        "content type {ct:?}"
    );
    assert_eq!(cs["resourceType"], "CapabilityStatement");
    assert_eq!(cs["status"], "active");
    assert_eq!(cs["fhirVersion"], "4.0.1");
}

// covers: server.metadata.002
#[test]
fn exactly_one_resource_operation_definition_with_read() {
    let (_, _, cs) = metadata();
    let rest = cs["rest"].as_array().expect("rest");
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0]["mode"], "server");
    let resources = rest[0]["resource"].as_array().expect("rest[0].resource");
    assert_eq!(
        resources.len(),
        1,
        "exactly the OperationDefinition entry HAPI's conformance provider contributes"
    );
    assert_eq!(resources[0]["type"], "OperationDefinition");
    assert_eq!(
        resources[0]["interaction"],
        json!([{"code": "read"}]),
        "the read interaction and nothing else"
    );
    assert!(
        rest[0].get("interaction").is_none(),
        "no system interaction"
    );
    assert!(rest[0].get("operation").is_none(), "no operation");
    assert!(resources[0].get("operation").is_none(), "no type operation");
}
