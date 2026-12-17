//! config.read: the keys the starter reads by name from the Spring Environment.

mod common;

use common::{NOPE, READS, parity, scan_wrapper, version_suffix};
use serde_json::{Value, json};

// covers: config.read.001
#[test]
fn the_reads_reported() {
    let r = parity("config.read.001");
    let reads = r.doc()["reads"].as_object().expect("reads");
    let mut got: Vec<&str> = reads.keys().map(String::as_str).collect();
    got.sort();
    let mut want = READS.to_vec();
    want.sort();
    assert_eq!(got, want);
    assert!(reads.values().all(|v| v.is_string() || v.is_null()));
    r.expect_read("hapi.fhir.fhir_version", json!("R4"))
        .expect_read("hapi.fhir.cr.enabled", json!("false"))
        .expect_read("hapi.fhir.mdm_enabled", json!("false"))
        .expect_read("hapi.fhir.ips_enabled", Value::Null)
        .expect_read("spring.ai.mcp.server.enabled", json!("true"))
        .expect_read("scheduling_disabled", Value::Null);
}

// covers: config.read.002
#[test]
fn an_underscore_name_is_read_exactly() {
    // DEBT-0022
    parity("config.read.002")
        .expect("hapi.fhir.mdm-enabled", json!(true))
        .expect("hapi.fhir.ips-enabled", json!(true))
        .expect_read("hapi.fhir.mdm_enabled", json!("false"))
        .expect_read("hapi.fhir.ips_enabled", Value::Null);
}

// covers: config.read.003
#[test]
fn a_canonical_name_is_read_relaxed() {
    parity("config.read.003")
        .expect_read("hapi.fhir.cr.enabled", json!("true"))
        .expect_read("hapi.fhir.cdshooks.enabled", json!("true"));
    parity("config.read.003-b").expect_read("hapi.fhir.custom-bean-packages", json!("a.b"));
}

// covers: config.read.004
#[test]
fn environment_variable_variants_for_an_exact_read() {
    parity("config.read.004").expect_read("hapi.fhir.mdm_enabled", json!("true"));
    parity("config.read.004-b")
        .expect_read("hapi.fhir.ips_enabled", Value::Null)
        .expect("hapi.fhir.ips-enabled", json!(true));
    // the variants: n with . and - replaced by _, upper-cased (HAPI_FHIR_IPS_ENABLED) ...
    parity("config.read.004-c").expect_read("hapi.fhir.ips_enabled", json!("true"));
    // ... and, recorded on Linux, the lower-case form with . replaced by _ (finding O-2)
    parity("config.read.004-d").expect_read("hapi.fhir.ips_enabled", json!("true"));
}

// covers: config.read.005
#[test]
fn a_dashed_spelling_splits_the_read_from_the_binding() {
    // DEBT-0022
    parity("config.read.005")
        .expect("hapi.fhir.fhir-version", json!("R5"))
        .expect_read("hapi.fhir.fhir_version", json!("R4"));
}

// covers: config.read.006
#[test]
fn reads_see_yaml_values_as_their_text() {
    parity("config.read.006").expect_read("hapi.fhir.mdm_enabled", json!("true"));
    parity("config.read.006-b").expect_read("hapi.fhir.mdm_enabled", json!(""));
}

/// The case of config.read.007 that sets each of the thirteen reads to `${nope}`.
const STRICT_CASES: [(&str, &str); 13] = [
    ("hapi.fhir.fhir_version", "config.read.007-b"),
    ("hapi.fhir.cr.enabled", "config.read.007-c"),
    ("hapi.fhir.cdshooks.enabled", "config.read.007-d"),
    ("hapi.fhir.mdm_enabled", "config.placeholder.011-c"),
    ("hapi.fhir.ips_enabled", "config.placeholder.011-g"),
    (
        "hapi.fhir.ig_runtime_upload_enabled",
        "config.placeholder.011-f",
    ),
    ("hapi.fhir.binary_storage_mode", "config.placeholder.011-d"),
    ("hapi.fhir.custom_content_path", "config.placeholder.011-b"),
    ("hapi.fhir.app_content_path", "config.placeholder.011"),
    (
        "hapi.fhir.enable_repository_validating_interceptor",
        "config.placeholder.011-e",
    ),
    ("hapi.fhir.custom-bean-packages", "config.read.007-e"),
    ("spring.ai.mcp.server.enabled", "config.placeholder.011-h"),
    ("scheduling_disabled", "config.read.007-f"),
];

/// The FHIR versions config.read.007 records for `custom-bean-packages` and
/// `scheduling_disabled`, with the case suffix: `R4` is the packaged file's.
const VERSIONS: [(&str, &str); 5] = [
    ("R4", ""),
    ("DSTU2", "-dstu2"),
    ("DSTU3", "-dstu3"),
    ("R4B", "-r4b"),
    ("R5", "-r5"),
];

// covers: config.read.007
#[test]
fn reads_resolve_placeholders_strictly() {
    // every one of the thirteen fails to start
    let mut reads: Vec<&str> = STRICT_CASES.iter().map(|(r, _)| *r).collect();
    reads.sort();
    let mut want = READS.to_vec();
    want.sort();
    assert_eq!(reads, want, "one case per read of config.read.001");
    for (read, id) in STRICT_CASES {
        parity(id).expect_failure();
        let file = std::fs::read_to_string(common::case(id).dir.join("files/application.yaml"))
            .expect("application.yaml");
        assert_eq!(file.trim_end(), format!("{read}: ${{nope}}"), "{id}");
    }
    // the first three strict reads: two exception lines, the WARN exception and the cause
    for (id, file, info) in [
        (
            "config.read.007-b",
            "common/FhirServerConfigDstu2.class",
            false,
        ),
        ("config.read.007-c", "cr/CrCommonConfig.class", true),
        (
            "config.read.007-d",
            "cdshooks/StarterCdsHooksConfig.class",
            false,
        ),
    ] {
        let scan = scan_wrapper(file);
        parity(id)
            .expect_refresh_failure(&scan, info, true)
            .expect_chain(&[&scan, NOPE]);
    }
}

/// `FhirServerConfig<V>`'s import failure of config.read.007.
fn import_failure(v: &str) -> String {
    format!(
        "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.common.FhirServerConfig{v}]: Could not resolve placeholder 'nope' in value \"${{nope}}\""
    )
}

/// The ten exception lines of `scheduling_disabled: ${nope}` (config.read.007), with `<V>`.
fn scheduler_chain(v: &str) -> Vec<String> {
    let tail = "Error creating bean with name 'expungeService': Unsatisfied dependency expressed through field 'myExpungeEverythingService': Error creating bean with name 'expungeEverythingService': Unsatisfied dependency expressed through field 'myJobMaintenanceService': Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed";
    let dao = format!(
        "Error creating bean with name 'mySystemDao{v}': Unsatisfied dependency expressed through field 'myExpungeService': {tail}"
    );
    let restful = format!(
        "Error creating bean with name 'restfulServer' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Unsatisfied dependency expressed through method 'restfulServer' parameter 1: {dao}"
    );
    let unsatisfied =
        "Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: ";
    vec![
        "org.springframework.context.ApplicationContextException: Unable to start web server".to_string(),
        "Caused by: org.springframework.boot.web.server.WebServerException: Unable to start embedded Tomcat".to_string(),
        format!(
            "{unsatisfied}Error creating bean with name 'hapiServletRegistration' defined in ca.uhn.fhir.jpa.starter.Application: Unsatisfied dependency expressed through method 'hapiServletRegistration' parameter 0: {restful}"
        ),
        format!("{unsatisfied}{restful}"),
        format!("{unsatisfied}{dao}"),
        format!("{unsatisfied}{tail}"),
        format!(
            "{unsatisfied}Error creating bean with name 'expungeEverythingService': Unsatisfied dependency expressed through field 'myJobMaintenanceService': Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed"
        ),
        format!(
            "{unsatisfied}Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed"
        ),
        "Caused by: org.springframework.beans.factory.BeanCreationException: Error creating bean with name 'schedulerService': Invocation of init method failed".to_string(),
        NOPE.to_string(),
    ]
}

// covers: config.read.007
#[test]
fn custom_bean_packages_names_the_active_versions_configuration_class() {
    for (version, suffix) in VERSIONS {
        let id = format!("config.read.007-e{suffix}");
        let v = version_suffix(version);
        let warn = import_failure(v);
        let r = parity(&id);
        r.expect_refresh_failure(&warn, true, true)
            .expect_chain(&[&warn, NOPE]);
        for other in VERSIONS.map(|(o, _)| version_suffix(o)) {
            if other != v {
                r.expect_no_text(&format!("FhirServerConfig{other}]"));
            }
        }
    }
}

// covers: config.read.007
#[test]
fn scheduling_disabled_names_the_active_versions_system_dao() {
    for (version, suffix) in VERSIONS {
        let id = format!("config.read.007-f{suffix}");
        let v = version_suffix(version);
        let r = parity(&id);
        r.expect_refresh_failure(
            "org.springframework.context.ApplicationContextException: Unable to start web server",
            true,
            true,
        );
        let chain = scheduler_chain(v);
        let want: Vec<&str> = chain.iter().map(String::as_str).collect();
        r.expect_chain(&want);
        assert_eq!(
            r.chain()
                .iter()
                .filter(|l| l.contains(&format!("'mySystemDao{v}'")))
                .count(),
            3,
            "{id}: the hapiServletRegistration, restfulServer and mySystemDao lines name the DAO"
        );
        // none of the lines HAPI's JPA layer logs before them (config.error.009)
        assert_eq!(r.logged().len(), 3, "{id}: WARN, INFO and ERROR only");
    }
}

// covers: config.read.008
#[test]
fn scheduling_disabled_is_read_by_exact_name() {
    parity("config.read.008").expect_read("scheduling_disabled", json!("true"));
    parity("config.read.008-b").expect_read("scheduling_disabled", json!("true"));
    parity("config.read.008-c").expect_read("scheduling_disabled", json!("true"));
    parity("config.read.008-d").expect_read("scheduling_disabled", json!("TRUE"));
    parity("config.read.008-e").expect_read("scheduling_disabled", Value::Null);
}

// covers: config.read.009
#[test]
fn each_condition_re_reads_its_key() {
    // ${f${random.int(2)}} resolves to "true" or "false" at random: gate cdshooks and gate
    // mcp-cdshooks each read hapi.fhir.cdshooks.enabled afresh, so over many starts they
    // disagree in some (probability 1/2 each; 2^-40 that 40 starts never do)
    parity("config.read.009");
    let mut disagree = 0;
    for _ in 0..40 {
        let r = common::run("config.read.009");
        let read = r.read("hapi.fhir.cdshooks.enabled");
        assert!(
            read == json!("true") || read == json!("false"),
            "the reads member reports one resolution: {read}"
        );
        if r.gate("cdshooks") != r.gate("mcp-cdshooks") {
            disagree += 1;
        }
    }
    assert!(
        disagree > 0,
        "the two conditions over one key never disagreed in 40 starts: the read is evaluated once and reused"
    );
}

// covers: config.read.010
#[test]
fn with_every_version_gate_off_custom_bean_packages_and_scheduling_disabled_are_not_read() {
    // The scenario says HAPI's real Application reads neither key with every version gate off.
    // Its record reads hapi.fhir.custom-bean-packages anyway: with `${nope}` it fails while
    // parsing `Application` (config.gate.026), so these two cases expect that failure
    // (tasks/blockers.md, task 27 findings, item 12). scheduling_disabled is not read.
    for id in ["config.read.010", "config.read.010-b"] {
        let r = common::run(id);
        r.expect_run_failed(&[
            "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to parse configuration class [ca.uhn.fhir.jpa.starter.Application]",
        ]);
        common::assert_as_real_application(&r);
    }
    for (id, like) in [
        ("config.read.010-c", "config.gate.004"),
        ("config.read.010-d", "config.gate.004-b"),
    ] {
        // Frevo does not fail on either read
        let r = common::run(id);
        for g in ["fhir-dstu2", "fhir-dstu3", "fhir-r4", "fhir-r4b", "fhir-r5"] {
            r.expect_gate(g, false);
        }
        // HAPI's real Application fails as it does with the version alone (config.gate.004): a
        // failure the configuration layer does not own, graded as config.oracle.001 grades
        // application_failures
        let h = common::hapi(id);
        let theirs = if h["runner"] == json!("application") {
            common::recorded_lines(id, "config_lines")
        } else {
            common::strings(&h["application"]["config_lines"])
        };
        assert_eq!(
            theirs,
            common::strings(&common::hapi(like)["application"]["config_lines"]),
            "{id}: HAPI's real Application reads neither key"
        );
    }
}
