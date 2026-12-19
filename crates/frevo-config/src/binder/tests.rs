//! Unit tests of the binder against the `config-roundtrip` record
//! (`harness/config-roundtrip/hapi-8.12.0-results.json`).
//!
//! Each case is loaded as the config data tests load it, the nine beans are bound over the
//! loaded sources ([`bind_all`]), and the result is compared with HAPI's: the `properties`
//! member of the document member for member for a case HAPI starts (sets sorted and the
//! case's `random` and `process` paths masked on both sides, as config.oracle.004 does), and
//! the failure analysis line for line, with the bean that fails, for a case HAPI fails to
//! bind. The `WARN`/`INFO` lines, reads, gates and the binary are tasks 18 to 20's.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::*;
use crate::config_data::tests::{
    graded_by_the_server, hapi, image_process, record, try_load_case_as,
};
use crate::sources::PropertySource;

/// Paths of `Set` properties, sorted before comparing (config.oracle.004).
const SET_PATHS: [&str; 4] = [
    "hapi.fhir:auto-version-reference-at-paths",
    "hapi.fhir:local-base-urls",
    "hapi.fhir:logical-urls",
    "hapi.fhir:implementation-guides.*.additional-resource-folders",
];

fn sort_at(node: &mut Value, parts: &[&str]) {
    if parts.is_empty() {
        if let Value::Array(a) = node {
            a.sort_by(|x, y| x.as_str().unwrap_or("").cmp(y.as_str().unwrap_or("")));
        }
        return;
    }
    if parts[0] == "*" {
        if let Value::Object(m) = node {
            for v in m.values_mut() {
                sort_at(v, &parts[1..]);
            }
        }
    } else if let Some(v) = node.get_mut(parts[0]) {
        sort_at(v, &parts[1..]);
    }
}

fn mask_at(properties: &mut Value, path: &str, with: &str) {
    let Some((prefix, rest)) = path.split_once(':') else {
        return;
    };
    let Some(mut node) = properties.get_mut(prefix) else {
        return;
    };
    let parts: Vec<&str> = rest.split('.').collect();
    for k in &parts[..parts.len() - 1] {
        match node.get_mut(*k) {
            Some(n) => node = n,
            None => return,
        }
    }
    // A random or process value is masked whatever its scalar type: config.read.009 draws the
    // boolean `hapi.fhir:cdshooks.enabled`. A null (unbound) value stays, so an unbound
    // property still differs from a bound one.
    if let Some(v) = node.get_mut(parts[parts.len() - 1]) {
        if v.is_string() || v.is_boolean() || v.is_number() {
            *v = Value::String(with.to_owned());
        }
    }
}

/// A case's `case.yaml` list field (`random`, `process`).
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

fn normalise(id: &str, mut properties: Value) -> Value {
    for p in SET_PATHS {
        let (prefix, rest) = p.split_once(':').expect("prefix:path");
        let parts: Vec<&str> = rest.split('.').collect();
        if let Some(node) = properties.get_mut(prefix) {
            sort_at(node, &parts);
        }
    }
    for p in case_list(id, "random") {
        mask_at(&mut properties, &p, "<random>");
    }
    for p in case_list(id, "process") {
        mask_at(&mut properties, &p, "<process>");
    }
    properties
}

fn diff(path: &str, e: &Value, a: &Value, out: &mut Vec<String>) {
    match (e, a) {
        (Value::Object(me), Value::Object(ma)) => {
            for (k, ve) in me {
                match ma.get(k) {
                    Some(va) => diff(&format!("{path}/{k}"), ve, va, out),
                    None => out.push(format!("{path}/{k}: HAPI {ve}, frevo absent")),
                }
            }
            for k in ma.keys().filter(|k| !me.contains_key(*k)) {
                out.push(format!("{path}/{k}: HAPI absent, frevo {}", ma[k]));
            }
        }
        _ if e != a => out.push(format!("{path}: HAPI {e}, frevo {a}")),
        _ => {}
    }
}

/// The outcome of binding a case.
enum Outcome {
    /// The sources or the config data do not load; not the binder's.
    NotLoaded(String),
    Bound(Box<BoundProperties>),
    Failed(Box<BeanBindFailure>),
}

fn bind_case(id: &str) -> Outcome {
    let loaded = match try_load_case_as(id, image_process()) {
        Ok(loaded) => loaded,
        Err(e) => return Outcome::NotLoaded(format!("sources: {e:?}")),
    };
    let env = match &loaded.outcome {
        Ok(env) => env,
        Err(e) => return Outcome::NotLoaded(format!("config data: {e}")),
    };
    let sources = PropertySources::new(&env.sources);
    match bind_all(&sources) {
        Ok(bound) => Outcome::Bound(Box::new(bound)),
        Err(f) => Outcome::Failed(Box::new(f)),
    }
}

fn properties_of(bound: &BoundProperties) -> Value {
    serde_json::from_str(&bound.to_json()).expect("the properties are JSON")
}

/// HAPI's failure lines from `Description:` on.
fn hapi_analysis(id: &str) -> Option<Vec<String>> {
    let lines: Vec<String> = hapi(id)["config_lines"]
        .as_array()?
        .iter()
        .map(|l| l.as_str().expect("a line").to_owned())
        .collect();
    let start = lines.iter().position(|l| l == "Description:")?;
    let description = lines.get(start + 2)?;
    (description.starts_with("Failed to bind properties")
        || description.starts_with("Binding to target"))
    .then(|| lines[start..].to_vec())
}

/// The bean HAPI's `WARN` line names: the bean of a `ConfigurationPropertiesBindException`,
/// or the class whose condition failed.
fn hapi_failing_bean(id: &str) -> String {
    let warn = hapi(id)["config_lines"]
        .as_array()
        .expect("config_lines")
        .iter()
        .filter_map(Value::as_str)
        .find(|l| l.contains("cancelling refresh attempt"))
        .unwrap_or_else(|| panic!("{id}: HAPI's WARN line"))
        .to_owned();
    if let Some(rest) = warn.split("bean with name '").nth(1) {
        return rest.split('\'').next().expect("a bean name").to_owned();
    }
    let class = warn.rsplit('/').next().expect("a class file");
    class.trim_end_matches(".class]").to_owned()
}

/// What Spring Boot's failure reporter prints for an analysis.
fn lines_of(analysis: &crate::config_data::FailureAnalysis) -> Vec<String> {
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

/// The bean a failure is reported against, as HAPI's `WARN` line names it.
fn failing_bean(f: &BeanBindFailure) -> String {
    match f.handler {
        Handler::Condition if f.prefix == "hapi.fhir" => "PartitionModeConfigurer".to_owned(),
        Handler::Condition => "ElasticsearchBootSvcImpl".to_owned(),
        Handler::ConfigurationProperties => f.bean_name(),
    }
}

/// Compares one case with HAPI's record; `Ok(false)` when it is not the binder's to judge.
fn agrees(id: &str) -> Result<bool, String> {
    let h = hapi(id);
    let starts = h["exit"] == json!(0);
    let analysis = hapi_analysis(id);
    if !starts && analysis.is_none() {
        return Ok(false);
    }
    // A case whose outcome a deviation decides is judged against the deviation
    // (`the_deviation_cases_follow_their_entries`).
    if !case_list(id, "deviation").is_empty() {
        return Ok(false);
    }
    match bind_case(id) {
        Outcome::NotLoaded(why) if starts => Err(format!("{id}: not loaded: {why}")),
        Outcome::NotLoaded(_) => Ok(false),
        Outcome::Bound(bound) => {
            if !starts {
                return Err(format!("{id}: binds; HAPI fails to bind"));
            }
            let theirs = normalise(id, h["document"]["properties"].clone());
            let ours = normalise(id, properties_of(&bound));
            let mut out = Vec::new();
            diff("", &theirs, &ours, &mut out);
            if out.is_empty() {
                Ok(true)
            } else {
                Err(format!("{id}: properties differ:\n  {}", out.join("\n  ")))
            }
        }
        Outcome::Failed(f) => {
            let Some(theirs) = analysis else {
                return Err(format!("{id}: fails to bind; HAPI starts:\n{}", f.error));
            };
            let BindError::Bind(e) = &f.error else {
                return Err(format!("{id}: {}", f.error));
            };
            let ours: Vec<String> = lines_of(&e.analysis())
                .iter()
                .map(|l| mask_hash(l))
                .collect();
            let theirs: Vec<String> = theirs.iter().map(|l| mask_hash(l)).collect();
            if ours != theirs {
                return Err(format!(
                    "{id}: analysis differs\n  HAPI:  {theirs:?}\n  frevo: {ours:?}"
                ));
            }
            let (bean, hapi_bean) = (failing_bean(&f), hapi_failing_bean(id));
            if bean != hapi_bean {
                return Err(format!("{id}: fails in {bean}; HAPI in {hapi_bean}"));
            }
            Ok(true)
        }
    }
}

fn assert_agrees(id: &str) {
    match agrees(id) {
        Ok(true) => {}
        Ok(false) => panic!("{id}: not a binding case"),
        Err(e) => panic!("{e}"),
    }
}

/// HAPI's bound value at `path` (`hapi.fhir:cors.allowed-origin`).
fn hapi_at(id: &str, path: &str) -> Value {
    let (prefix, rest) = path.split_once(':').expect("prefix:path");
    let mut node = &hapi(id)["document"]["properties"][prefix];
    for k in rest.split('.') {
        node = &node[k];
    }
    node.clone()
}

/// Frevo's bound value at `path`.
fn ours_at(id: &str, path: &str) -> Value {
    let Outcome::Bound(bound) = bind_case(id) else {
        panic!("{id}: binds");
    };
    let (prefix, rest) = path.split_once(':').expect("prefix:path");
    let doc = properties_of(&bound);
    let mut node = &doc[prefix];
    for k in rest.split('.') {
        node = &node[k];
    }
    node.clone()
}

fn expect(id: &str, path: &str, value: Value) {
    assert_eq!(hapi_at(id, path), value, "{id}: HAPI's {path}");
    assert_eq!(ours_at(id, path), value, "{id}: {path}");
}

fn failure(id: &str) -> BeanBindFailure {
    match bind_case(id) {
        Outcome::Failed(f) => *f,
        Outcome::Bound(_) => panic!("{id}: fails"),
        Outcome::NotLoaded(e) => panic!("{id}: {e}"),
    }
}

/// The cases HAPI fails with a binding failure analysis that the binder does not judge: the
/// property that fails to bind is a config data property (`spring.config.*`,
/// `spring.profiles.*`), bound while the config data loads, before the beans are bound, and
/// the config data tests judge them. Each entry names that property; the test asserts that
/// HAPI's analysis names it and that Frevo's config data fails to load.
const FAILS_BEFORE_BINDING: [(&str, &str); 18] = [
    ("config.placeholder.015", "spring.config.import"),
    ("config.placeholder.015-b", "spring.config.import"),
    ("config.placeholder.016", "spring.config.import"),
    ("config.placeholder.016-b", "spring.config.import[1]"),
    ("config.placeholder.016-c", "spring.profiles.active"),
    ("config.placeholder.017", "spring.profiles.active"),
    ("config.placeholder.017-b", "spring.profiles.default"),
    ("config.placeholder.017-d", "spring.profiles.active"),
    ("config.placeholder.017-e", "spring.profiles.active"),
    ("config.profile.015", "spring.profiles.active"),
    (
        "config.profile.020",
        "spring.config.activate.on-cloud-platform",
    ),
    ("config.profile.020-c", "spring.profiles.validate"),
    ("config.profile.020-f", "spring.profiles.validate"),
    ("config.profile.023-b", "spring.profiles.include"),
    ("config.profile.024", "spring.profiles.active[1]"),
    ("config.profile.026-d", "spring.profiles.group"),
    ("config.profile.027-c", "spring.profiles.active"),
    ("config.source.033-e", "spring.config.on-not-found"),
];

/// The cases HAPI fails with a binding failure analysis of a `spring.main.*` property: Spring
/// Boot binds `spring.main` to `SpringApplication` while it prepares the environment, before
/// any bean is bound, and `frevo-server`'s `start` module binds it to its
/// `ApplicationProperties` descriptor (add-server-skeleton design.md section 5, step 2;
/// server.start.007, .020), which `crates/frevo-server/tests/startup.rs` grades. Each entry
/// names that property; [`bound_by_the_server`] asserts that HAPI's analysis names it, that
/// this binder binds the beans (HAPI never reached them), and that the server's tests grade
/// the case.
const BOUND_BY_THE_SERVER: [(&str, &str); 5] = [
    ("server.start.007-a", "spring.main.banner-mode"),
    ("server.start.007-b", "spring.main.web-application-type"),
    (
        "server.start.007-c",
        "spring.main.allow-circular-references",
    ),
    ("server.start.007-d", "spring.main.lazy-initialization"),
    ("server.start.020-e", "spring.main.banner-mode"),
];

/// The cases HAPI fails with a binding failure analysis of a property `frevo-server`'s `start`
/// module binds (`spring.main.*` in the environment-preparation stage, step 2; `server.*` in
/// `onRefresh`, step 3: add-server-skeleton design.md section 5) while one of the beans this
/// binder binds holds a value that fails too: HAPI raises the server's failure first and
/// never reaches the bean's, so this binder's failure is held for the server, which reports
/// the phase HAPI reports (server.start.020, task 31). Each entry names the property HAPI's
/// analysis names and the bean property this binder fails on; [`bound_before_the_beans`]
/// asserts both and that the server's tests grade the case.
const BOUND_BEFORE_THE_BEANS: [(&str, &str, &str); 2] = [
    (
        "server.start.020-j",
        "spring.main.banner-mode",
        "hapi.fhir.default-page-size",
    ),
    (
        "server.start.020-o",
        "server.address",
        "hapi.fhir.cr.enabled",
    ),
];

/// A case of [`BOUND_BEFORE_THE_BEANS`].
fn bound_before_the_beans(id: &str, property: &str, bean: &str) -> Result<(), String> {
    if hapi(id)["exit"] == json!(0) || hapi(id)["runner"] != "application" {
        return Err(format!(
            "{id}: excluded as bound before the beans, but not a failure of HAPI's real \
             Application"
        ));
    }
    let Some(analysis) = hapi_analysis(id) else {
        return Err(format!(
            "{id}: excluded as bound before the beans, but HAPI's record has no binding analysis"
        ));
    };
    if !((property.starts_with("spring.main.") || property.starts_with("server."))
        && analysis[2].starts_with(&format!("Failed to bind properties under '{property}' ")))
    {
        return Err(format!(
            "{id}: excluded as bound before the beans ({property}), but HAPI's analysis is {:?}",
            analysis[2]
        ));
    }
    match bind_case(id) {
        Outcome::Failed(f)
            if matches!(&f.error, BindError::Bind(e) if lines_of(&e.analysis()).get(2)
                .is_some_and(|l| l.starts_with(&format!("Failed to bind properties under '{bean}' ")))) =>
            {}
        Outcome::Failed(f) => {
            return Err(format!(
                "{id}: excluded as bound before the beans, but the beans fail on another \
                 property than {bean}:\n{}",
                f.error
            ));
        }
        Outcome::Bound(_) => {
            return Err(format!(
                "{id}: excluded as bound before the beans, but the beans bind ({bean} does not \
                 fail)"
            ));
        }
        Outcome::NotLoaded(e) => {
            return Err(format!(
                "{id}: excluded as bound before the beans, but not loaded: {e}"
            ));
        }
    }
    graded_by_the_server(id)
}

/// A case of [`BOUND_BY_THE_SERVER`].
fn bound_by_the_server(id: &str, property: &str) -> Result<(), String> {
    if hapi(id)["exit"] == json!(0) || hapi(id)["runner"] != "application" {
        return Err(format!(
            "{id}: excluded as bound by the server, but not a failure of HAPI's real Application"
        ));
    }
    let Some(analysis) = hapi_analysis(id) else {
        return Err(format!(
            "{id}: excluded as bound by the server, but HAPI's record has no binding analysis"
        ));
    };
    if !(property.starts_with("spring.main.")
        && analysis[2].starts_with(&format!("Failed to bind properties under '{property}' ")))
    {
        return Err(format!(
            "{id}: excluded as bound by the server ({property}), but HAPI's analysis is {:?}",
            analysis[2]
        ));
    }
    match bind_case(id) {
        Outcome::Bound(_) => {}
        Outcome::Failed(f) => {
            return Err(format!(
                "{id}: excluded as bound by the server, but the beans fail to bind:\n{}",
                f.error
            ));
        }
        Outcome::NotLoaded(e) => {
            return Err(format!(
                "{id}: excluded as bound by the server, but not loaded: {e}"
            ));
        }
    }
    graded_by_the_server(id)
}

// covers: config.dump.002, config.key.004, config.key.005, config.key.006, config.key.007
// DEBT-0022
#[test]
fn every_recorded_case_binds_as_hapi_binds_it() {
    let cases = record()["cases"].as_object().expect("cases");
    let (mut started, mut failed) = (0, 0);
    let mut differ = BTreeMap::new();
    let mut before_binding = BTreeMap::new();
    for (id, property) in BOUND_BY_THE_SERVER {
        assert!(cases.contains_key(id), "{id} is in the record");
        if let Err(e) = bound_by_the_server(id, property) {
            differ.insert(id.to_owned(), e);
        }
    }
    for (id, property, bean) in BOUND_BEFORE_THE_BEANS {
        assert!(cases.contains_key(id), "{id} is in the record");
        if let Err(e) = bound_before_the_beans(id, property, bean) {
            differ.insert(id.to_owned(), e);
        }
    }
    for id in cases.keys() {
        if BOUND_BY_THE_SERVER.iter().any(|(c, _)| c == id)
            || BOUND_BEFORE_THE_BEANS.iter().any(|(c, ..)| c == id)
        {
            continue;
        }
        match agrees(id) {
            Ok(true) if hapi(id)["exit"] == json!(0) => started += 1,
            Ok(true) => failed += 1,
            Ok(false) => {
                if hapi(id)["exit"] != json!(0)
                    && hapi_analysis(id).is_some()
                    && case_list(id, "deviation").is_empty()
                {
                    let Outcome::NotLoaded(why) = bind_case(id) else {
                        panic!("{id}: judged as not loaded, but loads");
                    };
                    before_binding.insert(id.clone(), why);
                }
            }
            Err(e) => {
                differ.insert(id.clone(), e);
            }
        }
    }
    assert!(
        differ.is_empty(),
        "{} of {} cases differ from HAPI's record:\n{}",
        differ.len(),
        started + failed + differ.len(),
        differ.values().cloned().collect::<Vec<_>>().join("\n")
    );
    // Every case not judged that HAPI fails with a binding analysis is named, with the config
    // data property HAPI fails to bind, and Frevo fails in its config data.
    let not_judged: Vec<&String> = before_binding.keys().collect();
    let named: Vec<&str> = FAILS_BEFORE_BINDING.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        not_judged, named,
        "the binding failures that fail before binding:\n{before_binding:#?}"
    );
    for (id, property) in FAILS_BEFORE_BINDING {
        let analysis = hapi_analysis(id).expect("a binding failure analysis");
        assert!(
            analysis[2].starts_with(&format!("Failed to bind properties under '{property}' ")),
            "{id}: HAPI's analysis: {}",
            analysis[2]
        );
        assert!(
            before_binding[id].starts_with("config data: "),
            "{id}: {}",
            before_binding[id]
        );
    }
    // Read from the record: every case HAPI starts (exit 0) that no deviation decides, and
    // every case HAPI fails with a binding failure analysis that no deviation decides and
    // that is not in FAILS_BEFORE_BINDING, BOUND_BY_THE_SERVER or BOUND_BEFORE_THE_BEANS.
    let starts = cases
        .iter()
        .filter(|(id, h)| h["exit"] == json!(0) && case_list(id, "deviation").is_empty())
        .count();
    let binding_failures = cases
        .iter()
        .filter(|(id, h)| {
            h["exit"] != json!(0)
                && hapi_analysis(id).is_some()
                && case_list(id, "deviation").is_empty()
                && !FAILS_BEFORE_BINDING.iter().any(|(c, _)| c == id)
                && !BOUND_BY_THE_SERVER.iter().any(|(c, _)| c == id)
                && !BOUND_BEFORE_THE_BEANS.iter().any(|(c, ..)| c == id)
        })
        .count();
    assert_eq!(
        (started, failed),
        (starts, binding_failures),
        "cases judged"
    );
    // Of the record's 1026 cases, HAPI starts 721 (32 of which a deviation decides instead)
    // and fails 151 with a binding failure analysis that no deviation decides, 18 of them in
    // FAILS_BEFORE_BINDING and 5 in BOUND_BY_THE_SERVER: 721 - 32 = 689 and
    // 151 - 18 - 5 = 128. Against the 799-case record of add-config-application-yaml
    // (496, 128): 227 cases were added (159 server.*, 68 config.*), none removed; 189 of
    // them are judged starts (128 server.*, 61 config.*), none a judged binding failure;
    // config.profile.014 and 014-b to 014-d, starts HAPI's record still holds, lost their
    // DEV-0031 tag (add-server-skeleton task 2) and are judged now. 496 + 189 + 4 = 689;
    // no case of the old record changed its HAPI outcome.
    // The 1067-case record of add-server-skeleton task 30 adds 41 cases (all server.*, none
    // tagged with a deviation, none of the old record changed its outcome): 31 HAPI starts,
    // and 10 failures, 6 of them with a binding failure analysis, 2 of which are in
    // BOUND_BEFORE_THE_BEANS (server.start.020-j, -o); the other 4 are judged
    // (server.start.008-f, 020-n, 025-g, 026-f). 689 + 31 = 720 and 128 + 4 = 132.
    assert_eq!((started, failed), (720, 132), "cases judged");
}

// covers: config.dump.002
#[test]
fn the_nine_beans_report_shared_keys_alike() {
    let id = "all-keys.yaml";
    assert_agrees(id);
    let Outcome::Bound(bound) = bind_case(id) else {
        panic!("{id}: binds");
    };
    let doc = properties_of(&bound);
    let prefixes: Vec<&str> = doc
        .as_object()
        .expect("properties")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(prefixes.len(), 9);
    for (prefix, _) in &PROPERTIES_BEANS {
        assert!(doc.get(*prefix).is_some(), "{prefix}");
    }
    // `hapi.fhir.cr.cql.compiler.validate-units` is bound by three classes.
    let v = &doc["hapi.fhir.cr.cql.compiler"]["validate-units"];
    assert_eq!(&doc["hapi.fhir.cr.cql"]["compiler"]["validate-units"], v);
    assert_eq!(&doc["hapi.fhir.cr"]["cql"]["compiler"]["validate-units"], v);
    assert_eq!(*v, json!(false));
    assert_eq!(
        doc["hapi.fhir.cr.caregaps"],
        doc["hapi.fhir.cr"]["care-gaps"]
    );
}

// covers: config.key.004
#[test]
fn the_packaged_files_differences_from_the_class_defaults() {
    let id = "config.key.004";
    assert_agrees(id);
    expect(id, "hapi.fhir:openapi-enabled", json!(true));
    expect(id, "hapi.fhir:narrative-enabled", json!(false));
    expect(id, "hapi.fhir.cr.cql.data:profile-mode", json!("DECLARED"));
    expect(
        id,
        "hapi.fhir.cr.cql.terminology:code-lookup-mode",
        json!("USE_VALIDATE_CODE_OPERATION"),
    );
}

// covers: config.key.005, config.key.006, config.key.007
// DEBT-0022
#[test]
fn every_bound_key_round_trips() {
    for id in ["all-keys.yaml", "all-keys.env", "all-keys-kebab.yaml"] {
        assert_agrees(id);
    }
    let Outcome::Bound(yaml) = bind_case("all-keys.yaml") else {
        panic!("binds");
    };
    let Outcome::Bound(kebab) = bind_case("all-keys-kebab.yaml") else {
        panic!("binds");
    };
    assert_eq!(properties_of(&kebab), properties_of(&yaml));
}

// covers: config.collection.001
#[test]
fn the_highest_source_replaces_a_whole_list() {
    let id = "config.collection.001";
    assert_agrees(id);
    expect(id, "hapi.fhir:logical-urls", json!(["http://x/*"]));
}

// covers: config.collection.002
#[test]
fn an_index_gap_fails() {
    let id = "config.collection.002";
    assert_agrees(id);
    let f = failure(id);
    let BindError::Bind(e) = &f.error else {
        panic!("a BindException");
    };
    assert_eq!(e.name, "hapi.fhir.supported-resource-types");
    let description = e.analysis().description;
    let first = description.lines().next().expect("a line");
    assert_eq!(
        mask_hash(first),
        "Binding to target [Bindable@<hex> type = java.util.List<java.lang.String>, value = \
         'provided', annotations = array<Annotation>[[empty]], bindMethod = [null]] failed:"
    );
    assert!(description.contains(
        "    Reason: The elements [hapi.fhir.supportedresourcetypes[1]] were left unbound."
    ));
}

// covers: config.collection.003
#[test]
fn maps_merge_entries_across_sources() {
    let id = "config.collection.003";
    assert_agrees(id);
    let tester = ours_at(id, "hapi.fhir:tester");
    assert!(tester.get("home").is_some(), "the packaged entry");
    assert_eq!(tester["other"]["name"], json!("Other"));
    assert_eq!(
        tester["other"]["refuse-to-fetch-third-party-urls"],
        json!(true)
    );
    assert_eq!(tester["other"]["fhir-version"], json!("R4"));
    assert_eq!(tester["other"]["server-address"], Value::Null);
}

// covers: config.collection.004, config.collection.005
#[test]
fn map_keys_are_kept_verbatim_and_dotted_keys_whole() {
    for id in ["config.collection.004", "config.collection.005"] {
        assert_agrees(id);
    }
    let guides = ours_at("config.collection.004", "hapi.fhir:implementation-guides");
    assert!(guides.get("ips_1_0_0").is_some() && guides.get("Swiss").is_some());
    let namespaces = ours_at("config.collection.004", "hapi.fhir.cr.cql:namespaces");
    assert!(namespaces.get("Mixed_Key").is_some());
    assert_eq!(
        ours_at("config.collection.005", "hapi.fhir.cr.cql:namespaces"),
        json!({
            "hl7.fhir.uv.cql": "http://hl7.org/fhir/uv/cql",
            "hl7.fhir.us.cql": "http://hl7.org/fhir/us/cql"
        })
    );
}

// covers: config.object.001, config.object.002
#[test]
fn objects_exist_only_when_something_beneath_binds() {
    for id in ["config.object.001", "config.object.001-b"] {
        assert_agrees(id);
        expect(id, "hapi.fhir:partitioning", Value::Null);
    }
    expect(
        "config.object.001",
        "hapi.fhir:subscription.email",
        Value::Null,
    );
    let id = "config.object.002";
    assert_agrees(id);
    expect(
        id,
        "hapi.fhir:subscription.email",
        json!({
            "username": "", "port": 25, "auth": false, "start-tls-enable": false,
            "start-tls-required": false, "quit-wait": false,
            "from": null, "host": null, "password": null
        }),
    );
}

// covers: config.object.003
#[test]
fn a_scalar_for_an_object_fails_when_nothing_is_beneath() {
    let id = "config.object.003";
    assert_agrees(id);
    let f = failure(id);
    let BindError::Bind(e) = &f.error else {
        panic!("a BindException");
    };
    assert_eq!(
        e.message(),
        "Failed to bind properties under 'hapi.fhir.partitioning' to \
         ca.uhn.fhir.jpa.starter.AppProperties$Partitioning"
    );
    assert_eq!(e.property, None);
    assert_eq!(
        e.reason(),
        "org.springframework.core.convert.ConverterNotFoundException: No converter found \
         capable of converting from type [java.lang.String] to type \
         [ca.uhn.fhir.jpa.starter.AppProperties$Partitioning]"
    );
}

// covers: config.object.004, config.object.005
#[test]
fn a_scalar_for_an_object_is_ignored_when_keys_exist_beneath() {
    let id = "config.object.004";
    assert_agrees(id);
    expect(id, "hapi.fhir:cors.allowed-origin", json!(["*"]));
    let id = "config.object.005";
    assert_agrees(id);
    let app = ours_at(id, "hapi.fhir:validation");
    assert!(app.is_object());
    for path in [
        "partitioning",
        "elasticsearch",
        "subscription.email",
        "implementation-guides",
        "remote-terminology-service",
        "allowed-bundle-types",
    ] {
        assert_eq!(
            ours_at(id, &format!("hapi.fhir:{path}")),
            hapi_at(id, &format!("hapi.fhir:{path}")),
            "{path}"
        );
    }
}

// covers: config.unknown.001, config.unknown.002, config.unknown.003, config.unknown.004
#[test]
fn unknown_keys_bind_to_nothing() {
    for id in [
        "config.unknown.001",
        "config.unknown.002",
        "config.unknown.003",
        "config.unknown.003-b",
        "config.unknown.004",
    ] {
        assert_agrees(id);
    }
    expect(
        "config.unknown.001",
        "hapi.fhir:default-page-size",
        json!(3),
    );
    expect("config.unknown.003", "hapi.fhir:partitioning", Value::Null);
    expect(
        "config.unknown.003",
        "hapi.fhir:install-additional-resources-from-ig-folders",
        json!([]),
    );
}

// covers: config.unknown.005, config.unknown.006, config.unknown.008
// DEBT-0026
#[test]
fn setter_less_properties_fail_when_their_value_changes() {
    for id in [
        "config.unknown.005",
        "config.unknown.005-b",
        "config.unknown.006",
        "config.unknown.006-b",
        "config.unknown.008",
        "config.unknown.008-b",
        "config.unknown.008-c",
    ] {
        assert_agrees(id);
    }
    let f = failure("config.unknown.005");
    assert_eq!(f.bean_name(), "cqlProperties");
    assert_eq!(f.simple_class_name(), "CqlProperties");
}

/// One source of strings, as a document would hold them.
fn sources(entries: &[&[(&str, &str)]]) -> PropertySources {
    let sources: Vec<Arc<PropertySource>> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            Arc::new(PropertySource::strings(
                &format!("s{i}"),
                e.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
            ))
        })
        .collect();
    PropertySources::new(&sources)
}

fn app(sources: &PropertySources) -> Result<Option<BeanValue>, BindError> {
    Binder::new(sources).bind_bean(
        "hapi.fhir",
        &crate::descriptor::app_properties::APP_PROPERTIES,
        Handler::Condition,
    )
}

fn json_of(bean: &BeanValue) -> Value {
    serde_json::from_str(&bean.to_json()).expect("JSON")
}

// covers: config.collection.001
#[test]
fn a_list_comes_whole_from_one_source_and_a_map_from_all() {
    let s = sources(&[
        &[
            ("hapi.fhir.logical_urls[0]", "a"),
            ("hapi.fhir.tester.x.name", "X"),
        ],
        &[
            ("hapi.fhir.logical_urls", "b, c"),
            ("hapi.fhir.tester.x.server_address", "http://x"),
            ("hapi.fhir.tester.y.name", "Y"),
        ],
    ]);
    let doc = json_of(&app(&s).unwrap().unwrap());
    assert_eq!(doc["logical-urls"], json!(["a"]));
    assert_eq!(doc["tester"]["x"]["name"], json!("X"));
    assert_eq!(doc["tester"]["x"]["server-address"], json!("http://x"));
    assert_eq!(doc["tester"]["y"]["name"], json!("Y"));
    // An empty value in the highest source is an empty list.
    let s = sources(&[
        &[("hapi.fhir.logical_urls", "")],
        &[("hapi.fhir.logical_urls", "b")],
    ]);
    assert_eq!(
        json_of(&app(&s).unwrap().unwrap())["logical-urls"],
        json!([])
    );
    // Nothing bound at all: the condition sees no object.
    assert_eq!(app(&sources(&[&[("other", "1")]])).unwrap(), None);
}

// covers: config.key.008
#[test]
fn zero_cache_reuse_millis_is_null() {
    let s = sources(&[&[("hapi.fhir.reuse_cached_search_results_millis", "0")]]);
    assert_eq!(
        json_of(&app(&s).unwrap().unwrap())["reuse-cached-search-results-millis"],
        Value::Null
    );
    for id in ["config.key.008", "config.key.008-b"] {
        assert_agrees(id);
    }
}

// covers: config.dump.005
#[test]
fn the_email_password_is_redacted() {
    for id in ["config.dump.005", "config.dump.005-b"] {
        assert_agrees(id);
    }
    let s = sources(&[&[("hapi.fhir.subscription.email.password", "s3cret")]]);
    let bound = bind_all(&s).unwrap();
    let doc: Value = serde_json::from_str(&bound.to_json()).unwrap();
    assert_eq!(
        doc["hapi.fhir"]["subscription"]["email"]["password"],
        json!("******")
    );
    assert_eq!(
        bound
            .bean("hapi.fhir")
            .unwrap()
            .get("subscription")
            .unwrap(),
        bound
            .bean("hapi.fhir")
            .unwrap()
            .get("subscription")
            .unwrap()
    );
}

// covers: config.unknown.005
// DEBT-0026
#[test]
fn a_getter_only_scalar_binds_its_current_value() {
    let s = sources(&[&[("hapi.fhir.cr.cql.runtime.enable_validation", "false")]]);
    assert!(bind_all(&s).is_ok());
    let s = sources(&[&[("hapi.fhir.cr.cql.runtime.enable_validation", "true")]]);
    let f = bind_all(&s).unwrap_err();
    assert_eq!(f.prefix, "hapi.fhir.cr.cql");
    let BindError::Bind(e) = f.error else {
        panic!("a BindException");
    };
    assert_eq!(e.name, "hapi.fhir.cr.cql.runtime");
    assert_eq!(
        e.reason(),
        "java.lang.IllegalStateException: No setter found for property: enable-validation"
    );
    assert_eq!(
        e.property.map(|p| p.name.to_string()),
        Some("hapi.fhir.cr.cql.runtime.enable-validation".to_owned())
    );
}

// covers: config.profile.014, config.relaxed.007, config.source.020
#[test]
fn the_deviation_cases_follow_their_entries() {
    // DEV-0031 item (3) is retired (owner decision 2026-12-18, add-server-skeleton task 29):
    // the on-cloud-platform: kubernetes document applies on Kubernetes, as in HAPI.
    assert_eq!(
        ours_at("config.profile.014", "hapi.fhir:default-page-size"),
        json!(7)
    );
    // DEV-0032: two relaxed spellings in one source fail, where HAPI picks one.
    for (id, property) in [
        ("config.relaxed.007", "hapi.fhir.default-page-size"),
        ("config.relaxed.007-b", "hapi.fhir.max-page-size"),
    ] {
        let f = failure(id);
        let BindError::Ambiguous(e) = &f.error else {
            panic!("{id}: DEV-0032");
        };
        assert_eq!(e.property, property, "{id}");
        assert_eq!(f.prefix, "hapi.fhir", "{id}");
    }
    // DEV-0031: configtree: and .xml locations do not load, so nothing is bound.
    for id in ["config.source.020", "config.source.020-b"] {
        assert!(matches!(bind_case(id), Outcome::NotLoaded(_)), "{id}");
    }
}

/// A source holding `value` at `name`, as a loaded document would.
fn document(name: &str, entries: &[(&str, JavaValue)]) -> Arc<PropertySource> {
    let mut map = crate::value::OriginTrackedMap::new();
    for (k, v) in entries {
        map.put(
            (*k).to_owned(),
            crate::value::OriginTrackedValue {
                value: v.clone(),
                origin: None,
            },
        );
    }
    Arc::new(PropertySource::document(name, &map))
}

// covers: config.collection.002, config.collection.003
#[test]
fn unrecorded_rules_as_spring_boot_binds_them() {
    // An entry whose fields bind nothing is not added.
    let s = sources(&[&[("hapi.fhir.tester.x.no_such", "1")]]);
    assert_eq!(
        json_of(&app(&s).unwrap().unwrap_or_else(|| {
            BeanValue::new(&crate::descriptor::app_properties::APP_PROPERTIES)
        }))["tester"],
        Value::Null
    );
    // A `{}` at a map property is an empty map.
    let s = PropertySources::new(&[document(
        "json",
        &[("hapi.fhir.tester", JavaValue::EmptyMap)],
    )]);
    assert_eq!(json_of(&app(&s).unwrap().unwrap())["tester"], json!({}));
    // An element that converts to `null` ends the list; the rest are unbound.
    let s = sources(&[&[
        ("hapi.fhir.search_prefetch_thresholds[0]", "1"),
        ("hapi.fhir.search_prefetch_thresholds[1]", ""),
        ("hapi.fhir.search_prefetch_thresholds[2]", "3"),
    ]]);
    let Err(BindError::Bind(e)) = app(&s) else {
        panic!("an unbound failure");
    };
    assert_eq!(e.name, "hapi.fhir.search-prefetch-thresholds");
    assert_eq!(
        e.reason(),
        "org.springframework.boot.context.properties.bind.UnboundConfigurationPropertiesException: \
         The elements [hapi.fhir.searchprefetchthresholds[1],hapi.fhir.searchprefetchthresholds[2]] \
         were left unbound."
    );
    assert_eq!(e.analysis().description.matches("    Reason: ").count(), 2);
}
