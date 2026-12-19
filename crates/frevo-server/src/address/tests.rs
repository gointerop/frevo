use super::*;

use axum::http::HeaderValue;

use crate::start::server_properties::DEFAULT_INTERNAL_PROXIES;

fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (n, v) in pairs {
        h.append(
            HeaderName::try_from(*n).unwrap(),
            HeaderValue::from_str(v).unwrap(),
        );
    }
    h
}

fn servlet(host: &str, path: &str) -> ServletRequest {
    let h = headers(&[("host", host)]);
    let uri: Uri = path.parse().unwrap();
    ServletRequest::new(&h, &uri, None)
}

fn names(h: &HeaderMap) -> Vec<(String, String)> {
    h.iter()
        .map(|(n, v)| (n.as_str().to_owned(), v.to_str().unwrap().to_owned()))
        .collect()
}

// covers: server.address.001
#[test]
fn the_request_url_is_rebuilt_from_the_host_header() {
    assert_eq!(
        servlet("localhost:8080", "/fhir/metadata").request_url(),
        "http://localhost:8080/fhir/metadata"
    );
    assert_eq!(
        servlet("example.org:80", "/fhir/metadata").request_url(),
        "http://example.org/fhir/metadata"
    );
    assert_eq!(
        servlet("example.org", "/fhir/metadata").request_url(),
        "http://example.org/fhir/metadata"
    );
    assert_eq!(
        servlet("[::1]:8080", "/fhir").request_url(),
        "http://[::1]:8080/fhir"
    );
    // no Host: Tomcat's local name (`localhost` for a loopback listener) and the connector's
    // local port, not the bound address (record server.address.001-i, server-probe:
    // `Content-Location: http://localhost:8080/...` for an HTTP/1.0 request with no Host)
    let uri: Uri = "/fhir/metadata".parse().unwrap();
    let c = Connection {
        remote: "10.1.2.3:5000".parse().unwrap(),
        local: "127.0.0.1:9090".parse().unwrap(),
    };
    let s = ServletRequest::new(&HeaderMap::new(), &uri, Some(&c));
    assert_eq!(s.request_url(), "http://localhost:9090/fhir/metadata");
    assert_eq!(s.remote_addr, "10.1.2.3");
}

// covers: server.address.001
#[test]
fn the_incoming_request_strategy_cuts_after_the_servlet_path() {
    let base = |host: &str, path: &str| {
        AddressStrategy::IncomingRequest
            .determine(&servlet(host, path), None, &HeaderMap::new())
            .unwrap()
    };
    assert_eq!(
        base("localhost:8080", "/fhir/metadata"),
        "http://localhost:8080/fhir"
    );
    assert_eq!(
        base("example.org", "/ctx/fhir/metadata"),
        "http://example.org/ctx/fhir"
    );
    assert_eq!(base("host", "/fhir/fhir/metadata"), "http://host/fhir");
    assert_eq!(base("host", "/a/fhir/fhir/metadata"), "http://host/a/fhir");
    assert_eq!(
        base("host", "/ctx;x=1/fhir/metadata"),
        "http://host/ctx;x=1/fhir"
    );
    assert_eq!(base("host", "/fhir"), "http://host/fhir");
    // the servlet path not in the raw URL: Java cuts at `-1 + 5`
    assert_eq!(base("host", "/f%68ir/metadata"), "http");
    // forwarded headers are not read
    let h = headers(&[("x-forwarded-host", "ext.example"), ("forwarded", "host=x")]);
    assert_eq!(
        AddressStrategy::IncomingRequest
            .determine(&servlet("fhir.test", "/fhir/metadata"), None, &h)
            .unwrap(),
        "http://fhir.test/fhir"
    );
}

// covers: server.address.002, server.address.005
#[test]
fn the_hardcoded_strategy_is_the_value_as_bound() {
    let h = headers(&[("x-forwarded-host", "ext.example")]);
    for value in ["http://fhir.example.org/fhir/", "not a url"] {
        let s = AddressStrategy::Hardcoded(value.to_owned());
        assert_eq!(
            s.determine(&servlet("localhost:8080", "/fhir/metadata"), None, &h)
                .unwrap(),
            value
        );
    }
    assert_eq!(
        server_base_for_request("http://fhir.example.org/fhir/"),
        "http://fhir.example.org/fhir"
    );
    assert_eq!(server_base_for_request("a//"), "a/");
}

fn apache(https: bool, pairs: &[(&str, &str)]) -> Result<String, AddressError> {
    let mut all = vec![("host", "localhost:8080")];
    all.extend_from_slice(pairs);
    let h = headers(&all);
    let uri: Uri = "/fhir/metadata?_pretty=false".parse().unwrap();
    AddressStrategy::ApacheProxy { https }.determine(
        &ServletRequest::new(&h, &uri, None),
        Some("_pretty=false"),
        &h,
    )
}

// covers: server.address.003, server.address.004
#[test]
fn the_forwarded_header_strategy_adapts_the_request_url() {
    let ok = |https: bool, pairs: &[(&str, &str)]| apache(https, pairs).unwrap();
    assert_eq!(ok(false, &[]), "http://localhost:8080/fhir");
    assert_eq!(
        ok(false, &[("x-forwarded-host", "ext.example")]),
        "http://ext.example/fhir"
    );
    assert_eq!(
        ok(false, &[("x-forwarded-host", "ext.example:9000")]),
        "http://ext.example:9000/fhir"
    );
    assert_eq!(
        ok(
            false,
            &[
                ("x-forwarded-host", "ext.example"),
                ("x-forwarded-proto", "https"),
                ("x-forwarded-port", "8443"),
            ]
        ),
        "https://ext.example:8443/fhir"
    );
    assert_eq!(
        ok(
            false,
            &[
                ("x-forwarded-host", "ext.example"),
                ("x-forwarded-prefix", "/proxy")
            ]
        ),
        "http://ext.example/proxy"
    );
    assert_eq!(
        ok(true, &[("x-forwarded-host", "ext.example")]),
        "https://ext.example/fhir"
    );
    assert_eq!(
        ok(
            false,
            &[(
                "forwarded",
                "for=1.2.3.4;proto=https;host=fwd.example:7443, proto=http;host=second.example"
            )]
        ),
        "https://fwd.example:7443/fhir"
    );
    // X-Forwarded-Host without X-Forwarded-Proto: the flag decides, X-Forwarded-Ssl too
    assert_eq!(
        ok(
            false,
            &[
                ("x-forwarded-ssl", "on"),
                ("x-forwarded-host", "ext.example")
            ]
        ),
        "http://ext.example/fhir"
    );
    // the scheme from X-Forwarded-Ssl clears the port
    assert_eq!(
        ok(false, &[("x-forwarded-ssl", "on")]),
        "https://localhost/fhir"
    );
    // the first of several values; the default port of the scheme dropped
    assert_eq!(
        ok(
            false,
            &[
                ("x-forwarded-host", "a.example, b.example"),
                ("x-forwarded-proto", "https"),
                ("x-forwarded-port", "443")
            ]
        ),
        "https://a.example/fhir"
    );
    assert_eq!(
        ok(false, &[("x-forwarded-prefix", "proxy//x")]),
        "http://localhost:8080/proxy/x"
    );
    assert_eq!(
        ok(false, &[("x-forwarded-prefix", "")]),
        "http://localhost:8080"
    );
}

// covers: server.address.006
#[test]
fn an_unreadable_forwarded_port_fails() {
    let message = |pairs: &[(&str, &str)]| apache(false, pairs).unwrap_err().0;
    assert_eq!(
        message(&[("x-forwarded-port", "abc")]),
        "Failed to parse a port from \"forwarded\"-type headers. If not behind a trusted proxy, consider using ForwardedHeaderFilter with removeOnly=true. Request headers: [host:\"localhost:8080\", x-forwarded-port:\"abc\"]"
    );
    assert_eq!(
        message(&[("forwarded", "host=ext.example:abc")]),
        "Failed to parse a port from \"forwarded\"-type headers. If not behind a trusted proxy, consider using ForwardedHeaderFilter with removeOnly=true. Request headers: [host:\"localhost:8080\", forwarded:\"host=ext.example:abc\"]"
    );
    assert!(message(&[("x-forwarded-host", "ext.example:")]).starts_with("Failed to parse a port"));
    assert_eq!(
        message(&[("x-forwarded-host", "a:b:c")]),
        "Invalid IPv4 address: a:b:c"
    );
    assert_eq!(message(&[("x-forwarded-port", "-5")]), "Port must be >= -1");
    assert_eq!(
        message(&[("x-forwarded-proto", ",")]),
        "Index 0 out of bounds for length 0"
    );
    // several values of one header; the content type given the request's encoding, last
    assert!(
        message(&[
            ("content-type", "application/fhir+json"),
            ("x-forwarded-port", "x"),
            ("x-forwarded-port", "y"),
        ])
        .ends_with(
            "Request headers: [host:\"localhost:8080\", x-forwarded-port:\"x\", \"y\", Content-Type:\"application/fhir+json;charset=UTF-8\"]"
        )
    );
}

fn valve(yaml: &[(&str, &str)], platform: Option<CloudPlatform>) -> Option<RemoteIpValve> {
    let server = crate::start::tests_support::server_settings(yaml);
    RemoteIpValve::configured(&server, || Ok::<_, ()>(platform)).unwrap()
}

// covers: server.address.007
#[test]
fn the_valve_is_installed_as_spring_boot_decides() {
    let k8s = Some(CloudPlatform::Kubernetes);
    assert!(valve(&[], None).is_none());
    assert!(valve(&[], k8s).is_some());
    assert!(valve(&[], Some(CloudPlatform::Heroku)).is_some());
    assert!(valve(&[], Some(CloudPlatform::None)).is_none());
    assert!(
        valve(
            &[("server.tomcat.remoteip.remote-ip-header", "x-real-ip")],
            None
        )
        .is_some()
    );
    assert!(
        valve(
            &[(
                "server.tomcat.remoteip.protocol-header",
                "X-Forwarded-Proto"
            )],
            None
        )
        .is_some()
    );
    assert!(valve(&[("server.tomcat.remoteip.remote-ip-header", " ")], None).is_none());
    assert!(valve(&[("server.forward-headers-strategy", "native")], None).is_some());
    assert!(valve(&[("server.forward-headers-strategy", "none")], k8s).is_none());
    assert!(
        valve(
            &[
                ("server.forward-headers-strategy", "none"),
                (
                    "server.tomcat.remoteip.protocol-header",
                    "X-Forwarded-Proto"
                ),
            ],
            None
        )
        .is_some()
    );
    // the platform is not asked when a key decides
    let server = crate::start::tests_support::server_settings(&[(
        "server.forward-headers-strategy",
        "native",
    )]);
    assert!(
        RemoteIpValve::configured(&server, || Err::<Option<CloudPlatform>, _>("asked"))
            .unwrap()
            .is_some()
    );
    let server = crate::start::tests_support::server_settings(&[]);
    assert_eq!(
        RemoteIpValve::configured(&server, || Err::<Option<CloudPlatform>, _>("asked"))
            .unwrap_err(),
        "asked"
    );
}

fn through(
    valve: &RemoteIpValve,
    client: &str,
    pairs: &[(&str, &str)],
) -> (ServletRequest, Vec<(String, String)>) {
    let mut all = vec![("host", "localhost:8080")];
    all.extend_from_slice(pairs);
    let mut h = headers(&all);
    let uri: Uri = "/fhir/metadata".parse().unwrap();
    let c = Connection {
        remote: std::net::SocketAddr::new(client.parse().unwrap(), 40000),
        local: "127.0.0.1:8080".parse().unwrap(),
    };
    let mut s = ServletRequest::new(&h, &uri, Some(&c));
    valve.apply(&mut s, &mut h);
    (s, names(&h))
}

fn xff() -> RemoteIpValve {
    valve(
        &[("server.tomcat.remoteip.remote-ip-header", "X-Forwarded-For")],
        None,
    )
    .unwrap()
}

// covers: server.address.008
#[test]
fn the_valve_rewrites_scheme_port_and_server_name() {
    let v = xff();
    let (s, _) = through(
        &v,
        "127.0.0.1",
        &[
            ("x-forwarded-proto", "https"),
            ("x-forwarded-host", "ext.example"),
        ],
    );
    assert_eq!(s.request_url(), "https://ext.example/fhir/metadata");
    assert!(s.secure);
    let (s, _) = through(
        &v,
        "127.0.0.1",
        &[
            ("x-forwarded-proto", "https"),
            ("x-forwarded-host", "ext.example"),
            ("x-forwarded-port", "8443"),
        ],
    );
    assert_eq!(s.request_url(), "https://ext.example:8443/fhir/metadata");
    // the port alone changes nothing; the host's port is dropped
    let (s, _) = through(&v, "127.0.0.1", &[("x-forwarded-port", "8443")]);
    assert_eq!(s.request_url(), "http://localhost:8080/fhir/metadata");
    let (s, _) = through(&v, "127.0.0.1", &[("x-forwarded-host", "ext.example:9000")]);
    assert_eq!(s.request_url(), "http://ext.example:8080/fhir/metadata");
    // every part must be the https value, ignoring case
    let (s, _) = through(
        &v,
        "127.0.0.1",
        &[
            ("x-forwarded-proto", "HTTPS,https"),
            ("x-forwarded-host", "ext.example"),
        ],
    );
    assert_eq!(s.request_url(), "https://ext.example/fhir/metadata");
    let (s, _) = through(&v, "127.0.0.1", &[("x-forwarded-proto", "https, http")]);
    assert_eq!(s.request_url(), "http://localhost/fhir/metadata");
    // an unparsable host leaves the server name
    let (s, _) = through(&v, "127.0.0.1", &[("x-forwarded-host", "a_b")]);
    assert_eq!(s.server_name, "localhost");
    let (s, _) = through(&v, "::1", &[("x-forwarded-host", "[::2]:7")]);
    assert_eq!(s.server_name, "[::2]");
}

// covers: server.address.008
#[test]
fn the_valve_rewrites_the_remote_address_and_the_proxy_headers() {
    let v = xff();
    let (s, h) = through(
        &v,
        "127.0.0.1",
        &[("x-forwarded-for", "203.0.113.9, 198.51.100.7, 10.0.0.1")],
    );
    assert_eq!(s.remote_addr, "198.51.100.7");
    assert_eq!(
        h,
        [
            ("host".to_owned(), "localhost:8080".to_owned()),
            ("x-forwarded-for".to_owned(), "203.0.113.9".to_owned()),
        ]
    );
    let (s, h) = through(
        &v,
        "127.0.0.1",
        &[
            ("x-forwarded-for", "203.0.113.9"),
            ("x-forwarded-for", "10.0.0.5 ,10.0.0.6"),
        ],
    );
    assert_eq!(s.remote_addr, "203.0.113.9");
    assert_eq!(h, [("host".to_owned(), "localhost:8080".to_owned())]);
    // rewritten without spaces
    let (_, h) = through(
        &v,
        "127.0.0.1",
        &[("x-forwarded-for", "1.1.1.1,  2.2.2.2 , 3.3.3.3")],
    );
    assert_eq!(h[1].1, "1.1.1.1,2.2.2.2");
    // internal proxies narrowed: the client is not trusted
    let narrowed = valve(
        &[
            ("server.tomcat.remoteip.remote-ip-header", "X-Forwarded-For"),
            (
                "server.tomcat.remoteip.internal-proxies",
                "192\\.168\\.0\\.1",
            ),
        ],
        None,
    )
    .unwrap();
    let (s, h) = through(
        &narrowed,
        "127.0.0.1",
        &[
            ("x-forwarded-proto", "https"),
            ("x-forwarded-for", "203.0.113.9"),
        ],
    );
    assert_eq!(s.remote_addr, "127.0.0.1");
    assert_eq!(s.request_url(), "http://localhost:8080/fhir/metadata");
    assert_eq!(h[2].1, "203.0.113.9");
    // a trusted client: X-Forwarded-By lists the trusted hops, then the client
    let trusted = |proxies: &str| {
        valve(
            &[
                ("server.tomcat.remoteip.remote-ip-header", "X-Forwarded-For"),
                ("server.tomcat.remoteip.internal-proxies", "10\\.9\\.9\\.9"),
                ("server.tomcat.remoteip.trusted-proxies", proxies),
            ],
            None,
        )
        .unwrap()
    };
    let (s, h) = through(
        &trusted("127\\.0\\.0\\.1"),
        "127.0.0.1",
        &[("x-forwarded-for", "203.0.113.9")],
    );
    assert_eq!(s.remote_addr, "203.0.113.9");
    assert_eq!(
        h,
        [
            ("host".to_owned(), "localhost:8080".to_owned()),
            ("x-forwarded-by".to_owned(), "127.0.0.1".to_owned()),
        ]
    );
    let (s, h) = through(
        &trusted("127\\.0\\.0\\.1|198\\.51\\.100\\.7"),
        "127.0.0.1",
        &[("x-forwarded-for", "203.0.113.9, 198.51.100.7")],
    );
    assert_eq!(s.remote_addr, "203.0.113.9");
    assert_eq!(h[1].1, "198.51.100.7,127.0.0.1");
    // every address an internal proxy: the leftmost is the client, the header removed
    let (s, h) = through(
        &v,
        "127.0.0.1",
        &[("x-forwarded-for", "10.0.0.1, 10.0.0.2")],
    );
    assert_eq!(s.remote_addr, "10.0.0.1");
    assert_eq!(h.len(), 1);
}

// covers: server.address.009
#[test]
fn a_client_outside_the_proxies_is_left_as_it_is() {
    let v = valve(
        &[
            ("server.tomcat.remoteip.remote-ip-header", "X-Forwarded-For"),
            ("server.tomcat.remoteip.internal-proxies", "10\\.9\\.9\\.9"),
        ],
        None,
    )
    .unwrap();
    let pairs = [
        ("x-forwarded-proto", "https"),
        ("x-forwarded-host", "ext.example"),
        ("x-forwarded-for", "203.0.113.9"),
    ];
    let (s, h) = through(&v, "127.0.0.1", &pairs);
    assert_eq!(s.request_url(), "http://localhost:8080/fhir/metadata");
    assert_eq!(s.remote_addr, "127.0.0.1");
    assert_eq!(h.len(), 4);
}

// covers: server.address.008
#[test]
fn the_default_internal_proxies_are_tomcats() {
    let p = proxies_pattern(DEFAULT_INTERNAL_PROXIES).unwrap();
    for internal in [
        "10.0.0.1",
        "192.168.1.1",
        "169.254.0.1",
        "127.0.0.1",
        "100.64.0.1",
        "100.127.255.255",
        "172.16.0.1",
        "172.31.0.1",
        "0:0:0:0:0:0:0:1",
        "::1",
        "fe80:0:0:0:0:0:0:1",
        "fd12:3456:0:0:0:0:0:1",
    ] {
        assert!(p.is_match(internal), "{internal}");
    }
    for external in [
        "203.0.113.9",
        "100.128.0.1",
        "172.32.0.1",
        "8.8.8.8",
        "2001:db8::1",
        "x10.0.0.1",
    ] {
        assert!(!p.is_match(external), "{external}");
    }
    assert_eq!(
        java_regex(r"f[cd]\p{XDigit}{2}+:.*"),
        "f[cd][0-9a-fA-F]{2}:.*"
    );
    assert_eq!(java_regex(r"a++b*+c?+"), "a+b*c?");
    assert_eq!(java_regex(r"[\p{XDigit}:]+"), "[0-9a-fA-F:]+");
    assert!(proxies_pattern("").is_none());
}

#[test]
fn addresses_are_written_as_java_writes_them() {
    assert_eq!(host_address("127.0.0.1".parse().unwrap()), "127.0.0.1");
    assert_eq!(host_address("::1".parse().unwrap()), "0:0:0:0:0:0:0:1");
    assert_eq!(host_address("::ffff:10.0.0.1".parse().unwrap()), "10.0.0.1");
    assert_eq!(
        host_address("2001:db8::0a:1".parse().unwrap()),
        "2001:db8:0:0:0:0:a:1"
    );
}
