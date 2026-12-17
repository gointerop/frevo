//! config.properties: `.properties` files with OriginTrackedPropertiesLoader syntax.

mod common;

use common::parity;
use serde_json::json;

// covers: config.properties.001
#[test]
fn the_three_separators() {
    parity("config.properties.001")
        .expect("hapi.fhir.server-address", json!("http://a"))
        .expect("hapi.fhir.mdm-rules-json-location", json!("x"))
        .expect("hapi.fhir.custom-content-path", json!("abc"));
}

// covers: config.properties.002
#[test]
fn comments_contribute_nothing() {
    parity("config.properties.002")
        .expect("hapi.fhir.default-page-size", json!(20))
        .expect("hapi.fhir.max-page-size", json!(2147483647))
        .expect("hapi.fhir.server-address", serde_json::Value::Null)
        .expect("hapi.fhir.expunge-thread-count", json!(3));
}

// covers: config.properties.003
#[test]
fn trailing_whitespace_is_kept_leading_whitespace_is_not() {
    parity("config.properties.003").expect("hapi.fhir.server-address", json!("http://a   "));
}

// covers: config.properties.004
#[test]
fn unicode_escapes_character_escapes_and_line_continuation() {
    parity("config.properties.004")
        .expect("hapi.fhir.custom-content-path", json!("Abc"))
        .expect("hapi.fhir.mdm-rules-json-location", json!("ab"))
        .expect("hapi.fhir.server-address", json!("x\ty"));
}

// covers: config.properties.005
#[test]
fn hash_dash_dash_dash_separates_documents() {
    parity("config.properties.005").expect("hapi.fhir.default-page-size", json!(5));
    parity("config.properties.005-b").expect("hapi.fhir.default-page-size", json!(6));
}

// covers: config.properties.006
#[test]
fn every_value_is_text() {
    parity("config.properties.006").expect("hapi.fhir.graphql-enabled", json!(true));
    // unlike the YAML integer 1 of config.coerce.004
    parity("config.coerce.004").expect_failure();
}

// covers: config.properties.007
#[test]
fn an_empty_value_is_the_empty_string() {
    parity("config.properties.007").expect("hapi.fhir.app-content-path", json!(""));
}

const DPS: &str = "hapi.fhir.default-page-size";
const MPS: &str = "hapi.fhir.max-page-size";

// covers: config.properties.008
#[test]
fn document_separators_and_comment_prefixes() {
    // #--- after a ! comment separates: the second document applies
    parity("config.properties.008")
        .expect(MPS, json!(7))
        .expect(DPS, json!(20));
    // !--- straight after a ! comment is a comment: one document, active only for p
    parity("config.properties.008-b")
        .expect(MPS, json!(2147483647))
        .expect(DPS, json!(20));
    // `  #---`, `#----`, `#--- x` and `#--` are comments
    parity("config.properties.008-c")
        .expect(MPS, json!(2147483647))
        .expect(DPS, json!(20));
    // a comment straight after a separator reopens the document before it
    parity("config.properties.008-d").expect(MPS, json!(2147483647));
    // a separator may be followed by whitespace
    parity("config.properties.008-e").expect(MPS, json!(7));
    // #--- straight after a # comment is a comment
    parity("config.properties.008-f").expect(MPS, json!(2147483647));
    // an empty document is dropped
    parity("config.properties.008-g")
        .expect(DPS, json!(5))
        .expect(MPS, json!(7));
}

// covers: config.properties.009
#[test]
fn a_key_ending_brackets_expands_to_indexed_elements() {
    parity("config.properties.009").expect(
        "hapi.fhir.supported-resource-types",
        json!(["Patient", "Obs ", "a,b", ""]),
    );
    parity("config.properties.009-b").expect("hapi.fhir.supported-resource-types", json!([""]));
}

// covers: config.properties.010
#[test]
fn a_properties_file_is_read_as_iso_8859_1() {
    parity("config.properties.010").expect("hapi.fhir.server-address", json!("caf\u{c3}\u{a9}"));
    parity("config.properties.010-b").expect("hapi.fhir.server-address", json!("caf\u{e9}"));
}

// covers: config.properties.011
#[test]
fn a_malformed_unicode_escape_fails_to_start() {
    for id in [
        "config.properties.011",
        "config.properties.011-b",
        "config.properties.011-c",
    ] {
        parity(id)
            .expect_run_failed(&["java.lang.IllegalStateException: Malformed \\uxxxx encoding."]);
    }
    // later on a comment line the escape is skipped unread
    parity("config.properties.011-d").expect(DPS, json!(3));
}

// covers: config.properties.012
#[test]
fn origin_columns_follow_springs_count() {
    parity("config.properties.012")
        .expect_line("    Origin: URL [file:application.properties] - 1:43");
    parity("config.properties.012-b").expect_failure();
    // an empty value's origin is the next line at column 0
    parity("config.properties.012-c")
        .expect_line("    Origin: URL [file:application.properties] - 2:0");
    // with no final line break the line is counted once more
    parity("config.properties.012-d").expect_failure();
}
