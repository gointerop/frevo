//! Unit tests of the property sources and the relaxed lookup, against recordings of the
//! pinned Jackson and Spring Boot (`testdata/`) and the oracle's record.

use std::sync::Arc;

use serde_json::Value;

use super::mapped::{ConfigurationPropertySource, PropertyState};
use super::*;
use crate::name::ConfigurationPropertyName;

fn fixture(name: &str) -> Value {
    let path = format!("{}/src/sources/testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("JSON")
}

/// A fixture string: a literal, or segments of literals and `[unit, count]` runs.
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(segments) => segments
            .iter()
            .map(|s| match s {
                Value::String(s) => s.clone(),
                Value::Array(run) => run[0]
                    .as_str()
                    .expect("unit")
                    .repeat(usize::try_from(run[1].as_u64().expect("count")).expect("count")),
                other => panic!("segment {other}"),
            })
            .collect(),
        other => panic!("text {other}"),
    }
}

fn process() -> ProcessInfo {
    ProcessInfo {
        user_dir: "/work".into(),
        user_home: "/home/u".into(),
        user_name: "u".into(),
        pid: 42,
    }
}

fn inputs(args: &[&str], env: &[(&str, &str)]) -> ProcessInputs {
    ProcessInputs {
        args: args.iter().map(|&a| a.to_owned()).collect(),
        env: env
            .iter()
            .map(|&(n, v)| (n.to_owned(), v.to_owned()))
            .collect(),
        process: process(),
    }
}

fn sources(args: &[&str], env: &[(&str, &str)]) -> Vec<Arc<PropertySource>> {
    assemble(&inputs(args, env)).outcome.expect("sources")
}

fn names(sources: &[Arc<PropertySource>]) -> Vec<&str> {
    sources.iter().map(|s| s.name()).collect()
}

fn lookup(sources: &[Arc<PropertySource>], name: &str) -> Option<(String, String, String)> {
    let name = ConfigurationPropertyName::of(name).expect("a valid name");
    sources.iter().find_map(|s| {
        ConfigurationPropertySource::new(s.clone())
            .get(&name)
            .expect("unambiguous")
            .map(|p| {
                (
                    p.value.to_java_string(),
                    p.origin.to_string(),
                    p.source.to_string(),
                )
            })
    })
}

// ---- Jackson -----------------------------------------------------------------------

// covers: config.args.006, config.args.007
#[test]
fn json_parsing_matches_the_recorded_jackson() {
    let doc = fixture("jackson-2.21.6.json");
    let cases = doc["cases"].as_array().expect("cases");
    assert!(cases.len() > 200);
    for case in cases {
        let input = text(&case["in"]);
        let short: String = input.chars().take(80).collect();
        // The recording runs the whole post-processor, which skips an empty value.
        let outcome = if input.is_empty() {
            Ok(None)
        } else {
            json::process(&input)
        };
        match outcome {
            Ok(entries) => {
                let expected = case["ok"].as_array().unwrap_or_else(|| {
                    panic!("{short:?} parsed, but Jackson failed: {}", case["error"])
                });
                let actual: Vec<(String, String, String)> = entries
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(n, v)| match v {
                        Some(v) => (n, v.java_class().to_owned(), v.to_java_string()),
                        None => (n, "null".to_owned(), "null".to_owned()),
                    })
                    .collect();
                let expected: Vec<(String, String, String)> = expected
                    .iter()
                    .map(|e| (text(&e[0]), text(&e[1]), text(&e[2])))
                    .collect();
                assert_eq!(actual, expected, "{short:?}");
            }
            Err(e) => {
                let expected: Vec<String> = case["error"]
                    .as_array()
                    .unwrap_or_else(|| panic!("{short:?} failed with {e}, but Jackson parsed it"))
                    .iter()
                    .map(text)
                    .collect();
                assert_eq!(e.chain(), expected, "{short:?}");
            }
        }
    }
}

// ---- the relaxed lookup ------------------------------------------------------------

// covers: config.env.001, config.env.002, config.env.003, config.env.004
// covers: config.env.005, config.env.006, config.env.007, config.env.008
// covers: config.relaxed.001, config.relaxed.002, config.relaxed.003, config.relaxed.006
#[test]
fn the_lookup_matches_the_recorded_spring_boot() {
    let doc = fixture("spring-mappers-3.5.14.json");
    let queries: Vec<&str> = doc["queries"]
        .as_array()
        .expect("queries")
        .iter()
        .map(|q| q.as_str().expect("query"))
        .collect();
    for case in doc["cases"].as_array().expect("cases") {
        let entries: Vec<(String, String)> = case["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .map(|e| (text(&e[0]), text(&e[1])))
            .collect();
        let source = if case["kind"] == "env" {
            PropertySource::environment(entries.clone())
        } else {
            PropertySource::strings("doc", entries.clone())
        };
        let source = ConfigurationPropertySource::new(Arc::new(source));
        let mut mapped: Vec<String> = source.names().iter().map(ToString::to_string).collect();
        let mut expected: Vec<String> = case["names"]
            .as_array()
            .expect("names")
            .iter()
            .map(text)
            .collect();
        if case["kind"] == "env" {
            // The recording's environment is a plain map, which Spring lists in its own
            // order; HAPI's is `System.getenv()`, listed in `HashMap` order and mapper by
            // mapper (`environment_names_are_listed_as_hapi_lists_them`).
            mapped.sort();
            expected.sort();
        }
        assert_eq!(mapped, expected, "names of {entries:?}");
        let results = case["results"].as_array().expect("results");
        for &query in &queries {
            let name = ConfigurationPropertyName::adapt(query, '.');
            let expected = results.iter().find(|r| r[0] == query);
            let found = source.get(&name).expect("unambiguous");
            let actual = found.map(|p| (p.value.to_java_string(), p.origin.to_string()));
            let want = expected.and_then(|r| r[1].as_str().map(|v| (v.to_owned(), text(&r[2]))));
            assert_eq!(actual, want, "{query:?} in {entries:?}");
            let state = match source.contains_descendant_of(&name) {
                PropertyState::Present => "PRESENT",
                PropertyState::Absent => "ABSENT",
                PropertyState::Unknown => "UNKNOWN",
            };
            let want = expected.map_or("ABSENT", |r| r[3].as_str().expect("state"));
            assert_eq!(state, want, "descendants of {query:?} in {entries:?}");
        }
    }
}

// covers: config.relaxed.007
// DEV-0032
#[test]
fn two_relaxed_spellings_in_one_source_fail() {
    let mut map = crate::value::OriginTrackedMap::new();
    for (name, value) in [
        ("hapi.fhir.defaultPageSize", "6"),
        ("hapi.fhir.default_page_size", "7"),
    ] {
        map.put(
            name.to_owned(),
            crate::value::OriginTrackedValue {
                value: crate::value::JavaValue::String(value.to_owned()),
                origin: Some(crate::origin::TextResourceOrigin::new(
                    Arc::from("class path resource [application.yaml]"),
                    None,
                )),
            },
        );
    }
    let source = PropertySource::document(
        "Config resource 'class path resource [application.yaml]' via location 'optional:classpath:/'",
        &map,
    );
    let source = ConfigurationPropertySource::new(Arc::new(source));
    let name = ConfigurationPropertyName::of("hapi.fhir.default-page-size").unwrap();
    let error = source.get(&name).unwrap_err();
    let spellings: Vec<&str> = error.spellings.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(
        spellings,
        ["hapi.fhir.defaultPageSize", "hapi.fhir.default_page_size"]
    );
    let message = error.to_string();
    assert!(message.contains("hapi.fhir.default-page-size"), "{message}");
    assert!(message.contains("application.yaml"), "{message}");
    // The canonical spelling beside them settles it (config.relaxed.006).
    map.put(
        "hapi.fhir.default-page-size".to_owned(),
        crate::value::OriginTrackedValue {
            value: crate::value::JavaValue::String("8".to_owned()),
            origin: None,
        },
    );
    let source = ConfigurationPropertySource::new(Arc::new(PropertySource::document("d", &map)));
    let found = source.get(&name).unwrap().unwrap();
    assert_eq!(found.value.to_java_string(), "8");
    // A null spelling is no value, so does not make the lookup ambiguous.
    let source = PropertySource::json(
        vec![
            ("hapi.fhir.defaultPageSize".into(), None),
            (
                "hapi.fhir.default_page_size".into(),
                Some(JavaValue::Integer(5)),
            ),
        ],
        Origin::SystemEnvironment("SPRING_APPLICATION_JSON".into()),
    );
    let source = ConfigurationPropertySource::new(Arc::new(source));
    assert_eq!(
        source.get(&name).unwrap().unwrap().value,
        JavaValue::Integer(5)
    );
}

// covers: config.relaxed.005, config.relaxed.008
#[test]
fn a_higher_source_wins_whatever_its_spelling() {
    let s = sources(
        &["--hapi.fhir.defaultPageSize=3"],
        &[("HAPI_FHIR_DEFAULT_PAGE_SIZE", "4")],
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.default-page-size"),
        Some((
            "3".into(),
            "\"hapi.fhir.defaultPageSize\" from property source \"commandLineArgs\"".into(),
            "commandLineArgs".into()
        ))
    );
    let s = sources(
        &[],
        &[
            ("JAVA_TOOL_OPTIONS", "-Dhapi.fhir.default_page_size=5"),
            ("HAPI_FHIR_DEFAULT_PAGE_SIZE", "4"),
        ],
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.default-page-size").map(|(v, _, s)| (v, s)),
        Some(("5".into(), "systemProperties".into()))
    );
}

// ---- assembling the sources --------------------------------------------------------

// covers: config.args.001, config.args.002
#[test]
fn the_sources_in_order() {
    let s = sources(&[], &[("A", "1")]);
    assert_eq!(names(&s), ["systemProperties", "systemEnvironment"]);
    let s = sources(&["x"], &[]);
    assert_eq!(
        names(&s),
        ["commandLineArgs", "systemProperties", "systemEnvironment"]
    );
    let s = sources(
        &["--hapi.fhir.server_address=a"],
        &[(
            "SPRING_APPLICATION_JSON",
            "{\"hapi\":{\"fhir\":{\"default_page_size\":8}}}",
        )],
    );
    assert_eq!(
        names(&s),
        [
            "commandLineArgs",
            "spring.application.json",
            "systemProperties",
            "systemEnvironment"
        ]
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.default-page-size"),
        Some((
            "8".into(),
            "System Environment Property \"SPRING_APPLICATION_JSON\"".into(),
            "spring.application.json".into()
        ))
    );
    // The test seam is not a variable HAPI sees.
    let s = sources(&[], &[(TEST_ROOT_VARIABLE, "/x")]);
    assert!(s[1].property_names().is_empty());
}

// covers: config.args.003, config.args.004, config.args.005
#[test]
fn command_line_values() {
    let s = sources(
        &[
            "--hapi.fhir.supported_resource_types=Patient",
            "--hapi.fhir.supported_resource_types=Observation",
            "--hapi.fhir.ips_enabled",
            "plain",
        ],
        &[],
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.supported-resource-types").map(|t| t.0),
        Some("Patient,Observation".into())
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.ips-enabled").map(|t| t.0),
        Some(String::new())
    );
    assert_eq!(
        s[0].get_property("nonOptionArgs")
            .map(JavaValue::to_java_string),
        Some("plain".into())
    );
}

// covers: config.args.010
#[test]
fn a_malformed_argument_fails_before_spring() {
    let out = assemble(&inputs(&["--=x"], &[]));
    let Err(SourceFailure::RunFailed(e)) = out.outcome else {
        panic!("expected a failure");
    };
    assert_eq!(
        e.to_java_string(),
        "java.lang.IllegalArgumentException: Invalid argument syntax: --=x"
    );
}

// covers: config.args.006
#[test]
fn json_values_keep_their_types() {
    let s = sources(
        &[],
        &[(
            "SPRING_APPLICATION_JSON",
            "{\"a\":{\"i\":1,\"l\":3000000000,\"b\":12345678901234567890,\"d\":1.5,\"t\":true,\"s\":\"x\",\"n\":null,\"m\":{},\"e\":[],\"list\":[1,\"two\"]}}",
        )],
    );
    let json = &s[0];
    assert_eq!(json.name(), "spring.application.json");
    let class = |n: &str| json.get_property(n).map(JavaValue::java_class);
    assert_eq!(class("a.i"), Some("java.lang.Integer"));
    assert_eq!(class("a.l"), Some("java.lang.Long"));
    assert_eq!(class("a.b"), Some("java.math.BigInteger"));
    assert_eq!(class("a.d"), Some("java.lang.Double"));
    assert_eq!(class("a.t"), Some("java.lang.Boolean"));
    assert_eq!(class("a.s"), Some("java.lang.String"));
    assert_eq!(class("a.m"), Some("java.util.LinkedHashMap"));
    assert_eq!(class("a.e"), Some("java.util.ArrayList"));
    assert_eq!(class("a.list[1]"), Some("java.lang.String"));
    assert_eq!(class("a.n"), None);
    assert!(json.contains_property("a.n"));
    assert_eq!(
        json.property_names(),
        [
            "a.i",
            "a.l",
            "a.b",
            "a.d",
            "a.t",
            "a.s",
            "a.n",
            "a.m",
            "a.e",
            "a.list[0]",
            "a.list[1]"
        ]
    );
}

// covers: config.args.007
#[test]
fn malformed_json_fails_the_run() {
    let out = assemble(&inputs(&[], &[("SPRING_APPLICATION_JSON", "{bad")]));
    let Err(SourceFailure::RunFailed(e)) = out.outcome else {
        panic!("expected a failure");
    };
    assert_eq!(
        e.chain()[0],
        "org.springframework.boot.json.JsonParseException: Cannot parse JSON"
    );
    let out = assemble(&inputs(&["--spring.application.json=null"], &[]));
    let Err(SourceFailure::RunFailed(e)) = out.outcome else {
        panic!("expected a failure");
    };
    assert_eq!(
        e.chain(),
        [
            "java.lang.NullPointerException: Cannot invoke \"java.util.Map.isEmpty()\" because \"map\" is null"
        ]
    );
    // An empty value is no JSON, and an empty map no source.
    assert_eq!(
        names(&sources(&[], &[("SPRING_APPLICATION_JSON", "")])).len(),
        2
    );
    assert_eq!(
        names(&sources(&[], &[("SPRING_APPLICATION_JSON", " {} ")])).len(),
        2
    );
}

// covers: config.args.008, config.args.009
#[test]
fn only_the_first_json_is_read() {
    let s = sources(
        &["--spring.application.json={\"a\":1}"],
        &[("SPRING_APPLICATION_JSON", "{\"a\":2,\"b\":3}")],
    );
    assert_eq!(
        lookup(&s, "a").map(|t| (t.0, t.1)),
        Some((
            "1".into(),
            "\"spring.application.json\" from property source \"commandLineArgs\"".into()
        ))
    );
    assert_eq!(lookup(&s, "b"), None);
    // A lower malformed JSON is never parsed.
    assert!(
        assemble(&inputs(
            &["--spring.application.json={\"a\":1}"],
            &[("SPRING_APPLICATION_JSON", "{bad")]
        ))
        .outcome
        .is_ok()
    );
    // From the system properties, and under the environment's other spellings.
    let s = sources(
        &[],
        &[("JAVA_TOOL_OPTIONS", "-Dspring.application.json='{\"a\":4}'")],
    );
    assert_eq!(
        lookup(&s, "a").map(|t| (t.0, t.1)),
        Some((
            "4".into(),
            "\"spring.application.json\" from property source \"systemProperties\"".into()
        ))
    );
    let s = sources(&[], &[("spring_application_json", "{\"a\":5}")]);
    assert_eq!(
        lookup(&s, "a").map(|t| (t.0, t.1)),
        Some((
            "5".into(),
            "System Environment Property \"spring_application_json\"".into()
        ))
    );
    // Relaxed spellings of the three-element name count, others not (as recorded with
    // Spring Boot 3.5.14 and `configurationProperties` attached).
    let s = sources(
        &[
            "--SPRING_APPLICATION_JSON={\"a\":6}",
            "--spring.applicationJson={\"a\":7}",
        ],
        &[],
    );
    assert_eq!(lookup(&s, "a").map(|t| t.0), Some("6".into()));
    assert_eq!(
        names(&sources(&["--spring.applicationJson={\"a\":7}"], &[])).len(),
        3
    );
    let s = sources(&["--spring.application.JSON={\"a\":1}"], &[]);
    assert_eq!(
        lookup(&s, "a").map(|t| t.1),
        Some("\"spring.application.JSON\" from property source \"commandLineArgs\"".into())
    );
    let s = sources(
        &["--Spring.Application.Json={\"a\":1}"],
        &[("SPRING_APPLICATION_JSON", "{\"a\":3}")],
    );
    assert_eq!(lookup(&s, "a").map(|t| t.0), Some("1".into()));
    let s = sources(&[], &[("Spring_Application_Json", "{\"a\":2}")]);
    assert_eq!(
        lookup(&s, "a").map(|t| t.1),
        Some("System Environment Property \"Spring_Application_Json\"".into())
    );
    for env in ["spring.application-json", "SPRING_APPLICATIONJSON"] {
        assert_eq!(names(&sources(&[], &[(env, "{\"a\":4}")])).len(), 2);
    }
    // An empty first value passes the search on to the literal names.
    let s = sources(
        &["--spring.application.json="],
        &[("SPRING_APPLICATION_JSON", "{\"a\":3}")],
    );
    assert_eq!(lookup(&s, "a").map(|t| t.0), Some("3".into()));
    // Two relaxed spellings in one source fail (`DEV-0032`).
    let out = assemble(&inputs(
        &[
            "--spring.application.JSON={}",
            "--Spring.Application.Json={}",
        ],
        &[],
    ));
    assert!(matches!(out.outcome, Err(SourceFailure::Ambiguous(_))));
}

// covers: config.env.009, config.env.010, config.env.011, config.env.012, config.env.014
#[test]
fn environment_names() {
    let s = sources(
        &[],
        &[
            ("HAPI_FHIR_DEFAULT_PAGE_SIZE", "1"),
            ("hapi.fhir.server_address", "x"),
        ],
    );
    let env = &s[1];
    // `resolvePropertyName`: `.` and `-` as `_`, then upper case.
    assert_eq!(
        env.get_property("hapi.fhir.default-page-size")
            .map(JavaValue::to_java_string),
        Some("1".into())
    );
    assert_eq!(env.get_property("hapi.fhir.defaultpagesize"), None);
    assert_eq!(
        env.get_property("hapi.fhir.default_page_size")
            .map(JavaValue::to_java_string),
        Some("1".into())
    );
    assert_eq!(
        env.get_property("hapi.fhir.server_address")
            .map(JavaValue::to_java_string),
        Some("x".into())
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.server-address").map(|t| t.0),
        Some("x".into())
    );
    // Case-sensitive: the upper-case variable is not the lower-case one.
    let s = sources(
        &[],
        &[
            ("hapi_fhir_server_address", "low"),
            ("HAPI_FHIR_SERVER_ADDRESS", "up"),
        ],
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.server-address").map(|t| t.0),
        Some("up".into())
    );
    let s = sources(&[], &[("HAPI_FHIR_TESTER_HOME_SERVER_ADDRESS", "t")]);
    assert_eq!(
        lookup(&s, "hapi.fhir.tester.home.server-address").map(|t| t.0),
        Some("t".into())
    );
}

// covers: config.source.023, config.source.024, config.source.025
#[test]
fn system_properties_and_notices() {
    let out = assemble(&inputs(
        &[],
        &[(
            "JAVA_TOOL_OPTIONS",
            "-Dhapi.fhir.default_page_size=6 -Dhapi.fhir.server_address",
        )],
    ));
    assert_eq!(
        out.stderr,
        ["Picked up JAVA_TOOL_OPTIONS: -Dhapi.fhir.default_page_size=6 -Dhapi.fhir.server_address"]
    );
    let s = out.outcome.unwrap();
    assert_eq!(
        lookup(&s, "hapi.fhir.default-page-size").map(|t| (t.0, t.1)),
        Some((
            "6".into(),
            "\"hapi.fhir.default_page_size\" from property source \"systemProperties\"".into()
        ))
    );
    assert_eq!(
        lookup(&s, "hapi.fhir.server-address").map(|t| t.0),
        Some(String::new())
    );
    assert_eq!(
        s[0].get_property("user.dir").map(JavaValue::to_java_string),
        Some("/work".into())
    );
    let out = assemble(&inputs(&[], &[("JAVA_TOOL_OPTIONS", "-Dx='a")]));
    assert_eq!(out.outcome.unwrap_err(), SourceFailure::Jvm);
    assert_eq!(out.stderr.len(), 4);
}

#[test]
fn environment_names_are_listed_as_hapi_lists_them() {
    // `System.getenv()` order (`java_hash`), then the environment mapper's names before
    // the dotted mapper's, as Spring Boot's cache inserts them for an immutable source.
    let env = PropertySource::environment(
        [
            ("hapi.fhir.default-page-size", "3"),
            ("hapi_fhir_default_page_size", "4"),
            ("PATH", "/bin"),
            ("PATH", "/usr/bin"),
        ]
        .map(|(n, v)| (n.to_owned(), v.to_owned())),
    );
    let order = java_hash::iteration_order(
        [
            "PATH",
            "hapi_fhir_default_page_size",
            "hapi.fhir.default-page-size",
        ],
        7,
        java_hash::environment_hash,
    );
    assert_eq!(env.property_names(), order);
    // Of a name set twice, the first value counts.
    assert_eq!(
        env.get_property("PATH").map(JavaValue::to_java_string),
        Some("/bin".into())
    );
    let source = ConfigurationPropertySource::new(Arc::new(env));
    let names: Vec<String> = source.names().iter().map(ToString::to_string).collect();
    assert_eq!(
        names.last().map(String::as_str),
        Some("hapi.fhir.default-page-size")
    );
    assert_eq!(names.len(), 3);
}
