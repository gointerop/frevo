//! Unit tests of the named reads, the gates and HAPI's startup order against the
//! `config-roundtrip` record (`harness/config-roundtrip/hapi-8.12.0-results.json`).
//!
//! Each case is loaded as the config data tests load it and started over the loaded sources
//! ([`start`]). A case HAPI's probe starts is compared on its document's `reads` and `gates`
//! members (the case's `random` reads masked, as config.oracle.004 does). A case HAPI's real
//! `Application` fails during context refresh is compared on its config-related lines: the
//! `WARN` line's exception, whether the `INFO` line is there, and either the run-failed
//! exception lines (config.error.007) or the failure analysis (config.error.002). The
//! rendering of those lines is task 19's; the scenario tests in `tests/` need the binary.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::*;
use crate::config_data::tests::{
    graded_by_the_server, hapi, image_process, record, try_load_case_as,
};

/// A case's `case.yaml` list field.
fn case_list(id: &str, field: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../harness/config-roundtrip/cases")
        .join(id)
        .join("case.yaml");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, _)| k.trim() == field)
        .flat_map(|(_, v)| {
            v.split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The outcome of starting a case.
enum Outcome {
    /// The sources or the config data do not load: not this module's.
    NotLoaded(String),
    Started(Box<Started>),
    Failed(StartupFailure),
}

fn start_case(id: &str) -> Outcome {
    let loaded = match try_load_case_as(id, image_process()) {
        Ok(loaded) => loaded,
        Err(e) => return Outcome::NotLoaded(format!("sources: {e:?}")),
    };
    let env = match &loaded.outcome {
        Ok(env) => env,
        Err(e) => return Outcome::NotLoaded(format!("config data: {e}")),
    };
    let sources = PropertySources::environment(&env.sources).expect("the environment");
    match start(&sources) {
        Ok(s) => Outcome::Started(Box::new(s)),
        Err(f) => Outcome::Failed(f),
    }
}

fn started(id: &str) -> Started {
    match start_case(id) {
        Outcome::Started(s) => *s,
        Outcome::Failed(f) => panic!("{id}: fails: {f:?}"),
        Outcome::NotLoaded(e) => panic!("{id}: {e}"),
    }
}

fn refresh_failure(id: &str) -> RefreshFailure {
    match start_case(id) {
        Outcome::Failed(StartupFailure::Refresh(f)) => *f,
        Outcome::Failed(f) => panic!("{id}: {f:?}"),
        Outcome::Started(_) => panic!("{id}: starts"),
        Outcome::NotLoaded(e) => panic!("{id}: {e}"),
    }
}

/// A document member (`reads` or `gates`) with the case's `random` paths under that member
/// masked, as config.oracle.004 does. The value at a random path is masked whatever its JSON
/// type: a read is a string, a gate a boolean (config.read.009 lists `gates:cdshooks` and
/// `gates:mcp-cdshooks`, each drawn by its own condition's read).
fn masked(id: &str, member: &str, mut values: Value) -> Value {
    let prefix = format!("{member}:");
    for path in case_list(id, "random") {
        if let Some(name) = path.strip_prefix(prefix.as_str()) {
            if let Some(v) = values.get_mut(name) {
                if !v.is_null() {
                    *v = json!("<random>");
                }
            }
        }
    }
    values
}

/// HAPI's config-related lines of a refresh failure.
struct HapiFailure {
    warn: String,
    info: bool,
    /// The run-failed exception lines, or the failure analysis from `Description:` on.
    exception: Option<Vec<String>>,
    analysis: Option<Vec<String>>,
}

/// The cases HAPI's probe starts and its real `Application` fails in the second, strict pass
/// of the bean-definition phase that [`start`] models: their expected output is the record's
/// `application` member, as `tests/gate.rs` grades them with `assert_as_real_application`.
const GRADED_BY_THE_APPLICATION: [(&str, &str); 2] = [
    (
        "config.gate.026-c",
        "the probe does not resolve hapi.fhir.custom-bean-packages; the Application fails on \
         ${nope} while processing FhirServerConfigR4's imports (tasks/blockers.md, task 27 \
         findings, item 4)",
    ),
    (
        "config.gate.026-d",
        "the probe does not resolve hapi.fhir.custom-bean-packages; the Application fails on \
         ${nope} while parsing the Application class (tasks/blockers.md, task 27 findings, \
         item 4)",
    ),
];

/// The cases HAPI's real `Application` fails for a reason outside this change (design.md
/// section 7, "Cases the probe passes and the real `Application` does not start"), and
/// that the delta requires Frevo to start: graded as `tests/read.rs` grades them. Each
/// entry names the WARN exception HAPI's record holds, which [`outside_this_change`]
/// asserts.
const OUTSIDE_THIS_CHANGE: [(&str, &str, &str); 2] = [
    (
        "config.read.010-c",
        "F-18, add-server-skeleton: with every version gate off scheduling_disabled is not \
         read, and HAPI fails as config.gate.004 does (no FhirContext bean, config.read.010)",
        "org.springframework.context.ApplicationContextException: Unable to start web server",
    ),
    (
        "config.read.010-d",
        "F-18, add-server-skeleton: with every version gate off scheduling_disabled is not \
         read, and HAPI fails as config.gate.004-b does (no FhirContext bean, config.read.010)",
        "org.springframework.context.ApplicationContextException: Unable to start web server",
    ),
];

/// A case of [`OUTSIDE_THIS_CHANGE`]: HAPI's record fails with the entry's WARN exception,
/// and Frevo starts with every version gate off and `scheduling_disabled` not read.
fn outside_this_change(id: &str, why: &str, warn: &str) -> Result<(), String> {
    let h = hapi(id);
    if h["exit"] == json!(0) {
        return Err(format!("{id} is excluded ({why}) but HAPI starts it"));
    }
    let theirs = hapi_failure(id).map(|f| f.warn);
    if theirs.as_deref() != Some(warn) {
        return Err(format!(
            "{id} is excluded ({why}) but HAPI's WARN exception is {theirs:?}, not {warn:?}"
        ));
    }
    let s = match start_case(id) {
        Outcome::Started(s) => s,
        Outcome::Failed(f) => return Err(format!("{id}: fails; the delta starts it: {f:?}")),
        Outcome::NotLoaded(e) => return Err(format!("{id}: not loaded: {e}")),
    };
    for g in ["fhir-dstu2", "fhir-dstu3", "fhir-r4", "fhir-r4b", "fhir-r5"] {
        if s.gates.get(g) != Some(false) {
            return Err(format!("{id}: gate {g} is {:?}, not off", s.gates.get(g)));
        }
    }
    if s.reads.get(SCHEDULING_DISABLED).is_some()
        || s.gates.get("scheduling-disabled") != Some(false)
    {
        return Err(format!(
            "{id}: scheduling_disabled is read ({:?}, gate {:?})",
            s.reads.get(SCHEDULING_DISABLED),
            s.gates.get("scheduling-disabled")
        ));
    }
    Ok(())
}

/// The cases HAPI's real `Application` fails in the reactive application context
/// (`spring.main.web-application-type: reactive`, server.start.008 and .020): the context and
/// its failure are `frevo-server`'s `start` module's (add-server-skeleton design.md section 5,
/// step 3), after the configuration layer this module judges has started, and
/// `crates/frevo-server/tests/startup.rs` grades their whole output. Each entry names the
/// exception of HAPI's recorded `WARN` line, which [`rendered_by_the_server`] asserts with the
/// reactive context's logger field.
const RENDERED_BY_THE_SERVER: [(&str, &str, &str); 4] = [
    (
        "server.start.008-b",
        "web-application-type: reactive: HAPI has no reactive web server (server.start.008)",
        "org.springframework.context.ApplicationContextException: Unable to start reactive web server",
    ),
    (
        "server.start.008-d",
        "reactive with hapi.fhir.custom_interceptor_classes (F-1): the reactive refusal comes \
         first (server.start.008, .020)",
        "org.springframework.context.ApplicationContextException: Unable to start reactive web server",
    ),
    (
        "server.start.008-e",
        "reactive with server.port: not-a-number: F-17 fails in the reactive context \
         (server.start.008, .020)",
        "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import \
         candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: Error \
         processing condition on org.springframework.boot.actuate.autoconfigure.web.server.\
         ManagementContextAutoConfiguration$DifferentManagementContextConfiguration",
    ),
    (
        "server.start.020-m",
        "reactive with spring.main.cloud-platform: ${nope}: Actuator's health condition fails in \
         the reactive context (server.start.008, .020)",
        "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import \
         candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: Error \
         processing condition on org.springframework.boot.actuate.autoconfigure.health.\
         HealthEndpointAutoConfiguration",
    ),
];

/// The cases this module fails in its `Refresh` stage and HAPI's real `Application` fails
/// first in a phase of `frevo-server`'s `start` module: the failure is held and reported in
/// the phase where HAPI raises it (add-server-skeleton design.md section 5, step 1;
/// server.start.020, task 31), and `crates/frevo-server/tests/startup.rs` grades the case.
/// Each entry names HAPI's recorded `WARN` exception and this module's own, which
/// [`held_for_the_server`] asserts.
const HELD_FOR_THE_SERVER: [(&str, &str, &str, &str); 1] = [(
    "server.start.020-o",
    "server.address: not a host with hapi.fhir.cr.enabled: maybe: ServerProperties binds in \
     onRefresh, before the Cr property bean is created (server.start.020)",
    "org.springframework.context.ApplicationContextException: Unable to start web server",
    "org.springframework.boot.context.properties.ConfigurationPropertiesBindException: Error \
     creating bean with name 'crProperties': Could not bind properties to 'CrProperties' : \
     prefix=hapi.fhir.cr, ignoreInvalidFields=false, ignoreUnknownFields=true",
)];

/// A case of [`HELD_FOR_THE_SERVER`].
fn held_for_the_server(id: &str, why: &str, warn: &str, ours: &str) -> Result<(), String> {
    let h = hapi(id);
    if h["exit"] == json!(0) || h["runner"] != "application" {
        return Err(format!(
            "{id} is excluded ({why}) but it is not a failure of HAPI's real Application"
        ));
    }
    let theirs = hapi_failure(id).map(|f| f.warn);
    if theirs.as_deref() != Some(warn) {
        return Err(format!(
            "{id} is excluded ({why}) but HAPI's WARN exception is {theirs:?}, not {warn:?}"
        ));
    }
    match start_case(id) {
        Outcome::Failed(StartupFailure::Refresh(f)) if f.exception.to_java_string() == ours => {}
        Outcome::Failed(f) => {
            return Err(format!(
                "{id} is excluded ({why}) but the configuration layer fails it otherwise: {f:?}"
            ));
        }
        Outcome::Started(_) => {
            return Err(format!(
                "{id} is excluded ({why}) but the configuration layer starts it"
            ));
        }
        Outcome::NotLoaded(e) => return Err(format!("{id}: not loaded: {e}")),
    }
    graded_by_the_server(id).map_err(|e| format!("{id} is excluded ({why}) but {e}"))
}

/// A case of [`RENDERED_BY_THE_SERVER`]: HAPI's real `Application` fails it with the entry's
/// exception on the reactive context's `WARN` line, this module's start-up succeeds, and
/// `frevo-server`'s start-up tests grade it.
fn rendered_by_the_server(id: &str, why: &str, warn: &str) -> Result<(), String> {
    let h = hapi(id);
    if h["exit"] == json!(0) || h["runner"] != "application" {
        return Err(format!(
            "{id} is excluded ({why}) but it is not a failure of HAPI's real Application"
        ));
    }
    let theirs = hapi_failure(id).map(|f| f.warn);
    if theirs.as_deref() != Some(warn) {
        return Err(format!(
            "{id} is excluded ({why}) but HAPI's WARN exception is {theirs:?}, not {warn:?}"
        ));
    }
    let logger = " onfigReactiveWebServerApplicationContext : ";
    let on_reactive = h["config_lines"]
        .as_array()
        .and_then(|l| l.first())
        .and_then(Value::as_str)
        .is_some_and(|l| l.contains(" WARN ") && l.contains(logger));
    if !on_reactive {
        return Err(format!(
            "{id} is excluded ({why}) but HAPI's first config line is not the reactive \
             context's WARN line"
        ));
    }
    match start_case(id) {
        Outcome::Started(_) => {}
        Outcome::Failed(f) => {
            return Err(format!(
                "{id} is excluded ({why}) but the configuration layer fails it: {f:?}"
            ));
        }
        Outcome::NotLoaded(e) => return Err(format!("{id}: not loaded: {e}")),
    }
    graded_by_the_server(id).map_err(|e| format!("{id} is excluded ({why}) but {e}"))
}

/// The cases the non-web probe cannot run and HAPI's real `Application` starts
/// (`spring.main.web-application-type: servlet`, server.start.008-c; the record's
/// `runner_disagreements`, add-server-skeleton `oracle-findings.md` O-5).
const RUNNER_DISAGREEMENTS: [&str; 1] = ["server.start.008-c"];

/// HAPI's outcome for a case: the real `Application`'s run for a case in
/// [`GRADED_BY_THE_APPLICATION`], else the record itself.
fn hapi_outcome(id: &str) -> &'static Value {
    let h = hapi(id);
    if RUNNER_DISAGREEMENTS.contains(&id) {
        // the probe fails, the real Application starts: HAPI's outcome is a start
        assert_eq!(h["application"]["started"], json!(true), "{id}");
        static STARTED: std::sync::LazyLock<Value> =
            std::sync::LazyLock::new(|| json!({ "exit": 0 }));
        return &STARTED;
    }
    if GRADED_BY_THE_APPLICATION.iter().any(|(c, _)| *c == id) {
        assert_eq!(
            h["application"]["started"],
            json!(false),
            "{id}: HAPI's real Application fails"
        );
        &h["application"]
    } else {
        h
    }
}

fn hapi_failure(id: &str) -> Option<HapiFailure> {
    let lines: Vec<&str> = hapi_outcome(id)["config_lines"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let marker = "cancelling refresh attempt: ";
    let warn = lines
        .iter()
        .find_map(|l| l.split_once(marker))?
        .1
        .to_owned();
    let info = lines
        .iter()
        .any(|l| l.contains(".s.b.a.l.ConditionEvaluationReportLogger"));
    let exception = lines
        .iter()
        .position(|l| l.ends_with(": Application run failed"))
        .map(|i| lines[i + 2..].iter().map(|l| (*l).to_owned()).collect());
    let analysis = lines
        .iter()
        .position(|l| *l == "Description:")
        .map(|i| lines[i..].iter().map(|l| (*l).to_owned()).collect());
    Some(HapiFailure {
        warn,
        info,
        exception,
        analysis,
    })
}

/// The failure analysis as Spring Boot's reporter prints it.
fn analysis_lines(f: &BeanBindFailure) -> Vec<String> {
    let BindError::Bind(e) = &f.error else {
        panic!("a BindException");
    };
    let analysis = e.analysis();
    let mut lines = vec!["Description:".to_owned(), String::new()];
    lines.extend(analysis.description.split('\n').map(str::to_owned));
    lines.extend([String::new(), "Action:".to_owned(), String::new()]);
    lines.extend(analysis.action.split('\n').map(str::to_owned));
    lines
}

fn mask_hash(line: &str) -> String {
    match line.find("Bindable@") {
        Some(i) => {
            let rest = &line[i + "Bindable@".len()..];
            let end = rest
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(rest.len());
            format!("{}Bindable@<hex>{}", &line[..i], &rest[end..])
        }
        None => line.to_owned(),
    }
}

/// Compares one case with the record; `Ok(false)` when it is not this module's to judge.
fn agrees(id: &str) -> Result<bool, String> {
    let h = hapi(id);
    if !case_list(id, "deviation").is_empty() {
        return Ok(false);
    }
    if let Some((_, why, warn)) = OUTSIDE_THIS_CHANGE.iter().find(|(c, _, _)| *c == id) {
        outside_this_change(id, why, warn)?;
        return Ok(false);
    }
    if let Some((_, why, warn)) = RENDERED_BY_THE_SERVER.iter().find(|(c, _, _)| *c == id) {
        rendered_by_the_server(id, why, warn)?;
        return Ok(false);
    }
    if let Some((_, why, warn, ours)) = HELD_FOR_THE_SERVER.iter().find(|(c, ..)| *c == id) {
        held_for_the_server(id, why, warn, ours)?;
        return Ok(false);
    }
    if RUNNER_DISAGREEMENTS.contains(&id) {
        // the probe could not run it, so the record has no reads to compare: HAPI starts
        return match start_case(id) {
            Outcome::Started(_) => Ok(true),
            Outcome::Failed(f) => Err(format!("{id}: fails; HAPI starts: {f:?}")),
            Outcome::NotLoaded(e) => Err(format!("{id}: not loaded: {e}")),
        };
    }
    let document = &h["document"];
    if hapi_outcome(id)["exit"] == json!(0) {
        let outcome = start_case(id);
        let s = match outcome {
            Outcome::Started(s) => s,
            Outcome::Failed(f) => return Err(format!("{id}: fails; HAPI starts: {f:?}")),
            Outcome::NotLoaded(e) => return Err(format!("{id}: not loaded: {e}")),
        };
        let ours: Value = serde_json::from_str(&s.reads.to_json()).expect("JSON");
        let (theirs, ours) = (
            masked(id, "reads", document["reads"].clone()),
            masked(id, "reads", ours),
        );
        if theirs != ours {
            return Err(format!(
                "{id}: reads differ\n  HAPI:  {theirs}\n  frevo: {ours}"
            ));
        }
        let ours: Value = serde_json::from_str(&s.gates.to_json()).expect("JSON");
        let (theirs, ours) = (
            masked(id, "gates", document["gates"].clone()),
            masked(id, "gates", ours),
        );
        if theirs != ours {
            return Err(format!(
                "{id}: gates differ\n  HAPI:  {theirs}\n  frevo: {ours}"
            ));
        }
        return Ok(true);
    }
    let Some(theirs) = hapi_failure(id) else {
        return Ok(false);
    };
    let f = match start_case(id) {
        Outcome::Failed(StartupFailure::Refresh(f)) => f,
        Outcome::Failed(f) => return Err(format!("{id}: {f:?}")),
        Outcome::Started(_) => return Err(format!("{id}: starts; HAPI fails")),
        Outcome::NotLoaded(e) => return Err(format!("{id}: not loaded: {e}")),
    };
    let warn = f.exception.to_java_string();
    if warn != theirs.warn {
        return Err(format!(
            "{id}: WARN differs\n  HAPI:  {}\n  frevo: {warn}",
            theirs.warn
        ));
    }
    if f.condition_report != theirs.info {
        return Err(format!(
            "{id}: INFO line: HAPI {}, frevo {}",
            theirs.info, f.condition_report
        ));
    }
    match (&f.bind, theirs.exception, theirs.analysis) {
        (None, Some(lines), _) => {
            let ours = f.exception.chain();
            if ours != lines {
                return Err(format!(
                    "{id}: exception lines differ\n  HAPI:  {lines:#?}\n  frevo: {ours:#?}"
                ));
            }
        }
        (Some(b), None, Some(lines)) => {
            let ours: Vec<String> = analysis_lines(b).iter().map(|l| mask_hash(l)).collect();
            let lines: Vec<String> = lines.iter().map(|l| mask_hash(l)).collect();
            if ours != lines {
                return Err(format!(
                    "{id}: analysis differs\n  HAPI:  {lines:?}\n  frevo: {ours:?}"
                ));
            }
        }
        (bind, exception, _) => {
            return Err(format!(
                "{id}: form differs: frevo binding failure {}, HAPI run-failed {}",
                bind.is_some(),
                exception.is_some()
            ));
        }
    }
    Ok(true)
}

// covers: config.read.001, config.read.002, config.read.003, config.read.004
// covers: config.read.005, config.read.006, config.read.007, config.read.008
// covers: config.gate.001, config.gate.018, config.gate.019, config.placeholder.011
// covers: config.gate.026
// DEBT-0022
#[test]
fn every_recorded_case_reads_gates_and_fails_as_hapi_does() {
    let cases = record()["cases"].as_object().expect("cases");
    let (mut started, mut failed) = (0, 0);
    let mut differ = BTreeMap::new();
    for id in cases.keys() {
        match agrees(id) {
            Ok(true) if hapi_outcome(id)["exit"] == json!(0) => started += 1,
            Ok(true) => failed += 1,
            Ok(false) => {}
            Err(e) => {
                differ.insert(id.clone(), e);
            }
        }
    }
    assert!(
        differ.is_empty(),
        "{} cases differ from HAPI:\n{}",
        differ.len(),
        differ.into_values().collect::<Vec<_>>().join("\n")
    );
    // Read from the record: every case HAPI starts that no deviation decides (the two of
    // GRADED_BY_THE_APPLICATION graded on the real `Application`, which fails them), and
    // every refresh failure (a `WARN` line) that no deviation decides and that is not in
    // OUTSIDE_THIS_CHANGE, RENDERED_BY_THE_SERVER or HELD_FOR_THE_SERVER (graded by
    // `outside_this_change`, `rendered_by_the_server` and `held_for_the_server` above).
    let judged = |id: &str| {
        case_list(id, "deviation").is_empty()
            && !OUTSIDE_THIS_CHANGE.iter().any(|(c, _, _)| *c == id)
            && !RENDERED_BY_THE_SERVER.iter().any(|(c, _, _)| *c == id)
            && !HELD_FOR_THE_SERVER.iter().any(|(c, ..)| *c == id)
    };
    let starts = cases
        .keys()
        .filter(|id| judged(id) && hapi_outcome(id)["exit"] == json!(0))
        .count();
    let refresh_failures = cases
        .keys()
        .filter(|id| {
            judged(id) && hapi_outcome(id)["exit"] != json!(0) && hapi_failure(id).is_some()
        })
        .count();
    assert_eq!(
        (started, failed),
        (starts, refresh_failures),
        "cases compared (started, failed)"
    );
    // 688 and 161 of the record's 1026 cases. Against the 799-case record of
    // add-config-application-yaml (494, 161): 227 cases were added (159 server.*, 68
    // config.*), none removed; 190 of them are judged starts (129 server.*, 61 config.*;
    // server.start.008-c through RUNNER_DISAGREEMENTS), none a judged refresh failure (the
    // three of RENDERED_BY_THE_SERVER are excluded); config.profile.014 and 014-b to 014-d,
    // starts HAPI's record still holds, lost their DEV-0031 tag (add-server-skeleton task
    // 2) and are judged now. 494 + 190 + 4 = 688; no case of the old record changed its
    // HAPI outcome.
    // The 1067-case record of add-server-skeleton task 30 adds 41 cases (all server.*, none
    // tagged with a deviation, none of the old record changed its outcome): 31 HAPI starts,
    // and 10 failures, 8 of them refresh failures (a WARN line), one of which is in
    // RENDERED_BY_THE_SERVER (server.start.020-m) and one in HELD_FOR_THE_SERVER (020-o); the
    // other 6 are judged (server.start.008-f, 020-n, -p, 025-g, -h, 026-f). 688 + 31 = 719 and
    // 161 + 6 = 167.
    assert_eq!(
        (started, failed),
        (719, 167),
        "cases compared (started, failed)"
    );
    for (id, ..) in OUTSIDE_THIS_CHANGE.iter().chain(&RENDERED_BY_THE_SERVER) {
        assert!(cases.contains_key(*id), "{id} is in the record");
    }
    for (id, ..) in HELD_FOR_THE_SERVER {
        assert!(cases.contains_key(id), "{id} is in the record");
    }
}

fn gate(id: &str, name: &str) -> bool {
    started(id).gates.get(name).expect("a gate")
}

fn read(id: &str, name: &str) -> Option<String> {
    started(id).reads.get(name).map(str::to_owned)
}

// covers: config.read.001
#[test]
fn the_reads_reported() {
    let s = started("config.read.001");
    let names: Vec<&str> = s.reads.iter().map(|(n, _)| n).collect();
    assert_eq!(names, READS);
    assert_eq!(s.reads.get(FHIR_VERSION), Some("R4"));
    assert_eq!(s.reads.get(CR_ENABLED), Some("false"));
    assert_eq!(s.reads.get(MDM_ENABLED), Some("false"));
    assert_eq!(s.reads.get(IPS_ENABLED), None);
    assert_eq!(s.reads.get(MCP_SERVER_ENABLED), Some("true"));
    assert_eq!(s.reads.get(SCHEDULING_DISABLED), None);
}

// covers: config.gate.001
#[test]
fn the_gates_reported() {
    let s = started("config.gate.001");
    let on: Vec<&str> = s
        .gates
        .members()
        .into_iter()
        .filter(|(_, v)| *v)
        .map(|(n, _)| n)
        .collect();
    assert_eq!(
        on,
        [
            "fhir-r4",
            "fhir-any",
            "binary-storage-database",
            "mcp",
            "cors",
            "tester"
        ]
    );
    assert_eq!(s.gates.members().len(), 25);
    assert_eq!(s.version, Some(FhirVersion::R4));
}

// covers: config.gate.003
// DEBT-0023
#[test]
fn an_empty_version_turns_on_dstu2() {
    let id = "config.coerce.020";
    assert!(gate(id, "fhir-dstu2"));
    assert!(!gate(id, "fhir-r4"));
}

// covers: config.gate.005
#[test]
fn no_fhir_version_fails_in_the_first_version_class() {
    let f = refresh_failure("config.gate.005");
    assert_eq!(
        f.exception.chain(),
        [
            "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read \
             candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/\
             fhir/jpa/starter/common/FhirServerConfigDstu2.class]",
            "Caused by: java.lang.NullPointerException: Cannot invoke \"String.toUpperCase()\" \
             because the return value of \"org.springframework.core.env.Environment.\
             getProperty(String)\" is null",
        ]
    );
    assert!(!f.condition_report);
    assert!(f.bind.is_none());
}

// covers: config.placeholder.011
#[test]
fn a_key_read_by_name_resolves_strictly() {
    let f = refresh_failure("config.placeholder.011");
    assert_eq!(
        f.exception.chain(),
        [
            "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read \
             candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/\
             fhir/jpa/starter/web/WebAppFilesConfigurer.class]",
            "Caused by: java.lang.IllegalStateException: Error processing condition on \
             ca.uhn.fhir.jpa.starter.web.WebAppFilesConfigurer",
            "Caused by: org.springframework.util.PlaceholderResolutionException: Could not \
             resolve placeholder 'nope' in value \"${nope}\"",
        ]
    );
    assert!(f.condition_report);
}

// covers: config.read.007
#[test]
fn the_version_suffix_follows_the_read() {
    for (case, suffix) in [
        ("", "R4"),
        ("-dstu2", "Dstu2"),
        ("-dstu3", "Dstu3"),
        ("-r4b", "R4B"),
        ("-r5", "R5"),
    ] {
        let e = refresh_failure(&format!("config.read.007-e{case}"));
        assert!(
            e.exception.to_java_string().contains(&format!(
                "[ca.uhn.fhir.jpa.starter.common.FhirServerConfig{suffix}]"
            )),
            "{case}"
        );
        let f = refresh_failure(&format!("config.read.007-f{case}"));
        let chain = f.exception.chain();
        assert_eq!(chain.len(), 10, "{case}");
        let named = chain
            .iter()
            .filter(|l| l.contains(&format!("'mySystemDao{suffix}'")))
            .count();
        assert_eq!(named, 3, "{case}");
        assert!(f.condition_report);
    }
}

// covers: config.gate.021, config.read.008
#[test]
fn the_scheduling_disabled_gate_is_case_sensitive() {
    assert_eq!(
        read("config.read.008", SCHEDULING_DISABLED).as_deref(),
        Some("true")
    );
    assert!(gate("config.read.008", "scheduling-disabled"));
}

// covers: config.gate.020, config.gate.024
#[test]
fn the_elasticsearch_bind_fails_between_app_properties_and_the_beans() {
    let f = refresh_failure("config.error.008-order-es-cql");
    assert!(
        f.exception
            .to_java_string()
            .contains("elastic/ElasticsearchBootSvcImpl.class")
    );
    let f = refresh_failure("config.error.008-order-bind-es");
    assert!(
        f.exception
            .to_java_string()
            .contains("common/PartitionModeConfigurer.class")
    );
}

// covers: config.relaxed.007
#[test]
fn two_spellings_in_one_source_fail_as_dev_0032_decides() {
    // DEV-0032: HAPI starts (and binds `3`); Frevo fails by design.
    for id in ["config.relaxed.007", "config.relaxed.007-b"] {
        assert!(
            matches!(
                start_case(id),
                Outcome::Failed(StartupFailure::Ambiguous(_))
            ),
            "{id}"
        );
    }
}

#[test]
fn unrecorded_orders_as_hapi_reaches_them() {
    // `custom-bean-packages` with no version class on is read while `StarterJpaConfig` is
    // processed as a scanned class of `Application`.
    let doc = crate::sources::PropertySource::strings(
        "Config resource 'file [application.yaml]'",
        [
            ("hapi.fhir.fhir_version".to_owned(), "r-4".to_owned()),
            (
                "hapi.fhir.custom-bean-packages".to_owned(),
                "${nope}".to_owned(),
            ),
        ],
    );
    let sources = PropertySources::new(&[std::sync::Arc::new(doc)]);
    let Err(StartupFailure::Refresh(f)) = start(&sources) else {
        panic!("fails");
    };
    assert_eq!(
        f.exception.chain(),
        [
            "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to parse \
             configuration class [ca.uhn.fhir.jpa.starter.Application]",
            "Caused by: org.springframework.util.PlaceholderResolutionException: Could not \
             resolve placeholder 'nope' in value \"${nope}\"",
        ]
    );
}
