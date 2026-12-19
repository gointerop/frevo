//! server.log.010: Frevo writes no log line other than the access logger's (`DEV-0048`,
//! proposed). For the requests of the recorded cases whose HAPI run writes other lines
//! (`ExceptionHandlingInterceptor`, `ResourceBinding`, the container's `Parameters` and
//! `Http11Processor` lines, the interceptor service's `ERROR` line), and for the start and the
//! `SIGTERM` of `server.listen.009-a` (HAPI's CORS, `GracefulShutdown` and component shutdown
//! lines), every line of Frevo's standard output is an access line of `fhirtest.access`.
//!
//! HAPI's own lines are recorded on its side by those cases and are not compared
//! (server.oracle.004 compares the access logger only); the tests check only that the record
//! holds such lines, so that each request is one that makes HAPI write them.

mod common;

use common::wire::access_line_re;
use common::{Frevo, Launch, config_record, free_port, probe_case, repo};
use std::time::Duration;

/// The probe and live cases of server.log.010's oracle clause.
const REQUEST_CASES: [&str; 5] = [
    "server.params.005-a",
    "server.params.005-c",
    "server.params.005-g",
    "server.params.009-a",
    "server.log.009-a",
];

fn is_access_line(l: &str) -> bool {
    access_line_re()
        .captures(l)
        .is_some_and(|c| c["logger"].trim() == "fhirtest.access")
}

fn not_access_lines(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|l| !is_access_line(l))
        .cloned()
        .collect()
}

fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

// covers: server.log.010
#[test]
fn the_requests_that_make_hapi_log_write_access_lines_only() {
    // HAPI's side: the record of these requests holds lines other than the access line.
    let mut hapi_other = 0;
    for id in REQUEST_CASES {
        for ex in probe_case(id)["exchanges"].as_array().expect("exchanges") {
            hapi_other += not_access_lines(&strings(&ex["stdout"]))
                .iter()
                .filter(|l| !l.is_empty())
                .count();
        }
    }
    assert!(
        hapi_other > 0,
        "the records of {REQUEST_CASES:?} hold no line other than the access line"
    );
    let f = Frevo::listening(&Launch {
        port: Some(free_port()),
        ..Default::default()
    });
    let at_start = not_access_lines(&f.stdout());
    let mut failures = Vec::new();
    if !at_start.is_empty() {
        failures.push(format!("at start-up: {at_start:#?}"));
    }
    for id in REQUEST_CASES {
        for (i, ex) in probe_case(id)["exchanges"]
            .as_array()
            .expect("exchanges")
            .iter()
            .enumerate()
        {
            let (_, lines) = f.exchange(&ex["request"]);
            let other = not_access_lines(&lines);
            if !other.is_empty() {
                failures.push(format!("{id} request {i}: {other:#?}"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "frevo wrote lines other than the access logger's (server.log.010):\n{}",
        failures.join("\n")
    );
}

// covers: server.log.010
#[test]
fn start_and_sigterm_write_no_line() {
    // HAPI's side: server.listen.009-a's run wrote the CORS start-up lines and the graceful
    // shutdown lines (application.stdout of the config-roundtrip record).
    let app = &config_record()["cases"]["server.listen.009-a"]["application"];
    let stdout = strings(&app["stdout"]).join("\n");
    for needle in [
        "CORS is enabled on this server",
        "Commencing graceful shutdown. Waiting for active requests to complete",
        "Graceful shutdown complete",
    ] {
        assert!(
            stdout.contains(needle),
            "server.listen.009-a's record does not hold {needle:?}"
        );
    }
    let dir = repo().join("harness/config-roundtrip/cases/server.listen.009-a");
    let mut f = Frevo::listening(&Launch {
        files: Some(dir.join("files")),
        root: Some(dir.join("root")),
        port: Some(free_port()),
        ..Default::default()
    });
    std::thread::sleep(Duration::from_secs(1));
    f.terminate();
    let exit = f.wait_exit(Duration::from_secs(60));
    assert!(exit.is_some(), "frevo did not exit after SIGTERM");
    std::thread::sleep(Duration::from_millis(200)); // let the pumps drain
    let other = not_access_lines(&f.stdout());
    assert!(
        other.is_empty(),
        "frevo wrote lines at start-up or shutdown (server.log.010): {other:#?}"
    );
}
