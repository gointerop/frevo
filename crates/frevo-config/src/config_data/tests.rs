//! Unit tests of config data loading against the `config-roundtrip` record
//! (`harness/config-roundtrip/hapi-8.12.0-results.json`).
//!
//! Each case's files are laid out as the integration tests lay them out (a temporary
//! root with the image's `WORKDIR /app`, design.md section 11), its arguments and
//! environment become the sources, and the loaded documents are compared with HAPI's
//! recorded result: a property's raw value with the bound one in HAPI's document, the
//! profiles with the document's `profiles`, and a failure with HAPI's failure lines. The
//! binder, conversion and failure output (tasks 14, 17, 19) are not needed for that.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use serde_json::Value;

use super::*;
use crate::sources::mapped::ConfigurationPropertySource;
use crate::sources::{self, ProcessInfo, ProcessInputs};

fn harness() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harness/config-roundtrip")
}

pub(crate) fn record() -> &'static Value {
    static RECORD: OnceLock<Value> = OnceLock::new();
    RECORD.get_or_init(|| {
        let text = std::fs::read_to_string(harness().join("hapi-8.12.0-results.json"))
            .expect("the config-roundtrip record");
        serde_json::from_str(&text).expect("the record is JSON")
    })
}

pub(crate) fn hapi(id: &str) -> &'static Value {
    &record()["cases"][id]
}

/// Whether `crates/frevo-server/tests/startup.rs` grades a case the configuration layer
/// leaves to `frevo-server` (design.md section 5): the case's id is quoted in the body of a
/// `#[test]` whose `// covers:` line names a scenario the record lists for the case. A case
/// excluded from this crate's comparisons with HAPI's record because the server renders it
/// must be graded there, so that the exclusion moves the case rather than dropping it.
pub(crate) fn graded_by_the_server(id: &str) -> Result<(), String> {
    let covers: Vec<&str> = hapi(id)["covers"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if covers.is_empty() {
        return Err(format!(
            "{id}: the record lists no scenario the case covers"
        ));
    }
    let startup = Path::new(env!("CARGO_MANIFEST_DIR")).join("../frevo-server/tests/startup.rs");
    let text = std::fs::read_to_string(&startup).map_err(|e| format!("{startup:?}: {e}"))?;
    let quoted = format!("\"{id}\"");
    // Each test with the scenarios of the `// covers:` lines just above its `#[test]`, and
    // its body up to the closing brace of its function.
    let mut tests: Vec<(Vec<&str>, String)> = Vec::new();
    let mut tags: Vec<&str> = Vec::new();
    let mut in_test = false;
    for line in text.lines() {
        if let Some(t) = line.strip_prefix("// covers: ") {
            in_test = false;
            tags.extend(t.split(',').map(str::trim));
        } else if line == "#[test]" {
            tests.push((std::mem::take(&mut tags), String::new()));
            in_test = true;
        } else if in_test && line == "}" {
            in_test = false;
        } else if in_test {
            let body = &mut tests.last_mut().expect("a test").1;
            body.push_str(line);
            body.push('\n');
        } else if !line.starts_with("//") {
            tags.clear();
        }
    }
    let graded = tests
        .iter()
        .any(|(tags, body)| covers.iter().any(|c| tags.contains(c)) && body.contains(&quoted));
    if graded {
        Ok(())
    } else {
        Err(format!(
            "{id}: no #[test] of crates/frevo-server/tests/startup.rs covering {covers:?} grades it"
        ))
    }
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in entries {
        let entry = entry.expect("entry");
        // A case file name may hold %3A for ':' (config.source.035), which NTFS cannot hold;
        // the copy restores it, as tests/common/mod.rs `copy_tree` does.
        let target = to.join(entry.file_name().to_string_lossy().replace("%3A", ":"));
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|t| {
            t.split('\n')
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The outcome of loading one case.
pub(crate) struct Loaded {
    pub(crate) id: String,
    pub(crate) outcome: Result<ConfigDataEnvironment, ConfigDataFailure>,
}

/// The process of the pinned image as the unit tests run it.
pub(crate) fn image_process() -> ProcessInfo {
    ProcessInfo {
        user_dir: "/app".into(),
        user_home: "/root".into(),
        user_name: "root".into(),
        pid: 1,
    }
}

pub(crate) fn load_case(id: &str) -> Loaded {
    load_case_as(id, image_process())
}

/// Loads a case as a process with these process-dependent system properties.
pub(crate) fn load_case_as(id: &str, process: ProcessInfo) -> Loaded {
    try_load_case_as(id, process).unwrap_or_else(|e| panic!("{id}: the sources assemble: {e:?}"))
}

/// Loads a case, or gives the failure of the sources HAPI has before any file is read.
pub(crate) fn try_load_case_as(
    id: &str,
    process: ProcessInfo,
) -> Result<Loaded, sources::SourceFailure> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = harness().join("cases").join(id);
    let base = std::env::temp_dir().join("frevo-config-unit").join(format!(
        "{id}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("root");
    let workdir = root.join("app");
    std::fs::create_dir_all(&workdir).expect("working directory");
    copy_tree(&dir.join("root"), &root);
    copy_tree(&dir.join("files"), &workdir);
    let env: Vec<(String, String)> = lines(&dir.join("env"))
        .into_iter()
        .map(|l| {
            let (n, v) = l.split_once('=').expect("NAME=value");
            (n.to_owned(), v.to_owned())
        })
        .collect();
    let inputs = ProcessInputs {
        args: lines(&dir.join("args")),
        env: env.clone(),
        process,
    };
    let sources = match sources::assemble(&inputs).outcome {
        Ok(sources) => sources,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&base);
            return Err(e);
        }
    };
    let context = LoadContext {
        fs: FileSystem::at(Some(root), workdir),
        environment: env,
    };
    let outcome = load(&sources, &context);
    let _ = std::fs::remove_dir_all(&base);
    Ok(Loaded {
        id: id.to_owned(),
        outcome,
    })
}

/// The nine bean prefixes of config.dump.002, longest first.
const BEANS: [&str; 9] = [
    "hapi.fhir.cr.cql.terminology",
    "hapi.fhir.cr.cql.compiler",
    "hapi.fhir.cr.cql.runtime",
    "hapi.fhir.cr.cql.data",
    "hapi.fhir.cr.caregaps",
    "hapi.fhir.cr.cql",
    "hapi.fhir.cdshooks",
    "hapi.fhir.cr",
    "hapi.fhir",
];

/// A scalar property's value in a recorded document.
pub(crate) fn document_value<'a>(doc: &'a Value, property: &str) -> &'a Value {
    let bean = BEANS
        .iter()
        .find(|b| property.starts_with(&format!("{b}.")))
        .expect("a bean prefix");
    &doc["properties"][*bean][&property[bean.len() + 1..]]
}

fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The properties compared in every case.
const PROPERTIES: [&str; 10] = [
    "hapi.fhir.default-page-size",
    "hapi.fhir.max-page-size",
    "hapi.fhir.server-address",
    "hapi.fhir.custom-content-path",
    "hapi.fhir.openapi-enabled",
    "hapi.fhir.narrative-enabled",
    "hapi.fhir.expunge-thread-count",
    "hapi.fhir.reindex-thread-count",
    "hapi.fhir.fhir-version",
    "hapi.fhir.cr.enabled",
];

impl Loaded {
    pub(crate) fn env(&self) -> &ConfigDataEnvironment {
        match &self.outcome {
            Ok(env) => env,
            Err(e) => panic!("{}: config data fails to load:\n{e}", self.id),
        }
    }

    pub(crate) fn failure(&self) -> &ConfigDataFailure {
        match &self.outcome {
            Ok(_) => panic!("{}: config data loads, HAPI fails", self.id),
            Err(e) => e,
        }
    }

    /// The value of a property as the binder is given it: the first source that has it,
    /// its placeholders resolved as `PropertySourcesPlaceholdersResolver` resolves them
    /// (config.source.040-b, -c: `${loader.path}|${java.class.path}` binds resolved).
    fn raw(&self, property: &str) -> Option<String> {
        let name = bind::name(property);
        let resolver = crate::placeholder::PropertySources::environment(&self.env().sources)
            .expect("the environment's escape character");
        self.env().sources.iter().find_map(|s| {
            ConfigurationPropertySource::new(s.clone())
                .get(&name)
                .expect("unambiguous")
                .map(|p| {
                    resolver
                        .resolve_placeholders(&p.value)
                        .expect("resolvable")
                        .to_java_string()
                })
        })
    }

    /// The values and the profiles agree with HAPI's document.
    fn agrees(&self) {
        let doc = &hapi(&self.id)["document"];
        assert!(doc.is_object(), "{}: HAPI printed a document", self.id);
        let defaults = &hapi("config.key.001-v")["document"];
        for property in PROPERTIES {
            let expected = text_of(document_value(doc, property));
            match self.raw(property) {
                Some(raw) => assert_eq!(
                    Some(&raw),
                    expected.as_ref(),
                    "{}: {property} is loaded as HAPI binds it",
                    self.id
                ),
                None => assert_eq!(
                    expected,
                    text_of(document_value(defaults, property)),
                    "{}: {property} is not loaded, so HAPI has its class default",
                    self.id
                ),
            }
        }
        let profiles = &self.env().profiles;
        assert_eq!(
            doc["profiles"]["active"],
            serde_json::json!(profiles.active()),
            "{}: active profiles",
            self.id
        );
        assert_eq!(
            doc["profiles"]["default"],
            serde_json::json!(profiles.default_profiles()),
            "{}: default profiles",
            self.id
        );
    }

    /// The failure is the one HAPI reports while preparing the environment.
    fn fails_as_hapi(&self) {
        let recorded: Vec<String> = hapi(&self.id)["config_lines"]
            .as_array()
            .expect("config_lines")
            .iter()
            .map(|l| l.as_str().expect("a line").to_owned())
            .collect();
        match self.failure() {
            ConfigDataFailure::NotFound(analysis) => {
                let at = |label: &str| {
                    let i = recorded
                        .iter()
                        .position(|l| l == label)
                        .unwrap_or_else(|| panic!("{}: HAPI's {label}", self.id));
                    recorded[i + 2].clone()
                };
                assert_eq!(analysis.description, at("Description:"), "{}", self.id);
                assert_eq!(analysis.action, at("Action:"), "{}", self.id);
            }
            ConfigDataFailure::BindFailed(failure) => {
                let analysis = failure.analysis();
                let from = recorded
                    .iter()
                    .position(|l| l == "Description:")
                    .unwrap_or_else(|| panic!("{}: HAPI's Description:", self.id));
                let to = recorded
                    .iter()
                    .position(|l| l == "Action:")
                    .unwrap_or_else(|| panic!("{}: HAPI's Action:", self.id));
                assert_eq!(
                    analysis.description,
                    recorded[from + 2..to - 1].join("\n"),
                    "{}",
                    self.id
                );
                assert_eq!(analysis.action, recorded[to + 2], "{}", self.id);
            }
            ConfigDataFailure::InvalidValue(invalid) => {
                // config.profile.020, config.source.033: `BindFailureAnalyzer` over the
                // converter's failure, the valid values of an enum target in the action.
                let analysis = invalid.analysis();
                let from = recorded
                    .iter()
                    .position(|l| l == "Description:")
                    .unwrap_or_else(|| panic!("{}: HAPI's Description:", self.id));
                let to = recorded
                    .iter()
                    .position(|l| l == "Action:")
                    .unwrap_or_else(|| panic!("{}: HAPI's Action:", self.id));
                assert_eq!(
                    analysis.description,
                    recorded[from + 2..to - 1].join("\n"),
                    "{}",
                    self.id
                );
                let mut action = recorded[to + 2..].to_vec();
                while action.last().is_some_and(String::is_empty) {
                    action.pop();
                }
                assert_eq!(analysis.action, action.join("\n"), "{}", self.id);
            }
            ConfigDataFailure::RunFailed(e) => {
                assert!(
                    recorded[0].ends_with(
                        "o.s.boot.SpringApplication               : Application run failed"
                    ),
                    "{}: HAPI's run-failed output",
                    self.id
                );
                assert_eq!(e.chain(), recorded[2..], "{}: the exception lines", self.id);
            }
            other => panic!("{}: unexpected failure {other:?}", self.id),
        }
    }
}

/// HAPI's configuration layer accepted the case (the record's document, or a failure
/// that comes after the configuration data, config.gate.005's).
fn hapi_loads(id: &str) -> bool {
    let case = hapi(id);
    case["document"].is_object()
        || case["config_lines"].as_array().is_some_and(|l| {
            l.iter()
                .any(|l| l.as_str().is_some_and(|l| l.contains(" WARN ")))
        })
}

/// The `config.source` cases a deviation decides, each graded by its own test.
const SOURCE_CASES_DECIDED_BY_A_DEVIATION: [(&str, &str); 13] = [
    (
        "config.source.020",
        "DEV-0031: HAPI loads a configtree: location, Frevo refuses it",
    ),
    (
        "config.source.020-b",
        "DEV-0031: HAPI loads an .xml location, Frevo refuses it",
    ),
    (
        "config.source.031",
        "DEV-0034: HAPI fetches an http: location, Frevo refuses it",
    ),
    (
        "config.source.031-b",
        "DEV-0034: HAPI skips a missing optional http: location, Frevo refuses it",
    ),
    (
        "config.source.031-c",
        "DEV-0034: HAPI fetches an https: location, Frevo refuses it",
    ),
    (
        "config.source.031-d",
        "DEV-0034: HAPI reads a jar: location, Frevo refuses it",
    ),
    (
        "config.source.031-e",
        "DEV-0034: HAPI fetches an ftp: location, Frevo refuses it",
    ),
    (
        "config.source.031-f",
        "DEV-0034: HAPI reads a nested: location, Frevo refuses it",
    ),
    (
        "config.source.041",
        "DEV-0031: HAPI loads the .xml file, Frevo ignores or refuses it",
    ),
    (
        "config.source.041-b",
        "DEV-0031: HAPI loads the .xml file, Frevo ignores or refuses it",
    ),
    (
        "config.source.041-c",
        "DEV-0031: HAPI loads the .xml file, Frevo ignores or refuses it",
    ),
    (
        "config.source.041-d",
        "DEV-0031: HAPI loads the .xml file, Frevo ignores or refuses it",
    ),
    (
        "config.source.041-e",
        "DEV-0031: HAPI loads the .xml file, Frevo ignores or refuses it",
    ),
];

/// The check that moves a case to `frevo-server`'s start-up tests finds a graded case under
/// a test covering its scenario, and refuses a case no such test grades.
#[test]
fn a_case_is_graded_by_the_server_only_where_startup_rs_grades_it() {
    assert_eq!(graded_by_the_server("server.start.007-a"), Ok(()));
    assert_eq!(graded_by_the_server("server.start.024-b"), Ok(()));
    for id in ["config.yaml.003", "config.read.010-c", "no-such-case"] {
        assert!(graded_by_the_server(id).is_err(), "{id}");
    }
}

/// Every `config.source` case: loaded as HAPI loads it, or failing as HAPI fails.
// covers: config.source.002, config.source.003, config.source.004, config.source.005
// covers: config.source.006, config.source.007, config.source.008, config.source.009
// covers: config.source.010, config.source.011, config.source.012, config.source.013
// covers: config.source.014, config.source.015, config.source.016, config.source.017
// covers: config.source.018, config.source.019, config.source.021, config.source.022
// covers: config.source.026, config.source.027, config.source.028, config.source.029
// covers: config.source.030
#[test]
fn every_source_case_loads_as_hapi_loads_it() {
    let ids: Vec<String> = record()["cases"]
        .as_object()
        .expect("cases")
        .keys()
        .filter(|id| id.starts_with("config.source."))
        .filter(|id| {
            !SOURCE_CASES_DECIDED_BY_A_DEVIATION
                .iter()
                .any(|(c, _)| c == id)
        })
        .cloned()
        .collect();
    assert!(ids.len() > 50, "the record's config.source cases");
    for id in ids {
        let loaded = match try_load_case_as(&id, image_process()) {
            Ok(loaded) => loaded,
            Err(sources::SourceFailure::Jvm) => {
                // config.source.040-g, -h, -i: the JVM refuses the option variables, before
                // any source exists; HAPI's JVM refused them too (its standard error is
                // compared by failure::tests).
                let h = hapi(&id);
                assert_eq!(h["exit"], serde_json::json!(1), "{id}: HAPI's JVM refuses");
                assert_eq!(
                    h["stdout"],
                    serde_json::json!([]),
                    "{id}: HAPI prints nothing"
                );
                continue;
            }
            Err(e) => panic!("{id}: the sources assemble: {e:?}"),
        };
        if hapi_loads(&id) {
            if hapi(&id)["document"].is_object() {
                loaded.agrees();
            } else {
                loaded.env();
            }
        } else {
            loaded.fails_as_hapi();
        }
    }
}

/// `DEV-0031`: `configtree:` and `.xml` fail to start, naming the location, where HAPI
/// loads them.
// covers: config.source.020
#[test]
fn unsupported_location_kinds_fail_loudly() {
    for (id, location) in [
        ("config.source.020", "configtree:./tree/"),
        ("config.source.020-b", "x.xml"),
    ] {
        assert_eq!(hapi(id)["exit"], 0, "{id}: HAPI loads it");
        let loaded = load_case(id);
        let ConfigDataFailure::RunFailed(e) = loaded.failure() else {
            panic!("{id}: the run-failed form");
        };
        let text = e.chain().join("\n");
        assert!(text.contains(location), "{id}: names {location}: {text}");
        assert!(text.contains("not supported"), "{id}: {text}");
        assert!(text.contains("DEV-0031"), "{id}: {text}");
    }
    // optional: makes both a no-op, as for a missing file.
    let sources = sources::assemble(&ProcessInputs {
        args: vec!["--spring.config.import=optional:configtree:./tree/,optional:x.xml".into()],
        env: Vec::new(),
        process: ProcessInfo {
            user_dir: "/app".into(),
            user_home: "/root".into(),
            user_name: "root".into(),
            pid: 1,
        },
    })
    .outcome
    .expect("sources");
    let dir = std::env::temp_dir().join(format!("frevo-config-unit-xml-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("x.xml"), "<properties/>").expect("write");
    let context = LoadContext {
        fs: FileSystem::at(None, dir.clone()),
        environment: Vec::new(),
    };
    let loaded = load(&sources, &context);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(loaded.is_ok(), "{loaded:?}");
}

/// The documents in precedence order, as HAPI's environment lists them.
// covers: config.source.003, config.source.030
#[test]
fn documents_rank_as_spring_boot_ranks_them() {
    let names: Vec<String> = load_case("config.source.030-b")
        .env()
        .sources
        .iter()
        .map(|s| s.name().to_owned())
        .collect();
    let configs: Vec<&str> = names
        .iter()
        .filter(|n| n.starts_with("Config resource"))
        .map(String::as_str)
        .collect();
    assert_eq!(
        configs,
        [
            "Config resource 'file [config/application.yaml]' via location 'optional:file:./config/'",
            "Config resource 'file [application.yaml]' via location 'optional:file:./'",
            "Config resource 'class path resource [config/application.yaml]' via location 'optional:classpath:/config/'",
            "Config resource 'class path resource [application.properties]' via location 'optional:classpath:/'",
            "Config resource 'class path resource [application.yaml]' via location 'optional:classpath:/'",
        ]
    );
}

/// `env:` locations, which the spec does not state (`tasks/blockers.md`, task 11
/// findings), load a variable's content as HAPI does.
#[test]
fn env_locations_load_a_variables_content() {
    let env = vec![
        (
            "SPRING_CONFIG_IMPORT".to_owned(),
            "env:EXTRA,env:EXTRA_YAML[.yaml]".to_owned(),
        ),
        (
            "EXTRA".to_owned(),
            "hapi.fhir.default_page_size=12".to_owned(),
        ),
        (
            "EXTRA_YAML".to_owned(),
            "hapi.fhir.max_page_size: 13".to_owned(),
        ),
    ];
    let sources = sources::assemble(&ProcessInputs {
        args: Vec::new(),
        env: env.clone(),
        process: ProcessInfo {
            user_dir: "/app".into(),
            user_home: "/root".into(),
            user_name: "root".into(),
            pid: 1,
        },
    })
    .outcome
    .expect("sources");
    let context = LoadContext {
        fs: FileSystem::at(None, std::env::temp_dir()),
        environment: env,
    };
    let env = load(&sources, &context).expect("loads");
    let names: Vec<&str> = env.sources.iter().map(|s| s.name()).collect();
    assert!(names.contains(
        &"System environment variable [EXTRA] content loaded using PropertiesPropertySourceLoader"
    ));
    let missing = load(
        &sources::assemble(&ProcessInputs {
            args: vec!["--spring.config.import=env:NOPE".into()],
            env: Vec::new(),
            process: ProcessInfo {
                user_dir: "/".into(),
                user_home: "/".into(),
                user_name: "u".into(),
                pid: 1,
            },
        })
        .outcome
        .expect("sources"),
        &LoadContext {
            fs: FileSystem::at(None, std::env::temp_dir()),
            environment: Vec::new(),
        },
    );
    let Err(ConfigDataFailure::NotFound(a)) = missing else {
        panic!("{missing:?}");
    };
    assert_eq!(
        a.description,
        "Config data location 'env:NOPE' does not exist"
    );
}

/// The resolver's construction fails on a wildcard config name, as Spring's factory
/// loader reports it.
#[test]
fn a_wildcard_config_name_fails() {
    let sources = sources::assemble(&ProcessInputs {
        args: vec!["--spring.config.name=a*".into()],
        env: Vec::new(),
        process: ProcessInfo {
            user_dir: "/".into(),
            user_home: "/".into(),
            user_name: "u".into(),
            pid: 1,
        },
    })
    .outcome
    .expect("sources");
    let context = LoadContext {
        fs: FileSystem::at(None, std::env::temp_dir()),
        environment: Vec::new(),
    };
    let Err(ConfigDataFailure::RunFailed(e)) = load(&sources, &context) else {
        panic!("fails");
    };
    assert_eq!(
        e.chain().last().map(String::as_str),
        Some("Caused by: java.lang.IllegalStateException: Config name 'a*' cannot contain '*'")
    );
}

#[test]
fn the_loaded_sources_follow_the_given_ones() {
    let sources: Vec<Arc<PropertySource>> = sources::assemble(&ProcessInputs {
        args: Vec::new(),
        env: Vec::new(),
        process: ProcessInfo {
            user_dir: "/".into(),
            user_home: "/".into(),
            user_name: "u".into(),
            pid: 1,
        },
    })
    .outcome
    .expect("sources");
    let dir = std::env::temp_dir().join(format!("frevo-config-unit-empty-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let env = load(
        &sources,
        &LoadContext {
            fs: FileSystem::at(None, dir.clone()),
            environment: Vec::new(),
        },
    )
    .expect("loads");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(env.sources[..sources.len()].len(), sources.len());
    assert_eq!(
        env.sources.last().map(|s| s.name()),
        Some(
            "Config resource 'class path resource [application.yaml]' via location 'optional:classpath:/'"
        )
    );
}

/// Every `config.profile` case: loaded as HAPI loads it, or failing as HAPI fails. The
/// profiles are checked against HAPI's document, the raw values against its bound ones.
// covers: config.profile.001, config.profile.002, config.profile.003, config.profile.004
// covers: config.profile.005, config.profile.006, config.profile.007, config.profile.008
// covers: config.profile.009, config.profile.010, config.profile.011, config.profile.012
// covers: config.profile.013, config.profile.014, config.profile.015, config.profile.016
// covers: config.profile.017, config.profile.018, config.profile.028, config.profile.029
// covers: config.profile.030, config.profile.031, config.profile.032
#[test]
fn every_profile_case_loads_as_hapi_loads_it() {
    // DEV-0031 item (3) is retired (owner decision 2026-12-18, add-server-skeleton task 29):
    // every config.profile case, config.profile.014 and the platform cases of .028-.032
    // included, loads as HAPI loads it.
    let ids: Vec<String> = record()["cases"]
        .as_object()
        .expect("cases")
        .keys()
        .filter(|id| id.starts_with("config.profile."))
        .cloned()
        .collect();
    assert!(ids.len() >= 30, "the record's config.profile cases");
    for id in ids {
        let loaded = load_case(&id);
        if hapi_loads(&id) {
            loaded.agrees();
        } else {
            loaded.fails_as_hapi();
        }
    }
}

/// The values the packaged profile files set, as HAPI binds them (config.profile.001,
/// .002): the comparison above checks only the common properties.
// covers: config.profile.001, config.profile.002, config.profile.003
#[test]
fn the_packaged_profiles_apply() {
    let cds = load_case("config.profile.001");
    for (property, value) in [
        ("hapi.fhir.cdshooks.enabled", "true"),
        ("hapi.fhir.allow-external-references", "true"),
        (
            "hapi.fhir.cr.cql.terminology.valueset-pre-expansion-mode",
            "REQUIRE",
        ),
    ] {
        assert_eq!(cds.raw(property).as_deref(), Some(value), "{property}");
    }
    let elastic = load_case("config.profile.002");
    assert_eq!(
        elastic
            .raw("hapi.fhir.search-index-full-text-enabled")
            .as_deref(),
        Some("true")
    );
    let external = load_case("config.profile.003");
    assert_eq!(
        external.raw("hapi.fhir.cdshooks.enabled").as_deref(),
        Some("false")
    );
}

/// An `on-cloud-platform: kubernetes` document applies on Kubernetes, as in HAPI (DEV-0031
/// item (3) retired, add-server-skeleton task 29); an `on-cloud-platform: none` document
/// applies exactly when no platform is decided.
// covers: config.profile.014
#[test]
fn on_cloud_platform_documents_activate_for_the_decided_platform() {
    assert_eq!(
        text_of(document_value(
            &hapi("config.profile.014")["document"],
            "hapi.fhir.default-page-size"
        )),
        Some("7".to_owned()),
        "HAPI applies the document"
    );
    let loaded = load_case("config.profile.014");
    // Loaded, as HAPI loads it.
    assert_eq!(
        loaded.raw("hapi.fhir.default-page-size").as_deref(),
        Some("7")
    );
    assert_eq!(
        text_of(document_value(
            &hapi("config.key.001-v")["document"],
            "hapi.fhir.default-page-size"
        )),
        Some("20".to_owned())
    );
    assert_eq!(loaded.raw("hapi.fhir.max-page-size").as_deref(), Some("1"));

    let none = |env: &[(&str, &str)], args: &[&str]| -> Option<String> {
        let dir = std::env::temp_dir().join(format!(
            "frevo-config-unit-none-{}-{}",
            std::process::id(),
            env.len() + args.len() * 10
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("application.yaml"),
            "hapi.fhir.default_page_size: 1\n---\nspring.config.activate.on-cloud-platform: none\nhapi.fhir.default_page_size: 9\n",
        )
        .expect("write");
        let env: Vec<(String, String)> = env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let sources = sources::assemble(&ProcessInputs {
            args: args.iter().map(|&a| a.to_owned()).collect(),
            env: env.clone(),
            process: ProcessInfo {
                user_dir: "/app".into(),
                user_home: "/root".into(),
                user_name: "root".into(),
                pid: 1,
            },
        })
        .outcome
        .expect("sources");
        let loaded = load(
            &sources,
            &LoadContext {
                fs: FileSystem::at(None, dir.clone()),
                environment: env,
            },
        )
        .expect("loads");
        let _ = std::fs::remove_dir_all(&dir);
        let name = bind::name("hapi.fhir.default-page-size");
        loaded.sources.iter().find_map(|s| {
            ConfigurationPropertySource::new(s.clone())
                .get(&name)
                .expect("unambiguous")
                .map(|p| p.value.to_java_string())
        })
    };
    assert_eq!(none(&[], &[]).as_deref(), Some("9"));
    let k8s = [
        ("KUBERNETES_SERVICE_HOST", "10.0.0.1"),
        ("KUBERNETES_SERVICE_PORT", "443"),
    ];
    assert_eq!(none(&k8s, &[]).as_deref(), Some("1"));
    assert_eq!(
        none(&k8s, &["--spring.main.cloud-platform=none"]).as_deref(),
        Some("9")
    );
}

/// Profile validation fails before any profile-specific file is resolved: HAPI reports the
/// rejected name, not the location `application-a/b` would make (config.profile.015-c).
// covers: config.profile.015
#[test]
fn profile_names_are_rejected_before_profile_files_resolve() {
    let ConfigDataFailure::RunFailed(e) = load_case("config.profile.015-c").outcome.unwrap_err()
    else {
        panic!("the run-failed form");
    };
    assert_eq!(
        e.chain().last().map(String::as_str),
        Some(
            "Caused by: java.lang.IllegalStateException: Profile 'a/b' must contain a letter, \
             digit or allowed char ('-', '_', '.', '+', '@')"
        )
    );
}

/// Loads `files` (relative to the working directory) with these arguments and variables.
fn load_files(
    files: &[(&str, &str)],
    args: &[&str],
    env: &[(&str, &str)],
) -> Result<ConfigDataEnvironment, ConfigDataFailure> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join("frevo-config-unit").join(format!(
        "placeholders-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, content) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("mkdir");
        std::fs::write(path, content).expect("write");
    }
    std::fs::create_dir_all(&dir).expect("mkdir");
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let sources = sources::assemble(&ProcessInputs {
        args: args.iter().map(|&a| a.to_owned()).collect(),
        env: env.clone(),
        process: image_process(),
    })
    .outcome
    .expect("sources");
    let outcome = load(
        &sources,
        &LoadContext {
            fs: FileSystem::at(None, dir.clone()),
            environment: env,
        },
    );
    let _ = std::fs::remove_dir_all(&dir);
    outcome
}

fn loaded_names(env: &ConfigDataEnvironment) -> Vec<String> {
    env.sources.iter().map(|s| s.name().to_owned()).collect()
}

fn loads(env: &ConfigDataEnvironment, file: &str) -> bool {
    loaded_names(env)
        .iter()
        .any(|n| n.contains(&format!("file [{file}]")))
}

/// Placeholders in `spring.config.*` values, which the spec does not state
/// (`tasks/blockers.md`, task 13 findings): resolved as HAPI resolves them.
// covers: config.placeholder.001, config.placeholder.002
#[test]
fn config_data_properties_resolve_their_placeholders() {
    let extra = ("extra.yaml", "hapi.fhir.default_page_size: 12\n");
    let other = ("other.yaml", "hapi.fhir.default_page_size: 13\n");
    // a document's import, with a default and from the environment
    let app = (
        "application.yaml",
        "spring.config.import: ${EXTRA_FILE:extra.yaml}\n",
    );
    let env = load_files(&[app, extra, other], &[], &[]).expect("loads");
    assert!(loads(&env, "extra.yaml") && !loads(&env, "other.yaml"));
    let env =
        load_files(&[app, extra, other], &[], &[("EXTRA_FILE", "other.yaml")]).expect("loads");
    assert!(loads(&env, "other.yaml") && !loads(&env, "extra.yaml"));
    // a value of the same document (the contributor being bound is active)
    let app = (
        "application.yaml",
        "base: extra\nspring.config.import: ${base}.yaml\n",
    );
    assert!(loads(
        &load_files(&[app, extra], &[], &[]).expect("loads"),
        "extra.yaml"
    ));
    // the initial locations, from the arguments, against the environment
    let conf = ("c/application.yaml", "hapi.fhir.max_page_size: 3\n");
    let env = load_files(
        &[conf],
        &["--spring.config.location=${CONF}"],
        &[("CONF", "file:./c/")],
    )
    .expect("loads");
    assert!(loads(&env, "c/application.yaml"));
    // the profiles, from a document's value
    let app = (
        "application.yaml",
        "spring.profiles.active: ${PROFILE:dev}\n",
    );
    let dev = ("application-dev.yaml", "hapi.fhir.max_page_size: 4\n");
    let env = load_files(&[app, dev], &[], &[]).expect("loads");
    assert_eq!(env.profiles.active(), ["dev"]);
    assert!(loads(&env, "application-dev.yaml"));
    let env = load_files(&[app, dev], &["--spring.profiles.active=${NOPE:x}"], &[]).expect("loads");
    assert_eq!(env.profiles.active(), ["x"]);
}

/// A placeholder whose value is in a document that is not active fails, and a circular
/// one fails as the bind failure of the property being bound.
// covers: config.placeholder.007
#[test]
fn config_data_placeholders_fail_as_hapi_fails() {
    let app = (
        "application.yaml",
        "spring.config.import: optional:${where}.yaml\n---\nspring.config.activate.on-profile: p\nwhere: extra\n",
    );
    let Err(ConfigDataFailure::BindFailed(f)) = load_files(&[app], &[], &[]) else {
        panic!("fails");
    };
    assert_eq!(f.name, "spring.config.import");
    assert_eq!(
        f.target,
        "java.util.List<org.springframework.boot.context.config.ConfigDataLocation>"
    );
    assert_eq!(f.reason.class, error::INACTIVE_ACCESS);
    assert!(
        f.reason
            .message
            .as_deref()
            .is_some_and(|m| m.contains("cannot contain property 'where' [origin: ")),
        "{f:?}"
    );
    let app = (
        "application.yaml",
        "spring.config.import: ${spring.config.import}\n",
    );
    let Err(ConfigDataFailure::BindFailed(f)) = load_files(&[app], &[], &[]) else {
        panic!("fails");
    };
    assert_eq!(
        f.reason.to_java_string(),
        "org.springframework.util.PlaceholderResolutionException: Circular placeholder reference \
         'spring.config.import' in value \"${spring.config.import}\" <-- \"${spring.config.import}\""
    );
    // the environment's read of the active profiles is strict
    let Err(ConfigDataFailure::RunFailed(e)) =
        load_files(&[], &["--spring.profiles.active=${nope}"], &[])
    else {
        panic!("fails");
    };
    assert_eq!(
        e.chain(),
        [
            "org.springframework.util.PlaceholderResolutionException: Could not resolve placeholder \
          'nope' in value \"${nope}\""
        ]
    );
    // two unbound documents whose properties ask each other: HAPI's stack overflows
    let app = (
        "application.yaml",
        "spring.config.import: optional:${b}.yaml\na: p\n---\nspring.config.activate.on-profile: ${a}\nb: y\n",
    );
    let Err(ConfigDataFailure::RunFailed(e)) = load_files(&[app], &[], &[]) else {
        panic!("fails");
    };
    assert_eq!(e.chain(), ["java.lang.StackOverflowError"]);
    // an escape character of more than one character fails before anything is read
    let Err(ConfigDataFailure::RunFailed(e)) = load_files(
        &[],
        &[],
        &[(
            "JAVA_TOOL_OPTIONS",
            "-Dspring.placeholder.escapeCharacter.default=ab",
        )],
    ) else {
        panic!("fails");
    };
    assert!(e.chain()[0].starts_with("java.lang.IllegalArgumentException: Value [ab]"));
}
