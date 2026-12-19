use std::io::Read as _;

use axum::http::StatusCode;
use axum::http::header::{CONTENT_ENCODING, CONTENT_TYPE};
use flate2::read::GzDecoder;
use serde_json::Value;

use super::*;
use crate::negotiate::{FHIR_JSON_UTF8, LEGACY_JSON_UTF8};

fn p(s: &str) -> String {
    pretty_string(s)
}

fn gunzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut out).expect("gzip");
    out
}

async fn body_of(response: Response) -> Vec<u8> {
    axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body")
        .to_vec()
}

// covers: server.negotiate.012
#[test]
fn the_pretty_layout_is_jacksons() {
    assert_eq!(p(r#"{"a":1}"#), "{\n  \"a\": 1\n}");
    assert_eq!(p(r#"{"a":{},"b":[]}"#), "{\n  \"a\": { },\n  \"b\": [ ]\n}");
    assert_eq!(p("{}"), "{ }");
    assert_eq!(p("[]"), "[ ]");
    assert_eq!(
        p(r#"{"a":[1,"x",true,null]}"#),
        "{\n  \"a\": [ 1, \"x\", true, null ]\n}"
    );
    assert_eq!(
        p(r#"{"i":[{"a":1,"b":{"c":2}},{"d":[]}]}"#),
        "{\n  \"i\": [ {\n    \"a\": 1,\n    \"b\": {\n      \"c\": 2\n    }\n  }, {\n    \"d\": [ ]\n  } ]\n}"
    );
    assert_eq!(p("[[1,2],[3]]"), "[ [ 1, 2 ], [ 3 ] ]");
    // strings are copied as they are, structural bytes in them included
    assert_eq!(
        p(r#"{"s":"a\"{,:}[]\\","t":"é"}"#),
        "{\n  \"s\": \"a\\\"{,:}[]\\\\\",\n  \"t\": \"é\"\n}"
    );
    // whitespace outside strings is dropped
    assert_eq!(p("{ \"a\" : [ 1 , 2 ] }"), "{\n  \"a\": [ 1, 2 ]\n}");
}

// covers: server.negotiate.012
#[test]
fn deep_nesting_keeps_the_container_kinds() {
    // 80 containers: past the 64 kept as bits, within serde_json's recursion limit
    let depth = 40;
    let compact = format!("{}{}", "[{\"a\":".repeat(depth), "1");
    let compact = format!("{compact}{}", "}]".repeat(depth));
    let out = p(&compact);
    let reparsed: Value = serde_json::from_str(&out).expect("JSON");
    let original: Value = serde_json::from_str(&compact).expect("JSON");
    assert_eq!(reparsed, original);
    assert!(out.ends_with("\n} ]"));
}

/// The CapabilityStatement HAPI 8.12.0 wrote compact (case `server.negotiate.013-p`) and
/// pretty (`server.negotiate.012-p`), from the probe record.
fn hapi_capability_statement(case: &str) -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../harness/server-probe/hapi-8.12.0-results.json"
    );
    let record: Value =
        serde_json::from_slice(&std::fs::read(path).expect("the probe record")).expect("JSON");
    let response = &record["cases"][case]["exchanges"][0]["response"];
    if let Some(body) = response["body"].as_str() {
        return body.as_bytes().to_vec();
    }
    if let Some(b64) = response["body_b64"].as_str() {
        return base64(b64);
    }
    gunzip(&base64(response["body_gz_b64"].as_str().expect("a body")))
}

fn base64(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut buf, mut bits) = (0_u32, 0);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        buf = (buf << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((buf >> bits) & 0xFF).expect("byte"));
        }
    }
    out
}

// covers: server.negotiate.012, server.negotiate.013
#[test]
fn hapis_compact_capability_statement_reindents_to_hapis_pretty_one() {
    let compact = hapi_capability_statement("server.negotiate.013-p");
    let pretty_hapi = hapi_capability_statement("server.negotiate.012-p");
    assert!(compact.len() > 1000, "a CapabilityStatement");
    assert!(!compact.ends_with(b"\n") && !pretty_hapi.ends_with(b"\n"));
    assert_eq!(
        String::from_utf8(pretty(&compact)).expect("UTF-8"),
        String::from_utf8(pretty_hapi).expect("UTF-8")
    );
}

// covers: server.negotiate.009, server.negotiate.013
#[tokio::test]
async fn compact_answers_are_the_bytes_and_the_content_type_is_tomcats() {
    let compact = br#"{"resourceType":"Basic","code":{}}"#;
    let negotiated = Negotiated {
        pretty: false,
        ..Negotiated::default()
    };
    let r = write(StatusCode::OK, &compact[..], &negotiated, false);
    assert_eq!(r.headers()[CONTENT_TYPE], FHIR_JSON_UTF8);
    assert!(r.headers().get(CONTENT_ENCODING).is_none());
    assert_eq!(body_of(r).await, compact);
    let legacy = Negotiated {
        legacy: true,
        ..negotiated
    };
    let r = write(StatusCode::OK, &compact[..], &legacy, false);
    assert_eq!(r.headers()[CONTENT_TYPE], LEGACY_JSON_UTF8);
    assert_eq!(FHIR_JSON_UTF8, "application/fhir+json;charset=UTF-8");
    assert_eq!(LEGACY_JSON_UTF8, "application/json+fhir;charset=UTF-8");
}

// covers: server.negotiate.014
#[tokio::test]
async fn a_success_is_compressed_and_an_error_is_not() {
    let compact = br#"{"resourceType":"Basic","id":"1"}"#;
    let pretty_mode = Negotiated::default();
    let r = write(StatusCode::OK, &compact[..], &pretty_mode, true);
    assert_eq!(r.headers()[CONTENT_ENCODING], "gzip");
    assert_eq!(r.headers()[CONTENT_TYPE], FHIR_JSON_UTF8);
    assert_eq!(gunzip(&body_of(r).await), pretty(compact));
    let r = write(StatusCode::BAD_REQUEST, &compact[..], &pretty_mode, true);
    assert!(r.headers().get(CONTENT_ENCODING).is_none());
    assert_eq!(body_of(r).await, pretty(compact));
}

// covers: server.negotiate.012, server.negotiate.013, server.negotiate.014
#[tokio::test]
async fn an_encoded_body_answers_every_form() {
    let compact: &[u8] = br#"{"resourceType":"Basic","a":[1,2]}"#;
    let encoded = Encoded::new(Bytes::from_static(compact));
    assert_eq!(encoded.compact().as_ref(), compact);
    assert_eq!(encoded.pretty().as_ref(), pretty(compact).as_slice());
    for (pretty_mode, gzip) in [(false, false), (true, false), (false, true), (true, true)] {
        let negotiated = Negotiated {
            pretty: pretty_mode,
            ..Negotiated::default()
        };
        let r = write_encoded(StatusCode::OK, &encoded, &negotiated, gzip);
        assert_eq!(r.headers().get(CONTENT_ENCODING).is_some(), gzip);
        let body = body_of(r).await;
        let plain = if gzip { gunzip(&body) } else { body };
        let want = if pretty_mode {
            pretty(compact)
        } else {
            compact.to_vec()
        };
        assert_eq!(plain, want, "pretty {pretty_mode}, gzip {gzip}");
    }
    // the compressed forms are made once
    assert!(std::ptr::eq(
        encoded.body(true, true).as_ptr(),
        encoded.body(true, true).as_ptr()
    ));
}
