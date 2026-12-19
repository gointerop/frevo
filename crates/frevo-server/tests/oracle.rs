//! server.oracle.*: the oracles themselves. These grade the records and the coverage, not
//! `frevo`: they pass once the HAPI side is recorded and every scenario is covered.

mod common;

use common::{config_record, probe_record, repo};
use serde_json::Value;
use std::collections::BTreeSet;

const IMAGE: &str = "hapiproject/hapi:v8.12.0-2@sha256:0ff86aac4c7bd13a1ee226444a70263bb46ed1c28ef543c30a44f865b80ca04e";

fn read(p: &str) -> String {
    std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("{p}: {e}"))
}

fn case_ids(corpus: &str) -> BTreeSet<String> {
    let text = read(&format!("harness/corpus/{corpus}"));
    regex::Regex::new(r"(?m)^\s*-\s*(?:\{\s*)?id:\s*([A-Za-z0-9._-]+)")
        .unwrap()
        .captures_iter(&text)
        .map(|c| c[1].to_string())
        .collect()
}

// covers: server.oracle.001
#[test]
fn the_live_corpus_is_recorded_and_agrees_with_itself() {
    let rec = probe_record(); // checks freshness and the two-run self-test
    assert_eq!(rec["image"], IMAGE);
    let ids = case_ids("server-skeleton.yaml");
    assert!(ids.len() > 100, "the live corpus has {} cases", ids.len());
    for id in &ids {
        let c = &rec["cases"][id];
        assert_eq!(
            c["target"], "live",
            "{id} is recorded against the unmodified image"
        );
        let rules: Vec<&str> = c["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect();
        assert!(
            !rules.contains(&"volatile_headers"),
            "{id}: volatile_headers is not used"
        );
        assert!(
            !rules.contains(&"base_url"),
            "{id}: the live corpus does not strip bodies' bases"
        );
        // a CapabilityStatement or HAPI-0302 body depends on the wiring: headers only
        for ex in c["exchanges"].as_array().unwrap() {
            let body = ex["response"]["body"].as_str().unwrap_or("");
            if body.contains("\"CapabilityStatement\"") || body.contains("HAPI-0302") {
                assert!(
                    rules.contains(&"headers_only"),
                    "{id}: a wiring-dependent body is compared"
                );
            }
        }
    }
}

// covers: server.oracle.002
#[test]
fn the_probe_is_wired_as_frevo_is() {
    let rec = probe_record();
    let wiring = read("harness/server-probe/wiring.yaml");
    assert_eq!(
        rec["wiring"].as_str().unwrap().replace("\r\n", "\n"),
        wiring.replace("\r\n", "\n")
    );
    for needle in [
        "keep_all: false",
        "ca.uhn.fhir.jpa.provider.JpaCapabilityStatementProvider",
        "LoggingInterceptor",
        "CorsInterceptor",
        "paging_provider: none",
        "providers: []",
    ] {
        assert!(wiring.contains(needle), "wiring.yaml lacks {needle}");
    }
    for id in case_ids("server-probe.yaml") {
        assert_eq!(
            rec["cases"][&id]["target"], "probe",
            "{id} is recorded against the probe"
        );
    }
}

// covers: server.oracle.003
#[test]
fn the_probe_wired_with_everything_answers_as_the_image() {
    let st: Value =
        serde_json::from_str(&read("harness/server-probe/probe-self-test.json")).unwrap();
    assert_eq!(st["image"], IMAGE);
    assert_eq!(
        st["corpus"].as_str().unwrap().replace("\r\n", "\n"),
        read("harness/corpus/server-skeleton.yaml").replace("\r\n", "\n"),
        "the self-test ran on an older corpus: rerun run.py probe-self-test"
    );
    assert_eq!(
        st["differing"],
        Value::Array(vec![]),
        "server.oracle.003 differs"
    );
}

// covers: server.oracle.004
#[test]
fn access_log_cases_record_the_access_lines() {
    let rec = probe_record();
    let mut seen = 0;
    for (id, c) in rec["cases"].as_object().unwrap() {
        if !c["compare_access_log"].as_bool().unwrap_or(false) {
            continue;
        }
        seen += 1;
        let logger = c["logger_name"].as_str().unwrap_or("fhirtest.access");
        for ex in c["exchanges"].as_array().unwrap() {
            for l in ex["access_log"].as_array().unwrap() {
                let l = l.as_str().unwrap();
                let caps = common::wire::access_line_re()
                    .captures(l)
                    .unwrap_or_else(|| panic!("{id}: not a console line: {l}"));
                assert_eq!(caps["logger"].trim(), logger, "{id}");
                let masked = common::wire::mask_access_line(l, &[]);
                assert!(masked.starts_with("<ts> "), "{id}: {masked}");
            }
        }
    }
    assert!(seen > 10, "{seen} cases compare the access log");
}

// covers: server.oracle.005
#[test]
fn every_server_start_up_case_is_recorded_by_the_application_runner() {
    let rec = config_record();
    let mut n = 0;
    for d in std::fs::read_dir(repo().join("harness/config-roundtrip/cases")).unwrap() {
        let name = d.unwrap().file_name().to_string_lossy().into_owned();
        if !name.starts_with("server.") {
            continue;
        }
        n += 1;
        let c = &rec["cases"][&name];
        assert!(c.is_object(), "{name} is not recorded");
        let app = if c["runner"] == "application" {
            c
        } else {
            &c["application"]
        };
        assert!(app.is_object(), "{name}: no application member");
        let dir = repo().join("harness/config-roundtrip/cases").join(&name);
        if let Ok(t) = std::fs::read_to_string(dir.join("requests.json")) {
            let spec: Value = serde_json::from_str(&t).unwrap();
            let want = spec["requests"].as_array().map(Vec::len).unwrap_or(0);
            if want > 0 && app["started"] == true && app["start_signal"] != "running" {
                let got = &app["requests"];
                assert_eq!(
                    got.as_array().map(Vec::len),
                    Some(want),
                    "{name}: requests recorded"
                );
                for ex in got.as_array().unwrap() {
                    let s = ex["response"]["status"].as_u64().unwrap_or(0);
                    if (300..400).contains(&s) {
                        assert!(
                            ex["response"]["headers"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("location")),
                            "{name}: a redirect is recorded as it is, Location included"
                        );
                    }
                }
            }
        }
    }
    assert!(n > 100, "{n} server.* config-roundtrip cases");
}

// covers: server.oracle.006
#[test]
fn every_scenario_has_a_case_or_a_test() {
    let spec = read("openspec/changes/add-server-skeleton/specs/server/spec.md");
    let ids: Vec<String> = regex::Regex::new(r"#### Scenario: \[(server\.[a-z]+\.\d{3})\]")
        .unwrap()
        .captures_iter(&spec)
        .map(|c| c[1].to_string())
        .collect();
    let mut named = BTreeSet::new();
    let tag = regex::Regex::new(r"(server\.[a-z]+\.\d{3})").unwrap();
    for corpus in ["server-skeleton.yaml", "server-probe.yaml"] {
        let text = read(&format!("harness/corpus/{corpus}"));
        for l in text.lines().filter(|l| l.contains("scenarios:")) {
            named.extend(tag.captures_iter(l).map(|c| c[1].to_string()));
        }
    }
    for d in std::fs::read_dir(repo().join("harness/config-roundtrip/cases")).unwrap() {
        let p = d.unwrap().path().join("case.yaml");
        let text = std::fs::read_to_string(p).unwrap_or_default();
        for l in text.lines().filter(|l| l.starts_with("covers:")) {
            named.extend(tag.captures_iter(l).map(|c| c[1].to_string()));
        }
    }
    let mut files = vec![];
    for dir in [
        "crates/frevo-server/tests",
        "crates/frevo-server/src",
        "crates/frevo-server/benches",
    ] {
        let mut stack = vec![repo().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    stack.push(e.path());
                } else if e.path().extension().is_some_and(|x| x == "rs") {
                    files.push(e.path());
                }
            }
        }
    }
    for f in files {
        let text = std::fs::read_to_string(f).unwrap();
        for l in text.lines().filter(|l| {
            l.trim_start().starts_with("// covers:") || l.trim_start().starts_with("/// covers:")
        }) {
            named.extend(tag.captures_iter(l).map(|c| c[1].to_string()));
        }
    }
    let missing: Vec<&String> = ids.iter().filter(|i| !named.contains(*i)).collect();
    assert!(
        missing.is_empty(),
        "scenarios with no case and no test: {missing:?}"
    );
}
