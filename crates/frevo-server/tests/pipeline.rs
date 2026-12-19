//! server.pipeline.004: requests are independent. 64 concurrent mixed requests, each answered
//! as HAPI answered it alone (the recorded live cases).

mod common;

use common::wire::{self, Normalizer, Side};
use common::{Frevo, Launch, free_port, hapi_normalised, probe_record};
use serde_json::Value;
use std::sync::Arc;

// covers: server.pipeline.004
#[test]
fn sixty_four_concurrent_mixed_requests_are_each_answered_as_alone() {
    // live cases with one request, no wait, no access-log comparison, no server arguments and
    // no deviation (each is graded against HAPI's own answer)
    let rec = probe_record();
    let mut picked: Vec<(String, Value)> = rec["cases"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, c)| {
            c["target"] == "live"
                && c["exchanges"].as_array().map(Vec::len) == Some(1)
                && c["exchanges"][0]["wait_s"].as_f64().unwrap_or(0.0) == 0.0
                && !c["compare_access_log"].as_bool().unwrap_or(false)
                && c["server_args"]
                    .as_array()
                    .map(Vec::is_empty)
                    .unwrap_or(true)
                && c["expect_as"].is_null()
                && c["deviation"].is_null()
        })
        .map(|(k, c)| (k.clone(), c.clone()))
        .collect();
    picked.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(
        picked.len() >= 16,
        "too few recorded live cases ({})",
        picked.len()
    );
    // 16 different requests, spread over the corpus, four times each
    let step = picked.len() / 16;
    let sample: Vec<(String, Value)> = (0..16).map(|i| picked[i * step].clone()).collect();
    let f = Arc::new(Frevo::listening(&Launch {
        port: Some(free_port()),
        ..Default::default()
    }));
    let port = f.port.unwrap();
    let barrier = Arc::new(std::sync::Barrier::new(64));
    let handles: Vec<_> = (0..64)
        .map(|i| {
            let (id, case) = sample[i % 16].clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let req = case["exchanges"][0]["request"].clone();
                barrier.wait();
                (id, case, wire::send(port, &req))
            })
        })
        .collect();
    let mut failures = Vec::new();
    for h in handles {
        let (id, case, resp) = h.join().unwrap();
        let rules: Vec<String> = case["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        let got =
            Normalizer::new(&rules, Some(wire::BASE), Side::Frevo).exchange(&resp, &[], &[], false);
        let want = hapi_normalised(&case).remove(0);
        if got != want {
            failures.push(format!("{id}:\n  HAPI : {want}\n  frevo: {got}"));
        }
    }
    drop(f);
    assert!(
        failures.is_empty(),
        "{} of 64 concurrent answers differ from HAPI's answer alone:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
