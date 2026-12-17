//! config.error: failure reporting, compared on the config-related lines (config.oracle.003).

mod common;

use common::{NOPE, bind_wrapper, parity, parse_log_line, scan_wrapper, version_suffix};

const FAILING: [&str; 6] = [
    "config.error.002",
    "config.dump.006",
    "config.yaml.016",
    "config.args.010",
    "config.gate.005",
    "config.placeholder.011",
];

// covers: config.error.001
#[test]
fn an_invalid_configuration_stops_before_anything_else() {
    for id in FAILING {
        let r = parity(id);
        assert_eq!(r.exit, 1, "{id}: exit status 1");
    }
}

// covers: config.error.002
#[test]
fn the_failure_analysis_output() {
    let r = parity("config.error.002");
    let lines = r.failure_lines();
    let at = lines
        .iter()
        .position(|l| l.contains("o.s.b.d.LoggingFailureAnalysisReporter"))
        .expect("ERROR line");
    let error = parse_log_line(
        r.stdout
            .lines()
            .find(|l| l.contains("LoggingFailureAnalysisReporter"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(error.level, "ERROR");
    assert_eq!(error.message, "");
    let block: Vec<&str> = lines[at + 1..].iter().map(String::as_str).collect();
    assert_eq!(
        block,
        [
            "",
            "***************************",
            "APPLICATION FAILED TO START",
            "***************************",
            "",
            "Description:",
            "",
            "Failed to bind properties under 'hapi.fhir.graphql-enabled' to java.lang.Boolean:",
            "",
            "    Property: hapi.fhir.graphql-enabled",
            "    Value: \"Y\"",
            "    Origin: URL [file:config/application.yaml] - 3:22",
            "    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value 'Y')",
            "",
            "Action:",
            "",
            "Update your application's configuration",
        ]
    );
    // an AppProperties binding failure: the PartitionModeConfigurer WARN line, no INFO line
    r.expect_refresh_failure(
        &scan_wrapper("common/PartitionModeConfigurer.class"),
        false,
        true,
    );
    // the same form for missing resources and locations and a profile rejected while binding
    for id in [
        "config.source.008",
        "config.source.028-c",
        "config.profile.015",
    ] {
        parity(id).expect_text("APPLICATION FAILED TO START");
    }
}

// covers: config.error.003
#[test]
fn the_property_is_named_canonically_whatever_was_written() {
    for id in [
        "config.error.003",
        "config.error.003-b",
        "config.error.003-c",
    ] {
        parity(id).expect_line("    Property: hapi.fhir.graphql-enabled");
    }
}

// covers: config.error.004
#[test]
fn the_origin_of_an_environment_variable_an_argument_and_spring_application_json() {
    parity("config.error.004")
        .expect_line("    Origin: System Environment Property \"HAPI_FHIR_DEFAULT_PAGE_SIZE\"");
    parity("config.error.004-b").expect_line(
        "    Origin: \"hapi.fhir.default_page_size\" from property source \"commandLineArgs\"",
    );
    parity("config.error.004-c")
        .expect_line("    Origin: System Environment Property \"SPRING_APPLICATION_JSON\"");
}

// covers: config.error.005
#[test]
fn the_origin_line_and_column_are_of_the_value() {
    parity("config.error.002").expect_line("    Origin: URL [file:config/application.yaml] - 3:22");
    parity("config.coerce.010").expect_line("    Origin: URL [file:application.yaml] - 1:30");
}

// covers: config.error.006
#[test]
fn several_invalid_values() {
    let r = parity("config.error.006");
    r.expect_failure();
    assert!(
        r.stdout.contains("hapi.fhir.default-page-size")
            || r.stdout.contains("hapi.fhir.graphql-enabled"),
        "the report names at least one of them"
    );
}

// covers: config.error.007
// DEV-0033
#[test]
fn the_run_failed_output() {
    let r = parity("config.error.007");
    let lines = r.failure_lines();
    assert_eq!(
        lines[0],
        "<ts> ERROR  --- [           main] o.s.boot.SpringApplication               : Application run failed"
    );
    assert_eq!(lines[1], "");
    assert_eq!(
        lines[2],
        "java.lang.IllegalArgumentException: Invalid argument syntax: --=x"
    );
    assert_eq!(
        r.stderr, "",
        "nothing on standard error but the JVM-option notices"
    );
    // a cause chain
    parity("config.source.027-b").expect_run_failed(&[
        "java.lang.IllegalStateException: Unable to load config data from 'conf/noext'",
        "Caused by: java.lang.IllegalStateException: File extension is not known to any PropertySourceLoader. If the location is meant to reference a directory, it must end in '/' or File.separator",
    ]);
}

// covers: config.error.008
// DEV-0033
#[test]
fn the_config_related_log_lines_around_a_failure() {
    // before logging is initialised: no process id, no application name, the ERROR line only
    let early = parity("config.error.007");
    let line = early
        .stdout
        .lines()
        .find(|l| l.ends_with("Application run failed"))
        .expect("ERROR line");
    let l = parse_log_line(line).expect("console form");
    assert_eq!((l.pid, l.app, l.thread), ("", "", "           main"));
    assert!(line.ends_with(" ERROR  --- [           main] o.s.boot.SpringApplication               : Application run failed"));
    for id in [
        "config.error.007",
        "config.args.007",
        "config.args.009-e",
        "config.args.010",
        "config.profile.012",
        "config.profile.015",
        "config.source.008",
        "config.source.016",
        "config.source.027-b",
        "config.yaml.003",
        "config.yaml.016",
    ] {
        let r = parity(id);
        let logged = r.logged();
        assert_eq!(logged.len(), 1, "{id}: the ERROR line is the only log line");
        assert_eq!(logged[0].level, "ERROR", "{id}");
        assert_eq!(
            (logged[0].pid.as_str(), logged[0].app.as_str()),
            ("", ""),
            "{id}"
        );
    }

    // during context refresh: HAPI's WARN line with its logger, the INFO line where the
    // table has one, then the ERROR line, with the application name and a process id
    let bind = parity("config.error.002");
    let logged = bind.logged();
    assert_eq!(
        logged.len(),
        2,
        "the WARN and ERROR lines and no other log line"
    );
    assert_eq!(logged[0].level, "WARN");
    assert_eq!(logged[0].logger, "ConfigServletWebServerApplicationContext");
    assert!(logged[0].message.starts_with(
        "Exception encountered during context initialization - cancelling refresh attempt: "
    ));
    assert_eq!(logged[1].level, "ERROR");
    for l in &logged {
        assert_eq!(l.app, "[hapi-fhir-jpaserver-starter] ");
        assert!(!l.pid.is_empty());
    }
    let es = parity("config.gate.024-e");
    let logged = es.logged();
    assert_eq!(logged.len(), 3, "the WARN, INFO and ERROR lines");
    assert_eq!(logged[1].level, "INFO");
    assert_eq!(logged[1].logger, ".s.b.a.l.ConditionEvaluationReportLogger");
    assert!(es.stdout.contains(
        "\n\nError starting ApplicationContext. To display the condition evaluation report re-run your application with 'debug' enabled."
    ));

    // not for the NullPointerException of config.gate.005; with a profile active, too
    let npe = parity("config.gate.005");
    assert!(!npe.stdout.contains("ConditionEvaluationReportLogger"));
    parity("config.error.009");
}

// covers: config.error.008
// DEV-0033
#[test]
fn the_warn_line_per_failure_kind() {
    let partition = scan_wrapper("common/PartitionModeConfigurer.class");
    let dstu2 = scan_wrapper("common/FhirServerConfigDstu2.class");
    let es = scan_wrapper("elastic/ElasticsearchBootSvcImpl.class");
    // (case, WARN exception, INFO, failure analysis rather than run-failed, application name)
    let rows: Vec<(&str, String, bool, bool, bool)> = vec![
        // binding AppProperties, including config.placeholder.011's five lenient keys
        ("config.error.002", partition.clone(), false, true, true),
        ("config.dump.006", partition.clone(), false, true, true),
        (
            "config.placeholder.011-c",
            partition.clone(),
            false,
            true,
            true,
        ),
        // no hapi.fhir.fhir_version
        ("config.gate.005", dstu2.clone(), false, false, false),
        // binding ElasticsearchProperties
        ("config.gate.024-e", es.clone(), true, true, true),
        // a strict placeholder in a key only a condition reads
        (
            "config.placeholder.011",
            scan_wrapper("web/WebAppFilesConfigurer.class"),
            true,
            false,
            true,
        ),
        (
            "config.placeholder.011-b",
            scan_wrapper("web/CustomContentFilesConfigurer.class"),
            true,
            false,
            true,
        ),
        (
            "config.placeholder.011-h",
            scan_wrapper("mcp/McpServerConfig.class"),
            true,
            false,
            true,
        ),
        // the CQL beans
        (
            "config.unknown.005",
            bind_wrapper("cqlProperties", "CqlProperties", "hapi.fhir.cr.cql"),
            true,
            true,
            true,
        ),
        (
            "config.unknown.008",
            bind_wrapper("cqlData", "CqlData", "hapi.fhir.cr.cql.data"),
            true,
            true,
            true,
        ),
        (
            "config.unknown.008-b",
            bind_wrapper("cqlProperties", "CqlProperties", "hapi.fhir.cr.cql"),
            true,
            true,
            true,
        ),
        (
            "config.unknown.008-c",
            bind_wrapper(
                "cqlTerminologyProperties",
                "CqlTerminologyProperties",
                "hapi.fhir.cr.cql.terminology",
            ),
            true,
            true,
            true,
        ),
        // the four other properties beans
        (
            "config.error.008-cr",
            bind_wrapper("crProperties", "CrProperties", "hapi.fhir.cr"),
            true,
            true,
            true,
        ),
        (
            "config.error.008-cr-b",
            bind_wrapper("crProperties", "CrProperties", "hapi.fhir.cr"),
            true,
            true,
            true,
        ),
        (
            "config.error.008-caregaps",
            bind_wrapper(
                "careGapsProperties",
                "CareGapsProperties",
                "hapi.fhir.cr.caregaps",
            ),
            true,
            true,
            true,
        ),
        (
            "config.error.008-compiler",
            bind_wrapper(
                "cqlCompilerProperties",
                "CqlCompilerProperties",
                "hapi.fhir.cr.cql.compiler",
            ),
            true,
            true,
            true,
        ),
        (
            "config.error.008-compiler-b",
            bind_wrapper(
                "cqlCompilerProperties",
                "CqlCompilerProperties",
                "hapi.fhir.cr.cql.compiler",
            ),
            true,
            true,
            true,
        ),
        (
            "config.error.008-cdshooks",
            bind_wrapper(
                "cdsHooksProperties",
                "CdsHooksProperties",
                "hapi.fhir.cdshooks",
            ),
            true,
            true,
            true,
        ),
        (
            "config.error.008-cdshooks-b",
            bind_wrapper(
                "cdsHooksProperties",
                "CdsHooksProperties",
                "hapi.fhir.cdshooks",
            ),
            true,
            true,
            true,
        ),
        // the strict reads of config.read.007
        ("config.read.007-b", dstu2.clone(), false, false, true),
        (
            "config.read.007-c",
            scan_wrapper("cr/CrCommonConfig.class"),
            true,
            false,
            true,
        ),
        (
            "config.read.007-d",
            scan_wrapper("cdshooks/StarterCdsHooksConfig.class"),
            false,
            false,
            true,
        ),
        ("config.read.007-e", import_failure("R4"), true, false, true),
        (
            "config.read.007-f",
            "org.springframework.context.ApplicationContextException: Unable to start web server"
                .to_string(),
            true,
            false,
            true,
        ),
    ];
    for (id, warn, info, analysis, app) in &rows {
        let r = parity(id);
        r.expect_refresh_failure(warn, *info, *app);
        let error = r.logged().pop().expect("ERROR line");
        assert_eq!(error.level, "ERROR", "{id}");
        if *analysis {
            assert_eq!(
                error.logger, "o.s.b.d.LoggingFailureAnalysisReporter",
                "{id}"
            );
            r.expect_text("APPLICATION FAILED TO START");
        } else {
            assert_eq!(error.logger, "o.s.boot.SpringApplication", "{id}");
            assert_eq!(error.message, "Application run failed", "{id}");
        }
    }
}

/// The `custom-bean-packages` WARN exception of config.read.007 at a FHIR version.
fn import_failure(fhir_version: &str) -> String {
    format!(
        "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.common.FhirServerConfig{}]: Could not resolve placeholder 'nope' in value \"${{nope}}\"",
        version_suffix(fhir_version)
    )
}

// covers: config.error.008
// DEV-0033
#[test]
fn the_four_other_properties_beans_as_recorded() {
    let boolean = |v: &str| {
        format!(
            "    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value '{v}')"
        )
    };
    let primitive_boolean = "    Reason: failed to convert java.lang.String to boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value 'maybe')";
    parity("config.error.008-cr").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.cr.enabled' to java.lang.Boolean:",
        &[
            "    Property: hapi.fhir.cr.enabled",
            "    Value: \"maybe\"",
            "    Origin: URL [file:application.yaml] - 1:23",
            &boolean("maybe"),
        ],
    );
    parity("config.error.008-cr-b").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.cr.terminology-server-client-settings.max-retry-count' to int:",
        &[
            "    Origin: URL [file:application.yaml] - 1:66",
            "    Reason: failed to convert java.lang.String to int (caused by java.lang.NumberFormatException: For input string: \"abc\")",
        ],
    );
    // a key under hapi.fhir.cr.caregaps fails in careGapsProperties, not crProperties
    parity("config.error.008-caregaps").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.cr.caregaps.reporter' to java.lang.String:",
        &[
            "    Property: hapi.fhir.cr.caregaps.reporter",
            "    Origin: URL [file:application.yaml] - 1:33",
            "    Reason: org.springframework.util.PlaceholderResolutionException: Circular placeholder reference 'hapi.fhir.cr.caregaps.reporter' in value \"${hapi.fhir.cr.caregaps.reporter}\" <-- \"${hapi.fhir.cr.caregaps.reporter}\"",
        ],
    );
    parity("config.error.008-compiler").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.cr.cql.compiler.verify-only' to boolean:",
        &[
            "    Origin: URL [file:application.yaml] - 1:40",
            primitive_boolean,
        ],
    );
    // a key under hapi.fhir.cr.cql.compiler fails in cqlCompilerProperties, not cqlProperties
    let r = parity("config.error.008-compiler-b");
    r.expect_analysis(
        "Failed to bind properties under 'hapi.fhir.cr.cql.compiler.error-severity-level' to org.cqframework.cql.cql2elm.CqlCompilerException$ErrorSeverity:",
        &[
            "    Origin: URL [file:application.yaml] - 1:49",
            "    Reason: failed to convert java.lang.String to org.cqframework.cql.cql2elm.CqlCompilerException$ErrorSeverity (caused by java.lang.IllegalArgumentException: No enum constant org.cqframework.cql.cql2elm.CqlCompilerException.ErrorSeverity.Bogus)",
        ],
    );
    assert!(
        r.failure_lines().ends_with(&[
            "Update your application's configuration. The following values are valid:".to_string(),
            String::new(),
            "    Error".to_string(),
            "    Info".to_string(),
            "    Warning".to_string(),
        ]),
        "the enum action"
    );
    parity("config.error.008-cdshooks").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.cdshooks.enabled' to boolean:",
        &[
            "    Origin: URL [file:application.yaml] - 1:29",
            primitive_boolean,
        ],
    );
    parity("config.error.008-cdshooks-b").expect_analysis(
        "Failed to bind properties under 'hapi.fhir.cdshooks.client-id-header-name' to java.lang.String:",
        &[
            "    Value: \"${hapi.fhir.cdshooks.client_id_header_name}\"",
            "    Origin: URL [file:application.yaml] - 1:43",
            "    Reason: org.springframework.util.PlaceholderResolutionException: Circular placeholder reference 'hapi.fhir.cdshooks.client_id_header_name' in value \"${hapi.fhir.cdshooks.client_id_header_name}\" <-- \"${hapi.fhir.cdshooks.client_id_header_name}\"",
        ],
    );
    // no $$SpringCGLIB$$0 suffix, unlike config.unknown.008
    for id in [
        "config.error.008-cr",
        "config.error.008-cr-b",
        "config.error.008-caregaps",
        "config.error.008-compiler",
        "config.error.008-compiler-b",
        "config.error.008-cdshooks",
        "config.error.008-cdshooks-b",
    ] {
        parity(id).expect_no_text("$$SpringCGLIB$$");
    }
    // a scalar at CareGapsProperties' own prefix does not fail
    let started = parity("config.error.008-caregaps-b");
    assert_eq!(started.exit, 0, "hapi.fhir.cr.caregaps: abc starts");
    started.doc();
}

// covers: config.error.008
// DEV-0033
#[test]
fn the_first_failure_of_several_is_reported() {
    let partition = scan_wrapper("common/PartitionModeConfigurer.class");
    let dstu2 = scan_wrapper("common/FhirServerConfigDstu2.class");
    let es = scan_wrapper("elastic/ElasticsearchBootSvcImpl.class");
    let page_size =
        "Failed to bind properties under 'hapi.fhir.default-page-size' to java.lang.Integer:";
    let timeout = "Failed to bind properties under 'spring.elasticsearch.connection-timeout' to java.time.Duration:";
    // a missing version first: config.gate.005's output, no application name
    for id in [
        "config.error.008-order-noversion-bind",
        "config.error.008-order-noversion-es",
        "config.error.008-order-noversion-strict",
        "config.error.008-order-noversion-cql",
    ] {
        parity(id)
            .expect_refresh_failure(&dstu2, false, false)
            .expect_chain(&[
                &dstu2,
                "Caused by: java.lang.NullPointerException: Cannot invoke \"String.toUpperCase()\" because the return value of \"org.springframework.core.env.Environment.getProperty(String)\" is null",
            ]);
    }
    // then an AppProperties binding failure, whatever the file order
    for (id, origin) in [
        ("config.error.008-order-bind-es", "1:30"),
        ("config.error.008-order-es-bind", "2:30"),
        ("config.error.008-order-bind-strict", "1:30"),
        ("config.error.008-order-bind-cql", "1:30"),
        ("config.error.008-order-bind-cds", "1:30"),
    ] {
        parity(id)
            .expect_refresh_failure(&partition, false, true)
            .expect_analysis(
                page_size,
                &[&format!(
                    "    Origin: URL [file:application.yaml] - {origin}"
                )],
            );
    }
    // then a spring.elasticsearch.* binding failure
    for id in [
        "config.error.008-order-es-strict",
        "config.error.008-order-es-cql",
        "config.error.008-order-es-cds",
    ] {
        parity(id)
            .expect_refresh_failure(&es, true, true)
            .expect_analysis(timeout, &[]);
    }
    // then a strict placeholder in app_content_path, before a properties-bean failure
    let web = scan_wrapper("web/WebAppFilesConfigurer.class");
    parity("config.error.008-order-strict-cql")
        .expect_refresh_failure(&web, true, true)
        .expect_chain(&[
            &web,
            "Caused by: java.lang.IllegalStateException: Error processing condition on ca.uhn.fhir.jpa.starter.web.WebAppFilesConfigurer",
            NOPE,
        ]);
}

// covers: config.error.009
// DEV-0033
#[test]
fn stack_frames_and_non_config_log_lines_are_not_reproduced() {
    for id in [
        "config.error.009",
        "config.error.002",
        "config.yaml.016",
        "config.placeholder.011",
    ] {
        let r = parity(id);
        for line in r.stdout.lines() {
            assert!(
                !line.starts_with("\tat "),
                "{id}: a Java stack frame: {line}"
            );
            assert!(!common::is_frame(line), "{id}: a Java stack frame: {line}");
            assert!(
                !line.contains("Starting "),
                "{id}: a startup-info line: {line}"
            );
            assert!(!line.contains("No active profile set"), "{id}: {line}");
            assert!(!line.contains("The following "), "{id}: {line}");
            assert!(!line.contains("Tomcat"), "{id}: {line}");
        }
    }
}

// covers: config.error.010
#[test]
fn the_property_line_inside_a_map_entry_keeps_the_source_spelling_of_its_parents() {
    parity("config.error.010")
        .expect_line("    Property: hapi.fhir.implementationguides.x.package-contents");
}

// covers: config.error.011
#[test]
fn the_application_name_and_group_fields_of_a_log_line() {
    for (id, app) in [
        ("config.error.011", "[hapi-fhir-jpaserver-starter] [g] "),
        ("config.error.011-b", "[${nope}] "),
        ("config.error.011-c", ""),
        ("config.error.011-d", "[5] "),
        ("config.error.011-f", ""),
        ("config.error.011-g", "[hapi-fhir-jpaserver-starter] "),
    ] {
        let r = parity(id);
        r.expect_failure();
        let logged = r.logged();
        assert!(!logged.is_empty(), "{id}: log lines");
        for l in logged {
            assert_eq!(l.app, app, "{id}: the name and group fields");
        }
    }
    // failures before the context: the run-failed form with no process id
    let e = parity("config.error.011-e");
    e.expect_chain_line_starting(
        "org.springframework.util.PlaceholderResolutionException: Circular placeholder reference 'spring.application.name'",
    );
    let h = parity("config.error.011-h");
    h.expect_chain(&[
        "org.springframework.core.convert.ConversionFailedException: Failed to convert from type [java.lang.String] to type [java.lang.Boolean] for value [maybe]",
        "Caused by: java.lang.IllegalArgumentException: Invalid boolean value 'maybe'",
    ]);
    for r in [&e, &h] {
        for l in r.logged() {
            assert_eq!(l.pid, "", "{}: no process id before the context", r.case.id);
        }
    }
}

// covers: config.error.012
#[test]
fn which_properties_bean_fails_first() {
    for (id, bean) in [
        // the scenario names cqlTerminologyProperties; HAPI's record fails in cqlProperties
        // (tasks/blockers.md, task 27 findings, item 2): the test follows the record
        ("config.error.012", "cqlProperties"),
        ("config.error.012-c", "careGapsProperties"),
        ("config.error.012-d", "cqlCompilerProperties"),
    ] {
        let r = parity(id);
        r.expect_failure();
        let warn = r
            .logged()
            .into_iter()
            .find(|l| l.level == "WARN")
            .unwrap_or_else(|| panic!("{id}: no WARN line"));
        assert!(
            warn.message
                .contains(&format!("Error creating bean with name '{bean}'")),
            "{id}: the WARN line names {bean}: {}",
            warn.message
        );
    }
    // within partitioning, request-tenant-partitioning-mode binds first
    parity("config.error.012-b")
        .expect_line("    Property: hapi.fhir.partitioning.request-tenant-partitioning-mode")
        .expect_no_text("Property: hapi.fhir.partitioning.allow-references-across-partitions");
}

// covers: config.error.013
#[test]
fn when_the_info_line_is_written() {
    // a line for cr.enabled; none for fhir_version and AppProperties. The scenario says none for
    // cdshooks.enabled; HAPI's record has one (tasks/blockers.md, task 27 findings, item 3): the
    // test follows the record
    for (id, info) in [
        ("config.error.008-cr", true),
        ("config.error.008-cdshooks", true),
        ("config.gate.005", false),
        ("config.dump.006", false),
    ] {
        let r = parity(id);
        r.expect_failure();
        assert_eq!(
            r.levels().iter().any(|l| l == "INFO"),
            info,
            "{id}: the INFO line\n{}",
            r.stdout
        );
    }
}
