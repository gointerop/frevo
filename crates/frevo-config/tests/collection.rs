//! config.collection and config.object: collections, maps and nested objects across sources.

mod common;

use common::parity;
use serde_json::{Value, json};

// covers: config.collection.001
#[test]
fn the_highest_source_replaces_a_whole_list() {
    parity("config.collection.001").expect("hapi.fhir.logical-urls", json!(["http://x/*"]));
}

// covers: config.collection.002
#[test]
fn an_index_gap_fails_to_start() {
    // HAPI's description line carries a Java identity hash (`Bindable@<hex>`) that differs
    // between HAPI processes; config.oracle.003 masks it on both sides of every comparison.
    let r = parity("config.collection.002");
    r.expect_failure()
        .expect_line("    Property: hapi.fhir.supportedresourcetypes[1]")
        .expect_line("    Value: \"Patient\"")
        .expect_line(
            "    Reason: The elements [hapi.fhir.supportedresourcetypes[1]] were left unbound.",
        );
}

// covers: config.collection.003
#[test]
fn maps_merge_entries_across_sources() {
    let r = parity("config.collection.003");
    let mut keys: Vec<String> = r
        .get("hapi.fhir.tester")
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(keys, ["home", "other"]);
    r.expect(
        "hapi.fhir.tester.other.refuse-to-fetch-third-party-urls",
        json!(true),
    )
    .expect("hapi.fhir.tester.other.fhir-version", json!("R4"))
    .expect("hapi.fhir.tester.other.server-address", Value::Null);
}

// covers: config.collection.004
#[test]
fn map_keys_are_kept_verbatim() {
    let r = parity("config.collection.004");
    r.expect(
        "hapi.fhir.implementation-guides.ips_1_0_0.name",
        json!("ips"),
    )
    .expect("hapi.fhir.implementation-guides.Swiss.name", json!("swiss"))
    .expect("hapi.fhir.cr.cql.namespaces.Mixed_Key", json!("http://m"));
}

// covers: config.collection.005
#[test]
fn a_string_map_takes_dotted_keys_whole() {
    parity("config.collection.005").expect(
        "hapi.fhir.cr.cql.namespaces",
        json!({"hl7.fhir.uv.cql": "http://hl7.org/fhir/uv/cql", "hl7.fhir.us.cql": "http://hl7.org/fhir/us/cql"}),
    );
}

// covers: config.collection.006
#[test]
fn collections_with_no_setter_still_bind() {
    parity("config.collection.006")
        .expect("hapi.fhir.custom-interceptor-classes", json!(["a.B"]))
        .expect("hapi.fhir.custom-provider-classes", json!(["c.D"]))
        .expect("hapi.fhir.local-base-urls", json!(["http://l"]))
        .expect(
            "hapi.fhir.auto-version-reference-at-paths",
            json!(["Device.patient", "Observation.subject"]),
        );
}

// covers: config.collection.007
#[test]
fn a_map_entrys_fields_bind_from_every_source() {
    parity("config.collection.007")
        .expect("hapi.fhir.tester.home.name", json!("N"))
        .expect(
            "hapi.fhir.tester.home.server-address",
            json!("http://localhost:8080/fhir"),
        );
    // an entry whose fields bind nothing is not added
    parity("config.collection.007-b").expect("hapi.fhir.tester", Value::Null);
    // a JSON {} at a map property is an empty map
    parity("config.collection.007-c").expect("hapi.fhir.tester", json!({}));
}

// covers: config.collection.008
#[test]
fn empty_values_and_null_elements_in_lists() {
    parity("config.collection.008").expect("hapi.fhir.logical-urls", json!([]));
    parity("config.collection.008-b").expect_reason(
        "The elements [hapi.fhir.searchprefetchthresholds[1],hapi.fhir.searchprefetchthresholds[2]] were left unbound.",
    );
}
