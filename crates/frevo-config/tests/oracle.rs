//! config.oracle: the config-roundtrip oracle itself.

mod common;

use common::{config_lines, is_frame, mask_identity_hash, parity};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const IMAGE: &str = "hapiproject/hapi:v8.12.0-2@sha256:0ff86aac4c7bd13a1ee226444a70263bb46ed1c28ef543c30a44f865b80ca04e";

// covers: config.oracle.001
#[test]
fn the_hapi_side_is_the_starters_own_classes_in_the_images_launcher() {
    let rec = common::record();
    assert_eq!(rec["image"], json!(IMAGE));
    assert_eq!(
        rec["diagnostic"],
        json!(false),
        "a diagnostic run is never the record"
    );
    let insp = &rec["inspection"];
    assert_eq!(
        insp["application_files_in_lib"],
        json!([]),
        "no WEB-INF/lib jar carries an application file"
    );
    assert_eq!(insp["problems"], json!([]));
    assert_eq!(
        rec["system_properties"]["loader.path"],
        json!("main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes")
    );
    assert_eq!(
        rec["system_properties"]["java.class.path"],
        json!("/app/main.war")
    );
    // the Dockerfile keeps the image's ENTRYPOINT (no override; a comment may name it) and
    // adds only /app/extra-classes
    let dockerfile = std::fs::read_to_string(common::harness().join("Dockerfile")).unwrap();
    let directives: Vec<&str> = dockerfile
        .lines()
        .map(str::trim_start)
        .filter(|l| l.to_ascii_uppercase().starts_with("ENTRYPOINT"))
        .collect();
    assert_eq!(
        directives,
        Vec::<&str>::new(),
        "the probe image overrides the image's ENTRYPOINT"
    );
    assert!(dockerfile.contains("COPY --from=build /out/ /app/extra-classes/"));

    // the two runners
    let runners = rec["runners"].as_object().expect("runners");
    let mut names: Vec<&str> = runners.keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(
        names,
        ["application", "probe"],
        "the record describes both runners"
    );
    assert!(
        rec["runners"]["probe"]
            .as_str()
            .expect("probe runner")
            .contains("not that HAPI starts"),
        "a probe exit 0 means the configuration layer accepts the case, not that HAPI starts"
    );
    assert_eq!(
        rec["runner_disagreements"],
        json!(KNOWN_DISAGREEMENTS),
        "a case the probe fails and the real Application starts"
    );
    let cases = rec["cases"].as_object().expect("cases");
    let mut started = 0;
    let mut app_failures = BTreeSet::new();
    for (id, c) in cases {
        let runner = c["runner"]
            .as_str()
            .unwrap_or_else(|| panic!("{id}: runner"));
        let exit = c["exit"].as_i64().unwrap_or_else(|| panic!("{id}: exit"));
        let disagreement = KNOWN_DISAGREEMENTS.contains(&id.as_str());
        if exit != 0 && !disagreement {
            assert_eq!(
                runner, "application",
                "{id}: a failing case is the real Application's"
            );
        }
        match runner {
            "application" => {
                assert_eq!(
                    c["application_main"],
                    json!("ca.uhn.fhir.jpa.starter.Application"),
                    "{id}: application_main"
                );
                assert_ne!(
                    exit, 0,
                    "{id}: the application runner records only probe failures"
                );
                assert!(
                    c["probe"].is_object(),
                    "{id}: the probe's run is kept beside it"
                );
                assert!(c.get("application").is_none(), "{id}");
            }
            "probe" => {
                assert_eq!(exit == 0, !disagreement, "{id}");
                let a = &c["application"];
                assert_eq!(
                    a["main"],
                    json!("ca.uhn.fhir.jpa.starter.Application"),
                    "{id}"
                );
                for k in [
                    "started",
                    "start_signal",
                    "exit",
                    "config_lines",
                    "stack_frame_lines",
                    "stderr",
                ] {
                    assert!(a.get(k).is_some(), "{id}: application.{k}");
                }
                if a["started"] == json!(true) {
                    started += 1;
                    assert_eq!(a["exit"], Value::Null, "{id}: exit is null when started");
                    // "running": started with no listener and kept running
                    // (add-server-skeleton, server.start.003-c with server.port -1)
                    assert!(
                        a["start_signal"] == json!("start line")
                            || a["start_signal"] == json!("timeout")
                            || a["start_signal"] == json!("running"),
                        "{id}: start_signal {}",
                        a["start_signal"]
                    );
                } else {
                    assert_eq!(a["started"], json!(false), "{id}");
                    assert_ne!(
                        a["exit"],
                        json!(0),
                        "{id}: a failed start has an exit status"
                    );
                    assert!(a["stdout"].is_array(), "{id}: stdout kept for a failure");
                    app_failures.insert(id.clone());
                }
            }
            other => panic!("{id}: unknown runner {other}"),
        }
    }
    let listed: BTreeSet<String> = rec["application_failures"]
        .as_array()
        .expect("application_failures")
        .iter()
        .map(|v| v.as_str().expect("case id").to_string())
        .collect();
    assert_eq!(
        listed, app_failures,
        "application_failures lists exactly the probe-passing cases the real Application does not start"
    );
    // add-server-skeleton task 10a added server.params.005-l, which starts (oracle-findings.md O-8, O-11)
    // add-server-skeleton task 30 added 41 cases, none of the old ones changed: 31 the probe
    // passes, of which the real Application starts 20 and fails 11 (server.cors.008-d,
    // listen.005-b, 006-g, 006-h, 009-e, 009-f, start.011-c, 020-k, 020-l, 026-a, 026-h; the
    // two of listen.009 exit after the recorded signal); 1026 + 41 = 1067, 584 + 20 = 604,
    // 138 + 11 = 149
    assert_eq!((cases.len(), started, listed.len()), (1067, 604, 149));
    parity("config.oracle.001");
}

/// The only case whose probe run fails while HAPI's `Application` starts:
/// `spring.main.web-application-type: servlet` (server.start.008-c). The probe
/// runner is a non-web Spring application, so a servlet application type has no
/// servlet container to run in; the real Application starts normally. The
/// runner keeps the Application's outcome beside the probe's failure
/// (add-server-skeleton `oracle-findings.md`, O-5).
const KNOWN_DISAGREEMENTS: &[&str] = &["server.start.008-c"];

/// The only case allowed to differ between two runs of the corpus: GAP-0001 in
/// `docs/known-gaps.md` (owner-approved 2026-12-18). Its circular
/// `spring.config.import` makes HAPI's `Application` die with a JVM
/// `StackOverflowError`, whose standard-error trace starts wherever the stack
/// overflowed and so differs on every run; masking the frames would narrow the
/// oracle. The self-test requires exactly this list, so it fails if any other
/// case differs, and also if this case becomes stable, which means the gap
/// should be removed.
const KNOWN_NONDETERMINISTIC: &[&str] = &["config.placeholder.016-d"];

// covers: config.oracle.002
#[test]
fn self_test_two_runs_are_identical() {
    let rec = common::record();
    let st = &rec["self_test"];
    assert_eq!(st["runs"], json!(2));
    assert_eq!(
        st["differing"],
        json!(KNOWN_NONDETERMINISTIC),
        "cases that differed between two runs of the corpus must be exactly the \
         GAP-0001 case; another case differing is a regression, and that case \
         no longer differing means GAP-0001 should be removed"
    );
    assert_eq!(
        st["cases"].as_u64().unwrap() as usize,
        common::all_case_ids().len()
    );
}

const SAMPLE: &str = concat!(
    "2026-11-22T19:42:18.070Z  INFO 1 --- [hapi-fhir-jpaserver-starter] [           main] ca.uhn.fhir.jpa.starter.Application      : Starting Application using Java 21\n",
    "2026-11-22T19:42:19.000Z  WARN 1 --- [hapi-fhir-jpaserver-starter] [           main] ConfigServletWebServerApplicationContext : Exception encountered during context initialization - cancelling refresh attempt: x.Y: z\n",
    "2026-11-22T19:42:19.100Z  INFO 1 --- [hapi-fhir-jpaserver-starter] [           main] .s.b.a.l.ConditionEvaluationReportLogger : \n",
    "\n",
    "Error starting ApplicationContext. To display the condition evaluation report re-run your application with 'debug' enabled.\n",
    "2026-11-22T19:42:19.200Z ERROR 1 --- [hapi-fhir-jpaserver-starter] [           main] o.s.boot.SpringApplication               : Application run failed\n",
    "\n",
    "java.lang.IllegalStateException: boom\n",
    "\tat a.b.C.d(C.java:1)\n",
    "Caused by: com.fasterxml.jackson.core.JsonParseException: Unexpected character\n",
    " at [Source: REDACTED (`StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION` disabled); line: 1, column: 2]\n",
    "\tat c.d.E.f(E.java:2)\n",
    "\t... 3 common frames omitted\n",
    "Caused by: java.lang.RuntimeException: inner Bindable@15f47664\n",
    "\t\tat g.h.I.j(I.java:3)\n",
    "\t... 5 more\n",
);

// covers: config.oracle.003
// DEV-0033
#[test]
fn failures_are_compared_on_the_config_related_lines() {
    // the comparator: timestamps and pid masked, every logger kept, tab-led frames and the
    // startup-info line stripped, a space-led line kept
    let (kept, dropped) = config_lines(SAMPLE);
    assert_eq!(
        kept,
        [
            "<ts>  WARN <pid> --- [hapi-fhir-jpaserver-starter] [           main] ConfigServletWebServerApplicationContext : Exception encountered during context initialization - cancelling refresh attempt: x.Y: z",
            "<ts>  INFO <pid> --- [hapi-fhir-jpaserver-starter] [           main] .s.b.a.l.ConditionEvaluationReportLogger : ",
            "",
            "Error starting ApplicationContext. To display the condition evaluation report re-run your application with 'debug' enabled.",
            "<ts> ERROR <pid> --- [hapi-fhir-jpaserver-starter] [           main] o.s.boot.SpringApplication               : Application run failed",
            "",
            "java.lang.IllegalStateException: boom",
            "Caused by: com.fasterxml.jackson.core.JsonParseException: Unexpected character",
            " at [Source: REDACTED (`StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION` disabled); line: 1, column: 2]",
            "Caused by: java.lang.RuntimeException: inner Bindable@15f47664",
        ]
    );
    assert_eq!(
        dropped.len(),
        6,
        "the startup-info line and five tab-led frame lines: {dropped:#?}"
    );
    // a frame is exactly a tab-led `at `, `... N more` or `... N common frames omitted`
    for frame in [
        "\tat a.b.C.d(C.java:1)",
        "\t\tat a.b.C.d(C.java:1)",
        "\t... 12 more",
        "\t... 3 common frames omitted",
    ] {
        assert!(is_frame(frame), "{frame:?} is a frame");
    }
    for line in [
        " at [Source: REDACTED; line: 1, column: 2]",
        "    at a.b.C.d(C.java:1)",
        "at a.b.C.d(C.java:1)",
        "\t... more",
        "\t... 3 frames omitted",
        "\t... x more",
        "Caused by: x.Y: at z",
    ] {
        assert!(!is_frame(line), "{line:?} is not a frame");
    }
    // the identity hash is the only text mask
    assert_eq!(
        mask_identity_hash("x.y.Bindable@15f47664 and Bindable@19b89d4"),
        "x.y.Bindable@<hex> and Bindable@<hex>"
    );
    assert_eq!(
        mask_identity_hash(&kept[9]),
        "Caused by: java.lang.RuntimeException: inner Bindable@<hex>"
    );
    // and Frevo against HAPI on failing cases: a binding failure, a pre-context failure with
    // Jackson's location line, a bean-creation wrapper compared in full, and the hash
    parity("config.dump.006");
    parity("config.yaml.016");
    parity("config.args.009-e")
        .expect_line(" at [Source: REDACTED (`StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION` disabled); line: 1, column: 2]");
    parity("config.unknown.005");
    parity("config.collection.002");
}

// covers: config.oracle.004
#[test]
fn nothing_is_normalised_but_set_order() {
    let a = json!({"x": [1, 2], "y": null, "z": {"b": true, "a": "s"}});
    let b = json!({"z": {"a": "s", "b": true}, "y": null, "x": [1, 2]});
    assert_eq!(a, b, "object member order is ignored");
    assert_ne!(
        a,
        json!({"x": [2, 1], "y": null, "z": {"b": true, "a": "s"}}),
        "list order is compared"
    );
    assert_ne!(
        a,
        json!({"x": [1, 2], "z": {"b": true, "a": "s"}}),
        "a null is compared"
    );
    parity("config.source.002");
    parity("config.collection.006");
}

/// Scenarios with no configuration of their own: they are judged by inspection, by the
/// comparator, or by the bench, not by a case.
const NO_CASE: [&str; 10] = [
    "config.source.001",
    // source-derived: the recorded System.getenv() orders (src/sources/testdata/getenv-order.jsonl)
    "config.env.015",
    "config.key.011",
    "config.oracle.002",
    "config.oracle.003",
    "config.oracle.004",
    "config.oracle.005",
    "config.perf.001",
    "config.perf.002",
    "config.perf.003",
];

// covers: config.oracle.005
#[test]
fn the_case_corpus_covers_the_scenarios() {
    let spec = std::fs::read_to_string(common::repo().join(
        "openspec/changes/archive/2026-12-18-add-config-application-yaml/specs/config/spec.md",
    ))
    .expect("spec delta");
    let scenarios: BTreeSet<String> = spec
        .lines()
        .filter_map(|l| l.strip_prefix("#### Scenario: ["))
        .filter_map(|l| l.split(']').next())
        .map(str::to_string)
        .collect();
    assert_eq!(scenarios.len(), 301);
    // A case may also cover a scenario of a settled spec or of an active change's delta
    // (add-server-skeleton adds config.profile.028 to .032 and the server.* cases).
    let mut known = scenarios.clone();
    let mut dirs = vec![
        common::repo().join("openspec/specs"),
        common::repo().join("openspec/changes"),
    ];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).expect("openspec dir").flatten() {
            let p = e.path();
            if p.is_dir() && p.file_name().is_some_and(|n| n != "archive") {
                dirs.push(p);
            } else if p.file_name().is_some_and(|n| n == "spec.md") {
                let text = std::fs::read_to_string(&p).expect("spec");
                known.extend(
                    text.lines()
                        .filter_map(|l| l.strip_prefix("#### Scenario: ["))
                        .filter_map(|l| l.split(']').next())
                        .map(str::to_string),
                );
            }
        }
    }
    let mut tagged = BTreeSet::new();
    for id in common::all_case_ids() {
        for c in common::case(&id).covers {
            assert!(known.contains(&c), "case {id} covers unknown scenario {c}");
            tagged.insert(c);
        }
        // every case has a recorded HAPI result
        common::hapi(&id);
    }
    for s in &scenarios {
        if !NO_CASE.contains(&s.as_str()) {
            assert!(
                tagged.contains(s),
                "no case in harness/config-roundtrip/cases/ covers {s}"
            );
        }
    }
}
