use super::*;

fn strings(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|s| Some((*s).to_owned())).collect()
}

fn packaged() -> Cors {
    Cors::new(
        &strings(&[ALL]),
        &strings(&DEFAULT_ALLOWED_HEADERS),
        &strings(&DEFAULT_EXPOSED_HEADERS),
        &strings(&DEFAULT_ALLOWED_METHODS),
        false,
    )
}

fn servlet() -> ServletRequest {
    ServletRequest {
        scheme: "http",
        secure: false,
        server_name: "localhost".into(),
        server_port: 8080,
        remote_addr: "127.0.0.1".into(),
        request_uri: "/fhir/metadata".into(),
        context_path: String::new(),
    }
}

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

fn shown(h: &[(HeaderName, HeaderValue)]) -> Vec<(String, String)> {
    h.iter()
        .map(|(n, v)| (n.as_str().to_owned(), v.to_str().unwrap().to_owned()))
        .collect()
}

fn run(cors: &Cors, method: &str, pairs: &[(&str, &str)]) -> Outcome {
    cors.process(
        &Method::from_bytes(method.as_bytes()).unwrap(),
        &headers(pairs),
        &servlet(),
    )
}

const VARY3: [(&str, &str); 3] = [
    ("vary", "Origin"),
    ("vary", "Access-Control-Request-Method"),
    ("vary", "Access-Control-Request-Headers"),
];

const EXPOSED: &str = "Location, Content-Location, ETag, Date, Retry-After, X-Correlation-Id, X-Progress, X-Request-Id";

fn answered(o: Outcome) -> (StatusCode, Vec<(String, String)>) {
    match o {
        Outcome::Answered(r) => {
            let mut v = Vec::new();
            for (n, val) in r.headers() {
                v.push((n.as_str().to_owned(), val.to_str().unwrap().to_owned()));
            }
            (r.status(), v)
        }
        other => panic!("not answered: {other:?}"),
    }
}

fn owned(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

// covers: server.cors.002
#[test]
fn same_origin_and_no_origin_are_not_cors() {
    let c = packaged();
    assert!(matches!(run(&c, "GET", &[]), Outcome::NotCors));
    assert!(matches!(
        run(&c, "GET", &[("Origin", "http://localhost:8080")]),
        Outcome::NotCors
    ));
    // another port, scheme or host is cross-origin; the default port fills a missing one
    assert!(matches!(
        run(&c, "GET", &[("Origin", "http://localhost:8081")]),
        Outcome::Allowed(_)
    ));
    let mut s = servlet();
    s.server_port = 80;
    let h = headers(&[("Origin", "http://localhost")]);
    assert!(matches!(c.process(&Method::GET, &h, &s), Outcome::NotCors));
}

// covers: server.cors.003
#[test]
fn an_allowed_actual_request_keeps_the_headers() {
    let Outcome::Allowed(h) = run(&packaged(), "GET", &[("Origin", "http://x.example")]) else {
        panic!()
    };
    let mut expected = owned(&VARY3);
    expected.push((
        "access-control-allow-origin".into(),
        "http://x.example".into(),
    ));
    expected.push(("access-control-expose-headers".into(), EXPOSED.into()));
    assert_eq!(shown(&h), expected);
}

// covers: server.cors.004, server.cors.007
#[test]
fn an_allowed_preflight_is_answered() {
    let (status, h) = answered(run(
        &packaged(),
        "OPTIONS",
        &[
            ("Origin", "http://x.example"),
            ("Access-Control-Request-Method", "PATCH"),
            (
                "Access-Control-Request-Headers",
                "X-Foo, prefer,, content-type ",
            ),
        ],
    ));
    assert_eq!(status, StatusCode::OK);
    let mut expected = owned(&VARY3);
    expected.extend(owned(&[
        ("access-control-allow-origin", "http://x.example"),
        (
            "access-control-allow-methods",
            "GET,POST,PUT,DELETE,OPTIONS,PATCH,HEAD",
        ),
        ("access-control-allow-headers", "prefer, content-type"),
        ("access-control-expose-headers", EXPOSED),
    ]));
    assert_eq!(h, expected);
}

// covers: server.cors.005
#[test]
fn rejections_carry_only_vary() {
    let c = Cors::new(
        &strings(&["http://good.example"]),
        &strings(&DEFAULT_ALLOWED_HEADERS),
        &strings(&DEFAULT_EXPOSED_HEADERS),
        &strings(&DEFAULT_ALLOWED_METHODS),
        false,
    );
    for (method, pairs) in [
        ("GET", vec![("Origin", "http://bad.example")]),
        (
            "OPTIONS",
            vec![
                ("Origin", "http://good.example"),
                ("Access-Control-Request-Method", "FOO"),
            ],
        ),
        (
            "OPTIONS",
            vec![
                ("Origin", "http://good.example"),
                ("Access-Control-Request-Method", "GET"),
                ("Access-Control-Request-Headers", "X-Foo, X-Bar"),
            ],
        ),
        ("GET", vec![("Origin", "")]),
    ] {
        let (status, h) = answered(run(&c, method, &pairs));
        assert_eq!(status, StatusCode::FORBIDDEN, "{pairs:?}");
        assert_eq!(h, owned(&VARY3), "{pairs:?}");
    }
}

// covers: server.cors.006
#[test]
fn allowed_methods() {
    let with = |m: &[&str]| {
        Cors::new(
            &strings(&[ALL]),
            &strings(&DEFAULT_ALLOWED_HEADERS),
            &[],
            &strings(m),
            false,
        )
    };
    let pre = |c: &Cors, m: &str| {
        let o = run(
            c,
            "OPTIONS",
            &[
                ("Origin", "http://x.example"),
                ("Access-Control-Request-Method", m),
            ],
        );
        let (status, h) = answered(o);
        (
            status,
            h.into_iter()
                .find(|(n, _)| n == "access-control-allow-methods")
                .map(|(_, v)| v),
        )
    };
    let get = with(&["GET"]);
    assert_eq!(pre(&get, "GET"), (StatusCode::OK, Some("GET".into())));
    assert_eq!(pre(&get, "get").0, StatusCode::FORBIDDEN);
    assert!(matches!(
        run(&get, "DELETE", &[("Origin", "http://x.example")]),
        Outcome::Answered(_)
    ));
    let empty = with(&[]);
    assert_eq!(
        pre(&empty, "HEAD"),
        (StatusCode::OK, Some("GET,HEAD".into()))
    );
    assert_eq!(pre(&empty, "POST").0, StatusCode::FORBIDDEN);
    let any = with(&["*"]);
    assert_eq!(pre(&any, "FOO"), (StatusCode::OK, Some("FOO".into())));
    let bogus = with(&["GET", "bogus"]);
    assert_eq!(
        pre(&bogus, "bogus"),
        (StatusCode::OK, Some("GET,bogus".into()))
    );
    assert_eq!(pre(&bogus, "BOGUS").0, StatusCode::FORBIDDEN);
}

// covers: server.cors.007
#[test]
fn allowed_headers() {
    let c = packaged();
    assert_eq!(
        c.check_headers(&["Accept".into(), "X-Foo".into()]),
        Some(vec!["Accept".to_owned()])
    );
    assert_eq!(c.check_headers(&["X-Foo".into()]), None);
    assert_eq!(c.check_headers(&[]), Some(vec![]));
    let none = Cors::new(&strings(&[ALL]), &[], &[], &[], false);
    assert_eq!(none.check_headers(&["accept".into()]), None);
    let any = Cors::new(&strings(&[ALL]), &strings(&[ALL]), &[], &[], false);
    assert_eq!(
        any.check_headers(&["X-Any".into()]),
        Some(vec!["X-Any".to_owned()])
    );
    // an actual request is never refused for its headers
    assert!(matches!(
        run(
            &none,
            "GET",
            &[("Origin", "http://x.example"), ("X-Foo", "1")]
        ),
        Outcome::Allowed(_)
    ));
}

// covers: server.cors.008
#[test]
fn origin_patterns() {
    let c = |p: &str| Cors::new(&strings(&[p]), &[], &[], &[], false);
    let wildcard = c("http://*.example.com");
    assert!(wildcard.check_origin("http://a.b.example.com"));
    assert!(!wildcard.check_origin("http://example.com"));
    let ports = c("http://x.example:[8080,8081]");
    assert!(ports.check_origin("http://x.example:8081"));
    assert!(!ports.check_origin("http://x.example:8082"));
    assert!(!ports.check_origin("http://x.example"));
    let any_port = c("https://*.example.com:[*]");
    assert!(any_port.check_origin("https://a.example.com:9999/"));
    assert!(any_port.check_origin("https://a.example.com"));
    assert!(!any_port.check_origin("http://a.example.com:9999"));
    let all = c("*");
    assert!(all.check_origin("null"));
    assert!(!all.check_origin("  "));
    // the pattern's own trailing slash is dropped, a literal `.` is literal
    assert!(c("http://x.example/").check_origin("http://x.example"));
    assert!(!c("http://x.example").check_origin("http://xxexample"));
    // a comma separates patterns, but not within a port list
    let two = c("http://a.example, http://b.example:[1,2]");
    assert!(two.check_origin("http://a.example"));
    assert!(two.check_origin("http://b.example:2"));
    // the origin is echoed verbatim, trailing slash and all
    let Outcome::Allowed(h) = run(&packaged(), "GET", &[("Origin", "http://x.example/")]) else {
        panic!()
    };
    assert!(shown(&h).contains(&(
        "access-control-allow-origin".into(),
        "http://x.example/".into()
    )));
}

// covers: server.cors.009, server.cors.011
#[test]
fn credentials() {
    let c = Cors::new(
        &strings(&[ALL]),
        &[],
        &strings(&DEFAULT_EXPOSED_HEADERS),
        &[],
        true,
    );
    let Outcome::Allowed(h) = run(&c, "GET", &[("Origin", "http://any.example")]) else {
        panic!()
    };
    assert!(shown(&h).contains(&("access-control-allow-credentials".into(), "true".into())));
}

// covers: server.cors.010
#[test]
fn an_empty_exposed_list_sends_no_expose_header() {
    let c = Cors::new(&strings(&[ALL]), &[], &[], &strings(&["GET"]), false);
    let Outcome::Allowed(h) = run(&c, "GET", &[("Origin", "http://x.example")]) else {
        panic!()
    };
    assert!(
        shown(&h)
            .iter()
            .all(|(n, _)| n != "access-control-expose-headers")
    );
}

// covers: server.cors.013
#[test]
fn an_origin_that_is_not_a_uri_fails() {
    match run(&packaged(), "GET", &[("Origin", "http://a b")]) {
        Outcome::Failed(m) => assert_eq!(m, "Bad authority"),
        other => panic!("{other:?}"),
    }
    // the port is read only when scheme and host are the request's
    match run(&packaged(), "GET", &[("Origin", "http://localhost:")]) {
        Outcome::Failed(m) => assert_eq!(m, "The port must be an integer: "),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        run(&packaged(), "GET", &[("Origin", "http://other:")]),
        Outcome::Allowed(_)
    ));
}

#[test]
fn java_string_helpers() {
    assert!(java_equals_ignore_case("content-TYPE", "Content-Type"));
    assert!(java_equals_ignore_case("\u{e9}", "\u{c9}"));
    assert!(!java_equals_ignore_case("a", "ab"));
    assert!(!has_text(" \t\u{1c}"));
    assert!(has_text("\u{a0}"));
    assert_eq!(java_trim("\u{1} a \u{20}"), "a");
}
