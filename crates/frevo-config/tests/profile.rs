//! config.profile: profile activation, profile files and on-profile documents.

mod common;

use common::parity;
use serde_json::{Value, json};

// covers: config.profile.001
#[test]
fn the_packaged_cds_profile() {
    let r = parity("config.profile.001");
    assert_eq!(r.active(), ["cds"]);
    r.expect("hapi.fhir.cr.enabled", json!(true))
        .expect("hapi.fhir.cdshooks.enabled", json!(true))
        .expect("hapi.fhir.allow-external-references", json!(true))
        .expect("hapi.fhir.cr.cql.terminology.valueset-pre-expansion-mode", json!("REQUIRE"))
        .expect("hapi.fhir.cr.cql.terminology.code-lookup-mode", json!("USE_CODESYSTEM_URL"))
        .expect(
            "hapi.fhir.cr.cql.namespaces",
            json!({"hl7.fhir.uv.cql": "http://hl7.org/fhir/uv/cql", "hl7.fhir.us.cql": "http://hl7.org/fhir/us/cql"}),
        )
        .expect("hapi.fhir.implementation-guides.cql.name", json!("hl7.fhir.uv.cql"))
        .expect("hapi.fhir.implementation-guides.cql.version", json!("2.0.0"))
        .expect("hapi.fhir.implementation-guides.uscql.name", json!("hl7.fhir.us.cql"))
        .expect("hapi.fhir.implementation-guides.uscql.version", json!("1.0.0"))
        .expect("hapi.fhir.tester.home.name", json!("Local Tester"));
    let types = json!([
        "CodeSystem",
        "ValueSet",
        "ConceptMap",
        "ActivityDefinition",
        "PlanDefinition",
        "Library",
        "Measure",
        "StructureDefinition"
    ]);
    for ig in ["cql", "uscql"] {
        r.expect(
            &format!("hapi.fhir.implementation-guides.{ig}.install-mode"),
            json!("STORE_AND_INSTALL"),
        )
        .expect(
            &format!("hapi.fhir.implementation-guides.{ig}.install-resource-types"),
            types.clone(),
        );
    }
}

// covers: config.profile.002
#[test]
fn the_packaged_elastic_profile() {
    parity("config.profile.002")
        .expect("hapi.fhir.advanced-lucene-indexing", json!(true))
        .expect("hapi.fhir.search-index-full-text-enabled", json!(true))
        .expect_gate("elasticsearch", true);
}

// covers: config.profile.003
#[test]
fn external_base_files_beat_packaged_profile_files() {
    parity("config.profile.003").expect("hapi.fhir.cdshooks.enabled", json!(false));
}

// covers: config.profile.004
#[test]
fn the_last_active_profile_wins() {
    parity("config.profile.004").expect("hapi.fhir.default-page-size", json!(12));
    parity("config.profile.004-b").expect("hapi.fhir.default-page-size", json!(11));
}

// covers: config.profile.005
#[test]
fn a_profile_specific_file_beats_a_profile_document_in_a_base_file() {
    parity("config.profile.005").expect("hapi.fhir.default-page-size", json!(10));
    parity("config.profile.005-b").expect("hapi.fhir.default-page-size", json!(10));
}

// covers: config.profile.006
#[test]
fn on_profile_documents_negation_and_expressions() {
    parity("config.profile.006")
        .expect("hapi.fhir.default-page-size", json!(1))
        .expect("hapi.fhir.max-page-size", json!(3))
        .expect("hapi.fhir.server-address", Value::Null);
    parity("config.profile.006-b")
        .expect("hapi.fhir.default-page-size", json!(2))
        .expect("hapi.fhir.max-page-size", json!(2))
        .expect("hapi.fhir.server-address", Value::Null);
    parity("config.profile.006-c")
        .expect("hapi.fhir.max-page-size", json!(2))
        .expect("hapi.fhir.server-address", json!("a-and-b"));
}

// covers: config.profile.007
#[test]
fn the_default_profile() {
    let r = parity("config.profile.007");
    r.expect("hapi.fhir.server-address", json!("default-profile"));
    assert!(r.active().is_empty());
    parity("config.profile.007-b").expect("hapi.fhir.server-address", Value::Null);
}

// covers: config.profile.008
#[test]
fn spring_profiles_default_renames_the_default_profile() {
    let r = parity("config.profile.008");
    r.expect("hapi.fhir.server-address", json!("dflt"));
    assert_eq!(r.default_profiles(), ["dd"]);
}

// covers: config.profile.009
#[test]
fn include_adds_profiles_ahead_of_the_active_ones() {
    let r = parity("config.profile.009");
    assert_eq!(r.active(), ["b", "cds"]);
    r.expect("hapi.fhir.default-page-size", json!(15));
}

// covers: config.profile.010
#[test]
fn spring_profiles_active_set_in_a_file_activates_profiles() {
    let r = parity("config.profile.010");
    assert_eq!(r.active(), ["cds"]);
    r.expect("hapi.fhir.cr.enabled", json!(true));
}

// covers: config.profile.011
#[test]
fn profile_groups_expand_in_place() {
    let r = parity("config.profile.011");
    assert_eq!(r.active(), ["g", "b", "a"]);
    r.expect("hapi.fhir.default-page-size", json!(11));
}

// covers: config.profile.012
#[test]
fn spring_profiles_active_in_a_profile_specific_file_fails_to_start() {
    parity("config.profile.012").expect_run_failed(&[
        "org.springframework.boot.context.config.InvalidConfigDataPropertyException: Property 'spring.profiles.active' imported from location 'file [application-q.yaml]' is invalid in a profile specific resource [origin: URL [file:application-q.yaml] - 1:25]",
    ]);
}

// covers: config.profile.013
#[test]
fn spring_profiles_active_in_an_on_profile_document_is_ignored() {
    assert_eq!(parity("config.profile.013").active(), ["q"]);
}

// covers: config.profile.014
#[test]
fn on_cloud_platform_documents_activate_on_their_platform() {
    // DEV-0031 item (3) retired (owner decision 2026-12-18, add-server-skeleton task 29): HAPI
    // applies the document when it detects Kubernetes, and so does Frevo.
    parity("config.profile.014")
        .expect("hapi.fhir.default-page-size", json!(7))
        .expect("hapi.fhir.max-page-size", json!(1));
    // no platform: the document does not apply
    parity("config.profile.014-e").expect("hapi.fhir.default-page-size", json!(20));
}

// covers: config.profile.015
#[test]
fn profile_names_are_validated() {
    parity("config.profile.015").expect_analysis(
        "Failed to bind properties under 'spring.profiles.active' to java.util.Set<java.lang.String>:",
        &[
            "    Property: spring.profiles.active",
            "    Value: \"a b\"",
            "    Origin: System Environment Property \"SPRING_PROFILES_ACTIVE\"",
            "    Reason: java.lang.IllegalStateException: Profile 'a b' must contain a letter, digit or allowed char ('-', '_', '.', '+', '@')",
        ],
    );
    let head = "java.lang.IllegalStateException: Invalid profile property value found in Environment under 'spring.profiles.active'";
    for (id, cause) in [
        (
            "config.profile.015-b",
            "Caused by: java.lang.IllegalStateException: Profile '-x' must start and end with a letter or digit",
        ),
        (
            "config.profile.015-c",
            "Caused by: java.lang.IllegalStateException: Profile 'a/b' must contain a letter, digit or allowed char ('-', '_', '.', '+', '@')",
        ),
        (
            "config.profile.015-d",
            "Caused by: java.lang.IllegalStateException: Profile 'x!' must contain a letter, digit or allowed char ('-', '_', '.', '+', '@')",
        ),
        (
            "config.profile.015-e",
            "Caused by: java.lang.IllegalStateException: Invalid empty profile",
        ),
    ] {
        parity(id).expect_run_failed(&[head, cause]);
    }
    assert_eq!(parity("config.profile.015-f").active(), ["a.b+c@d_e"]);
    assert_eq!(parity("config.profile.015-g").active(), ["a", "b"]);
}

// covers: config.profile.016
#[test]
fn validation_can_be_turned_off() {
    assert_eq!(parity("config.profile.016").active(), ["-x"]);
}

// covers: config.profile.017
#[test]
fn the_legacy_spring_profiles_key_fails_to_start() {
    parity("config.profile.017").expect_run_failed(&[
        "org.springframework.boot.context.config.InvalidConfigDataPropertyException: Property 'spring.profiles' imported from location 'file [application.yaml]' is invalid and should be replaced with 'spring.config.activate.on-profile' [origin: URL [file:application.yaml] - 1:18]",
    ]);
}

// covers: config.profile.018
#[test]
fn include_and_default_are_invalid_in_a_profile_specific_file_group_is_not() {
    for (id, key) in [
        ("config.profile.018", "include"),
        ("config.profile.018-b", "default"),
    ] {
        parity(id).expect_run_failed(&[&format!(
            "org.springframework.boot.context.config.InvalidConfigDataPropertyException: Property 'spring.profiles.{key}' imported from location 'file [application-q.yaml]' is invalid in a profile specific resource [origin: URL [file:application-q.yaml] - 1:26]"
        )]);
    }
    assert_eq!(parity("config.profile.018-c").active(), ["q"]);
}

const DPS: &str = "hapi.fhir.default-page-size";

// covers: config.profile.014
// The platform enforced by an argument or by ./application.yaml, or detected from DYNO: the
// document of that platform applies, as in HAPI (DEV-0031 item (3) retired).
#[test]
fn on_cloud_platform_documents_activate_whatever_decides_the_platform() {
    for id in [
        "config.profile.014-b",
        "config.profile.014-c",
        "config.profile.014-d",
    ] {
        parity(id).expect("hapi.fhir.max-page-size", json!(1));
    }
}

// covers: config.profile.019
#[test]
fn on_cloud_platform_none_applies_when_no_platform_is_detected() {
    for (suffix, applies) in [
        ("", true),
        ("-b", true),  // any case
        ("-c", false), // VCAP_APPLICATION
        ("-d", false), // VCAP_SERVICES
        ("-e", false), // DYNO
        ("-f", false), // HC_LANDSCAPE
        ("-g", false), // NOMAD_ALLOC_ID
        ("-h", false), // KUBERNETES_SERVICE_HOST and _PORT
        ("-i", false), // <X>_SERVICE_HOST and _PORT
        ("-j", false), // the four WEBSITE_* variables
        ("-k", true),  // three of them
        ("-l", false), // --DYNO=1: every initial source
        ("-m", false), // -DDYNO=1 in JAVA_TOOL_OPTIONS
        ("-n", true),  // Kubernetes, spring.main.cloud-platform: none in a plain document
        ("-o", false), // Kubernetes, kubernetes there
        ("-p", false), // Kubernetes, --spring.main.cloud-platform=kubernetes
        ("-q", true),  // Kubernetes, --spring.main.cloud-platform=foo: detection off
        ("-r", false), // Kubernetes, foo in ./application.yaml: still detected
        ("-s", true),  // Kubernetes, --spring.main.cloud-platform=none
        ("-t", true),  // KUBERNETES_SERVICE_HOST alone
        ("-u", true),  // the Kubernetes check reads the environment only
    ] {
        let id = format!("config.profile.019{suffix}");
        parity(&id)
            .expect(DPS, json!(if applies { 7 } else { 20 }))
            .expect("hapi.fhir.max-page-size", json!(1));
    }
}

// covers: config.profile.020
#[test]
fn invalid_on_cloud_platform_and_spring_profiles_validate_values() {
    let t = "org.springframework.boot.cloud.CloudPlatform";
    parity("config.profile.020").expect_analysis(
        &format!("Failed to bind properties under 'spring.config.activate.on-cloud-platform' to {t}:"),
        &[
            "    Value: \"k8s\"",
            &format!(
                "    Reason: failed to convert java.lang.String to {t} (caused by java.lang.IllegalArgumentException: No enum constant {t}.k8s)"
            ),
            "    AZURE_APP_SERVICE",
            "    CLOUD_FOUNDRY",
            "    HEROKU",
            "    KUBERNETES",
            "    NOMAD",
            "    NONE",
            "    SAP",
        ],
    );
    // Cloud-Foundry matches CLOUD_FOUNDRY leniently; no platform is detected
    parity("config.profile.020-b").expect(DPS, json!(20));
    parity("config.profile.020-c").expect_analysis(
        "Failed to bind properties under 'spring.profiles.validate' to java.lang.Boolean:",
        &[
            "    Value: \"maybe\"",
            "    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value 'maybe')",
        ],
    );
    for id in ["config.profile.020-d", "config.profile.020-e"] {
        assert_eq!(parity(id).active(), ["-x"], "{id}: validation is off");
    }
    // Reason: after placeholder resolution; Value: the raw value
    parity("config.profile.020-f").expect_analysis(
        "Failed to bind properties under 'spring.profiles.validate' to java.lang.Boolean:",
        &[
            "    Value: \"${V}\"",
            "    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value 'maybe')",
        ],
    );
    // blank is unset: validation stays on
    parity("config.profile.020-g").expect_failure();
}

// covers: config.profile.021
#[test]
fn profile_properties_in_documents_that_are_not_active() {
    assert_eq!(parity("config.profile.021").active(), ["r"]);
    for (id, name) in [
        ("config.profile.021-b", "spring.main.cloud-platform"),
        ("config.profile.021-c", "spring.profiles.validate"),
        ("config.profile.021-d", "spring.profiles.include"),
        ("config.profile.021-e", "spring.profiles.include[0]"),
    ] {
        let r = parity(id);
        r.expect_failure();
        let first = r.chain().first().cloned().unwrap_or_default();
        assert!(
            first.starts_with(
                "org.springframework.boot.context.config.InactiveConfigDataAccessException: Inactive property source '"
            ) && first.contains(&format!("cannot contain property '{name}' [origin: ")),
            "{id}: the exception line: {first}"
        );
    }
}

// covers: config.profile.022
#[test]
fn malformed_profile_expressions() {
    parity("config.profile.022").expect_run_failed(&[
        "java.lang.IllegalArgumentException: Malformed profile expression [a & b | c]",
    ]);
    parity("config.profile.022-b").expect_run_failed(&[
        "java.lang.IllegalArgumentException: Malformed profile expression [()]",
    ]);
    parity("config.profile.022-c").expect_run_failed(&[
        // the scenario quotes `[ ]`; HAPI's record prints the trimmed `[]` (tasks/blockers.md,
        // task 27 findings, item 7)
        "java.lang.IllegalArgumentException: Invalid profile expression []: must contain text",
    ]);
    // (a)(b) means a | b, and a trailing `a &` means a
    parity("config.profile.022-d").expect(DPS, json!(7));
    parity("config.profile.022-e").expect(DPS, json!(7));
    // a document whose cloud-platform condition fails is not parsed
    parity("config.profile.022-f").expect(DPS, json!(20));
    // every expression of a document is parsed before any is matched
    parity("config.profile.022-g").expect_run_failed(&[
        "java.lang.IllegalArgumentException: Malformed profile expression [a & b | c]",
    ]);
}

// covers: config.profile.023
#[test]
fn includes_come_from_every_document_each_validated_by_its_own_setting() {
    let r = parity("config.profile.023");
    let active = r.active();
    assert!(
        active.contains(&"a".to_string()) && active.contains(&"b".to_string()),
        "both includes are added: {active:?}"
    );
    r.expect(DPS, json!(5))
        .expect("hapi.fhir.max-page-size", json!(6));
    parity("config.profile.023-b").expect_analysis(
        "Failed to bind properties under 'spring.profiles.include' to java.util.List<java.lang.String>:",
        &[],
    );
    // The scenario says an include its own document exempts fails the combined validation. HAPI's
    // record starts with `-x` active (tasks/blockers.md, task 27 findings, item 8): the test
    // follows the record
    assert_eq!(parity("config.profile.023-c").active(), ["-x"]);
}

// covers: config.profile.024
#[test]
fn an_invalid_element_of_an_indexed_profile_list() {
    parity("config.profile.024").expect_analysis(
        "Failed to bind properties under 'spring.profiles.active[1]' to java.lang.String:",
        &[
            "    Property: spring.profiles.active[1]",
            "    Reason: java.lang.IllegalStateException: Profile '-x' must start and end with a letter or digit",
        ],
    );
}

// covers: config.profile.025
#[test]
fn the_environment_refuses_empty_and_negated_names() {
    for id in ["config.profile.025", "config.profile.025-b"] {
        parity(id).expect_run_failed(&[
            "java.lang.IllegalArgumentException: Invalid profile []: must contain text",
        ]);
    }
    parity("config.profile.025-c").expect_run_failed(&[
        "java.lang.IllegalArgumentException: Invalid profile [!x]: must not begin with ! operator",
    ]);
    // a missing mandatory location is reported first
    parity("config.profile.025-d")
        .expect_failure()
        .expect_no_text("Invalid profile");
    // default profiles before active ones
    parity("config.profile.025-e")
        .expect_run_failed(&[
            "java.lang.IllegalArgumentException: Invalid profile [!y]: must not begin with ! operator",
        ])
        .expect_no_text("[!x]");
}

// covers: config.profile.026
#[test]
fn group_expansion() {
    // the members come from the highest-ranked source that names the group
    let r = parity("config.profile.026");
    let active = r.active();
    assert!(
        active.contains(&"b".to_string()) && !active.contains(&"a".to_string()),
        "{active:?}"
    );
    r.expect(DPS, json!(20))
        .expect("hapi.fhir.max-page-size", json!(6));
    // recursive, depth first, each name once
    let b = parity("config.profile.026-b").active();
    for p in ["g", "a", "h", "b"] {
        assert_eq!(b.iter().filter(|x| *x == p).count(), 1, "{p} once in {b:?}");
    }
    // the default profiles are expanded too
    parity("config.profile.026-c").expect("hapi.fhir.server-address", json!("dx"));
    parity("config.profile.026-d").expect_analysis(
        "Failed to bind properties under 'spring.profiles.group' to org.springframework.util.MultiValueMap<java.lang.String, java.lang.String>:",
        &[
            "    Reason: org.springframework.core.convert.ConverterNotFoundException: No converter found capable of converting from type [java.lang.String] to type [org.springframework.util.MultiValueMap<java.lang.String, java.lang.String>]",
        ],
    );
}

// covers: config.profile.027
#[test]
fn profile_name_characters_are_java_letters_and_digits() {
    assert_eq!(parity("config.profile.027").active(), ["pr\u{fc}fung"]);
    assert_eq!(parity("config.profile.027-b").active(), ["\u{665}"]);
    parity("config.profile.027-c").expect_failure().expect_text(
        "Profile 'a\u{1F600}' must contain a letter, digit or allowed char ('-', '_', '.', '+', '@')",
    );
}

/// The platform cases of add-server-skeleton task 29: each graded against HAPI's whole
/// document (or its failure) by `parity`.
fn all_parity(prefix: &str, last: char) {
    for c in 'a'..=last {
        parity(&format!("{prefix}-{c}"));
    }
}

// covers: config.profile.028
#[test]
fn each_real_platform_is_detected_from_its_own_variables() {
    all_parity("config.profile.028", 'u');
}

// covers: config.profile.029
#[test]
fn the_first_detected_platform_in_declaration_order_is_active() {
    all_parity("config.profile.029", 'c');
}

// covers: config.profile.030
#[test]
fn spring_main_cloud_platform_enforces_a_platform() {
    all_parity("config.profile.030", 'p');
}

// covers: config.profile.031
#[test]
fn the_platform_is_decided_once_before_any_activated_document() {
    all_parity("config.profile.031", 'j');
}

// covers: config.profile.032
#[test]
fn the_none_document_and_a_real_platform_never_apply_together() {
    all_parity("config.profile.032", 'q');
}
