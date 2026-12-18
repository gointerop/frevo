//! config.unknown: unknown, unbound and setter-less keys.

mod common;

use common::parity;
use serde_json::{Value, json};

// covers: config.unknown.001
#[test]
fn unknown_keys_are_ignored() {
    let r = parity("config.unknown.001");
    r.expect("hapi.fhir.default-page-size", json!(3));
    let mut doc = r.doc().clone();
    let mut base = parity("config.source.002").doc().clone();
    doc["properties"]["hapi.fhir"]["default-page-size"] = Value::Null;
    base["properties"]["hapi.fhir"]["default-page-size"] = Value::Null;
    assert_eq!(doc, base, "nothing else differs from config.source.002");
    // HAPI_FHIR_ALLOW_PLACEHOLDER_REFERENCES of config.env.013 names no property
    let text = serde_json::to_string(parity("config.env.013").doc()).unwrap();
    assert!(!text.contains("allow-placeholder-references"));
}

// covers: config.unknown.002
#[test]
fn the_packaged_search_coord_keys_bind_to_nothing() {
    let packaged = parity("config.source.002");
    let text = serde_json::to_string(packaged.doc()).unwrap();
    assert!(
        !text.contains("search-coord"),
        "no property carries the search-coord keys"
    );
    let r = parity("config.unknown.002");
    assert_eq!(
        r.doc(),
        packaged.doc(),
        "setting them to abc changes nothing"
    );
}

// covers: config.unknown.003
#[test]
fn keys_documented_at_the_wrong_level_bind_to_nothing() {
    parity("config.unknown.003")
        .expect("hapi.fhir.partitioning", Value::Null)
        .expect(
            "hapi.fhir.install-additional-resources-from-ig-folders",
            json!([]),
        );
    parity("config.unknown.003-b")
        .expect(
            "hapi.fhir.partitioning.database-partition-mode-enabled",
            json!(true),
        )
        .expect(
            "hapi.fhir.partitioning.patient-id-partitioning-mode",
            json!(true),
        )
        .expect(
            "hapi.fhir.partitioning.request-tenant-partitioning-mode",
            json!(false),
        );
}

// covers: config.unknown.004
#[test]
fn keys_outside_hapi_fhir_are_kept_for_reads() {
    let r = parity("config.unknown.004");
    let props = r.doc()["properties"].as_object().unwrap();
    assert!(
        props.keys().all(|k| k.starts_with("hapi.fhir")),
        "spring.*, server.*, management.* are not properties"
    );
    r.expect_read("spring.ai.mcp.server.enabled", json!("false"))
        .expect_gate("mcp", false);
    // spring.elasticsearch.* is the one exception: bound and type-checked (config.gate.024)
    parity("config.gate.024-g").expect_failure();
}

// covers: config.unknown.005
#[test]
fn a_setter_less_property_fails_when_set_to_a_new_value() {
    // the WARN line carries the wrapper of the CqlProperties bean that holds it, then INFO
    parity("config.unknown.005")
        .expect_refresh_failure(
            &common::bind_wrapper("cqlProperties", "CqlProperties", "hapi.fhir.cr.cql"),
            true,
            true,
        )
        .expect_analysis(
            "Failed to bind properties under 'hapi.fhir.cr.cql.runtime' to ca.uhn.fhir.jpa.starter.cr.CqlRuntimeProperties:",
            &[
                "    Property: hapi.fhir.cr.cql.runtime.enable-validation",
                "    Value: \"true\"",
                "    Reason: java.lang.IllegalStateException: No setter found for property: enable-validation",
            ],
        );
    // DEBT-0026: its current value starts
    parity("config.unknown.005-b")
        .expect("hapi.fhir.cr.cql.runtime.enable-validation", json!(false));
}

// covers: config.unknown.006
#[test]
fn the_getter_only_remote_terminology_map() {
    parity("config.unknown.006").expect_analysis(
        "Failed to bind properties under 'hapi.fhir' to ca.uhn.fhir.jpa.starter.AppProperties:",
        &["    Reason: java.lang.IllegalStateException: No setter found for property: remote-terminology-services-map"],
    );
    parity("config.unknown.006-b").expect(
        "hapi.fhir.remote-terminology-service.a.url",
        json!("http://x"),
    );
}

// covers: config.unknown.007
#[test]
fn a_set_key_this_build_does_not_act_on_is_accepted_silently() {
    // No HAPI counterpart for "silently" beyond the record's empty standard error; the
    // scenario's text is asserted directly.
    let r = parity("config.unknown.007");
    r.expect("hapi.fhir.bulk-export-enabled", json!(true));
    let printed: serde_json::Value =
        serde_json::from_str(&r.stdout).expect("standard output is the document only");
    assert_eq!(&printed, r.doc());
    assert_eq!(r.stderr, "", "nothing about the key on standard error");
    assert!(
        !r.stdout.to_lowercase().contains("not implemented")
            && !r.stdout.to_lowercase().contains("ignored")
    );
}

// covers: config.unknown.008
#[test]
fn the_setter_less_derived_properties_fail_when_set() {
    for (id, bean, class, prefix, setting) in [
        (
            "config.unknown.008",
            "cqlData",
            "CqlData",
            "hapi.fhir.cr.cql.data",
            "retrieve-settings",
        ),
        (
            "config.unknown.008-b",
            "cqlProperties",
            "CqlProperties",
            "hapi.fhir.cr.cql",
            "retrieve-settings",
        ),
        (
            "config.unknown.008-c",
            "cqlTerminologyProperties",
            "CqlTerminologyProperties",
            "hapi.fhir.cr.cql.terminology",
            "terminology-settings",
        ),
    ] {
        let r = parity(id);
        r.expect_refresh_failure(&common::bind_wrapper(bean, class, prefix), true, true)
            .expect_analysis(
                // the bean's CGLIB proxy class, as HAPI prints it
                &format!(
                    "Failed to bind properties under '{prefix}' to ca.uhn.fhir.jpa.starter.cr.{class}$$SpringCGLIB$$0:"
                ),
                &[],
            );
        // then a blank line, the reason (no Property:, Value: or Origin: line), the plain action
        let lines = r.failure_lines();
        let at = lines
            .iter()
            .position(|l| l.starts_with("Failed to bind properties under"))
            .expect("description");
        assert_eq!(
            &lines[at + 1..],
            [
                String::new(),
                format!(
                    "    Reason: java.lang.IllegalStateException: No setter found for property: {setting}"
                ),
                String::new(),
                "Action:".to_string(),
                String::new(),
                "Update your application's configuration".to_string(),
            ],
            "case {id}"
        );
    }
}

/// The `bound` rows of keys.md section 5: (inventory key, canonical path).
fn bound_keys() -> Vec<(String, String)> {
    let keys_md = common::repo()
        .join("openspec/changes/archive/2026-12-18-add-config-application-yaml/keys.md");
    let text = std::fs::read_to_string(&keys_md).expect("keys.md");
    text.lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            // | # | key | disposition | path | scenarios | wired by | note |
            if cells.len() < 6 || cells[1].parse::<u32>().is_err() || cells[3] != "bound" {
                return None;
            }
            Some((
                cells[2].trim_matches('`').to_string(),
                cells[4].trim_matches('`').to_string(),
            ))
        })
        .collect()
}

/// A key name in a form that ignores Spring's relaxed spellings (case, `-` and `_`).
fn relaxed(key: &str) -> String {
    key.chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

fn lines_of(case: &str, file: &str) -> Vec<String> {
    let p = common::harness().join("cases").join(case).join(file);
    std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .lines()
        .map(str::to_string)
        .collect()
}

/// Runs `frevo-config effective` with only the packaged files plus `yaml` in the working
/// directory's `application.yaml` and `env` in the environment.
fn run_with(id: &str, yaml: &str, env: Vec<(String, String)>) -> common::Run {
    let dir = std::env::temp_dir()
        .join("frevo-config-tests")
        .join("unknown-007-cases")
        .join(format!("{id}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("files")).expect("case directory");
    if !yaml.is_empty() {
        std::fs::write(dir.join("files/application.yaml"), yaml).expect("application.yaml");
    }
    common::run_case(common::Case {
        id: id.to_string(),
        dir,
        covers: vec!["config.unknown.007".to_string()],
        env,
        args: Vec::new(),
        random: Vec::new(),
        process: Vec::new(),
        deviation: None,
    })
}

/// Asserts the scenario's THEN clause for one run: Frevo starts, the key is bound to a
/// value other than the packaged one, and nothing but the document is written.
fn assert_silent(r: &common::Run, baseline: &common::Run, paths: &[String], what: &str) {
    assert_eq!(
        r.exit, 0,
        "{what}: frevo-config did not start\nstdout:\n{}\nstderr:\n{}",
        r.stdout, r.stderr
    );
    assert_eq!(
        r.stderr, "",
        "{what}: nothing about the key on standard error"
    );
    let printed: Value =
        serde_json::from_str(&r.stdout).expect("standard output is the document only");
    assert_eq!(
        &printed,
        r.doc(),
        "{what}: standard output is the document only"
    );
    for p in paths {
        assert!(r.has(p), "{what}: {p} is not reported");
        assert_ne!(
            r.get(p),
            baseline.get(p),
            "{what}: {p} is reported with its packaged value, so the key was not bound"
        );
    }
}

// covers: config.unknown.007
#[test]
fn every_bound_key_set_to_a_non_default_value_is_accepted_silently() {
    // The non-default values are config.key.005-.007's (all-keys.*, generated from keys.md
    // by make_cases.py); line i of the three files sets the same property.
    let kebab = lines_of("all-keys-kebab.yaml", "files/application.yaml");
    let yaml = lines_of("all-keys.yaml", "files/application.yaml");
    let env = lines_of("all-keys.env", "env");
    assert_eq!(kebab.len(), yaml.len());
    assert_eq!(kebab.len(), env.len());
    // Where the packaged file already sets the corpus value, another value of the type:
    // the scenario is about a value other than the one this build starts with.
    let packaged_equal = [
        (
            "hapi.fhir.cr.cql.data.terminology-parameter-mode",
            "USE_INLINE_CODES",
        ),
        (
            "hapi.fhir.cr.cql.terminology.valueset-expansion-mode",
            "USE_EXPAND_OPERATION",
        ),
        (
            "hapi.fhir.cr.cql.terminology.valueset-membership-mode",
            "USE_VALIDATE_CODE_OPERATION",
        ),
        ("hapi.fhir.narrative-enabled", "true"),
        ("hapi.fhir.openapi-enabled", "false"),
    ];
    let split = |l: &String, sep: &str| -> (String, String) {
        let (k, v) = l.split_once(sep).expect("key and value");
        (k.to_string(), v.to_string())
    };
    let kebab: Vec<(String, String)> = kebab.iter().map(|l| split(l, ": ")).collect();
    let yaml_keys: Vec<String> = yaml.iter().map(|l| split(l, ": ").0).collect();
    let env: Vec<(String, String)> = env.iter().map(|l| split(l, "=")).collect();
    let value = |i: usize, from_env: bool| -> String {
        match packaged_equal.iter().find(|(p, _)| *p == kebab[i].0) {
            Some((_, v)) => v.to_string(),
            None if from_env => env[i].1.clone(),
            None => kebab[i].1.clone(),
        }
    };

    let baseline = run_with("config.unknown.007-baseline", "", Vec::new());
    assert_eq!(baseline.exit, 0, "the packaged configuration starts");

    let bound = bound_keys();
    assert_eq!(bound.len(), 163, "keys.md section 5 lists 163 bound rows");
    for (n, (key, canonical)) in bound.iter().enumerate() {
        let want = relaxed(key);
        // the property itself, or for an object or map key every member the corpus sets
        let exact: Vec<usize> = (0..kebab.len())
            .filter(|i| relaxed(&kebab[*i].0) == want)
            .collect();
        let at: Vec<usize> = if exact.is_empty() {
            (0..kebab.len())
                .filter(|i| relaxed(&kebab[*i].0).starts_with(&format!("{want}.")))
                .collect()
        } else {
            exact.clone()
        };
        assert!(
            !at.is_empty(),
            "{key}: the all-keys corpus sets nothing for it"
        );
        let mut paths: Vec<String> = at.iter().map(|i| kebab[*i].0.clone()).collect();
        if !exact.is_empty() && !paths.contains(canonical) {
            paths.push(canonical.clone());
        }

        // from YAML, spelled as the inventory spells it where the row is one property
        let text: String = at
            .iter()
            .map(|i| {
                let k = if exact.is_empty() {
                    &yaml_keys[*i]
                } else {
                    key
                };
                format!("{k}: {}\n", value(*i, false))
            })
            .collect();
        let r = run_with(&format!("config.unknown.007-y{n}"), &text, Vec::new());
        assert_silent(
            &r,
            &baseline,
            &paths,
            &format!("{key} from YAML ({text:?})"),
        );

        // from the environment
        let vars: Vec<(String, String)> = at
            .iter()
            .map(|i| (env[*i].0.clone(), value(*i, true)))
            .collect();
        let r = run_with(&format!("config.unknown.007-e{n}"), "", vars.clone());
        assert_silent(
            &r,
            &baseline,
            &paths,
            &format!("{key} from the environment ({vars:?})"),
        );
    }
}

// covers: config.unknown.009
// DEV-0036: HAPI treats java.lang.String as a JavaBean, binding String.isEmpty() as a
// setter-less property, and fails for `bytes` with `No setter found for property: bytes`;
// Frevo binds nothing beneath a String property.
#[test]
fn names_beneath_a_string_property_bind_nothing() {
    for id in ["config.unknown.009", "config.unknown.009-b"] {
        let r = common::run(id);
        assert_eq!(
            r.doc()["properties"],
            common::hapi("config.source.002")["document"]["properties"],
            "{id}: nothing is bound beneath hapi.fhir.server-address"
        );
    }
    let lines = common::recorded_lines("config.unknown.009-b", "config_lines");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("No setter found for property: bytes")),
        "HAPI fails for bytes (DEV-0036 evidence): {lines:#?}"
    );
}
