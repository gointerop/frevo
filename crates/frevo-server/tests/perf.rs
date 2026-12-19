//! server.perf.005, the part an integration test can see: the first `GET /fhir/metadata` is
//! answered within 1 s of process start, and the idle resident set is at most 64 MiB. The
//! throughput and latency budgets (server.perf.001-.004, .006) are `bench/` workloads
//! (tasks.md tasks 21 and 26).

mod common;

use common::{Frevo, Launch, Started, free_port};
use serde_json::json;
use std::time::{Duration, Instant};

// covers: server.perf.005
#[test]
fn first_metadata_within_one_second_and_idle_rss_at_most_64_mib() {
    let port = free_port();
    let t0 = Instant::now();
    let f = match Frevo::start(
        &Launch {
            port: Some(port),
            ..Default::default()
        },
        Duration::from_secs(15),
    ) {
        Started::Listening(f) => f,
        Started::Running(_) => panic!("frevo does not listen on server.port {port}"),
        Started::Exited { status, .. } => panic!("frevo exited with {status}"),
    };
    let r = common::wire::send(port, &json!({"method": "GET", "target": "/fhir/metadata"}));
    let elapsed = t0.elapsed();
    assert_eq!(r.status, 200);
    assert!(
        r.header("x-powered-by").is_some(),
        "the answer is the FHIR server's (server.header.001)"
    );
    assert!(
        elapsed <= Duration::from_secs(1),
        "first answer after {elapsed:?}"
    );
    #[cfg(target_os = "linux")]
    {
        std::thread::sleep(Duration::from_secs(1));
        let status = std::fs::read_to_string(format!("/proc/{}/status", f.pid())).unwrap();
        let kib: u64 = status
            .lines()
            .find(|l| l.starts_with("VmRSS:"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse().ok())
            .expect("VmRSS");
        assert!(kib <= 64 * 1024, "idle resident set {kib} KiB");
    }
}
