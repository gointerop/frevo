//! config.placeholder: `${...}` resolution, lenient when binding, strict for named reads.

mod common;

use common::parity;
use serde_json::{Value, json};

// covers: config.placeholder.001
#[test]
fn a_placeholder_with_a_default() {
    parity("config.placeholder.001")
        .expect("hapi.fhir.server-address", json!("http://fallback/fhir"));
    parity("config.placeholder.001-b").expect("hapi.fhir.server-address", json!("http://env/fhir"));
}

// covers: config.placeholder.002
#[test]
fn nested_defaults() {
    parity("config.placeholder.002").expect("hapi.fhir.mdm-rules-json-location", json!("nested"));
    parity("config.placeholder.002-b").expect("hapi.fhir.mdm-rules-json-location", json!("y"));
}

// covers: config.placeholder.003
#[test]
fn a_placeholder_names_another_property_by_any_spelling() {
    parity("config.placeholder.003").expect("hapi.fhir.custom-content-path", json!("nested"));
}

// covers: config.placeholder.004
#[test]
fn an_unresolvable_placeholder_in_a_bound_string_stays_literal() {
    parity("config.placeholder.004")
        .expect("hapi.fhir.supported-resource-types", json!(["${nope3}"]));
}

// covers: config.placeholder.005
#[test]
fn an_unresolvable_placeholder_in_a_bound_number_fails_conversion() {
    parity("config.placeholder.005").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.default-page-size' to java.lang.Integer:",
        &[
            "    Property: hapi.fhir.default-page-size",
            "    Value: \"${NOPE}\"",
            "    Reason: failed to convert java.lang.String to java.lang.Integer (caused by java.lang.NumberFormatException: For input string: \"${NOPE}\")",
        ],
    );
}

// covers: config.placeholder.006
#[test]
fn an_escaped_placeholder_is_literal() {
    parity("config.placeholder.006").expect("hapi.fhir.logger.name", json!("${escaped}"));
}

// covers: config.placeholder.007
#[test]
fn a_circular_reference_fails_to_start() {
    let r = parity("config.placeholder.007");
    r.expect_failure();
    r.expect_text("Circular placeholder reference 'hapi.fhir.server_address' in value \"${hapi.fhir.server_address}\"");
}

// covers: config.placeholder.008
#[test]
fn placeholders_resolve_before_comma_splitting() {
    parity("config.placeholder.008").expect("hapi.fhir.cors.allowed-origin", json!(["a", "b"]));
    parity("config.placeholder.008-b").expect("hapi.fhir.cors.allowed-origin", json!(["x", "y"]));
}

// covers: config.placeholder.009
#[test]
fn the_request_logger_templates_are_placeholders_too() {
    // DEBT-0024: HAPI's behaviour, reproduced.
    parity("config.placeholder.009").expect(
        "hapi.fhir.logger.error-format",
        json!("ERROR - GET ${requestUrl}"),
    );
    parity("config.placeholder.009-b").expect(
        "hapi.fhir.logger.error-format",
        json!("ERROR - ${requestVerb} ${requestUrl}"),
    );
}

fn is_digits(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

// covers: config.placeholder.010
#[test]
fn random_values() {
    let r = parity("config.placeholder.010");
    let v = r.get("hapi.fhir.server-address");
    let n: i64 = v
        .as_str()
        .expect("text")
        .parse()
        .expect("a decimal integer");
    assert!((0..10).contains(&n), "random.int(10) gave {n}");
    r.expect("hapi.fhir.default-page-size", json!(5));
    let b = parity("config.placeholder.010-b");
    let uuid = b.get("hapi.fhir.server-address");
    let uuid = uuid.as_str().unwrap();
    assert_eq!(uuid.len(), 36);
    assert!(
        uuid.chars()
            .enumerate()
            .all(|(i, c)| if [8, 13, 18, 23].contains(&i) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            })
    );
    let long = b.get("hapi.fhir.custom-content-path");
    assert!(is_digits(long.as_str().unwrap()) && long.as_str().unwrap().parse::<i64>().is_ok());
    let int = b.get("hapi.fhir.mdm-rules-json-location");
    assert!(int.as_str().unwrap().parse::<i32>().is_ok());
    let value = b.get("hapi.fhir.app-content-path");
    let value = value.as_str().unwrap();
    assert_eq!(value.len(), 32);
    assert!(value.chars().all(|c| c.is_ascii_hexdigit()));
}

// covers: config.placeholder.011
#[test]
fn a_key_read_by_name_resolves_strictly() {
    // the three keys only a condition reads: the strict resolution, with the INFO line
    for (id, file, class) in [
        (
            "config.placeholder.011",
            "web/WebAppFilesConfigurer.class",
            "ca.uhn.fhir.jpa.starter.web.WebAppFilesConfigurer",
        ),
        (
            "config.placeholder.011-b",
            "web/CustomContentFilesConfigurer.class",
            "ca.uhn.fhir.jpa.starter.web.CustomContentFilesConfigurer",
        ),
        (
            "config.placeholder.011-h",
            "mcp/McpServerConfig.class",
            "ca.uhn.fhir.jpa.starter.mcp.McpServerConfig",
        ),
    ] {
        let scan = common::scan_wrapper(file);
        parity(id)
            .expect_refresh_failure(&scan, true, true)
            .expect_chain(&[
                &scan,
                &format!("Caused by: java.lang.IllegalStateException: Error processing condition on {class}"),
                common::NOPE,
            ]);
    }
    // the five keys AppProperties also binds: the lenient binding's conversion failure,
    // after the PartitionModeConfigurer WARN line and no INFO line
    let partition = common::scan_wrapper("common/PartitionModeConfigurer.class");
    let boolean = "    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value '${nope}')";
    for (id, key, column) in [
        ("config.placeholder.011-c", "mdm-enabled", 24),
        (
            "config.placeholder.011-e",
            "enable-repository-validating-interceptor",
            53,
        ),
        ("config.placeholder.011-f", "ig-runtime-upload-enabled", 38),
        ("config.placeholder.011-g", "ips-enabled", 24),
    ] {
        parity(id)
            .expect_refresh_failure(&partition, false, true)
            .expect_analysis(
                &format!("Failed to bind properties under 'hapi.fhir.{key}' to java.lang.Boolean:"),
                &[
                    &format!("    Property: hapi.fhir.{key}"),
                    "    Value: \"${nope}\"",
                    &format!("    Origin: URL [file:application.yaml] - 1:{column}"),
                    boolean,
                    "Update your application's configuration",
                ],
            );
    }
    let r = parity("config.placeholder.011-d");
    r.expect_refresh_failure(&partition, false, true).expect_analysis(
        "Failed to bind properties under 'hapi.fhir.binary-storage-mode' to ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode:",
        &[
            "    Property: hapi.fhir.binary-storage-mode",
            "    Value: \"${nope}\"",
            "    Origin: URL [file:application.yaml] - 1:32",
            "    Reason: failed to convert java.lang.String to ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode (caused by java.lang.IllegalArgumentException: No enum constant ca.uhn.fhir.jpa.starter.AppProperties.BinaryStorageMode.${nope})",
        ],
    );
    let lines = r.failure_lines();
    assert!(
        lines.ends_with(&[
            "Update your application's configuration. The following values are valid:".to_string(),
            String::new(),
            "    DATABASE".to_string(),
            "    FILESYSTEM".to_string(),
        ]),
        "the enum action: {lines:#?}"
    );
}

/// The name of the user this test runs as, which is the user of the child process.
fn process_user() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .expect("USER or USERNAME")
}

// covers: config.placeholder.012
#[test]
fn the_jvms_system_properties_resolve_in_placeholders() {
    let r = parity("config.placeholder.012");
    let hapi_value = common::hapi("config.placeholder.012")["document"]["properties"]["hapi.fhir"]
        ["server-address"]
        .clone();
    assert_eq!(
        hapi_value,
        json!(
            "/tmp|/app|1|Linux|/|main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes|nonroot"
        ),
        "the recorded HAPI value"
    );
    // user.dir, PID and user.name take the running process's values, every other name the
    // image's (design.md section 3.6).
    let expected = format!(
        "/tmp|{}|{}|Linux|/|main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes|{}",
        r.workdir.display(),
        r.pid,
        process_user()
    );
    r.expect("hapi.fhir.server-address", Value::String(expected));
    // The recorded set of system-property names is the set Frevo provides.
    let names = common::record()["system_properties"]
        .as_object()
        .expect("system_properties recorded");
    for n in [
        "java.io.tmpdir",
        "user.dir",
        "PID",
        "os.name",
        "file.separator",
        "loader.path",
        "user.name",
        "user.home",
    ] {
        assert!(names.contains_key(n), "system_properties lacks {n}");
    }
}

// covers: config.placeholder.013
#[test]
fn jvm_identity_properties_resolve_to_the_images_values() {
    let r = parity("config.placeholder.013");
    let sp = &common::record()["system_properties"];
    let expected = format!(
        "{}|{}|{}|{}",
        sp["java.version"].as_str().unwrap(),
        sp["java.vendor"].as_str().unwrap(),
        sp["java.home"].as_str().unwrap(),
        sp["java.class.path"].as_str().unwrap()
    );
    assert_eq!(sp["java.class.path"], json!("/app/main.war"));
    r.expect("hapi.fhir.server-address", Value::String(expected));
}

const DPS: &str = "hapi.fhir.default-page-size";
const IMPORT_LIST: &str =
    "java.util.List<org.springframework.boot.context.config.ConfigDataLocation>";

// covers: config.placeholder.014
#[test]
fn placeholders_in_spring_config_and_spring_profiles_values() {
    parity("config.placeholder.014").expect("hapi.fhir.max-page-size", json!(7));
    parity("config.placeholder.014-b").expect(DPS, json!(5));
    let c = parity("config.placeholder.014-c");
    assert_eq!(c.active(), ["q"]);
    c.expect(DPS, json!(5));
    // the initial import resolves against the sources present before any file is read
    parity("config.placeholder.014-d").expect("hapi.fhir.max-page-size", json!(2147483647));
}

// covers: config.placeholder.015
#[test]
fn a_placeholder_resolved_from_a_document_that_is_not_active_fails() {
    let inactive = |l: &String| {
        l.starts_with(
            "org.springframework.boot.context.config.InactiveConfigDataAccessException: Inactive property source '",
        ) && l.contains("cannot contain property 'x' [origin: ")
    };
    for id in ["config.placeholder.015", "config.placeholder.015-b"] {
        let r = parity(id);
        r.expect_analysis(
            &format!("Failed to bind properties under 'spring.config.import' to {IMPORT_LIST}:"),
            &[],
        );
        assert!(
            r.failure_lines().iter().any(|l| l
                .strip_prefix("    Reason: ")
                .is_some_and(|x| inactive(&x.to_string()))),
            "{id}: the Reason: line\n{}",
            r.stdout
        );
    }
    // for spring.main.cloud-platform and the profile properties it is unwrapped
    for id in ["config.placeholder.015-c", "config.placeholder.015-d"] {
        let r = parity(id);
        r.expect_failure();
        assert!(r.chain().iter().any(inactive), "{id}: {:#?}", r.chain());
    }
}

// covers: config.placeholder.016
#[test]
fn circular_references_and_bad_random_ranges_in_configuration_data_values() {
    parity("config.placeholder.016")
        .expect_analysis(
            &format!("Failed to bind properties under 'spring.config.import' to {IMPORT_LIST}:"),
            &[],
        )
        .expect_reason("Circular placeholder reference 'a'");
    parity("config.placeholder.016-b")
        .expect_analysis(
            "Failed to bind properties under 'spring.config.import[1]' to org.springframework.boot.context.config.ConfigDataLocation:",
            &[],
        )
        .expect_reason("Circular placeholder reference 'a'");
    parity("config.placeholder.016-c")
        .expect_text("Failed to bind properties under 'spring.profiles.active' to ")
        .expect_reason("Bound must be positive.");
    parity("config.placeholder.016-d").expect_chain_line_starting("java.lang.StackOverflowError");
}

// covers: config.placeholder.017
#[test]
fn the_environments_own_reads_resolve_strictly() {
    // The scenario says these fail with a PlaceholderResolutionException. HAPI's record does not
    // (tasks/blockers.md, task 27 findings, item 6): the profile lists keep the placeholder text,
    // which fails profile validation when it is on and is the profile name when it is off, and
    // spring.main.cloud-platform: ${nope} starts. The test follows the record.
    for (id, list) in [
        ("config.placeholder.017", "active"),
        ("config.placeholder.017-b", "default"),
        ("config.placeholder.017-d", "active"),
        ("config.placeholder.017-e", "active"),
    ] {
        let value = if id.ends_with("-d") {
            "${my-profile}"
        } else if id.ends_with("-e") {
            "${myProfile}"
        } else {
            "${nope}"
        };
        parity(id).expect_analysis(
            &format!(
                "Failed to bind properties under 'spring.profiles.{list}' to java.util.Set<java.lang.String>:"
            ),
            &[&format!(
                "    Reason: java.lang.IllegalStateException: Profile '{value}' must contain a letter, digit or allowed char ('-', '_', '.', '+', '@')"
            )],
        );
    }
    parity("config.placeholder.017-c");
    assert_eq!(parity("config.placeholder.017-f").active(), ["${nope}"]);
    assert_eq!(
        parity("config.placeholder.017-g").default_profiles(),
        ["${nope}"]
    );
    assert_eq!(
        parity("config.placeholder.017-h").active(),
        ["${my-profile}"]
    );
    assert_eq!(
        parity("config.placeholder.017-i").active(),
        ["${myProfile}"]
    );
}

// covers: config.placeholder.018
#[test]
fn the_escape_character_system_property() {
    // strict resolution (the named reads) escapes with %, the binder still with \
    parity("config.placeholder.018")
        .expect_read("hapi.fhir.custom_content_path", json!("${x}"))
        .expect_read("hapi.fhir.app_content_path", json!("\\v"))
        .expect("hapi.fhir.custom-content-path", json!("%v"))
        .expect("hapi.fhir.app-content-path", json!("${x}"));
    // an empty value disables escaping
    parity("config.placeholder.018-b")
        .expect_read("hapi.fhir.custom_content_path", json!("\\v"))
        .expect("hapi.fhir.custom-content-path", json!("${x}"));
    parity("config.placeholder.018-c").expect_failure().expect_text(
        "java.lang.IllegalArgumentException: Value [ab] for property [spring.placeholder.escapeCharacter.default] must be a single character or an empty string",
    );
}

// covers: config.placeholder.019
#[test]
fn random_ranges_and_names() {
    // [1, 2): always 1
    parity("config.placeholder.019").expect(DPS, json!(1));
    parity("config.placeholder.019-g").expect(DPS, json!(1));
    for (id, cause) in [
        (
            "config.placeholder.019-b",
            "java.lang.NumberFormatException: For input string: \" 6\"",
        ),
        (
            "config.placeholder.019-c",
            "java.lang.IllegalStateException: Bound must be positive.",
        ),
        (
            "config.placeholder.019-d",
            "Lower bound must be less than upper bound.",
        ),
        (
            "config.placeholder.019-e",
            "java.lang.ArrayIndexOutOfBoundsException: Index 0 out of bounds for length 0",
        ),
        (
            "config.placeholder.019-f",
            "java.lang.NumberFormatException: For input string: \"ge\"",
        ),
    ] {
        parity(id)
            .expect_text(
                "Failed to bind properties under 'hapi.fhir.default-page-size' to java.lang.Integer:",
            )
            .expect_reason(cause);
    }
    let hex = regex::Regex::new("^[0-9a-f]{32}$").unwrap();
    for id in ["config.placeholder.019-h", "config.placeholder.019-i"] {
        let r = parity(id);
        let v = r.get("hapi.fhir.server-address");
        assert!(
            v.as_str().is_some_and(|s| hex.is_match(s)),
            "{id}: 32 lower-case hexadecimal digits, got {v}"
        );
    }
}

// covers: config.placeholder.020
#[test]
fn only_text_is_resolved() {
    parity("config.placeholder.020").expect("hapi.fhir.server-address", json!("x5"));
    parity("config.placeholder.020-b").expect("hapi.fhir.server-address", json!("xtrue"));
}
