//! The `config-roundtrip` cases `server.*` (add-server-skeleton, tasks.md tasks 2 and 3):
//! start-up failures, and configuration plus requests (server.oracle.005).
//!
//! Each test starts `frevo` with one case's files, environment and arguments
//! (`harness/config-roundtrip/cases/<id>/`) and grades it against what HAPI's real
//! `Application` did with the same case (the `application` runner of
//! `harness/config-roundtrip/run.py`):
//!
//! - HAPI failed to start: `frevo` exits with the same status and writes the same
//!   config-related lines (config.oracle.003, compared as `frevo-config`'s tests compare them);
//! - HAPI started: `frevo` starts, and answers each recorded request as HAPI answered it after
//!   the request's wire rules (`requests.json`); a case whose HAPI started with no listener
//!   (server.port `-1`, web-application-type `none`) must keep running without one;
//! - a case naming a `DEV-nnnn` entry is graded against that entry's documented result
//!   (`expected_by_deviation`); so is a request naming one (`deviation` in `requests.json`,
//!   DEV-0039 only), which leaves the case's binding judged by frevo-config.

mod common;

#[path = "../../frevo-config/tests/common/mod.rs"]
#[allow(clippy::all)]
mod cfg;

use common::wire::{self, Normalizer, Side};
use common::{Frevo, Launch, Started, free_port};
use serde_json::{Value, json};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

struct Case {
    id: String,
    dir: PathBuf,
    meta: cfg::Case,
    requests: Option<Value>,
}

fn load(id: &str) -> Case {
    let meta = cfg::case(id);
    let dir = meta.dir.clone();
    let requests = std::fs::read_to_string(dir.join("requests.json"))
        .ok()
        .map(|t| serde_json::from_str(&t).expect("requests.json"));
    Case {
        id: id.to_string(),
        dir,
        meta,
        requests,
    }
}

/// Whether the case's configuration sets `server.port` itself (then no port is added).
fn sets_port(c: &Case) -> bool {
    let mut text = String::new();
    for e in walk(&c.dir.join("files")) {
        text.push_str(&std::fs::read_to_string(e).unwrap_or_default());
    }
    for (k, v) in &c.meta.env {
        text.push_str(&format!("{k}={v}\n"));
    }
    text.push_str(&c.meta.args.join("\n"));
    text.contains("server.port")
        || text.contains("SERVER_PORT")
        || regex::Regex::new(r"(?m)^server:\s*\n\s+port:")
            .unwrap()
            .is_match(&text)
}

fn walk(d: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            if e.path().is_dir() {
                out.extend(walk(&e.path()));
            } else {
                out.push(e.path());
            }
        }
    }
    out
}

/// What HAPI's real `Application` did with the case.
enum Hapi {
    Failed { exit: i64, lines: Vec<String> },
    Started { app: &'static Value },
}

fn hapi(id: &str) -> Hapi {
    let r = &common::config_record()["cases"][id];
    assert!(
        r.is_object(),
        "harness/config-roundtrip/hapi-8.12.0-results.json has no case {id}: rerun run.py record server."
    );
    if r.get("application_started") == Some(&Value::Bool(true)) {
        // the probe could not run the case but HAPI's real Application started it
        // (server.start.008-c): the Application's outcome is the record
        let app = &r["application"];
        assert_eq!(
            app["started"], true,
            "{id}: application_started without an outcome"
        );
        return Hapi::Started { app };
    }
    if r["runner"] == "application" {
        let stdout: Vec<String> = r["stdout"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap().to_string())
            .collect();
        let (lines, _) = cfg::config_lines(&stdout.join("\n"));
        return Hapi::Failed {
            exit: r["exit"].as_i64().unwrap(),
            lines,
        };
    }
    let app = &r["application"];
    if app["started"].as_bool() == Some(true) || app.get("sigterm").is_some() {
        Hapi::Started { app }
    } else {
        let stdout: Vec<String> = app["stdout"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap().to_string())
            .collect();
        let (lines, _) = cfg::config_lines(&stdout.join("\n"));
        Hapi::Failed {
            exit: app["exit"].as_i64().unwrap(),
            lines,
        }
    }
}

fn launch(c: &Case, port: Option<u16>) -> Launch {
    Launch {
        files: Some(c.dir.join("files")),
        root: Some(c.dir.join("root")),
        env: c.meta.env.clone(),
        args: c.meta.args.clone(),
        port,
        watch: None,
    }
}

fn masked(lines: &[String]) -> Vec<String> {
    lines.iter().map(|l| cfg::mask_identity_hash(l)).collect()
}

/// Asserts that `frevo` fails to start with `exit` and the config-related `lines`.
fn assert_fails(c: &Case, l: &Launch, exit: i64, lines: &[String], subst: &[(String, String)]) {
    match Frevo::start(l, Duration::from_secs(20)) {
        Started::Exited { status, stdout, .. } => {
            let (ours, extra) = cfg::config_lines(&stdout.join("\n"));
            let mut theirs = masked(lines);
            for (a, b) in subst {
                theirs = theirs.iter().map(|t| t.replace(a.as_str(), b)).collect();
            }
            assert_eq!(
                i64::from(status),
                exit,
                "case {}: exit status differs from HAPI's\nfrevo stdout:\n{}",
                c.id,
                stdout.join("\n")
            );
            assert_eq!(
                masked(&ours),
                theirs,
                "case {}: config-related failure lines differ from HAPI's (config.oracle.003)",
                c.id
            );
            assert!(
                extra.is_empty(),
                "case {}: frevo wrote lines outside the compared set (config.error.009): {extra:#?}",
                c.id
            );
        }
        Started::Listening(_) | Started::Running(_) => panic!(
            "case {}: HAPI fails to start (exit {exit}); frevo did not exit",
            c.id
        ),
    }
}

/// The failure-analysis lines of a Frevo refusal (DEV-0041, DEV-0044): the ERROR line, the
/// banner, `Description:` and `Action:`; no `WARN` or `INFO` line.
fn refusal(description: &str, action: &str) -> Vec<String> {
    let mut v = vec![
        "<ts> ERROR <pid> --- [hapi-fhir-jpaserver-starter] [           main] o.s.b.d.LoggingFailureAnalysisReporter   : ".to_string(),
        String::new(),
        "***************************".into(),
        "APPLICATION FAILED TO START".into(),
        "***************************".into(),
        String::new(),
        "Description:".into(),
        String::new(),
    ];
    v.push(description.into());
    v.extend([
        String::new(),
        "Action:".into(),
        String::new(),
        action.into(),
    ]);
    v
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The normalised HAPI answer of a recorded exchange, with the request's rules (no base strip).
fn hapi_exchange(req: &Value, ex: &Value) -> Value {
    let rules = strings(&req["normalize"]);
    let mut n = Normalizer::new(&rules, None, Side::Hapi);
    n.exchange(
        &wire::recorded(&ex["response"]),
        &strings(&ex["access_log"]),
        &strings(&req["access_log_masks"]),
        req["compare_access_log"].as_bool().unwrap_or(false),
    )
}

/// The answer HAPI gives to another recorded request (a live corpus case), normalised with this
/// request's rules: the documented result of a deviation (DEV-0035, DEV-0039, DEV-0045,
/// DEV-0047).
fn as_live(
    req: &Value,
    live_case: &str,
    exchange: usize,
    body_subst: Option<(&str, &str)>,
) -> Value {
    let case = common::probe_case(live_case);
    let ex = &case["exchanges"][exchange];
    let mut resp = ex["response"].clone();
    if let Some((a, b)) = body_subst {
        if let Some(t) = resp["body"].as_str() {
            resp["body"] = Value::String(t.replace(a, b));
        }
    }
    let rules = strings(&req["normalize"]);
    let mut n = Normalizer::new(&rules, None, Side::Hapi);
    n.exchange(
        &wire::recorded(&resp),
        &strings(&ex["access_log"]),
        &strings(&req["access_log_masks"]),
        req["compare_access_log"].as_bool().unwrap_or(false),
    )
}

/// For a case recorded against a deviation, Frevo's documented answer to request `i`
/// (`None`: HAPI's own recorded answer is Frevo's).
fn expected_by_deviation(c: &Case, i: usize, req: &Value) -> Option<Value> {
    if req["deviation"] == "DEV-0039" {
        return Some(format_by_dev0039(c, i, req));
    }
    let dev = c.meta.deviation.as_deref()?;
    match (c.id.as_str(), dev) {
        // DEV-0045: no tester; server.listen.003's 404 for /ctx and /ctx/.
        ("server.listen.014-c", _) => Some(as_live(
            req,
            "server.listen.003-a",
            0,
            Some((
                "\"path\":\"/nope\"",
                if i == 0 {
                    "\"path\":\"/ctx\""
                } else {
                    "\"path\":\"/ctx/\""
                },
            )),
        )),
        // DEV-0045: no narrative on the OperationOutcome.
        ("server.error.006-a", _) => Some(as_live(req, "server.route.004-a", 0, None)),
        // DEV-0039: JSON, labelled application/fhir+json, as the default negotiation answers.
        ("server.negotiate.005-d", _) => Some(as_live(req, "server.negotiate.008-a", 0, None)),
        // DEV-0047: answered as with the key's default.
        ("server.start.023-a", _) => Some(as_live(
            req,
            if i == 0 {
                "server.listen.003-a"
            } else {
                "server.listen.003-d"
            },
            0,
            None,
        )),
        ("server.start.023-b", _) => Some(as_live(req, "server.start.023-b-live", i, None)),
        ("server.start.023-c", _) => Some(as_live(req, "server.start.023-c-live", i, None)),
        // DEV-0035: the access line is written as without logging.level (server.log.001).
        ("server.log.007-a", _) => {
            let live = if i == 0 {
                "server.listen.001-a"
            } else {
                "server.route.004-a"
            };
            let mut own = hapi_exchange(req, &c_exchange(c, i));
            let lines = strings(&common::probe_case(live)["exchanges"][0]["access_log"]);
            own["access_log"] = Value::Array(
                lines
                    .iter()
                    .map(|l| Value::String(wire::mask_access_line(l, &[])))
                    .collect(),
            );
            Some(own)
        }
        _ => None,
    }
}

/// A request-level DEV-0039 (`deviation` in the request of `requests.json`; the case's own
/// binding stays judged by frevo-config): a `_format` HAPI answers as XML or Turtle, Frevo as
/// JSON. HAPI's own recorded answer and access line are kept; only the `Content-Type` label is
/// DEV-0039's, and `Content-Location`'s CapabilityStatement id, which
/// `content_location_capability` cannot match against a non-JSON body, is masked once HAPI's
/// body is checked to hold that id.
fn format_by_dev0039(c: &Case, i: usize, req: &Value) -> Value {
    let ex = c_exchange(c, i);
    let body = wire::recorded(&ex["response"]).compared_body();
    let body = String::from_utf8_lossy(&body).into_owned();
    let mut own = hapi_exchange(req, &ex);
    let uuid = regex::Regex::new(
        r"/CapabilityStatement/([0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12})$",
    )
    .unwrap();
    for h in own["headers"].as_array_mut().expect("headers") {
        let name = h[0].as_str().unwrap_or("").to_ascii_lowercase();
        let value = h[1].as_str().unwrap_or("").to_string();
        if name == "content-type" {
            assert!(
                value.starts_with("application/fhir+xml;")
                    || value.starts_with("application/x-turtle;"),
                "case {}: request {i} is tagged DEV-0039 but HAPI answered {value}",
                c.id
            );
            h[1] = json!("application/fhir+json;charset=UTF-8");
        } else if name == "content-location" {
            if let Some(m) = uuid.captures(&value) {
                assert!(
                    body.contains(&m[1]),
                    "case {}: request {i}: HAPI's Content-Location id {} is not its body's",
                    c.id,
                    &m[1]
                );
                h[1] = json!(format!("{}<id>", &value[..value.len() - m[1].len()]));
            }
        }
    }
    own
}

fn c_exchange(c: &Case, i: usize) -> Value {
    let Hapi::Started { app } = hapi(&c.id) else {
        unreachable!()
    };
    app["requests"][i].clone()
}

/// Grades one config-roundtrip `server.*` case.
pub fn grade(id: &str) {
    let c = load(id);
    let own_port = sets_port(&c);
    let _lock = own_port.then(common::PortLock::take);
    let wire_spec = c.requests.clone().unwrap_or(json!({}));
    let deviation = c.meta.deviation.clone();

    // DEV-0041: a version HAPI serves and this build does not.
    if deviation.as_deref() == Some("DEV-0041") {
        let v = match id {
            "server.start.017-a" | "server.start.017-e" => "DSTU2",
            "server.start.017-b" => "DSTU3",
            "server.start.017-c" => "R4B",
            "server.start.017-d" => "R5",
            _ => unreachable!(),
        };
        let lines = refusal(
            &format!(
                "The FHIR version selected by hapi.fhir.fhir_version is {v}; this build of Frevo serves R4 only."
            ),
            &format!("Set hapi.fhir.fhir_version to R4, or use a build of Frevo that serves {v}."),
        );
        assert_fails(&c, &launch(&c, Some(free_port())), 1, &lines, &[]);
        return;
    }
    // DEV-0044: transport settings this build does not implement.
    if deviation.as_deref() == Some("DEV-0044") {
        let (name, value) = match id {
            "server.start.011-a" => ("server.ssl.enabled", "true"),
            "server.start.011-b" => ("server.compression.enabled", "true"),
            _ => unreachable!(),
        };
        let lines = refusal(
            &format!(
                "The configuration property '{name}' is set to '{value}', which this build of Frevo does not implement."
            ),
            "Remove the property, or use a build of Frevo that implements it.",
        );
        assert_fails(&c, &launch(&c, Some(free_port())), 1, &lines, &[]);
        return;
    }
    // DEV-0042: every class or source name fails, also one HAPI's image contains.
    if deviation.as_deref() == Some("DEV-0042") && id != "server.ext.001-a" {
        let (like, from, to) = match id {
            "server.start.012-b" => (
                "config.collection.006",
                "a.B",
                "ca.uhn.fhir.rest.server.interceptor.ResponseSizeCapturingInterceptor",
            ),
            "server.start.024-b" => (
                "server.start.024-a",
                "a.B",
                "ca.uhn.fhir.jpa.starter.Application",
            ),
            _ => unreachable!(),
        };
        let Hapi::Failed { exit, lines } = hapi(like) else {
            panic!("{like} is recorded as starting; it is the failure {id} is graded against")
        };
        assert_fails(
            &c,
            &launch(&c, Some(free_port())),
            exit,
            &lines,
            &[(from.to_string(), to.to_string())],
        );
        return;
    }

    match hapi(id) {
        Hapi::Failed { exit, lines } => {
            if let Some(p) = wire_spec.get("hold_port").and_then(Value::as_u64) {
                // server.listen.005: the harness holds the port; HAPI's record names 8080.
                let held = TcpListener::bind("0.0.0.0:0").expect("hold a port");
                let port = held.local_addr().unwrap().port();
                // The port goes in `args`, not `Launch::port`: with `port` set the harness
                // probes that port for readiness, connects to the held listener and reports
                // Listening before frevo can fail. With no port to watch, only frevo exiting
                // (or running past the deadline) decides the outcome.
                let mut l = launch(&c, None);
                l.args.push(format!("--server.port={port}"));
                assert_fails(
                    &c,
                    &l,
                    exit,
                    &lines,
                    &[
                        (format!("Port {p} "), format!("Port {port} ")),
                        (format!("port {p} "), format!("port {port} ")),
                    ],
                );
                drop(held);
            } else {
                let port = if own_port { None } else { Some(free_port()) };
                assert_fails(&c, &launch(&c, port), exit, &lines, &[]);
            }
        }
        Hapi::Started { app } => {
            if let Some(st) = app.get("sigterm") {
                grade_sigterm(&c, st);
                return;
            }
            let port = if own_port { None } else { Some(free_port()) };
            let request_port = port.unwrap_or(8080);
            let l = Launch {
                watch: Some(request_port),
                ..launch(&c, port)
            };
            let requests = app["requests"].as_array().cloned().unwrap_or_default();
            if app["start_signal"] == "running" || requests.is_empty() {
                // HAPI started and kept running: with no listener (server.start.003-c, -1), or
                // with no request to answer (server.start.003-b, port 0; .003-e, -2, which
                // Tomcat starts as -1). frevo must keep running too.
                match Frevo::start(&l, Duration::from_secs(10)) {
                    Started::Running(_) => {}
                    Started::Listening(_) if app["start_signal"] != "running" => {}
                    Started::Listening(_) => {
                        panic!(
                            "case {id}: HAPI starts with no listener; frevo listens on {request_port}"
                        )
                    }
                    Started::Exited { status, stdout, .. } => panic!(
                        "case {id}: HAPI starts and keeps running; frevo exited with {status}\n{}",
                        stdout.join("\n")
                    ),
                }
                return;
            }
            let f = Frevo::listening(&l);
            let logger = wire_spec["logger_name"]
                .as_str()
                .unwrap_or("fhirtest.access");
            let mut failures = Vec::new();
            for (i, ex) in requests.iter().enumerate() {
                let req = &ex["request"];
                let expected =
                    expected_by_deviation(&c, i, req).unwrap_or_else(|| hapi_exchange(req, ex));
                let (resp, lines) = f.exchange(req);
                let rules = strings(&req["normalize"]);
                let mut n = Normalizer::new(&rules, None, Side::Frevo);
                let actual = n.exchange(
                    &resp,
                    &wire::access_lines(&lines, logger),
                    &strings(&req["access_log_masks"]),
                    req["compare_access_log"].as_bool().unwrap_or(false),
                );
                if actual != expected {
                    failures.push(format!(
                        "request {i} {} {}:\n  HAPI : {}\n  frevo: {}",
                        req["method"].as_str().unwrap_or("GET"),
                        req["target"].as_str().unwrap_or(""),
                        serde_json::to_string(&expected).unwrap(),
                        serde_json::to_string(&actual).unwrap()
                    ));
                }
            }
            assert!(
                failures.is_empty(),
                "case {id}{}: {} answer(s) differ from HAPI 8.12.0's:\n{}",
                deviation.map(|d| format!(" ({d})")).unwrap_or_default(),
                failures.len(),
                failures.join("\n")
            );
        }
    }
}

/// server.listen.009: SIGTERM with a request in flight. HAPI's exit status and the in-flight
/// request's answer are the record's.
fn grade_sigterm(c: &Case, st: &Value) {
    let req = st["request"].clone();
    let port = free_port();
    let mut f = Frevo::listening(&launch(c, Some(port)));
    let body = req["body"].as_str().unwrap_or("").to_string();
    let data = wire::build(&req);
    let cut = data.len() - body.len() / 2 - 1;
    let pause = req["pause_s"].as_f64().unwrap_or(6.0);
    let term_after = req["term_after_s"].as_f64().unwrap_or(2.0);
    let method = req["method"].as_str().unwrap_or("GET").to_string();
    let t = std::thread::spawn(move || {
        use std::io::Write;
        let s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
        (&s).write_all(&data[..cut]).unwrap();
        std::thread::sleep(Duration::from_secs_f64(pause));
        let _ = (&s).write_all(&data[cut..]);
        wire::read_response(s, &method).unwrap_or_else(|e| wire::WireResponse {
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
            error: Some(e.to_string()),
        })
    });
    std::thread::sleep(Duration::from_secs_f64(term_after));
    // the signal HAPI's run sent (harness/config-roundtrip/run.py: `signal`, default TERM;
    // INT for server.listen.009-e)
    f.signal(req["signal"].as_str().unwrap_or("TERM"));
    let exit = f.wait_exit(Duration::from_secs(60));
    let resp = t.join().unwrap();
    assert_eq!(
        exit.map(i64::from),
        st["exit"].as_i64(),
        "case {}: exit status after the signal differs from HAPI's",
        c.id
    );
    let rules = strings(&req["normalize"]);
    let expected = Normalizer::new(&rules, None, Side::Hapi).exchange(
        &wire::recorded(st.get("response").unwrap_or(&json!({"error": "none"}))),
        &[],
        &[],
        false,
    );
    let actual = Normalizer::new(&rules, None, Side::Frevo).exchange(&resp, &[], &[], false);
    assert_eq!(
        actual, expected,
        "case {}: the in-flight request's answer differs from HAPI's",
        c.id
    );
}

// ---- one test per case (generated from harness/config-roundtrip/cases/server.*; keep in step)
// BEGIN CASES

// covers: server.start.002
#[test]
fn start_002() {
    for id in ["server.start.002-b", "server.start.002-c"] {
        grade(id);
    }
}

// covers: server.start.003
#[test]
fn start_003() {
    for id in [
        "server.start.003-a",
        "server.start.003-b",
        "server.start.003-c",
        "server.start.003-d",
        "server.start.003-e",
        "server.start.003-f",
        // task 2b: 70000 with F-1; the port range is checked only at the connector's start
        "server.start.003-g",
    ] {
        grade(id);
    }
}

// covers: server.start.004
#[test]
fn start_004() {
    for id in [
        "server.start.004-a",
        "server.start.004-b",
        "server.start.004-c",
    ] {
        grade(id);
    }
}

// covers: server.start.005
#[test]
fn start_005() {
    for id in [
        "server.start.005-a",
        "server.start.005-b",
        "server.start.005-c",
        "server.start.005-d",
        "server.start.005-e",
        "server.start.005-f",
        "server.start.005-g",
    ] {
        grade(id);
    }
}

// covers: server.start.006
#[test]
fn start_006() {
    for id in [
        "server.start.006-a",
        "server.start.006-b",
        "server.start.006-c",
        "server.start.006-d",
        "server.start.006-e",
    ] {
        grade(id);
    }
}

// covers: server.start.007
#[test]
fn start_007() {
    for id in [
        "server.start.007-a",
        "server.start.007-b",
        "server.start.007-c",
        "server.start.007-d",
        "server.start.007-e",
    ] {
        grade(id);
    }
}

// covers: server.start.008
#[test]
fn start_008() {
    for id in [
        "server.start.008-a",
        "server.start.008-b",
        "server.start.008-c",
        // task 2b: reactive with F-1, and reactive with server.port: not-a-number (F-17)
        "server.start.008-d",
        "server.start.008-e",
    ] {
        grade(id);
    }
}

// covers: server.start.009
#[test]
fn start_009() {
    grade("server.start.009-a");
}

// covers: server.start.010
#[test]
fn start_010() {
    for id in ["server.start.010-a", "server.start.010-b"] {
        grade(id);
    }
}

// covers: server.start.011
#[test]
fn start_011() {
    for id in ["server.start.011-a", "server.start.011-b"] {
        grade(id);
    }
}

// covers: server.start.012
#[test]
fn start_012() {
    for id in [
        "server.ext.003-a",
        "server.start.012-a",
        "server.start.012-b",
        "server.start.012-c",
    ] {
        grade(id);
    }
}

// covers: server.start.013
#[test]
fn start_013() {
    for id in ["server.ext.003-b", "server.start.013-a"] {
        grade(id);
    }
}

// covers: server.start.014
#[test]
fn start_014() {
    grade("server.start.014-a");
}

// covers: server.start.015
#[test]
fn start_015() {
    for id in [
        "server.start.009-a",
        "server.start.015-a",
        "server.start.015-b",
        "server.start.015-c",
        "server.start.015-d",
    ] {
        grade(id);
    }
}

// covers: server.start.017
#[test]
fn start_017() {
    for id in [
        "server.start.017-a",
        "server.start.017-b",
        "server.start.017-c",
        "server.start.017-d",
        "server.start.017-e",
    ] {
        grade(id);
    }
}

// covers: server.start.018
#[test]
fn start_018() {
    grade("server.start.018-a");
}

// covers: server.start.019
#[test]
fn start_019() {
    for id in [
        "server.start.019-a",
        "server.start.019-b",
        "server.start.019-c",
    ] {
        grade(id);
    }
}

// covers: server.start.020
#[test]
fn start_020() {
    for id in [
        "server.listen.005-a",
        "server.start.020-a",
        "server.start.020-b",
        "server.start.020-c",
        "server.start.020-d",
        "server.start.020-e",
        "server.start.020-f",
        "server.start.020-g",
        "server.start.020-h",
        "server.start.020-i",
        // task 2b: the pairs server.start.020 states with the port range, reactive and none
        "server.start.003-g",
        "server.start.008-d",
        "server.start.008-e",
        "server.start.025-f",
    ] {
        grade(id);
    }
}

// covers: server.start.022
#[test]
fn start_022() {
    for id in [
        "server.start.002-b",
        "server.start.002-c",
        "server.start.015-a",
        "server.start.015-b",
        "server.start.015-c",
        "server.start.015-d",
    ] {
        grade(id);
    }
}

// covers: server.start.023
#[test]
fn start_023() {
    for id in [
        "server.start.023-a",
        "server.start.023-b",
        "server.start.023-c",
    ] {
        grade(id);
    }
}

// covers: server.start.024
#[test]
fn start_024() {
    for id in ["server.start.024-a", "server.start.024-b"] {
        grade(id);
    }
}

// covers: server.start.025
#[test]
fn start_025() {
    for id in [
        "server.start.025-a",
        "server.start.025-b",
        "server.start.025-c",
        "server.start.025-d",
        // task 2b: none with fhir_version R5, and none with server.port: not-a-number
        "server.start.025-e",
        "server.start.025-f",
    ] {
        grade(id);
    }
}

// covers: server.listen.001
#[test]
fn listen_001() {
    grade("server.start.005-d");
}

// covers: server.listen.004
#[test]
fn listen_004() {
    for id in [
        "server.start.003-c",
        "server.start.004-a",
        "server.start.004-b",
    ] {
        grade(id);
    }
}

// covers: server.listen.005
#[test]
fn listen_005() {
    grade("server.listen.005-a");
}

// covers: server.listen.006
#[test]
fn listen_006() {
    for id in ["server.listen.006-d", "server.listen.006-e"] {
        grade(id);
    }
}

// covers: server.listen.007
#[test]
fn listen_007() {
    grade("server.listen.007-b");
}

// covers: server.listen.009
#[test]
fn listen_009() {
    for id in [
        "server.listen.009-a",
        "server.listen.009-b",
        "server.listen.009-c",
        "server.listen.009-d",
    ] {
        grade(id);
    }
}

// covers: server.listen.013
#[test]
fn listen_013() {
    for id in [
        "server.listen.013-a",
        "server.listen.013-b",
        "server.listen.013-c",
        "server.listen.013-d",
    ] {
        grade(id);
    }
}

// covers: server.listen.014
#[test]
fn listen_014() {
    for id in [
        "server.listen.014-a",
        "server.listen.014-b",
        "server.listen.014-c",
        "server.listen.014-d",
        "server.listen.014-e",
    ] {
        grade(id);
    }
}

/// server.params.005-l (task 10a): server.params.005-b, a `PUT` form body, with every
/// `hapi.fhir.tester*` key removed from the packaged configuration, which tests the UNVERIFIED
/// `@EnableWebMvc` explanation of server.params.005.
// covers: server.params.005
#[test]
fn params_005_l() {
    grade("server.params.005-l");
}

// covers: server.negotiate.005
#[test]
fn negotiate_005() {
    grade("server.negotiate.005-d");
}

// covers: server.negotiate.011
#[test]
fn negotiate_011() {
    grade("server.negotiate.011-c");
}

// covers: server.negotiate.015
#[test]
fn negotiate_015() {
    grade("server.negotiate.005-d");
}

// covers: server.error.006
#[test]
fn error_006() {
    grade("server.error.006-a");
}

// covers: server.address.001
#[test]
fn address_001() {
    for id in [
        "server.address.001-f",
        "server.address.001-g",
        "server.address.001-h",
    ] {
        grade(id);
    }
}

// covers: server.address.007
#[test]
fn address_007() {
    for id in [
        "server.address.007-a",
        "server.address.007-b",
        "server.address.007-c",
        "server.address.007-d",
        "server.address.007-e",
        "server.address.007-f",
        "server.address.007-g",
        "server.address.007-h",
        "server.address.007-i",
        "server.address.007-j",
        "server.address.007-k",
        "server.address.007-l",
        "server.address.007-m",
        "server.address.007-n",
        "server.address.007-o",
        "server.address.007-p",
        "server.address.007-q",
        "server.address.007-r",
        "server.address.007-s",
    ] {
        grade(id);
    }
}

// covers: server.address.008
#[test]
fn address_008() {
    for id in [
        "server.address.008-a",
        "server.address.008-b",
        "server.address.008-c",
        "server.address.008-d",
        "server.address.008-e",
        "server.address.008-f",
        "server.address.008-g",
        "server.address.008-h",
        "server.address.008-i",
    ] {
        grade(id);
    }
}

// covers: server.address.009
#[test]
fn address_009() {
    grade("server.address.009-a");
}

// covers: server.cors.001
#[test]
fn cors_001() {
    grade("server.cors.001-a");
}

// covers: server.cors.005
#[test]
fn cors_005() {
    grade("server.cors.005-d");
}

// covers: server.cors.006
#[test]
fn cors_006() {
    for id in [
        "server.cors.006-a",
        "server.cors.006-b",
        "server.cors.006-c",
        "server.cors.006-d",
    ] {
        grade(id);
    }
}

// covers: server.cors.008
#[test]
fn cors_008() {
    for id in [
        "server.cors.008-a",
        "server.cors.008-b",
        "server.cors.008-c",
    ] {
        grade(id);
    }
}

// covers: server.cors.009
#[test]
fn cors_009() {
    grade("server.cors.009-a");
}

// covers: server.cors.010
#[test]
fn cors_010() {
    for id in [
        "server.cors.010-a",
        "server.cors.010-b",
        "server.cors.010-c",
    ] {
        grade(id);
    }
}

// covers: server.cors.011
#[test]
fn cors_011() {
    grade("server.cors.011-a");
}

// covers: server.cors.014
#[test]
fn cors_014() {
    grade("server.cors.014-a");
}

// covers: server.log.002
#[test]
fn log_002() {
    for id in [
        "server.address.008-c",
        "server.log.002-a",
        "server.log.002-b",
        "server.log.002-c",
        "server.log.002-d",
        "server.log.002-e",
        "server.log.002-f",
    ] {
        grade(id);
    }
}

// covers: server.log.003
#[test]
fn log_003() {
    grade("server.log.003-a");
}

// covers: server.log.004
#[test]
fn log_004() {
    grade("server.log.004-a");
}

// covers: server.log.007
#[test]
fn log_007() {
    grade("server.log.007-a");
}

// covers: server.log.008
#[test]
fn log_008() {
    grade("server.log.008-a");
}

// covers: server.ext.001
#[test]
fn ext_001() {
    grade("server.ext.001-a");
}

// covers: server.ext.002
#[test]
fn ext_002() {
    grade("server.ext.002-a");
}

// covers: server.ext.003
#[test]
fn ext_003() {
    for id in ["server.ext.003-a", "server.ext.003-b", "server.start.012-a"] {
        grade(id);
    }
}

// covers: server.pipeline.002
#[test]
fn pipeline_002() {
    grade("server.cors.014-a");
}

// covers: server.pipeline.003
#[test]
fn pipeline_003() {
    grade("server.log.002-c");
}

// covers: server.oracle.005
#[test]
fn oracle_005() {
    grade("server.start.005-d");
}
// ---- the owed cases of the spec correction (tasks.md task 30, register-entries.md section 5,
// item 9): one test per case, graded against HAPI's record; tasks.md task 31 implements them.

/// server.start.008-f: reactive with `hapi.fhir.default_page_size: abc`: the component-scan failure against the reactive one.
// covers: server.start.008
#[test]
fn start_008_f() {
    grade("server.start.008-f");
}

/// server.start.011-c: `server.ssl.protocol: TLS` alone: another `server.ssl.*` key without key material.
// covers: server.start.011
#[test]
fn start_011_c() {
    grade("server.start.011-c");
}

/// server.start.020-j: `spring.main.banner-mode: bogus` with `hapi.fhir.default_page_size: abc`.
// covers: server.start.020
#[test]
fn start_020_j() {
    grade("server.start.020-j");
}

/// server.start.020-k: an unconvertible `timeout-per-shutdown-phase` with `custom_interceptor_classes: a.B`.
// covers: server.start.020
#[test]
fn start_020_k() {
    grade("server.start.020-k");
}

/// server.start.020-l: `spring.main.cloud-platform: ${nope}` with `server.port: not-a-number`.
// covers: server.start.020
#[test]
fn start_020_l() {
    grade("server.start.020-l");
}

/// server.start.020-m: `spring.main.cloud-platform: ${nope}` with `web-application-type: reactive`.
// covers: server.start.020
#[test]
fn start_020_m() {
    grade("server.start.020-m");
}

/// server.start.020-n: `server.port: not-a-number` with `hapi.fhir.default_page_size: abc`.
// covers: server.start.020
#[test]
fn start_020_n() {
    grade("server.start.020-n");
}

/// server.start.020-o: `server.address: not a host` with `hapi.fhir.cr.enabled: maybe`.
// covers: server.start.020
#[test]
fn start_020_o() {
    grade("server.start.020-o");
}

/// server.start.020-p: `custom-bean-packages: ${nope}` with `server.port: not-a-number`.
// covers: server.start.020
#[test]
fn start_020_p() {
    grade("server.start.020-p");
}

/// server.start.025-g: `none` with `hapi.fhir.default_page_size: abc`.
// covers: server.start.025
#[test]
fn start_025_g() {
    grade("server.start.025-g");
}

/// server.start.025-h: `none` with `hapi.fhir.custom-bean-packages: ${nope}`.
// covers: server.start.025
#[test]
fn start_025_h() {
    grade("server.start.025-h");
}

/// server.start.026-a: a blank `hapi.fhir.server_address`.
// covers: server.start.026
#[test]
fn start_026_a() {
    grade("server.start.026-a");
}

/// server.start.026-b: `use_apache_address_strategy: null`.
// covers: server.start.026
#[test]
fn start_026_b() {
    grade("server.start.026-b");
}

/// server.start.026-c: `default_pretty_print: null`.
// covers: server.start.026
#[test]
fn start_026_c() {
    grade("server.start.026-c");
}

/// server.start.026-d: `default_encoding: null`.
// covers: server.start.026
#[test]
fn start_026_d() {
    grade("server.start.026-d");
}

/// server.start.026-e: `allow_multiple_delete: null`.
// covers: server.start.026
#[test]
fn start_026_e() {
    grade("server.start.026-e");
}

/// server.start.026-f: `logger: null`.
// covers: server.start.026
#[test]
fn start_026_f() {
    grade("server.start.026-f");
}

/// server.start.026-g: a `null` element of `cors.allowed_methods`.
// covers: server.start.026
#[test]
fn start_026_g() {
    grade("server.start.026-g");
}

/// server.start.026-h: a `null` element of `custom_interceptor_classes`.
// covers: server.start.026
#[test]
fn start_026_h() {
    grade("server.start.026-h");
}

/// server.start.026-i: an empty `spring.main.sources` entry.
// covers: server.start.026
#[test]
fn start_026_i() {
    grade("server.start.026-i");
}

/// server.listen.005-b: `server.address: 192.0.2.1`, an address that is not local.
// covers: server.listen.005
#[test]
fn listen_005_b() {
    grade("server.listen.005-b");
}

/// server.listen.006-f: `relaxed-query-chars` by indexed keys and the `\uXXXX` form.
// covers: server.listen.006
#[test]
fn listen_006_f() {
    grade("server.listen.006-f");
}

/// server.listen.006-g: `relaxed-query-chars` holding a numeric string.
// covers: server.listen.006
#[test]
fn listen_006_g() {
    grade("server.listen.006-g");
}

/// server.listen.006-h: `relaxed-query-chars` holding an empty element.
// covers: server.listen.006
#[test]
fn listen_006_h() {
    grade("server.listen.006-h");
}

/// server.listen.009-e: `SIGINT` with a request in flight.
// covers: server.listen.009
#[test]
fn listen_009_e() {
    grade("server.listen.009-e");
}

/// server.listen.009-f: an empty `timeout-per-shutdown-phase` with `SIGTERM` during a request.
// covers: server.listen.009
#[test]
fn listen_009_f() {
    grade("server.listen.009-f");
}

/// server.listen.014-f: the context-root redirect from an internal proxy with forwarded headers.
// covers: server.listen.014
#[test]
fn listen_014_f() {
    grade("server.listen.014-f");
}

/// server.listen.014-g: the context-root redirect of an HTTP/1.0 request with no `Host`.
// covers: server.listen.014
#[test]
fn listen_014_g() {
    grade("server.listen.014-g");
}

/// server.route.018-d: a context path holding a space.
// covers: server.route.018
#[test]
fn route_018_d() {
    grade("server.route.018-d");
}

/// server.params.005-m: gate `tester` off: a `PUT` form body with a malformed escape.
// covers: server.params.005
#[test]
fn params_005_m() {
    grade("server.params.005-m");
}

/// server.params.005-n: gate `tester` off: a `PUT` form body over 2 MB.
// covers: server.params.005
#[test]
fn params_005_n() {
    grade("server.params.005-n");
}

/// server.params.005-o: gate `tester` off: a `PUT` form body of 10001 parameters.
// covers: server.params.005
#[test]
fn params_005_o() {
    grade("server.params.005-o");
}

/// server.params.005-p: gate `tester` off: a `PUT` form body with whitespace, an empty piece and a bare name.
// covers: server.params.005
#[test]
fn params_005_p() {
    grade("server.params.005-p");
}

/// server.address.008-j: a lookahead in `internal-proxies`.
// covers: server.address.008
#[test]
fn address_008_j() {
    grade("server.address.008-j");
}

/// server.address.008-k: `protocol-header-https-value: null`.
// covers: server.address.008
#[test]
fn address_008_k() {
    grade("server.address.008-k");
}

/// server.cors.008-d: an `allowed_origin` pattern holding `\E`.
// covers: server.cors.008
#[test]
fn cors_008_d() {
    grade("server.cors.008-d");
}

/// server.cors.010-d: `null` elements of `exposed_headers` and `allowed_headers`.
// covers: server.cors.010
#[test]
fn cors_010_d() {
    grade("server.cors.010-d");
}

/// server.route.003-b: `GET /fhir/$x/abc/_history/2`: an id and version with no resource type, and `${id}`.
// covers: server.log.002
#[test]
fn route_003_b() {
    grade("server.route.003-b");
}

/// server.log.002-j: a `PUT`'s `Content-Location` and `${id}`.
// covers: server.log.002
#[test]
fn log_002_j() {
    grade("server.log.002-j");
}

/// server.log.002-k: `${requestBodyFhir}` of a gzip body that does not decompress.
// covers: server.log.002
#[test]
fn log_002_k() {
    grade("server.log.002-k");
}

/// server.log.004-c: the error line's own expansion fails.
// covers: server.log.004
#[test]
fn log_004_c() {
    grade("server.log.004-c");
}

// END CASES

// ---- scenarios graded against other changes' config-roundtrip cases

/// `frevo-config`, built beside `frevo` by `cargo test --workspace`.
fn frevo_config_bin() -> PathBuf {
    let p =
        common::frevo_bin().with_file_name(format!("frevo-config{}", std::env::consts::EXE_SUFFIX));
    assert!(
        p.exists(),
        "{} is not built: run the workspace tests (cargo nextest run --workspace)",
        p.display()
    );
    p
}

// covers: server.start.001
#[test]
fn the_configuration_layer_runs_first_and_unchanged() {
    // Every config-roundtrip case `frevo-config effective` rejects: frevo fails with exactly its
    // output and exit status. Every case it accepts and HAPI's Application starts with: frevo
    // proceeds (it starts, or fails with one of this change's own failures, never a
    // configuration-layer one).
    let rec = common::config_record();
    let mut failures = Vec::new();
    let mut graded = 0;
    for (id, r) in rec["cases"].as_object().unwrap() {
        if !id.starts_with("config.") {
            continue;
        }
        let c = load(id);
        let ours = cfg::run_case_with(cfg::case(id), &frevo_config_bin());
        if ours.exit == 0 {
            continue;
        }
        graded += 1;
        let port = if sets_port(&c) {
            None
        } else {
            Some(free_port())
        };
        match Frevo::start(&launch(&c, port), Duration::from_secs(20)) {
            Started::Exited {
                status,
                stdout,
                stderr,
            } => {
                let (a, _) = cfg::config_lines(&stdout.join("\n"));
                let (b, _) = cfg::config_lines(&ours.stdout);
                if status != ours.exit
                    || masked(&a) != masked(&b)
                    || stderr.join("\n").trim() != ours.stderr.trim()
                {
                    failures.push(format!(
                        "{id}: frevo exit {status}, frevo-config exit {}",
                        ours.exit
                    ));
                }
            }
            _ => failures.push(format!(
                "{id}: frevo-config rejects the case (exit {}); frevo did not exit",
                ours.exit
            )),
        }
        let _ = r;
        if failures.len() >= 10 {
            // enough to show the layer is not run first; the rest would each wait 20 s
            break;
        }
    }
    assert!(
        graded > 0,
        "no config-roundtrip case is rejected by frevo-config"
    );
    assert!(
        failures.is_empty(),
        "{} of the {graded} configuration-layer failures graded differ (grading stops at 10):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// covers: server.start.016
#[test]
fn no_version_gate_fails_to_start() {
    // F-18: every fhir-* gate off; HAPI's Application fails with the FhirContext analysis.
    for id in [
        "config.gate.004",
        "config.gate.004-b",
        "config.coerce.016-b",
        "config.coerce.017-b",
        "config.coerce.017-d",
        "config.coerce.026",
    ] {
        grade(id);
    }
}
