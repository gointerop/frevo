//! The live differential (`harness/corpus/server-skeleton.yaml`, server.oracle.001) and the
//! server probe (`harness/corpus/server-probe.yaml`, server.oracle.002), graded against the
//! `frevo` binary from `harness/server-probe/hapi-8.12.0-results.json`: one test per scenario,
//! running every recorded case that names it (`common::grade_scenario`). A case recorded against
//! a deviation (`expect_as`) is graded against HAPI's answer to the case it names.
//!
//! The scenario list here is the corpora's; `oracle.rs` checks that it is complete
//! (server.oracle.006).

mod common;

use common::wire::{self, Normalizer, Side, WireResponse};
use common::{
    DEV0050_CASES, Frevo, Launch, expected_by_dev0050, free_port, grade_cases, grade_one,
    grade_scenario, probe_case, probe_cases_for,
};
use serde_json::Value;

// covers: server.metadata.001
#[test]
fn metadata_001() {
    grade_scenario("server.metadata.001");
}

// covers: server.metadata.002
#[test]
fn metadata_002() {
    grade_scenario("server.metadata.002");
}

// covers: server.start.023
#[test]
fn start_023() {
    grade_scenario("server.start.023");
}

// covers: server.listen.001
#[test]
fn listen_001() {
    grade_scenario("server.listen.001");
}

// covers: server.listen.002
#[test]
fn listen_002() {
    grade_scenario("server.listen.002");
}

// covers: server.listen.003
#[test]
fn listen_003() {
    grade_scenario("server.listen.003");
}

// covers: server.listen.006
#[test]
fn listen_006() {
    grade_scenario("server.listen.006");
}

/// DEV-0050 grades exactly `server.params.009-a` and `-b`, both server.listen.006 cases, and
/// nothing else: the same recorded exchange graded under an id outside the list is compared
/// with HAPI's record unchanged, and Frevo's empty `400` then differs from Tomcat's page.
// covers: server.listen.006
#[test]
fn listen_006_dev0050_grades_only_its_cases() {
    assert_eq!(
        DEV0050_CASES,
        &["server.params.009-a", "server.params.009-b"],
        "DEV-0050 grades exactly the cases add-server-skeleton task 34 names"
    );
    let listen_006 = probe_cases_for("server.listen.006");
    for id in DEV0050_CASES {
        assert!(
            listen_006.iter().any(|c| c == id),
            "{id} is graded against DEV-0050 but is not a server.listen.006 case"
        );
    }
    let f = Frevo::listening(&Launch {
        port: Some(free_port()),
        ..Default::default()
    });
    for id in DEV0050_CASES {
        assert_eq!(
            grade_one(&f, id, probe_case(id)),
            None,
            "{id} differs from DEV-0050's documented answer"
        );
        let outside = format!("{id}-outside-dev0050");
        let diff = grade_one(&f, &outside, probe_case(id));
        assert!(
            diff.as_deref()
                .is_some_and(|d| d.contains("HTTP Status 400") && !d.contains("DEV-0050")),
            "{outside}: a case outside DEV-0050's list whose answer differs from its record \
             must still fail, compared with HAPI's record unchanged; got {diff:?}"
        );
    }
}

/// DEV-0050's documented answer is `hyper`'s empty `400` only: Frevo answering one of its cases
/// with a body, a `Content-Type`, a `Server` header, an access line or another status fails.
// covers: server.listen.006
#[test]
fn listen_006_dev0050_rejects_a_page() {
    for id in DEV0050_CASES {
        let case = probe_case(id);
        let expected = expected_by_dev0050(id, case);
        let rules: Vec<String> = case["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        let frevo =
            |status: u16, extra: &[(&str, &str)], body: &str, access: &[&str]| -> Vec<Value> {
                let mut headers = vec![
                    (
                        "date".to_string(),
                        "Sat, 19 Dec 2026 17:09:27 GMT".to_string(),
                    ),
                    ("content-length".to_string(), body.len().to_string()),
                    ("connection".to_string(), "close".to_string()),
                ];
                headers.extend(extra.iter().map(|(n, v)| (n.to_string(), v.to_string())));
                let resp = WireResponse {
                    status,
                    headers,
                    body: body.as_bytes().to_vec(),
                    error: None,
                };
                let access: Vec<String> = access.iter().map(|l| l.to_string()).collect();
                let mut n = Normalizer::new(&rules, Some(wire::BASE), Side::Frevo);
                vec![n.exchange(&resp, &access, &[], true)]
            };
        // hyper's own 400: what DEV-0050 documents
        assert_eq!(
            frevo(400, &[], "", &[]),
            expected,
            "{id}: hyper's empty 400 is DEV-0050's answer"
        );
        let tomcat_page = probe_case(id)["exchanges"][0]["response"]["body"]
            .as_str()
            .unwrap()
            .to_string();
        let access_line = "2026-12-19 17:09:27.078 [http-nio-8080-exec-2] INFO  fhirtest.access \
                           [LoggingInterceptor.java:175] Path[/OperationDefinition] Source[]";
        for (what, actual) in [
            ("a body", frevo(400, &[], "Bad Request", &[])),
            ("Tomcat's page", frevo(400, &[], &tomcat_page, &[])),
            (
                "a Content-Type",
                frevo(400, &[("Content-Type", "text/plain")], "", &[]),
            ),
            (
                "Tomcat's page and Content-Type",
                frevo(
                    400,
                    &[("Content-Type", "text/html;charset=utf-8")],
                    &tomcat_page,
                    &[],
                ),
            ),
            (
                "a Server header",
                frevo(400, &[("Server", "frevo")], "", &[]),
            ),
            ("an access line", frevo(400, &[], "", &[access_line])),
            ("another status", frevo(500, &[], "", &[])),
        ] {
            assert_ne!(
                actual, expected,
                "{id}: DEV-0050's grading must fail when Frevo answers with {what}"
            );
        }
    }
}

// covers: server.listen.007
#[test]
fn listen_007() {
    grade_scenario("server.listen.007");
}

// covers: server.listen.008
#[test]
fn listen_008() {
    grade_scenario("server.listen.008");
}

// covers: server.listen.011
#[test]
fn listen_011() {
    grade_scenario("server.listen.011");
}

// covers: server.listen.012
#[test]
fn listen_012() {
    grade_scenario("server.listen.012");
}

// covers: server.route.001
#[test]
fn route_001() {
    grade_scenario("server.route.001");
}

// covers: server.route.002
#[test]
fn route_002() {
    grade_scenario("server.route.002");
}

// covers: server.route.003
#[test]
fn route_003() {
    grade_scenario("server.route.003");
}

// covers: server.route.004
#[test]
fn route_004() {
    grade_scenario("server.route.004");
}

// covers: server.route.005
#[test]
fn route_005() {
    grade_scenario("server.route.005");
}

// covers: server.route.006
#[test]
fn route_006() {
    grade_scenario("server.route.006");
}

// covers: server.route.007
#[test]
fn route_007() {
    grade_scenario("server.route.007");
}

// covers: server.route.008
#[test]
fn route_008() {
    grade_scenario("server.route.008");
}

// covers: server.route.009
#[test]
fn route_009() {
    grade_scenario("server.route.009");
}

// covers: server.route.010
#[test]
fn route_010() {
    grade_scenario("server.route.010");
}

// covers: server.route.011
#[test]
fn route_011() {
    grade_scenario("server.route.011");
}

// covers: server.route.012
#[test]
fn route_012() {
    grade_scenario("server.route.012");
}

// covers: server.route.013
#[test]
fn route_013() {
    grade_scenario("server.route.013");
}

// covers: server.route.014
#[test]
fn route_014() {
    grade_scenario("server.route.014");
}

// covers: server.route.015
#[test]
fn route_015() {
    grade_scenario("server.route.015");
}

// covers: server.route.016
#[test]
fn route_016() {
    grade_scenario("server.route.016");
}

// covers: server.route.017
#[test]
fn route_017() {
    grade_scenario("server.route.017");
}

// covers: server.route.018
#[test]
fn route_018() {
    grade_scenario("server.route.018");
}

// covers: server.params.001
#[test]
fn params_001() {
    grade_scenario("server.params.001");
}

// covers: server.params.002
#[test]
fn params_002() {
    grade_scenario("server.params.002");
}

// covers: server.params.003
#[test]
fn params_003() {
    grade_scenario("server.params.003");
}

// covers: server.params.004
#[test]
fn params_004() {
    grade_scenario("server.params.004");
}

// covers: server.params.005
#[test]
fn params_005() {
    grade_scenario("server.params.005");
}

// covers: server.params.006
#[test]
fn params_006() {
    grade_scenario("server.params.006");
}

// The owed cases of task 10a, one test each so that each is graded on its own (they are
// graded with their scenario's other cases above as well).

/// server.params.005-e: a `multipart/form-data` POST body adds no parameters.
// covers: server.params.005
#[test]
fn params_005_e() {
    grade_cases(&["server.params.005-e".to_string()]);
}

/// server.params.005-f: a form body of 2 MB plus one byte (Tomcat's max-http-form-post-size).
// covers: server.params.005
#[test]
fn params_005_f() {
    grade_cases(&["server.params.005-f".to_string()]);
}

/// server.params.005-g: 10001 form parameters (Tomcat's max-parameter-count).
// covers: server.params.005
#[test]
fn params_005_g() {
    grade_cases(&["server.params.005-g".to_string()]);
}

/// server.params.005-h: a byte-order mark at the start of a container-parsed form body.
// covers: server.params.005
#[test]
fn params_005_h() {
    grade_cases(&["server.params.005-h".to_string()]);
}

/// server.params.005-i: a leading `?` of a DELETE query is not stripped by the container.
// covers: server.params.005
#[test]
fn params_005_i() {
    grade_cases(&["server.params.005-i".to_string()]);
}

/// server.params.005-j: a PATCH form body.
// covers: server.params.005
#[test]
fn params_005_j() {
    grade_cases(&["server.params.005-j".to_string()]);
}

/// server.params.005-k: a DELETE form body.
// covers: server.params.005
#[test]
fn params_005_k() {
    grade_cases(&["server.params.005-k".to_string()]);
}

/// server.params.006-f: a byte-order mark at the start of a HAPI-parsed form body.
// covers: server.params.006
#[test]
fn params_006_f() {
    grade_cases(&["server.params.006-f".to_string()]);
}

/// server.params.006-g: a leading `?` of a GET query is stripped by HAPI's parser.
// covers: server.params.006
#[test]
fn params_006_g() {
    grade_cases(&["server.params.006-g".to_string()]);
}

/// server.params.006-h: a HAPI-parsed form body over 2 MB.
// covers: server.params.006
#[test]
fn params_006_h() {
    grade_cases(&["server.params.006-h".to_string()]);
}

/// server.params.006-i: a `multipart/form-data` POST body with a query.
// covers: server.params.006
#[test]
fn params_006_i() {
    grade_cases(&["server.params.006-i".to_string()]);
}

/// server.params.005-f-at: a form body of exactly 2 MB (the boundary of 005-f).
// covers: server.params.005
#[test]
fn params_005_f_at() {
    grade_cases(&["server.params.005-f-at".to_string()]);
}

/// server.params.005-g-at: exactly 10000 form parameters (the boundary of 005-g).
// covers: server.params.005
#[test]
fn params_005_g_at() {
    grade_cases(&["server.params.005-g-at".to_string()]);
}

/// server.params.004-e: a form `POST` with no query: the container's map, copied.
// covers: server.params.004
#[test]
fn params_004_e() {
    grade_cases(&["server.params.004-e".to_string()]);
}

// covers: server.params.007
#[test]
fn params_007() {
    grade_scenario("server.params.007");
}

// covers: server.params.008
#[test]
fn params_008() {
    grade_scenario("server.params.008");
}

// covers: server.params.009
#[test]
fn params_009() {
    grade_scenario("server.params.009");
}

// covers: server.negotiate.001
#[test]
fn negotiate_001() {
    grade_scenario("server.negotiate.001");
}

// covers: server.negotiate.002
#[test]
fn negotiate_002() {
    grade_scenario("server.negotiate.002");
}

// covers: server.negotiate.003
#[test]
fn negotiate_003() {
    grade_scenario("server.negotiate.003");
}

// covers: server.negotiate.004
#[test]
fn negotiate_004() {
    grade_scenario("server.negotiate.004");
}

// covers: server.negotiate.005
#[test]
fn negotiate_005() {
    grade_scenario("server.negotiate.005");
}

// covers: server.negotiate.006
#[test]
fn negotiate_006() {
    grade_scenario("server.negotiate.006");
}

// covers: server.negotiate.007
#[test]
fn negotiate_007() {
    grade_scenario("server.negotiate.007");
}

// covers: server.negotiate.008
#[test]
fn negotiate_008() {
    grade_scenario("server.negotiate.008");
}

// covers: server.negotiate.009
#[test]
fn negotiate_009() {
    grade_scenario("server.negotiate.009");
}

// covers: server.negotiate.010
#[test]
fn negotiate_010() {
    grade_scenario("server.negotiate.010");
}

// covers: server.negotiate.011
#[test]
fn negotiate_011() {
    grade_scenario("server.negotiate.011");
}

// covers: server.negotiate.012
#[test]
fn negotiate_012() {
    grade_scenario("server.negotiate.012");
}

// covers: server.negotiate.013
#[test]
fn negotiate_013() {
    grade_scenario("server.negotiate.013");
}

// covers: server.negotiate.014
#[test]
fn negotiate_014() {
    grade_scenario("server.negotiate.014");
}

// covers: server.negotiate.015
#[test]
fn negotiate_015() {
    grade_scenario("server.negotiate.015");
}

// covers: server.negotiate.016
#[test]
fn negotiate_016() {
    grade_scenario("server.negotiate.016");
}

// covers: server.negotiate.017
#[test]
fn negotiate_017() {
    grade_scenario("server.negotiate.017");
}

// covers: server.header.001
#[test]
fn header_001() {
    grade_scenario("server.header.001");
}

// covers: server.header.002
#[test]
fn header_002() {
    grade_scenario("server.header.002");
}

// covers: server.header.003
#[test]
fn header_003() {
    grade_scenario("server.header.003");
}

// covers: server.header.004
#[test]
fn header_004() {
    grade_scenario("server.header.004");
}

// covers: server.header.005
#[test]
fn header_005() {
    grade_scenario("server.header.005");
}

// covers: server.header.006
#[test]
fn header_006() {
    grade_scenario("server.header.006");
}

// covers: server.error.001
#[test]
fn error_001() {
    grade_scenario("server.error.001");
}

// covers: server.error.002
#[test]
fn error_002() {
    grade_scenario("server.error.002");
}

// covers: server.error.003
#[test]
fn error_003() {
    grade_scenario("server.error.003");
}

// covers: server.error.004
#[test]
fn error_004() {
    grade_scenario("server.error.004");
}

// covers: server.error.005
#[test]
fn error_005() {
    grade_scenario("server.error.005");
}

// covers: server.error.006
#[test]
fn error_006() {
    grade_scenario("server.error.006");
}

// covers: server.metadata.003
#[test]
fn metadata_003() {
    grade_scenario("server.metadata.003");
}

// covers: server.metadata.004
#[test]
fn metadata_004() {
    grade_scenario("server.metadata.004");
}

// covers: server.metadata.005
#[test]
fn metadata_005() {
    grade_scenario("server.metadata.005");
}

// covers: server.metadata.006
#[test]
fn metadata_006() {
    grade_scenario("server.metadata.006");
}

// covers: server.metadata.007
#[test]
fn metadata_007() {
    grade_scenario("server.metadata.007");
}

// covers: server.metadata.008
#[test]
fn metadata_008() {
    grade_scenario("server.metadata.008");
}

// covers: server.metadata.009
#[test]
fn metadata_009() {
    grade_scenario("server.metadata.009");
}

// covers: server.metadata.010
#[test]
fn metadata_010() {
    grade_scenario("server.metadata.010");
}

// covers: server.metadata.011
#[test]
fn metadata_011() {
    grade_scenario("server.metadata.011");
}

// covers: server.metadata.012
#[test]
fn metadata_012() {
    grade_scenario("server.metadata.012");
}

// covers: server.metadata.013
#[test]
fn metadata_013() {
    grade_scenario("server.metadata.013");
}

// covers: server.metadata.014
#[test]
fn metadata_014() {
    grade_scenario("server.metadata.014");
}

// covers: server.metadata.015
#[test]
fn metadata_015() {
    grade_scenario("server.metadata.015");
}

// covers: server.metadata.016
#[test]
fn metadata_016() {
    grade_scenario("server.metadata.016");
}

// covers: server.metadata.017
#[test]
fn metadata_017() {
    grade_scenario("server.metadata.017");
}

// covers: server.metadata.018
#[test]
fn metadata_018() {
    grade_scenario("server.metadata.018");
}

// covers: server.metadata.019
#[test]
fn metadata_019() {
    grade_scenario("server.metadata.019");
}

// covers: server.address.001
#[test]
fn address_001() {
    grade_scenario("server.address.001");
}

// covers: server.address.002
#[test]
fn address_002() {
    grade_scenario("server.address.002");
}

// covers: server.address.003
#[test]
fn address_003() {
    grade_scenario("server.address.003");
}

// covers: server.address.004
#[test]
fn address_004() {
    grade_scenario("server.address.004");
}

// covers: server.address.005
#[test]
fn address_005() {
    grade_scenario("server.address.005");
}

// covers: server.address.006
#[test]
fn address_006() {
    grade_scenario("server.address.006");
}

// covers: server.cors.002
#[test]
fn cors_002() {
    grade_scenario("server.cors.002");
}

// covers: server.cors.003
#[test]
fn cors_003() {
    grade_scenario("server.cors.003");
}

// covers: server.cors.004
#[test]
fn cors_004() {
    grade_scenario("server.cors.004");
}

// covers: server.cors.005
#[test]
fn cors_005() {
    grade_scenario("server.cors.005");
}

// covers: server.cors.006
#[test]
fn cors_006() {
    grade_scenario("server.cors.006");
}

// covers: server.cors.007
#[test]
fn cors_007() {
    grade_scenario("server.cors.007");
}

// covers: server.cors.008
#[test]
fn cors_008() {
    grade_scenario("server.cors.008");
}

// covers: server.cors.012
#[test]
fn cors_012() {
    grade_scenario("server.cors.012");
}

// covers: server.cors.013
#[test]
fn cors_013() {
    grade_scenario("server.cors.013");
}

// covers: server.log.001
#[test]
fn log_001() {
    grade_scenario("server.log.001");
}

// covers: server.log.002
#[test]
fn log_002() {
    grade_scenario("server.log.002");
}

// covers: server.log.009
#[test]
fn log_009() {
    grade_scenario("server.log.009");
}

// covers: server.log.004
#[test]
fn log_004() {
    grade_scenario("server.log.004");
}

// covers: server.log.005
#[test]
fn log_005() {
    grade_scenario("server.log.005");
}

// covers: server.log.006
#[test]
fn log_006() {
    grade_scenario("server.log.006");
}

// covers: server.pipeline.001
#[test]
fn pipeline_001() {
    grade_scenario("server.pipeline.001");
}

// covers: server.pipeline.002
#[test]
fn pipeline_002() {
    grade_scenario("server.pipeline.002");
}

// covers: server.pipeline.003
#[test]
fn pipeline_003() {
    grade_scenario("server.pipeline.003");
}

// covers: server.oracle.002
#[test]
fn oracle_002() {
    grade_scenario("server.oracle.002");
}

// The owed cases of the spec correction (tasks.md task 30, register-entries.md section 5,
// item 9), one test each, as for task 10a's above; each is also graded with its scenario's
// other cases. Their expectation is HAPI's record; tasks.md task 31 implements them.

// covers: server.route.019
#[test]
fn route_019() {
    grade_scenario("server.route.019");
}

// covers: server.negotiate.018
#[test]
fn negotiate_018() {
    grade_scenario("server.negotiate.018");
}

/// server.route.001-h: `GET /fhir//`: the path beneath the base is `/`, not the root request.
// covers: server.route.001
#[test]
fn route_001_h() {
    grade_cases(&["server.route.001-h".to_string()]);
}

/// server.route.010-g: `GET /fhir/OperationDefinition/%20`: an id with no id part (HAPI-2245).
// covers: server.route.010
#[test]
fn route_010_g() {
    grade_cases(&["server.route.010-g".to_string()]);
}

/// server.route.013-f: lower-case `trace`: method names are case-sensitive.
// covers: server.route.013
#[test]
fn route_013_f() {
    grade_cases(&["server.route.013-f".to_string()]);
}

/// server.route.013-g: lower-case `get` and `head`.
// covers: server.route.013
#[test]
fn route_013_g() {
    grade_cases(&["server.route.013-g".to_string()]);
}

/// server.route.013-h: `TRACE` outside the FHIR base.
// covers: server.route.013
#[test]
fn route_013_h() {
    grade_cases(&["server.route.013-h".to_string()]);
}

/// server.route.018-c: an escape inside the `/fhir` segment shifts the cut of the raw path.
// covers: server.route.018
#[test]
fn route_018_c() {
    grade_cases(&["server.route.018-c".to_string()]);
}

/// server.params.006-j: a gzip form body cut after its header.
// covers: server.params.006
#[test]
fn params_006_j() {
    grade_cases(&["server.params.006-j".to_string()]);
}

/// server.params.006-k: two concatenated gzip members.
// covers: server.params.006
#[test]
fn params_006_k() {
    grade_cases(&["server.params.006-k".to_string()]);
}

/// server.params.006-l: a raw `0xFF` byte in a form body.
// covers: server.params.006
#[test]
fn params_006_l() {
    grade_cases(&["server.params.006-l".to_string()]);
}

/// server.params.009-d: two names sanitised to the same name, percent-encoded.
// covers: server.params.009
#[test]
fn params_009_d() {
    grade_cases(&["server.params.009-d".to_string()]);
}

/// server.negotiate.004-h: a space ends the media type of an `Accept` piece.
// covers: server.negotiate.004
#[test]
fn negotiate_004_h() {
    grade_cases(&["server.negotiate.004-h".to_string()]);
}

/// server.negotiate.004-i: `q` values in the forms Java's `Float.parseFloat` reads.
// covers: server.negotiate.004
#[test]
fn negotiate_004_i() {
    grade_cases(&["server.negotiate.004-i".to_string()]);
}

/// server.negotiate.013-b: a control character in compact JSON diagnostics.
// covers: server.negotiate.013
#[test]
fn negotiate_013_b() {
    grade_cases(&["server.negotiate.013-b".to_string()]);
}

/// server.negotiate.017-c: an error while the parameter map is built is negotiated with no parameters.
// covers: server.negotiate.017
#[test]
fn negotiate_017_c() {
    grade_cases(&["server.negotiate.017-c".to_string()]);
}

/// server.header.002-c: ISO-8859-1 letters above U+007F in an echoed `X-Request-ID`.
// covers: server.header.002
#[test]
fn header_002_c() {
    grade_cases(&["server.header.002-c".to_string()]);
}

/// server.header.002-d: ISO-8859-1 characters that are not letters: an id is generated.
// covers: server.header.002
#[test]
fn header_002_d() {
    grade_cases(&["server.header.002-d".to_string()]);
}

/// server.address.001-i: no `Host` header (HTTP/1.0): the base.
// covers: server.address.001
#[test]
fn address_001_i() {
    grade_cases(&["server.address.001-i".to_string()]);
}

/// server.address.003-h: `Host: a_b` under the forwarded-header strategy.
// covers: server.address.003
#[test]
fn address_003_h() {
    grade_cases(&["server.address.003-h".to_string()]);
}

/// server.address.006-c: the unreadable forwarded port with the request's own `Content-Type`.
// covers: server.address.006
#[test]
fn address_006_c() {
    grade_cases(&["server.address.006-c".to_string()]);
}

/// server.cors.004-d: quoted pieces and inner whitespace in `Access-Control-Request-Headers`.
// covers: server.cors.004
#[test]
fn cors_004_d() {
    grade_cases(&["server.cors.004-d".to_string()]);
}

/// server.cors.008-e: the same-origin test with a `Host` cased differently from the `Origin`.
// covers: server.cors.008
#[test]
fn cors_008_e() {
    grade_cases(&["server.cors.008-e".to_string()]);
}

/// server.cors.013-b: an `Origin` whose port is not a number.
// covers: server.cors.013
#[test]
fn cors_013_b() {
    grade_cases(&["server.cors.013-b".to_string()]);
}

/// server.listen.003-e: a mixed `Accept` list outside the FHIR base.
// covers: server.listen.003
#[test]
fn listen_003_e() {
    grade_cases(&["server.listen.003-e".to_string()]);
}

/// server.listen.011-b: an absolute target whose authority differs from `Host`.
// covers: server.listen.011
#[test]
fn listen_011_b() {
    grade_cases(&["server.listen.011-b".to_string()]);
}

/// server.listen.011-c: `OPTIONS *`.
// covers: server.listen.011
#[test]
fn listen_011_c() {
    grade_cases(&["server.listen.011-c".to_string()]);
}
