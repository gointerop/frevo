//! server.params.004: parameter names are shown in Java `HashMap` iteration order, checked
//! against the table the probe's JVM wrote (`harness/server-probe/hashmap-order.json`,
//! `HashMapOrder.java`: for each name sequence and each prefix of 1 to 64 names, the order of
//! one-by-one insertion and of `new HashMap<>(map)`).
//!
//! Black-box: the order is read from server.route.011's diagnostics
//! (`... with parameters [[<names>]]`), for a `GET` with a query (HAPI's own parser, inserted
//! one by one: `insert`) and a `DELETE` (a copy of the container's map: `copy`), as the probe
//! cases `server.params.004-a` to `-d` show it.

mod common;

use common::{Frevo, Launch, free_port, repo};
use serde_json::{Value, json};

fn table() -> Value {
    let p = repo().join("harness/server-probe/hashmap-order.json");
    serde_json::from_str(&std::fs::read_to_string(&p).expect("hashmap-order.json is recorded"))
        .expect("JSON")
}

/// The value sent for a name: one that does not change how the request is answered.
fn value(name: &str) -> &'static str {
    match name {
        "_format" => "json",
        "_pretty" => "true",
        "_summary" => "true",
        "_elements" => "id",
        _ => "1",
    }
}

fn shown(f: &Frevo, method: &str, names: &[String]) -> Result<Vec<String>, String> {
    let q: Vec<String> = names.iter().map(|n| format!("{n}={}", value(n))).collect();
    let req = json!({"method": method, "target": format!("/fhir/$foo?{}", q.join("&"))});
    let (resp, _) = f.exchange(&req);
    let body: Value = serde_json::from_slice(&resp.compared_body()).map_err(|e| {
        format!(
            "{method} with {} names: status {}, body not JSON ({e})",
            names.len(),
            resp.status
        )
    })?;
    let d = body["issue"][0]["diagnostics"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let start = d.find("with parameters [[").ok_or_else(|| {
        format!(
            "{method} with {} names: diagnostics {d:?} carry no parameter list",
            names.len()
        )
    })?;
    let rest = &d[start + "with parameters [[".len()..];
    let end = rest
        .rfind("]]")
        .ok_or_else(|| format!("unterminated list in {d:?}"))?;
    Ok(rest[..end].split(", ").map(str::to_string).collect())
}

// covers: server.params.004
#[test]
fn parameter_names_are_in_java_hashmap_order() {
    let t = table();
    assert!(
        t["java.version"].as_str().unwrap_or("").starts_with("17")
            || t["java.version"].as_str().unwrap_or("").starts_with("21"),
        "the table is the image JVM's"
    );
    let f = Frevo::listening(&Launch {
        port: Some(free_port()),
        ..Default::default()
    });
    let mut failures = Vec::new();
    let mut checked = 0;
    for (seq, s) in t["sequences"].as_object().expect("sequences") {
        for p in s["prefixes"].as_array().unwrap() {
            let n = p["n"].as_u64().unwrap() as usize;
            let names: Vec<String> = s["names"].as_array().unwrap()[..n]
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect();
            // _getpages and its offset select the paging handler (server.route.016), not the
            // operation whose diagnostics show the names
            if names.iter().any(|x| x.starts_with("_getpages")) {
                continue;
            }
            for (method, key) in [("GET", "insert"), ("DELETE", "copy")] {
                let want: Vec<String> = p[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string())
                    .collect();
                checked += 1;
                match shown(&f, method, &names) {
                    Ok(got) if got == want => {}
                    Ok(got) => {
                        failures.push(format!("{seq} n={n} {method}: JVM {want:?}, frevo {got:?}"))
                    }
                    Err(e) => failures.push(format!("{seq} n={n}: {e}")),
                }
            }
        }
    }
    assert!(
        checked > 100,
        "the table covers too little ({checked} orders)"
    );
    assert!(
        failures.is_empty(),
        "{} of {checked} orders differ from the JVM's; first: {}",
        failures.len(),
        failures
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
