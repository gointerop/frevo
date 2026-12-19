use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::IntoResponse;

use super::*;
use crate::pipeline::Pipeline;

/// Expands `template` with a lookup of fixed values (`null` for `nul`).
fn expand_with(template: &str, values: &[(&str, &str)]) -> Result<String, Cycle> {
    let mut buf = format!("> {template}");
    let mut scratch = Scratch::default();
    expand(&mut buf, 2, &mut scratch, &mut |key, out| {
        if key == "nul" {
            return false;
        }
        match values.iter().find(|(k, _)| *k == key) {
            Some((_, v)) => out.push_str(v),
            None => out.push_str("!VAL!"),
        }
        true
    })?;
    Ok(buf[2..].to_owned())
}

// covers: server.log.002
#[test]
fn values_are_expanded_again_and_defaults_apply_to_null() {
    let v = [("verb", "GET"), ("ua", "${verb}"), ("deep", "[${ua}]")];
    assert_eq!(expand_with("UA[${ua}]", &v).unwrap(), "UA[GET]");
    assert_eq!(expand_with("${deep}${deep}", &v).unwrap(), "[GET][GET]");
    // a default applies to `null` only
    assert_eq!(
        expand_with("${nul:-none}|${verb:-x}", &v).unwrap(),
        "none|GET"
    );
    // the name ends at the first `}`: the default is `${verb`, the `}` text
    assert_eq!(expand_with("${nul:-${verb}}", &v).unwrap(), "${verb}");
    // `null` with no default stays as written
    assert_eq!(expand_with("ex[${nul}]", &v).unwrap(), "ex[${nul}]");
    // every other key is the lookup's `!VAL!`
    assert_eq!(expand_with("${nope} ${}", &v).unwrap(), "!VAL! !VAL!");
    // an unterminated variable is text
    assert_eq!(expand_with("a ${verb", &v).unwrap(), "a ${verb");
    // no substitution in names: the name ends at the first `}`
    assert_eq!(expand_with("${a${verb}}", &v).unwrap(), "!VAL!}");
}

// covers: server.log.002
#[test]
fn the_escape_writes_the_variable_as_text() {
    let v = [("verb", "GET"), ("ua", "${nul:-none} \\${x} ${nope}")];
    assert_eq!(expand_with("\\${verb}", &v).unwrap(), "${verb}");
    assert_eq!(
        expand_with("a\\${verb}b${verb}", &v).unwrap(),
        "a${verb}bGET"
    );
    // case server.log.002-h
    assert_eq!(expand_with("UA[${ua}]", &v).unwrap(), "UA[none ${x} !VAL!]");
    // scanning resumes inside the escaped variable
    assert_eq!(expand_with("\\${a${verb}}", &v).unwrap(), "${aGET}");
}

// covers: server.log.002, server.log.009
#[test]
fn a_value_that_refers_to_itself_fails() {
    let v = [
        ("a", "${a}"),
        ("b", "${c}"),
        ("c", "x${b}"),
        ("d", "${verb}${verb}"),
    ];
    assert_eq!(expand_with("[${a}]", &v), Err(Cycle));
    assert_eq!(expand_with("[${b}]", &v), Err(Cycle));
    // the same variable twice in one value is no cycle
    assert_eq!(
        expand_with("${d}", &[("d", "${verb}${verb}"), ("verb", "G")]).unwrap(),
        "GG"
    );
}

// covers: server.log.006
#[test]
fn parameters_are_escaped_as_url_encoder_escapes_them() {
    let mut out = String::new();
    escape_url_param("é x*~-_.Az09/&=+%", &mut out);
    assert_eq!(out, "%C3%A9%20x*%7E-_.Az09%2F%26%3D%2B%25");
}

// covers: server.log.001, server.log.008
#[test]
fn the_logger_field_is_logbacks() {
    assert_eq!(
        logger_field("fhirtest.access"),
        format!("{:<40}", "fhirtest.access")
    );
    assert_eq!(logger_field("my.access").len(), 40);
    assert_eq!(
        logger_field("org.springframework.boot.diagnostics.LoggingFailureAnalysisReporter"),
        format!("{:<40}", "o.s.b.d.LoggingFailureAnalysisReporter")
    );
    assert_eq!(
        logger_field("ca.uhn.fhir.rest.server.interceptor.LoggingInterceptor"),
        format!("{:<40}", "c.u.f.r.s.i.LoggingInterceptor")
    );
    // a name with no package longer than forty characters keeps its last forty
    let long = "x".repeat(45) + "yz";
    assert_eq!(logger_field(&long), long[7..]);
}

#[test]
fn timestamps_are_utc_with_milliseconds() {
    let mut out = String::new();
    write_timestamp(&mut out, 1_797_635_565_447);
    assert_eq!(out, "2026-12-18T23:12:45.447Z");
    out.clear();
    write_timestamp(&mut out, 0);
    assert_eq!(out, "1970-01-01T00:00:00.000Z");
}

/// A pipeline whose access lines are collected, with the given templates.
fn logged(format: &str, error_format: &str, log_exceptions: bool) -> (Pipeline, Collected) {
    let collected = Collected::default();
    let sink = Arc::clone(&collected.0);
    let writer = Writer::spawn(move |bytes| sink.lock().unwrap().extend_from_slice(bytes)).unwrap();
    let access = AccessLog::new(
        DEFAULT_NAME,
        format,
        error_format,
        log_exceptions,
        7,
        "[app] ",
        Some(writer.clone()),
    );
    *collected.1.lock().unwrap() = Some(writer);
    let pipeline = Pipeline::new(Arc::new(|_: &RequestContext, _: &Request| {
        StatusCode::OK.into_response()
    }))
    .with_access_log(Some(access));
    (pipeline, collected)
}

#[derive(Default, Clone)]
struct Collected(Arc<Mutex<Vec<u8>>>, Arc<Mutex<Option<Writer>>>);

impl Collected {
    /// The messages written so far.
    fn take(&self) -> Vec<String> {
        if let Some(w) = self.1.lock().unwrap().as_ref() {
            w.flush(Duration::from_secs(5));
        }
        let bytes = std::mem::take(&mut *self.0.lock().unwrap());
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(|l| {
                let (head, msg) = l.split_once(" : ").unwrap();
                assert_eq!(
                    head.len(),
                    24 + "  INFO 7 --- [app] ".len() + 18 + 40,
                    "{l:?}"
                );
                assert!(head[24..].starts_with("  INFO 7 --- [app] ["), "{l:?}");
                assert!(head.ends_with(&format!("] {:<40}", DEFAULT_NAME)), "{l:?}");
                msg.to_owned()
            })
            .collect()
    }
}

fn get(target: &str, headers: &[(&str, &str)]) -> Request {
    let mut b = Request::builder().uri(target);
    for (n, v) in headers {
        b = b.header(*n, *v);
    }
    b.body(Body::empty()).unwrap()
}

// covers: server.log.001, server.log.002, server.log.004
#[test]
fn one_line_per_request_with_the_default_templates() {
    let (p, lines) = logged(DEFAULT_FORMAT, DEFAULT_ERROR_FORMAT, true);
    let _ = p.handle(get("/fhir/metadata", &[("User-Agent", "curl/8.5.0")]));
    assert_eq!(
        lines.take(),
        [
            "Path[/fhir] Source[] Operation[metadata  ] UA[curl/8.5.0] Params[] ResponseEncoding[] Operation[metadata  ] UA[curl/8.5.0] Params[] ResponseEncoding[]"
        ]
    );
    let _ = p.handle(get("/fhir/Foo/$a/$b", &[]));
    assert_eq!(
        lines.take(),
        ["ERROR - GET http://localhost/fhir/Foo/$a/$b"]
    );
    let _ = p.handle(get("/fhir/metadata?b=1&a=2&_count=3", &[]));
    assert_eq!(
        lines.take()[0],
        "Path[/fhir] Source[] Operation[metadata  ] UA[] Params[?a=2&b=1&_count=3] ResponseEncoding[] Operation[metadata  ] UA[] Params[?a=2&b=1&_count=3] ResponseEncoding[]"
    );
}

// covers: server.log.002
#[test]
fn the_keys_of_the_error_line() {
    let (p, lines) = logged(
        DEFAULT_FORMAT,
        "op[${operationType}] id[${id}] ior[${idOrResourceName}] ex[${exceptionMessage}] rid[${requestId}]",
        true,
    );
    let _ = p.handle(get(
        "/fhir/OperationDefinition/x",
        &[("X-Request-ID", "r1")],
    ));
    let _ = p.handle(get("/fhir/Foo/$a/$b", &[("X-Request-ID", "r1")]));
    let _ = p.handle(get("/fhir/$foo?a=1", &[("X-Request-ID", "r1")]));
    assert_eq!(
        lines.take(),
        [
            "op[read] id[OperationDefinition/x] ior[OperationDefinition/x] ex[HAPI-2249: OperationDefinition/x] rid[r1]",
            "op[] id[] ior[Foo] ex[HAPI-0299: URL Path contains two operations: Foo/$a/$b] rid[r1]",
            "op[] id[] ior[] ex[HAPI-0303: Invalid request: The FHIR endpoint on this server does not know how to handle GET operation[$foo] with parameters [[a]]] rid[r1]",
        ]
    );
}

// covers: server.log.002, server.log.009
#[test]
fn the_normal_line_of_a_self_reference_is_not_written() {
    let (p, lines) = logged(
        "ex[${exceptionMessage}] ua[${requestHeader.user-agent}]",
        "E",
        true,
    );
    let r = p.handle(get(
        "/fhir/metadata",
        &[("User-Agent", "${requestHeader.user-agent}")],
    ));
    assert_eq!(r.status(), StatusCode::OK, "the answer is kept");
    let _ = p.handle(get("/fhir/metadata", &[("user-agent", "${requestVerb}")]));
    assert_eq!(lines.take(), ["ex[${exceptionMessage}] ua[GET]"]);
}

// covers: server.log.004
#[test]
fn log_exceptions_off_writes_no_error_line() {
    let (p, lines) = logged("ok", "E", false);
    let _ = p.handle(get("/fhir/Foo", &[]));
    let _ = p.handle(get("/fhir/metadata", &[]));
    assert_eq!(lines.take(), ["ok"]);
}

// covers: server.log.002
#[tokio::test(flavor = "multi_thread")]
async fn the_fhir_body_and_the_encoding() {
    let (p, lines) = logged(
        "b",
        "body[${requestBodyFhir}] enc[${responseEncodingNoDefault}]",
        true,
    );
    let post = |ct: &str| {
        Request::builder()
            .method(Method::POST)
            .uri("/fhir/Foo/$a/$b?_format=json")
            .header("Content-Type", ct)
            .body(Body::from("{\"resourceType\":\"Patient\"}"))
            .unwrap()
    };
    let _ = p.serve(post("application/fhir+json; charset=UTF-8")).await;
    let _ = p.serve(post("text/plain")).await;
    assert_eq!(
        lines.take(),
        [
            "body[{\"resourceType\":\"Patient\"}] enc[JSON]",
            "body[] enc[JSON]"
        ]
    );
}
