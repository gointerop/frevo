//! The parameter map against the HAPI answers recorded in
//! `harness/server-probe/hapi-8.12.0-results.json` (the names server.route.011 shows).

use super::*;
use axum::http::{HeaderName, HeaderValue};
use flate2::Compression;
use flate2::write::GzEncoder;
use std::io::Write as _;

fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (n, v) in pairs {
        h.append(
            HeaderName::from_bytes(n.as_bytes()).unwrap(),
            HeaderValue::from_str(v).unwrap(),
        );
    }
    h
}

const FORM: (&str, &str) = ("Content-Type", FORM_URLENCODED);

fn run(
    method: &Method,
    query: Option<&str>,
    h: &[(&str, &str)],
    body: &[u8],
) -> Result<Params, ParamError> {
    let headers = headers(h);
    let body = match body_use(method, query, &headers) {
        BodyUse::None => None,
        BodyUse::Contents => Some(Body::Contents(Ok(Bytes::copy_from_slice(body)))),
        BodyUse::ContainerForm => Some(Body::ContainerForm(Some(Bytes::copy_from_slice(body)))),
    };
    build(method, query, &headers, body.as_ref()).map(|b| b.params)
}

fn names(method: &Method, query: Option<&str>, h: &[(&str, &str)], body: &[u8]) -> String {
    run(method, query, h, body).unwrap().key_set_string()
}

fn get(query: &str) -> String {
    names(&Method::GET, Some(query), &[], b"")
}

// covers: server.params.001
#[test]
fn hapi_s_parser_for_a_get_query() {
    assert_eq!(get("a=1&b"), "[a, b]"); // server.params.001-a
    assert_eq!(get("&&a=1&&b=x=y&"), "[a, b]"); // -b
    let p = run(&Method::GET, Some("&&a=1&&b=x=y&"), &[], b"").unwrap();
    assert_eq!(p.get("a"), Some(&["1".to_owned()][..]));
    assert_eq!(p.get("b"), Some(&["x=y".to_owned()][..]));
    let p = run(&Method::GET, Some("a=1&b&a=2"), &[], b"").unwrap();
    assert_eq!(p.get("a"), Some(&["1".to_owned(), "2".to_owned()][..]));
    assert_eq!(p.get("b"), Some(&[String::new()][..]));
    // a blank query is the container's map: empty (-c)
    assert_eq!(get(""), "[]");
    assert_eq!(names(&Method::GET, None, &[], b""), "[]");
    // a leading `?` is dropped
    assert_eq!(get("?a=1"), "[a]");
    // POST with a query and no form body: the query alone
    assert_eq!(names(&Method::POST, Some("a=1"), &[], b"b=2"), "[a]");
}

// covers: server.params.002
#[test]
fn names_and_values_are_unescaped() {
    let p = run(
        &Method::GET,
        Some("_format=application/json+fhir&x=a+b&y=%41"),
        &[],
        b"",
    )
    .unwrap();
    assert_eq!(p.get("_format").unwrap(), ["application/json+fhir"]);
    assert_eq!(p.get("x").unwrap(), ["a b"]);
    assert_eq!(p.get("y").unwrap(), ["A"]);
    let p = run(
        &Method::GET,
        Some("_format=application%2Fjson%2Bfhir"),
        &[],
        b"",
    )
    .unwrap();
    assert_eq!(p.get("_format").unwrap(), ["application/json+fhir"]);
    let p = run(&Method::GET, Some("a%20b=1"), &[], b"").unwrap();
    assert_eq!(p.names().collect::<Vec<_>>(), ["a b"]);
}

// covers: server.params.003
#[test]
fn a_malformed_escape_is_the_decoder_s_error() {
    let e = run(&Method::GET, Some("a=%zz"), &[], b"").unwrap_err();
    assert_eq!(e.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        e.message(),
        "URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 0 in: \"zz\""
    );
    let e = run(&Method::POST, Some("a=%2"), &[], b"").unwrap_err();
    assert_eq!(
        e.message(),
        "URLDecoder: Incomplete trailing escape (%) pattern"
    );
    // a name is decoded too
    assert!(run(&Method::GET, Some("%zz=1"), &[], b"").is_err());
}

// covers: server.params.004
#[test]
fn names_are_in_the_recorded_hashmap_order() {
    assert_eq!(get("b&a&_count"), "[a, b, _count]"); // server.params.004-a
    assert_eq!(get("b=1&a=2&_count=3"), "[a, b, _count]"); // server.route.011-d
    assert_eq!(
        get("m=1&l=1&k=1&j=1&i=1&h=1&g=1&f=1&e=1&d=1&c=1&b=1&a=1"),
        "[a, b, c, d, e, f, g, h, i, j, k, l, m]"
    ); // -b
    assert_eq!(
        names(
            &Method::DELETE,
            Some("p12=1&p11=1&p10=1&p9=1&p8=1&p7=1&p6=1&p5=1&p4=1&p3=1&p2=1&p1=1"),
            &[],
            b""
        ),
        "[p12, p11, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10]"
    ); // -c: the copy's table (16 for 12 names)
    // -d: names of one hash; HAPI's parser puts each new name at the front of its bucket
    assert_eq!(
        get("AaAa=1&BBBB=2&AaBB=3&BBAa=4&x=5"),
        "[x, BBAa, AaBB, BBBB, AaAa]"
    );
    assert_eq!(
        names(
            &Method::DELETE,
            Some("AaAa=1&BBBB=2&AaBB=3&BBAa=4&x=5"),
            &[],
            b""
        ),
        "[x, AaAa, BBBB, AaBB, BBAa]"
    );
}

#[test]
fn many_colliding_names_keep_a_stable_order() {
    // past the tree threshold of HAPI's computeIfAbsent map: every name kept once
    let collide: Vec<String> = (0..16)
        .map(|i| {
            (0..4)
                .rev()
                .map(|bit| if (i >> bit) & 1 == 0 { "Aa" } else { "BB" })
                .collect()
        })
        .collect();
    let q: Vec<String> = collide.iter().map(|n| format!("{n}=1")).collect();
    let p = run(&Method::GET, Some(&q.join("&")), &[], b"").unwrap();
    let mut got: Vec<&str> = p.names().collect();
    assert_eq!(got.len(), 16);
    got.sort_unstable();
    let mut want: Vec<&str> = collide.iter().map(String::as_str).collect();
    want.sort_unstable();
    assert_eq!(got, want);
}

// covers: server.params.005
#[test]
fn the_other_methods_get_the_container_s_map() {
    // -a: a malformed escape drops the parameter, no error
    assert_eq!(names(&Method::DELETE, Some("a=%zz"), &[], b""), "[]");
    // -c
    let p = run(&Method::DELETE, Some("a=%zz&b=%41+c"), &[], b"").unwrap();
    assert_eq!(p.key_set_string(), "[b]");
    assert_eq!(p.get("b").unwrap(), ["A c"]);
    // -b: a PUT's form body is not parsed
    let p = run(&Method::PUT, Some("q=a+b"), &[FORM], b"b=2&q=3").unwrap();
    assert_eq!(p.key_set_string(), "[q]");
    assert_eq!(p.get("q").unwrap(), ["a b"]);
    // -d: a form POST without a query: the container parses the body
    assert_eq!(names(&Method::POST, None, &[FORM], b"b=2&a=3"), "[a, b]");
    assert_eq!(
        names(
            &Method::POST,
            Some(""),
            &[(
                "Content-Type",
                "application/x-www-form-urlencoded; charset=UTF-8"
            )],
            b"b=2&a=3"
        ),
        "[a, b]"
    );
    // `+` is always a space for the container
    let p = run(
        &Method::HEAD,
        Some("_format=application/fhir+json"),
        &[],
        b"",
    )
    .unwrap();
    assert_eq!(p.get("_format").unwrap(), ["application/fhir json"]);
    // a name-less piece is skipped
    assert_eq!(names(&Method::DELETE, Some("=1&&a"), &[], b""), "[a]");
}

#[test]
fn the_container_parses_at_most_its_parameter_count() {
    let q: Vec<String> = (0..MAX_PARAMETER_COUNT + 5)
        .map(|i| format!("p{i}=1"))
        .collect();
    let p = run(&Method::DELETE, Some(&q.join("&")), &[], b"").unwrap();
    assert_eq!(p.len(), MAX_PARAMETER_COUNT);
    let h = headers(&[FORM, ("Content-Length", "3000000")]);
    assert!(!container_reads_form(&h));
    assert!(container_reads_form(&headers(&[FORM])));
}

fn gz(data: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

// covers: server.params.006
#[test]
fn a_form_post_with_a_query_adds_its_contents() {
    // -a: the query's values first
    let p = run(&Method::POST, Some("a=1"), &[FORM], b"b=2&a=3").unwrap();
    assert_eq!(p.key_set_string(), "[a, b]");
    assert_eq!(p.get("a").unwrap(), ["1", "3"]);
    // -c: a gzipped form body
    let gzip = ("Content-Encoding", "gzip");
    assert_eq!(
        names(&Method::POST, Some("a=1"), &[FORM, gzip], &gz(b"b=2&a=3")),
        "[a, b]"
    );
    // -d: not gzip data
    let e = run(&Method::POST, Some("a=1"), &[FORM, gzip], b"b=2&a=3").unwrap_err();
    assert_eq!(e.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        e.message(),
        "HAPI-0308: Could not load request resource: Not in GZIP format"
    );
    // -e: any other value reads the raw bytes
    assert_eq!(
        names(
            &Method::POST,
            Some("a=1"),
            &[FORM, ("Content-Encoding", "GZIP")],
            b"b=2&a=3"
        ),
        "[a, b]"
    );
    // an empty gzip body is not gunzipped
    assert_eq!(names(&Method::POST, Some("a=1"), &[FORM, gzip], b""), "[a]");
    // the contents are kept, decompressed, a byte-order mark dropped from the parsed text
    let h = headers(&[FORM, gzip]);
    let b = Body::Contents(Ok(Bytes::from(gz(b"\xEF\xBB\xBFb=2"))));
    let built = build(&Method::POST, Some("a=1"), &h, Some(&b)).unwrap();
    assert_eq!(built.params.key_set_string(), "[a, b]");
    assert_eq!(built.contents.as_deref(), Some(&b"\xEF\xBB\xBFb=2"[..]));
    // the body's read failure is HAPI-0308 too, and precedes a malformed query
    let b = Body::Contents(Err("Connection reset".to_owned()));
    let h = headers(&[FORM]);
    assert_eq!(
        build(&Method::POST, Some("a=%zz"), &h, Some(&b))
            .unwrap_err()
            .message(),
        "HAPI-0308: Could not load request resource: Connection reset"
    );
    // blank pieces of the body are skipped
    assert_eq!(
        names(&Method::POST, Some("a=1"), &[FORM], b"b=2&\r\n&c"),
        "[a, b, c]"
    );
}

// covers: server.params.007
#[test]
fn content_encoding_suppresses_form_parsing() {
    let gzip = ("Content-Encoding", "gzip");
    // -a
    assert_eq!(names(&Method::DELETE, Some("a=1"), &[gzip], b""), "[a]");
    // -b
    assert_eq!(
        names(
            &Method::POST,
            None,
            &[FORM, ("Content-Encoding", "br")],
            b"b=2&a=3"
        ),
        "[]"
    );
    assert_eq!(
        body_use(&Method::POST, None, &headers(&[FORM, gzip])),
        BodyUse::None
    );
    // the query is HAPI's parser's, so a malformed escape is an error here
    assert!(run(&Method::DELETE, Some("a=%zz"), &[gzip], b"").is_err());
    // a blank Content-Encoding does not count
    assert_eq!(
        names(
            &Method::POST,
            None,
            &[FORM, ("Content-Encoding", " ")],
            b"b=2"
        ),
        "[b]"
    );
}

// covers: server.params.008
#[test]
fn elements_values_may_not_hold_a_colon() {
    let check = |q: &str| validate(&run(&Method::GET, Some(q), &[], b"").unwrap());
    assert_eq!(
        check("_elements=Patient:name").unwrap_err().message(),
        "HAPI-0295: Invalid _elements value: \"Patient:name\""
    );
    let e = check("_elements:exclude=Patient:name,id").unwrap_err();
    assert_eq!(e.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        e.message(),
        "HAPI-0296: Invalid _elements value: \"Patient:name,id\""
    );
    assert_eq!(
        check("_elements=a:b").unwrap_err().message(),
        "HAPI-0295: Invalid _elements value: \"a:b\""
    );
    // _elements before _elements:exclude; every value
    assert_eq!(
        check("_elements:exclude=x:y&_elements=id&_elements=a:b")
            .unwrap_err()
            .message(),
        "HAPI-0295: Invalid _elements value: \"a:b\""
    );
    assert!(check("_elements=id,name").is_ok());
    assert!(check("_elements%3Aexclude=id").is_ok());
}

// covers: server.params.009
#[test]
fn names_are_sanitised_and_the_map_rebuilt() {
    // -c
    assert_eq!(get("a%0Ab=1&a%22c=2&d=3"), "[a&quot;c, d, a&#10;b]");
    // -b, with the name escaped so the listener lets it through
    let e = run(&Method::GET, Some("a%3C=1&a%26lt;=2"), &[], b"").unwrap_err();
    assert_eq!(e.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let m = e.message();
    assert!(
        m.starts_with("Duplicate key a&lt; (attempted merging values [Ljava.lang.String;@"),
        "{m}"
    );
    assert!(
        m.contains(" and [Ljava.lang.String;@") && m.ends_with(')'),
        "{m}"
    );
    // values are not sanitised
    let p = run(&Method::GET, Some("a%3Cb=%3C"), &[], b"").unwrap();
    assert_eq!(p.get("a&lt;b").unwrap(), ["<"]);
}

// covers: server.params.010
mod swallow_tests {
    use super::super::swallow::swallow_with;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    const IDLE: Duration = Duration::from_millis(50);

    #[tokio::test]
    async fn it_ends_with_the_body() {
        let left = AtomicUsize::new(3);
        swallow_with(
            || async {
                let n = left.load(Ordering::SeqCst);
                if n == 0 {
                    return None;
                }
                left.store(n - 1, Ordering::SeqCst);
                Some(10)
            },
            100,
            IDLE,
        )
        .await;
        assert_eq!(left.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn it_consumes_the_byte_past_the_bound_and_stops_after() {
        // a body of bound + 1 bytes is read to its end; later bytes are not read
        let calls = AtomicUsize::new(0);
        swallow_with(
            || async {
                calls.fetch_add(1, Ordering::SeqCst);
                Some(1)
            },
            4,
            IDLE,
        )
        .await;
        assert_eq!(calls.load(Ordering::SeqCst), 5);
    }

    #[tokio::test]
    async fn it_gives_up_after_the_idle_time() {
        let started = std::time::Instant::now();
        swallow_with(std::future::pending::<Option<usize>>, 100, IDLE).await;
        assert!(started.elapsed() >= IDLE);
    }
}
