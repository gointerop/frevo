//! Listener scenarios graded by integration tests of `frevo` rather than by a recorded case:
//! keep-alive and HTTP/1.0 (server.listen.010), the bootstrap port variable
//! (server.listen.012), nothing listening before every check passed (server.start.021).

mod common;

use common::wire::{self, read_response};
use common::{Frevo, Launch, Started, free_port};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

fn packaged() -> Frevo {
    Frevo::listening(&Launch {
        port: Some(free_port()),
        ..Default::default()
    })
}

// covers: server.listen.010
#[test]
fn http11_keep_alive_answers_each_request_on_one_connection() {
    let f = packaged();
    let s = TcpStream::connect(("127.0.0.1", f.port.unwrap())).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    // three requests on one connection: the CapabilityStatement, a routing error, again
    for target in ["/fhir/metadata", "/fhir/Foo/$a/$b", "/fhir/metadata"] {
        (&s).write_all(&wire::build(&json!({"method": "GET", "target": target})))
            .unwrap();
        let r =
            read_response(s.try_clone().unwrap(), "GET").expect("an answer on the same connection");
        let want = if target == "/fhir/metadata" { 200 } else { 400 };
        assert_eq!(r.status, want, "{target} on a kept-alive connection");
        assert!(
            r.header("content-type")
                .unwrap_or("")
                .starts_with("application/fhir+json"),
            "{target}: a FHIR answer"
        );
        assert!(
            r.header("x-powered-by").is_some(),
            "{target}: server.header.001"
        );
        if r.header("connection")
            .map(|c| c.eq_ignore_ascii_case("close"))
            .unwrap_or(false)
        {
            // HAPI closes after an error (Connection: close); then the next request needs a new
            // connection, which the test cannot send on this one
            break;
        }
    }
}

// covers: server.listen.010
#[test]
fn http10_is_answered_without_chunked_framing() {
    let f = packaged();
    let (r, _) =
        f.exchange(&json!({"method": "GET", "target": "/fhir/metadata", "version": "HTTP/1.0"}));
    assert_eq!(r.status, 200);
    assert!(
        !r.header("transfer-encoding")
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("chunked"),
        "HTTP/1.0 has no chunked framing"
    );
    let cs: serde_json::Value = serde_json::from_slice(&r.compared_body()).expect("a JSON body");
    assert_eq!(cs["resourceType"], "CapabilityStatement");
}

// covers: server.listen.010
#[test]
fn http2_is_not_offered() {
    let f = packaged();
    let mut s = TcpStream::connect(("127.0.0.1", f.port.unwrap())).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    // HTTP/2 prior knowledge: an HTTP/2 server answers with a SETTINGS frame
    s.write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n").unwrap();
    let mut buf = [0u8; 9];
    let n = s.read(&mut buf).unwrap_or(0);
    assert!(
        !(n == 9 && buf[3] == 0x04),
        "frevo answered the HTTP/2 preface with a SETTINGS frame"
    );
    // and the listener speaks HTTP/1.1 (the packaged metadata answer)
    let (r, _) = f.exchange(&json!({"method": "GET", "target": "/fhir/metadata"}));
    assert_eq!(r.status, 200);
    assert!(
        r.header("x-powered-by").is_some(),
        "the FHIR server answers"
    );
}

// covers: server.listen.012
#[test]
fn frevo_port_has_no_effect() {
    let port = free_port();
    let bootstrap = free_port();
    let f = Frevo::listening(&Launch {
        port: Some(port),
        env: vec![("FREVO_PORT".into(), bootstrap.to_string())],
        ..Default::default()
    });
    assert!(
        TcpStream::connect(("127.0.0.1", bootstrap)).is_err(),
        "FREVO_PORT={bootstrap} opened a listener"
    );
    let (r, _) = f.exchange(&json!({"method": "GET", "target": "/healthz"}));
    assert_eq!(r.status, 404, "/healthz is gone (server.listen.003)");
}

// covers: server.listen.012
#[test]
fn the_default_port_is_8080_from_the_packaged_configuration() {
    let _lock = common::PortLock::take();
    assert!(
        TcpListener::bind("0.0.0.0:8080").is_ok(),
        "port 8080 is taken by something other than these tests; the default port cannot be observed"
    );
    let l = Launch {
        env: vec![("FREVO_PORT".into(), free_port().to_string())],
        ..Default::default()
    };
    let _f = match Frevo::start(&l, Duration::from_secs(5)) {
        Started::Running(f) => f,
        Started::Listening(_) => unreachable!("no port to watch"),
        Started::Exited { status, stdout, .. } => {
            panic!("frevo exited with {status}:\n{}", stdout.join("\n"))
        }
    };
    let r = wire::send(8080, &json!({"method": "GET", "target": "/fhir/metadata"}));
    assert_eq!(r.status, 200, "server.port defaults to 8080: {:?}", r.error);
    assert!(
        r.header("x-powered-by").is_some(),
        "the FHIR server answers on 8080"
    );
}

// covers: server.start.021
#[test]
fn nothing_listens_when_a_start_up_check_fails() {
    // server.start.012's failure (a custom interceptor class): the port stays free throughout.
    let dir = std::env::temp_dir().join(format!("frevo-start-021-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(
        dir.join("config/application.yaml"),
        "hapi.fhir.custom_interceptor_classes: a.B\n",
    )
    .unwrap();
    let port = free_port();
    let l = Launch {
        files: Some(dir.clone()),
        port: Some(port),
        ..Default::default()
    };
    // watch the port while frevo starts and fails
    let watcher = std::thread::spawn(move || {
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < until {
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    });
    match Frevo::start(&l, Duration::from_secs(10)) {
        Started::Exited { status, stdout, .. } => {
            assert_eq!(status, 1, "the F-1 failure exits 1");
            assert!(
                stdout
                    .iter()
                    .any(|l| l.ends_with("Caused by: java.lang.ClassNotFoundException: a.B")),
                "frevo exited, but not with server.start.012's failure:\n{}",
                stdout.join("\n")
            );
        }
        Started::Listening(_) | Started::Running(_) => {
            panic!("frevo did not fail to start with a custom interceptor class (server.start.012)")
        }
    }
    assert!(
        !watcher.join().unwrap(),
        "a socket was bound before the start-up checks failed"
    );
}

// covers: server.start.021
#[test]
fn metadata_is_answered_once_every_check_passes_without_a_database() {
    let f = packaged();
    let (r, _) = f.exchange(&json!({"method": "GET", "target": "/fhir/metadata"}));
    assert_eq!(r.status, 200);
    let cs: serde_json::Value = serde_json::from_slice(&r.compared_body()).expect("JSON");
    assert_eq!(
        cs["software"]["name"], "Frevo",
        "DEV-0040: the CapabilityStatement names Frevo"
    );
    assert!(
        r.header("x-request-id").is_some(),
        "the pipeline answered (server.header.002)"
    );
}
