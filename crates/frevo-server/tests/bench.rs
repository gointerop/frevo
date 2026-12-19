//! server.perf.001 to .004 and .006: the budgets of design.md section 10, asserted against the
//! bench records, as `crates/frevo-config/tests/perf.rs` asserts config.perf.*. These
//! scenarios have no HAPI counterpart.
//!
//! The records read here:
//! - `bench/workloads.yaml` and `bench/micro/workloads.yaml`: the workload definitions
//!   (task 26);
//! - `bench/micro/results.json` and `bench/micro/baseline.json`: the micro rows (task 21);
//! - `bench/results-frevo.json`: Frevo's HTTP workloads, as `bench/run.py --json` writes them
//!   (`workloads[]` with `name`, `p99_ms`, `rps`), and `bench/baseline-frevo.json`, the same
//!   form, its baseline (task 21). Both names are this test's proposal; task 21 may rename
//!   them together with this file.

mod common;

use common::repo;
use serde_json::Value;

fn text(p: &str) -> String {
    std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("{p}: {e} (task 21/26)"))
}

/// The block of workload `name` in a workloads file, from `- name: <name>` to the next one.
fn block(file: &str, name: &str) -> String {
    let y = text(file);
    let start = y
        .find(&format!("- name: {name}\n"))
        .unwrap_or_else(|| panic!("{file} has no `{name}` workload (task 26 not done)"));
    let rest = &y[start + 1..];
    let end = rest.find("- name: ").unwrap_or(rest.len());
    y[start..start + 1 + end].to_string()
}

fn row(file: &str, name: &str) -> Value {
    let v: Value = serde_json::from_str(&text(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    v["workloads"]
        .as_array()
        .unwrap_or_else(|| panic!("{file}: workloads"))
        .iter()
        .find(|w| w["name"] == name)
        .cloned()
        .unwrap_or_else(|| panic!("{file} has no `{name}` row (task 21 not done)"))
}

fn num(r: &Value, k: &str) -> f64 {
    r[k].as_f64()
        .unwrap_or_else(|| panic!("row {}: no numeric `{k}`", r["name"]))
}

fn http_workload(name: &str, path: &str) {
    let b = block("bench/workloads.yaml", name);
    for want in [
        "method: GET".to_string(),
        format!("path: {path}\n"),
        "concurrency: 16".to_string(),
        "iterations: 5000".to_string(),
    ] {
        assert!(b.contains(&want), "workload {name} lacks `{want}`:\n{b}");
    }
}

// covers: server.perf.001
#[test]
fn metadata_p99_at_most_2_ms_and_at_least_10000_rps() {
    http_workload("metadata", "/metadata");
    let r = row("bench/results-frevo.json", "metadata");
    assert_eq!(r["errors"], Value::from(0), "metadata: transport errors");
    let p99 = num(&r, "p99_ms");
    let rps = num(&r, "rps");
    assert!(p99 <= 2.0, "metadata p99 {p99} ms exceeds 2 ms");
    assert!(
        rps >= 10_000.0,
        "metadata throughput {rps} rps is under 10,000"
    );
}

// covers: server.perf.002
#[test]
fn unknown_type_p99_at_most_2_ms() {
    http_workload("unknown-type", "/Foo");
    let r = row("bench/results-frevo.json", "unknown-type");
    assert_eq!(
        r["errors"],
        Value::from(0),
        "unknown-type: transport errors"
    );
    let p99 = num(&r, "p99_ms");
    assert!(p99 <= 2.0, "unknown-type p99 {p99} ms exceeds 2 ms");
}

// covers: server.perf.003
#[test]
fn a_cached_statement_is_served_in_5_us_with_no_json_work() {
    let b = block("bench/micro/workloads.yaml", "server-pipeline");
    assert!(b.contains("scenario: server.perf.003"), "{b}");
    let r = row("bench/micro/results.json", "server-pipeline");
    let median = num(&r, "median_us");
    assert!(
        median <= 5.0,
        "server-pipeline median {median} us exceeds 5 us"
    );
    // "no JSON is parsed or serialised per request": the bench counts both
    for k in ["json_encodes", "json_parses"] {
        assert_eq!(r[k], Value::from(0), "server-pipeline: `{k}` per request");
    }
}

// covers: server.perf.004
#[test]
fn negotiation_takes_at_most_1_us_and_allocates_nothing() {
    let b = block("bench/micro/workloads.yaml", "server-negotiate");
    assert!(b.contains("scenario: server.perf.004"), "{b}");
    let r = row("bench/micro/results.json", "server-negotiate");
    let median = num(&r, "median_us");
    assert!(
        median <= 1.0,
        "server-negotiate median {median} us exceeds 1 us"
    );
    assert_eq!(
        r["allocations"],
        Value::from(0),
        "server-negotiate must perform no allocation"
    );
}

// covers: server.perf.006
#[test]
fn no_workload_regresses_more_than_10_percent() {
    for name in ["server-pipeline", "server-negotiate"] {
        let now = num(&row("bench/micro/results.json", name), "median_us");
        let base = num(&row("bench/micro/baseline.json", name), "median_us");
        assert!(
            now <= base * 1.10,
            "{name}: median {now} us is more than 10% over the baseline {base} us"
        );
    }
    for name in ["metadata", "unknown-type"] {
        let now = row("bench/results-frevo.json", name);
        let base = row("bench/baseline-frevo.json", name);
        let (p, bp) = (num(&now, "p99_ms"), num(&base, "p99_ms"));
        assert!(
            p <= bp * 1.10,
            "{name}: p99 {p} ms is more than 10% over the baseline {bp} ms"
        );
        let (r, br) = (num(&now, "rps"), num(&base, "rps"));
        assert!(
            r >= br / 1.10,
            "{name}: {r} rps is more than 10% under the baseline {br} rps"
        );
    }
}
