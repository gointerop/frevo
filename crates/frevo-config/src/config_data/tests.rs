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

fn record() -> &'static Value {
    static RECORD: OnceLock<Value> = OnceLock::new();
    RECORD.get_or_init(|| {
        let text = std::fs::read_to_string(harness().join("hapi-8.12.0-results.json"))
            .expect("the config-roundtrip record");
        serde_json::from_str(&text).expect("the record is JSON")
    })
}

fn hapi(id: &str) -> &'static Value {
    &record()["cases"][id]
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in entries {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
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
struct Loaded {
    id: String,
    outcome: Result<ConfigDataEnvironment, ConfigDataFailure>,
}

fn load_case(id: &str) -> Loaded {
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
        process: ProcessInfo {
            user_dir: "/app".into(),
            user_home: "/root".into(),
            user_name: "root".into(),
            pid: 1,
        },
    };
    let sources = sources::assemble(&inputs)
        .outcome
        .unwrap_or_else(|e| panic!("{id}: the sources assemble: {e:?}"));
    let context = LoadContext {
        fs: FileSystem::at(Some(root), workdir),
        environment: env,
    };
    let outcome = load(&sources, &context);
    let _ = std::fs::remove_dir_all(&base);
    Loaded {
        id: id.to_owned(),
        outcome,
    }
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
fn document_value<'a>(doc: &'a Value, property: &str) -> &'a Value {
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
    fn env(&self) -> &ConfigDataEnvironment {
        match &self.outcome {
            Ok(env) => env,
            Err(e) => panic!("{}: config data fails to load:\n{e}", self.id),
        }
    }

    fn failure(&self) -> &ConfigDataFailure {
        match &self.outcome {
            Ok(_) => panic!("{}: config data loads, HAPI fails", self.id),
            Err(e) => e,
        }
    }

    /// The raw value of a property: the first source that has it.
    fn raw(&self, property: &str) -> Option<String> {
        let name = bind::name(property);
        self.env().sources.iter().find_map(|s| {
            ConfigurationPropertySource::new(s.clone())
                .get(&name)
                .expect("unambiguous")
                .map(|p| p.value.to_java_string())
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
        // DEV-0031: HAPI loads these, Frevo refuses them (the test below).
        .filter(|id| !matches!(id.as_str(), "config.source.020" | "config.source.020-b"))
        .cloned()
        .collect();
    assert!(ids.len() > 50, "the record's config.source cases");
    for id in ids {
        let loaded = load_case(&id);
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
