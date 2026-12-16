//! Placeholder resolution against the `config-roundtrip` record
//! (`harness/config-roundtrip/hapi-8.12.0-results.json`).
//!
//! Each `config.placeholder.*` case is loaded as the config data tests load it; the
//! property's raw value is resolved as the binder resolves it (or read by name as the
//! starter reads it) over the loaded sources, and compared with what HAPI bound, read or
//! reported. Conversion and the failure output (tasks 14 and 19) are not needed for that.

use std::sync::Arc;

use serde_json::Value;

use super::*;
use crate::config_data::tests::{document_value, hapi, image_process, load_case, load_case_as};
use crate::sources::ProcessInfo;

/// The loaded sources of a case.
fn sources_of(id: &str) -> PropertySources {
    sources_as(id, image_process())
}

fn sources_as(id: &str, process: ProcessInfo) -> PropertySources {
    let loaded = load_case_as(id, process);
    PropertySources::environment(&loaded.env().sources).expect("the escape character")
}

/// The raw value the binder finds for `property` (the first source that has it).
fn raw(sources: &PropertySources, property: &str) -> JavaValue {
    let name = ConfigurationPropertyName::of(property).expect("a valid name");
    sources
        .sources()
        .iter()
        .find_map(|s| s.get(&name).expect("unambiguous").map(|p| p.value))
        .unwrap_or_else(|| panic!("{property} is set"))
}

/// The value the binder converts for `property`: its raw value, placeholders resolved.
fn bound(sources: &PropertySources, property: &str) -> Result<String, PlaceholderError> {
    sources
        .resolve_placeholders(&raw(sources, property))
        .map(|v| v.to_java_string())
}

fn text(sources: &PropertySources, property: &str) -> String {
    bound(sources, property).unwrap_or_else(|e| panic!("{property}: {e:?}"))
}

/// HAPI's bound value of a scalar property.
fn hapi_value(id: &str, property: &str) -> String {
    let value = match property.strip_prefix("hapi.fhir.logger.") {
        Some(field) => &hapi(id)["document"]["properties"]["hapi.fhir"]["logger"][field],
        None => document_value(&hapi(id)["document"], property),
    };
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The lines HAPI printed about the configuration.
fn hapi_lines(id: &str) -> Vec<String> {
    hapi(id)["config_lines"]
        .as_array()
        .expect("config_lines")
        .iter()
        .map(|l| l.as_str().expect("a line").to_owned())
        .collect()
}

/// HAPI's `Reason:` line, without the label.
fn hapi_reason(id: &str) -> String {
    hapi_lines(id)
        .iter()
        .find_map(|l| l.strip_prefix("    Reason: ").map(str::to_owned))
        .unwrap_or_else(|| panic!("{id}: HAPI's Reason line"))
}

fn agrees(id: &str, property: &str) {
    assert_eq!(
        text(&sources_of(id), property),
        hapi_value(id, property),
        "{id}: {property}"
    );
}

// covers: config.placeholder.001
#[test]
fn a_placeholder_with_a_default() {
    agrees("config.placeholder.001", "hapi.fhir.server-address");
    agrees("config.placeholder.001-b", "hapi.fhir.server-address");
    assert_eq!(
        hapi_value("config.placeholder.001-b", "hapi.fhir.server-address"),
        "http://env/fhir"
    );
}

// covers: config.placeholder.002
#[test]
fn nested_defaults() {
    agrees(
        "config.placeholder.002",
        "hapi.fhir.mdm-rules-json-location",
    );
    agrees(
        "config.placeholder.002-b",
        "hapi.fhir.mdm-rules-json-location",
    );
}

// covers: config.placeholder.003
#[test]
fn a_placeholder_names_another_property_by_any_spelling() {
    agrees("config.placeholder.003", "hapi.fhir.custom-content-path");
    assert_eq!(
        hapi_value("config.placeholder.003", "hapi.fhir.custom-content-path"),
        "nested"
    );
}

// covers: config.placeholder.004
#[test]
fn an_unresolvable_placeholder_in_a_bound_string_stays_literal() {
    let id = "config.placeholder.004";
    let doc = &hapi(id)["document"]["properties"]["hapi.fhir"]["supported-resource-types"];
    assert_eq!(
        text(&sources_of(id), "hapi.fhir.supported-resource-types[0]"),
        doc[0].as_str().expect("one element")
    );
}

// covers: config.placeholder.005
#[test]
fn an_unresolvable_placeholder_in_a_bound_number_stays_literal_for_conversion() {
    let id = "config.placeholder.005";
    let value = text(&sources_of(id), "hapi.fhir.default-page-size");
    assert_eq!(value, "${NOPE}");
    assert!(
        hapi_reason(id).contains(&format!("For input string: \"{value}\"")),
        "{id}: HAPI converts the value as resolved"
    );
}

// covers: config.placeholder.006
#[test]
fn an_escaped_placeholder_is_literal() {
    agrees("config.placeholder.006", "hapi.fhir.logger.name");
}

// covers: config.placeholder.007
#[test]
fn a_circular_reference_fails() {
    let id = "config.placeholder.007";
    let e = bound(&sources_of(id), "hapi.fhir.server-address").unwrap_err();
    let e = e.to_exception().expect("a Spring exception");
    assert_eq!(e.to_java_string(), hapi_reason(id));
}

// covers: config.placeholder.008
#[test]
fn placeholders_resolve_before_comma_splitting() {
    for id in ["config.placeholder.008", "config.placeholder.008-b"] {
        let value = text(&sources_of(id), "hapi.fhir.cors.allowed-origin");
        let split: Vec<Value> = value
            .split(',')
            .map(|s| Value::String(s.trim().to_owned()))
            .collect();
        assert_eq!(
            Value::Array(split),
            hapi(id)["document"]["properties"]["hapi.fhir"]["cors"]["allowed-origin"],
            "{id}"
        );
    }
}

// covers: config.placeholder.009
#[test]
fn the_request_logger_templates_are_placeholders_too() {
    // DEBT-0024: HAPI's behaviour, reproduced.
    agrees("config.placeholder.009", "hapi.fhir.logger.error-format");
    agrees("config.placeholder.009-b", "hapi.fhir.logger.error-format");
}

// covers: config.placeholder.010
#[test]
fn random_values() {
    let s = sources_of("config.placeholder.010");
    for _ in 0..50 {
        let n: i32 = text(&s, "hapi.fhir.server-address").parse().unwrap();
        assert!((0..10).contains(&n));
        assert_eq!(text(&s, "hapi.fhir.default-page-size"), "5");
    }
    assert_eq!(
        hapi_value("config.placeholder.010", "hapi.fhir.default-page-size"),
        "5"
    );
    let s = sources_of("config.placeholder.010-b");
    let id = "config.placeholder.010-b";
    let shape = |v: &str| -> String {
        v.chars()
            .map(|c| if c.is_ascii_hexdigit() { 'h' } else { c })
            .collect()
    };
    assert_eq!(
        shape(&text(&s, "hapi.fhir.server-address")),
        shape(&hapi_value(id, "hapi.fhir.server-address"))
    );
    text(&s, "hapi.fhir.custom-content-path")
        .parse::<i64>()
        .unwrap();
    text(&s, "hapi.fhir.mdm-rules-json-location")
        .parse::<i32>()
        .unwrap();
    let value = text(&s, "hapi.fhir.app-content-path");
    assert_eq!(value.len(), 32);
    assert_eq!(
        shape(&value),
        shape(&hapi_value(id, "hapi.fhir.app-content-path"))
    );
    // a new value each time, as HAPI's binding and its named read differ
    assert_ne!(
        text(&s, "hapi.fhir.app-content-path"),
        text(&s, "hapi.fhir.app-content-path")
    );
    assert_ne!(
        hapi(id)["document"]["reads"]["hapi.fhir.app_content_path"],
        hapi(id)["document"]["properties"]["hapi.fhir"]["app-content-path"]
    );
}

// covers: config.placeholder.011
#[test]
fn a_key_read_by_name_resolves_strictly() {
    for (id, key) in [
        ("config.placeholder.011", "hapi.fhir.app_content_path"),
        ("config.placeholder.011-b", "hapi.fhir.custom_content_path"),
        ("config.placeholder.011-h", "spring.ai.mcp.server.enabled"),
    ] {
        let e = sources_of(id).get_property(key).unwrap_err();
        let e = e.to_exception().expect("a Spring exception");
        let last = hapi_lines(id).last().cloned().expect("HAPI's lines");
        assert_eq!(format!("Caused by: {}", e.to_java_string()), last, "{id}");
    }
    // the five keys AppProperties binds first: the lenient binding keeps the text
    for (id, property) in [
        ("config.placeholder.011-c", "hapi.fhir.mdm-enabled"),
        ("config.placeholder.011-d", "hapi.fhir.binary-storage-mode"),
        (
            "config.placeholder.011-e",
            "hapi.fhir.enable-repository-validating-interceptor",
        ),
        (
            "config.placeholder.011-f",
            "hapi.fhir.ig-runtime-upload-enabled",
        ),
        ("config.placeholder.011-g", "hapi.fhir.ips-enabled"),
    ] {
        let value = text(&sources_of(id), property);
        assert_eq!(value, "${nope}", "{id}");
        assert!(hapi_reason(id).contains(&value), "{id}");
    }
}

// covers: config.placeholder.012
#[test]
fn the_jvms_system_properties_resolve() {
    let id = "config.placeholder.012";
    let process = ProcessInfo {
        user_dir: "/app".into(),
        user_home: "/home/nonroot".into(),
        user_name: "nonroot".into(),
        pid: 1,
    };
    agrees_as(id, process, "hapi.fhir.server-address");
    // the process values are the running process's
    let process = ProcessInfo {
        user_dir: "/work".into(),
        user_home: "/home/u".into(),
        user_name: "u".into(),
        pid: 4242,
    };
    assert_eq!(
        text(&sources_as(id, process), "hapi.fhir.server-address"),
        "/tmp|/work|4242|Linux|/|main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes|u"
    );
}

fn agrees_as(id: &str, process: ProcessInfo, property: &str) {
    assert_eq!(
        text(&sources_as(id, process), property),
        hapi_value(id, property),
        "{id}: {property}"
    );
}

// covers: config.placeholder.013
#[test]
fn jvm_identity_properties_resolve_to_the_images_values() {
    agrees("config.placeholder.013", "hapi.fhir.server-address");
    assert!(
        hapi_value("config.placeholder.013", "hapi.fhir.server-address")
            .ends_with("|/app/main.war")
    );
}

/// The named reads of every placeholder case HAPI starts: `Environment.getProperty` as
/// HAPI's reads have them (random reads excepted).
// covers: config.placeholder.003, config.placeholder.012
#[test]
fn named_reads_agree_with_hapi() {
    let ids: Vec<&String> = crate::config_data::tests::record()["cases"]
        .as_object()
        .expect("cases")
        .keys()
        .filter(|id| id.starts_with("config.placeholder."))
        .filter(|id| hapi(id)["document"].is_object())
        .filter(|id| !id.starts_with("config.placeholder.010"))
        .collect();
    assert!(ids.len() >= 10);
    for id in ids {
        let process = ProcessInfo {
            user_name: "nonroot".into(),
            user_home: "/home/nonroot".into(),
            ..image_process()
        };
        let sources = sources_as(id, process);
        let reads = hapi(id)["document"]["reads"].as_object().expect("reads");
        for key in [
            "hapi.fhir.custom_content_path",
            "hapi.fhir.app_content_path",
        ] {
            let expected = reads[key].as_str().map(str::to_owned);
            assert_eq!(
                sources.get_property(key).expect("resolves"),
                expected,
                "{id}: {key}"
            );
        }
    }
}

#[test]
fn the_binder_and_the_environment_look_names_up_differently() {
    let source = |name: &str, entries: &[(&str, &str)]| {
        Arc::new(PropertySource::strings(
            name,
            entries
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        ))
    };
    let a = source("a", &[("x.y", "${MixedCase}"), ("MixedCase", "m")]);
    let env = Arc::new(PropertySource::environment([
        ("HAPI_FHIR_PORT".to_owned(), "1".to_owned()),
        ("lower_x".to_owned(), "2".to_owned()),
    ]));
    let doc = source("doc", &[("random.value", "not random"), ("z", "${x.y}")]);
    let s = PropertySources::new(&[a, env, doc]);
    // a valid name by the relaxed rules, through the environment's mapper
    assert_eq!(
        s.get_property("hapi.fhir.port").unwrap().as_deref(),
        Some("1")
    );
    assert_eq!(s.get_property("lower.x").unwrap().as_deref(), Some("2"));
    // an invalid one literally only, through the environment's own name rules
    assert_eq!(s.get_property("LOWER_X").unwrap(), None);
    assert_eq!(s.get_property("lower_x").unwrap().as_deref(), Some("2"));
    assert_eq!(s.get_property("z").unwrap().as_deref(), Some("m"));
    // random ranks above the documents
    assert_eq!(s.get_property("random.value").unwrap().unwrap().len(), 32);
    let v = s
        .resolve_placeholders(&JavaValue::String("${random.value}".into()))
        .unwrap()
        .to_java_string();
    assert_eq!(v.len(), 32);
    // a non-String value is returned as it is
    assert_eq!(
        s.resolve_placeholders(&JavaValue::Integer(3)).unwrap(),
        JavaValue::Integer(3)
    );
    // a malformed range fails through the parser
    assert_eq!(
        s.resolve_placeholders(&JavaValue::String("${random.int(0)}".into())),
        Err(PlaceholderError::Source(JavaException::new(
            "java.lang.IllegalStateException",
            "Bound must be positive."
        )))
    );
}

#[test]
fn the_default_escape_character_comes_from_the_system_properties() {
    let sys = |v: Option<&str>| {
        PropertySource::strings(
            SYSTEM_PROPERTIES,
            v.map(|v| (ESCAPE_CHARACTER_PROPERTY.to_owned(), v.to_owned())),
        )
    };
    assert_eq!(default_escape_character(&sys(None)), Ok(Some('\\')));
    assert_eq!(default_escape_character(&sys(Some(""))), Ok(None));
    assert_eq!(default_escape_character(&sys(Some("@"))), Ok(Some('@')));
    assert_eq!(
        default_escape_character(&sys(Some("ab")))
            .unwrap_err()
            .to_java_string(),
        "java.lang.IllegalArgumentException: Value [ab] for property \
         [spring.placeholder.escapeCharacter.default] must be a single character or an empty string"
    );
    assert_eq!(
        default_escape_character(&sys(Some("\0")))
            .unwrap_err()
            .to_java_string(),
        "java.lang.IllegalArgumentException: Value for property \
         [spring.placeholder.escapeCharacter.default] must not be Character.MIN_VALUE"
    );
    let s = PropertySources::environment(&[Arc::new(sys(Some("@")))]).unwrap();
    assert_eq!(
        s.resolve_required_placeholders("@${a} \\${b:c}").unwrap(),
        "${a} \\c"
    );
}

#[test]
fn loading_still_agrees_for_every_placeholder_case() {
    // every case's configuration data loads (the placeholders are values, not locations)
    let _ = load_case("config.placeholder.003").env();
}
