//! config.args: command-line arguments and SPRING_APPLICATION_JSON.

mod common;

use common::parity;
use serde_json::json;

// covers: config.args.001
#[test]
fn arguments_override_every_other_source() {
    parity("config.args.001").expect("hapi.fhir.default-page-size", json!(4));
}

// covers: config.args.002
#[test]
fn argument_names_are_relaxed() {
    parity("config.args.002").expect("hapi.fhir.reindex-thread-count", json!(4));
}

// covers: config.args.003
#[test]
fn other_arguments_are_ignored() {
    let r = parity("config.args.003");
    assert_eq!(r.doc(), parity("config.source.002").doc());
}

// covers: config.args.004
#[test]
fn an_argument_with_no_value_is_the_empty_string() {
    parity("config.args.004").expect("hapi.fhir.server-address", json!(""));
}

// covers: config.args.005
#[test]
fn a_repeated_argument_joins_its_values_with_commas() {
    parity("config.args.005").expect("hapi.fhir.supported-resource-types", json!(["A", "B"]));
}

// covers: config.args.006
#[test]
fn spring_application_json_is_flattened_like_yaml() {
    parity("config.args.006").expect("hapi.fhir.server-address", json!("json"));
    parity("config.args.006-b")
        .expect("hapi.fhir.default-page-size", json!(7))
        .expect("hapi.fhir.graphql-enabled", json!(true))
        .expect("hapi.fhir.mdm-rules-json-location", json!("1.1"))
        .expect("hapi.fhir.server-address", json!("true"));
}

/// Jackson's location line of config.args.007 and .009 (column 2 in both).
const JACKSON_LOCATION: &str = " at [Source: REDACTED (`StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION` disabled); line: 1, column: 2]";

// covers: config.args.007
#[test]
fn invalid_spring_application_json_fails_to_start() {
    // In the image Spring's JsonParserFactory picks Jackson 2. The third line is Jackson's
    // second message line, led by one space: a message line, not a frame (config.error.009).
    let r = parity("config.args.007");
    r.expect_chain(&[
        "org.springframework.boot.json.JsonParseException: Cannot parse JSON",
        "Caused by: com.fasterxml.jackson.core.JsonParseException: Unexpected character ('b' (code 98)): was expecting double-quote to start field name",
        JACKSON_LOCATION,
    ]);
    // before the context exists: the ERROR line is the only log line
    assert_eq!(r.logged().len(), 1, "only the ERROR line");
}

// covers: config.args.008
#[test]
fn spring_application_json_as_an_argument() {
    parity("config.args.008").expect("hapi.fhir.default-page-size", json!(7));
    parity("config.args.008-b").expect("hapi.fhir.default-page-size", json!(7));
    parity("config.args.008-c").expect("hapi.fhir.default-page-size", json!(4));
    parity("config.args.008-d").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.default-page-size' to java.lang.Integer:",
        &["    Origin: \"spring.application.json\" from property source \"commandLineArgs\""],
    );
}

// covers: config.args.009
#[test]
fn spring_application_json_as_a_system_property() {
    parity("config.args.009").expect("hapi.fhir.default-page-size", json!(8));
    parity("config.args.009-b").expect("hapi.fhir.default-page-size", json!(8));
    parity("config.args.009-c").expect("hapi.fhir.default-page-size", json!(7));
    parity("config.args.009-d").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.default-page-size' to java.lang.Integer:",
        &["    Origin: \"spring.application.json\" from property source \"systemProperties\""],
    );
    // an invalid value set this way fails during context refresh: WARN, no INFO
    parity("config.args.009-d").expect_refresh_failure(
        &common::scan_wrapper("common/PartitionModeConfigurer.class"),
        false,
        true,
    );
    // Without the single quotes the JVM strips the double quotes: Jackson's three lines,
    // before the context exists (no WARN, no INFO).
    let r = parity("config.args.009-e");
    r.expect_chain(&[
        "org.springframework.boot.json.JsonParseException: Cannot parse JSON",
        "Caused by: com.fasterxml.jackson.core.JsonParseException: Unexpected character ('h' (code 104)): was expecting double-quote to start field name",
        JACKSON_LOCATION,
    ]);
    assert_eq!(r.logged().len(), 1, "only the ERROR line");
}

// covers: config.args.010
#[test]
fn an_empty_argument_name_is_invalid() {
    parity("config.args.010")
        .expect_run_failed(&["java.lang.IllegalArgumentException: Invalid argument syntax: --=x"]);
}

// covers: config.args.011
#[test]
fn double_dash_ends_option_parsing() {
    parity("config.args.011").expect("hapi.fhir.default-page-size", json!(20));
    parity("config.args.011-b")
        .expect("hapi.fhir.default-page-size", json!(3))
        .expect("hapi.fhir.max-page-size", json!(2147483647));
}

// covers: config.args.012
#[test]
fn the_first_equals_sign_splits_name_from_value() {
    parity("config.args.012").expect("hapi.fhir.server-address", json!("a=b"));
}

const DPS: &str = "hapi.fhir.default-page-size";

// covers: config.args.013
// DEV-0037: HAPI's JVM refuses to start on these option variables; Frevo reads only their -D
// tokens and starts.
#[test]
fn jvm_start_refusals_from_the_option_variables_are_not_reproduced() {
    for (id, hapi_says) in [
        (
            "config.args.013",
            "Error: Cannot specify main class in environment variable JDK_JAVA_OPTIONS",
        ),
        ("config.args.013-b", "Unrecognized option: -Xbogus"),
        ("config.args.013-c", "java.lang.ExceptionInInitializerError"),
    ] {
        let r = common::run(id);
        assert_eq!(
            r.doc()["properties"],
            common::hapi("config.source.002")["document"]["properties"],
            "{id}: Frevo starts on the packaged configuration"
        );
        let h = common::hapi(id);
        assert_ne!(
            h["exit"],
            json!(0),
            "{id}: HAPI's JVM refuses to start (DEV-0037 evidence)"
        );
        let mut text = common::recorded_lines(id, "stderr");
        text.extend(common::recorded_lines(id, "stdout"));
        assert!(
            text.iter().any(|l| l.contains(hapi_says)),
            "{id}: HAPI's JVM prints {hapi_says:?} (DEV-0037 evidence): {text:#?}"
        );
    }
    let mut text = common::recorded_lines("config.args.013-c", "stderr");
    text.extend(common::recorded_lines("config.args.013-c", "stdout"));
    assert!(
        text.iter()
            .any(|l| l.contains("NoSuchFileException: /nonexist/lib/modules")),
        "DEV-0037 evidence for -Djava.home"
    );
    // -Djava.class.path does not break HAPI's JVM: graded by equality (config.source.040)
    parity("config.args.013-d").expect("hapi.fhir.server-address", json!("/app/main.war"));
}

// covers: config.args.014
#[test]
fn spring_application_json_is_found_by_relaxed_name_first_and_only_the_first_is_read() {
    for id in ["config.args.014", "config.args.014-b", "config.args.014-c"] {
        parity(id).expect(DPS, json!(5));
    }
    // --spring.applicationJson, spring.application-json and SPRING_APPLICATIONJSON are not read
    for id in [
        "config.args.014-d",
        "config.args.014-e",
        "config.args.014-f",
    ] {
        parity(id).expect(DPS, json!(20));
    }
    // an empty first value passes the search on to the literal lookups
    parity("config.args.014-g").expect(DPS, json!(6));
    // a lower JSON is ignored even when malformed
    parity("config.args.014-h").expect(DPS, json!(5));
    // below the arguments, above the system properties, wherever it came from
    parity("config.args.014-i").expect(DPS, json!(4));
    parity("config.args.014-j").expect(DPS, json!(5));
    // an empty object adds no source
    let k = parity("config.args.014-k");
    assert_eq!(
        k.doc()["properties"],
        common::hapi("config.source.002")["document"]["properties"]
    );
}

// covers: config.args.014
// DEV-0032 (extension awaiting the owner's confirmation, register-entries.md): two relaxed
// spellings of spring.application.json in one source fail as config.relaxed.007 does, where
// HAPI starts with the spelling HashSet order puts first.
#[test]
fn two_relaxed_spellings_of_spring_application_json_in_one_source_fail() {
    let r = common::run("config.args.014-l");
    r.expect_failure();
    for spelling in ["Spring.Application.Json", "spring.application.JSON"] {
        assert!(
            r.stdout.contains(spelling),
            "the report names {spelling}:\n{}",
            r.stdout
        );
    }
    assert_eq!(
        common::hapi("config.args.014-l")["exit"],
        json!(0),
        "HAPI starts (DEV-0032 evidence)"
    );
}

// covers: config.args.015
#[test]
fn spring_application_json_is_parsed_as_jackson_parses_it() {
    parity("config.args.015")
        .expect_failure()
        .expect_text("No content to map due to end-of-input");
    // null at the root: a NullPointerException not wrapped by Spring's JsonParseException
    let b = parity("config.args.015-b");
    b.expect_chain_line_starting("java.lang.NullPointerException");
    assert!(
        !b.chain().iter().any(|l| l.contains("JsonParseException")),
        "{:#?}",
        b.chain()
    );
    parity("config.args.015-c");
    parity("config.args.015-d")
        .expect_failure()
        .expect_text(" at [Source: ");
    parity("config.args.015-e");
    // text after the root object is ignored
    parity("config.args.015-f").expect(DPS, json!(5));
    // an empty [] below the root stays a value
    parity("config.args.015-g").expect("hapi.fhir.supported-resource-types", json!([]));
    // a BigInteger and a Long by size
    parity("config.args.015-h")
        .expect("hapi.fhir.server-address", json!("12345678901234567890"))
        .expect("hapi.fhir.custom-content-path", json!("12345678901"));
    // a lone surrogate escape prints as ?
    parity("config.args.015-i")
        .expect_failure()
        .expect_line("    Value: \"a?b\"");
    // Jackson's stream limits: nesting depth 1000, number length 1000
    for id in ["config.args.015-j", "config.args.015-k"] {
        parity(id)
            .expect_failure()
            .expect_text("exceeds the maximum allowed (1000");
    }
}
