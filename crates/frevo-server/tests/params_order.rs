//! server.params.004 and .009: parameter names are shown in Java `HashMap` iteration order,
//! checked against the table the probe's JVM wrote (`harness/server-probe/hashmap-order.json`,
//! `HashMapOrder.java`): for each name sequence and each prefix of 1 to 64 names, the order
//! of the maps HAPI builds (add-server-skeleton task 10a):
//!
//! - `parse`: HAPI's own parser (server.params.001, .006), the image's
//!   `UrlUtil.parseQueryString` (`computeIfAbsent` into a `HashMap`, then `put` of each entry,
//!   in that map's iteration order, into a second `HashMap`): a `GET` or `POST` with a query;
//! - `copy`: `new HashMap<>(map)` of the container's map in arrival order (server.params.005):
//!   `DELETE`, `PUT`, `PATCH` with a query (server.params.004-c, .005-b, .005-j), and a form
//!   `POST` with no query (server.params.004-e);
//! - `sanitised`: the prefix plus the name `q<` parsed as `parse`, then rebuilt with each name
//!   sanitised (`RequestDetails.setParameters`, `Collectors.toMap`, server.params.009).
//!
//! Black-box: the order is read from server.route.011's diagnostics
//! (`... with parameters [[<names>]]`), as the probe cases `server.params.004-a` to `-d` and
//! `server.params.009-a` show it.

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

/// How the names travel: in the query, or as a form body with no query.
#[derive(Clone, Copy)]
enum Carrier {
    Query,
    Form,
}

fn shown(
    f: &Frevo,
    method: &str,
    carrier: Carrier,
    names: &[String],
    extra: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut q: Vec<String> = names.iter().map(|n| format!("{n}={}", value(n))).collect();
    if let Some(e) = extra {
        q.push(e.to_string());
    }
    let q = q.join("&");
    let req = match carrier {
        Carrier::Query => json!({"method": method, "target": format!("/fhir/$foo?{q}")}),
        Carrier::Form => json!({
            "method": method,
            "target": "/fhir/$foo",
            "headers": [["Content-Type", "application/x-www-form-urlencoded"]],
            "body": q,
        }),
    };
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

/// One way of building the map: the method, how the names are sent, the table column it is
/// graded against, and an extra query piece appended after the names.
struct Way {
    label: &'static str,
    method: &'static str,
    carrier: Carrier,
    column: &'static str,
    extra: Option<&'static str>,
}

fn grade(ways: &[Way]) {
    let t = table();
    assert!(
        t["java.version"].as_str().unwrap_or("").starts_with("21"),
        "the table is the pinned image JVM's (Java 21)"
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
            for w in ways {
                let want: Vec<String> = p[w.column]
                    .as_array()
                    .unwrap_or_else(|| {
                        panic!(
                            "hashmap-order.json has no `{}` column: re-record it",
                            w.column
                        )
                    })
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string())
                    .collect();
                checked += 1;
                match shown(&f, w.method, w.carrier, &names, w.extra) {
                    Ok(got) if got == want => {}
                    Ok(got) => failures.push(format!(
                        "{seq} n={n} {}: JVM {want:?}, frevo {got:?}",
                        w.label
                    )),
                    Err(e) => failures.push(format!("{seq} n={n} {}: {e}", w.label)),
                }
            }
        }
    }
    assert!(
        checked > 100 * ways.len(),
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

// covers: server.params.004
// covers: server.params.001
#[test]
fn hapi_parser_order_for_get_and_post_queries() {
    grade(&[
        Way {
            label: "GET query (parse)",
            method: "GET",
            carrier: Carrier::Query,
            column: "parse",
            extra: None,
        },
        Way {
            label: "POST query (parse)",
            method: "POST",
            carrier: Carrier::Query,
            column: "parse",
            extra: None,
        },
    ]);
}

// covers: server.params.004
// covers: server.params.005
#[test]
fn container_map_copy_order_for_the_other_methods() {
    grade(&[
        Way {
            label: "DELETE query (copy)",
            method: "DELETE",
            carrier: Carrier::Query,
            column: "copy",
            extra: None,
        },
        Way {
            label: "PUT query (copy)",
            method: "PUT",
            carrier: Carrier::Query,
            column: "copy",
            extra: None,
        },
        Way {
            label: "PATCH query (copy)",
            method: "PATCH",
            carrier: Carrier::Query,
            column: "copy",
            extra: None,
        },
        Way {
            label: "POST form body, no query (copy)",
            method: "POST",
            carrier: Carrier::Form,
            column: "copy",
            extra: None,
        },
    ]);
}

// covers: server.params.009
// covers: server.params.004
#[test]
fn sanitised_rebuild_order() {
    grade(&[Way {
        label: "GET query plus q< (sanitised)",
        method: "GET",
        carrier: Carrier::Query,
        column: "sanitised",
        extra: Some("q%3C=1"),
    }]);
}

// ---------------------------------------------------------------------------------------
// The same table against the parameter stage itself (`frevo_server::params::build`), so the
// order is graded apart from routing and the OperationOutcome that show it over the wire.
// ---------------------------------------------------------------------------------------

mod stage {
    use super::{Carrier, table, value};
    use axum::body::Bytes;
    use axum::http::{HeaderMap, HeaderValue, Method, header::CONTENT_TYPE};
    use frevo_server::params::{Body, BodyUse, body_use, build};

    fn names(method: &Method, carrier: Carrier, names: &[String], extra: Option<&str>) -> String {
        let mut q: Vec<String> = names.iter().map(|n| format!("{n}={}", value(n))).collect();
        if let Some(e) = extra {
            q.push(e.to_string());
        }
        let q = q.join("&");
        let mut headers = HeaderMap::new();
        let (query, raw) = match carrier {
            Carrier::Query => (Some(q.as_str()), Bytes::new()),
            Carrier::Form => {
                headers.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static("application/x-www-form-urlencoded"),
                );
                (None, Bytes::from(q.clone()))
            }
        };
        let body = match body_use(method, query, &headers) {
            BodyUse::None => None,
            BodyUse::Contents => Some(Body::Contents(Ok(raw))),
            BodyUse::ContainerForm => Some(Body::ContainerForm(Some(raw))),
        };
        match build(method, query, &headers, body.as_ref()) {
            Ok(b) => b.params.key_set_string(),
            Err(e) => format!("error {e:?}"),
        }
    }

    fn grade(ways: &[(&str, Method, Carrier, &str, Option<&str>)]) {
        let t = table();
        let mut failures = Vec::new();
        let mut checked = 0;
        for (seq, s) in t["sequences"].as_object().expect("sequences") {
            for p in s["prefixes"].as_array().unwrap() {
                let n = p["n"].as_u64().unwrap() as usize;
                let all: Vec<String> = s["names"].as_array().unwrap()[..n]
                    .iter()
                    .map(|v| v.as_str().unwrap().to_string())
                    .collect();
                for (label, method, carrier, column, extra) in ways {
                    let want = format!(
                        "[{}]",
                        p[*column]
                            .as_array()
                            .unwrap_or_else(|| panic!("no `{column}` column: re-record"))
                            .iter()
                            .map(|v| v.as_str().unwrap())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    checked += 1;
                    let got = names(method, *carrier, &all, *extra);
                    if got != want {
                        failures.push(format!("{seq} n={n} {label}: JVM {want}, frevo {got}"));
                    }
                }
            }
        }
        assert!(checked > 100 * ways.len(), "{checked} orders");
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

    // covers: server.params.004
    // covers: server.params.001
    #[test]
    fn stage_hapi_parser_order() {
        grade(&[
            ("GET query", Method::GET, Carrier::Query, "parse", None),
            ("POST query", Method::POST, Carrier::Query, "parse", None),
        ]);
    }

    // covers: server.params.004
    // covers: server.params.005
    #[test]
    fn stage_container_copy_order() {
        grade(&[
            ("DELETE query", Method::DELETE, Carrier::Query, "copy", None),
            ("PUT query", Method::PUT, Carrier::Query, "copy", None),
            ("PATCH query", Method::PATCH, Carrier::Query, "copy", None),
            (
                "POST form, no query",
                Method::POST,
                Carrier::Form,
                "copy",
                None,
            ),
        ]);
    }

    // covers: server.params.009
    // covers: server.params.004
    #[test]
    fn stage_sanitised_rebuild_order() {
        grade(&[(
            "GET query plus q<",
            Method::GET,
            Carrier::Query,
            "sanitised",
            Some("q%3C=1"),
        )]);
    }
}
