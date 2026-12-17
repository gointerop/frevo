//! YAML documents as Spring Boot 3.5.14 loads them (`OriginTrackedYamlLoader` over
//! SnakeYAML 2.4, then Spring's `YamlProcessor` flattening).
//!
//! [`load`] turns the bytes of one resource into its documents, each an ordered map of
//! flattened property names to Java-typed values with their origins — what Spring
//! puts in one `OriginTrackedMapPropertySource` per document (`<name> (document #i)`
//! when there are several). Everything Spring's configuration layer does next
//! (activation, profiles, binding, conversion) works on that map.
//!
//! The pipeline, one module per SnakeYAML or Spring stage:
//!
//! | Module | Stage |
//! |---|---|
//! | `source` | `UnicodeReader` decoding, `StreamReader` positions, `Mark` snippets |
//! | `events` | the ADR 0007 parser, adapted to SnakeYAML's marks and messages |
//! | `compose` | `Composer`: the node graph, anchors and aliases, tag resolution |
//! | `resolve` | `Resolver` without timestamps: YAML 1.1 implicit types |
//! | `construct` | `OriginTrackingConstructor`: Java objects, merge keys, duplicates |
//! | `number` | `SafeConstructor`'s int, float, bool, binary and timestamp constructors |
//! | `flatten` | `YamlProcessor.asMap` and `buildFlattenedMap` |

mod compose;
mod construct;
mod error;
mod events;
mod flatten;
mod number;
mod resolve;
mod source;

use std::sync::Arc;

pub use error::{Mark, MarkedKind, MarkedYamlError, YamlError};

use crate::value::OriginTrackedMap;

/// Loads one YAML resource: `OriginTrackedYamlLoader.load()`.
///
/// `resource` is the resource's description as origins print it (for example
/// `URL [file:config/application.yaml]` or `class path resource [application.yaml]`).
/// Documents Spring skips (empty, `null`, an empty sequence) are not returned, so the
/// result's indices are Spring's document numbers.
///
/// # Errors
///
/// The exception HAPI's SnakeYAML raises for the same bytes: a syntax error, a
/// duplicate key, an undefined alias, a refused tag or code point, and so on.
pub fn load(bytes: &[u8], resource: &Arc<str>) -> Result<Vec<OriginTrackedMap>, YamlError> {
    let source = source::Source::decode(bytes)?;
    load_source(&source, resource)
}

/// [`load`] for text already decoded.
///
/// # Errors
///
/// As [`load`].
pub fn load_str(text: &str, resource: &Arc<str>) -> Result<Vec<OriginTrackedMap>, YamlError> {
    load_source(&source::Source::new(text.to_owned()), resource)
}

fn load_source(
    source: &source::Source,
    resource: &Arc<str>,
) -> Result<Vec<OriginTrackedMap>, YamlError> {
    let mut composer = compose::Composer::new(events::Events::new(source), source);
    let mut documents = Vec::new();
    // `Yaml.loadAll`: each document is composed, then constructed, before the next
    // is read.
    while let Some(mut document) = composer.next_document()? {
        let data = construct::Constructor::new(&mut document, source).construct_document()?;
        if let Some(map) = flatten::flatten_document(data, source, resource)? {
            documents.push(map);
        }
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{JavaValue, OriginTrackedValue};

    fn resource() -> Arc<str> {
        Arc::from("URL [file:./application.yaml]")
    }

    fn docs(text: &str) -> Vec<OriginTrackedMap> {
        load_str(text, &resource()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn one(text: &str) -> OriginTrackedMap {
        let mut d = docs(text);
        assert_eq!(d.len(), 1, "{d:?}");
        d.remove(0)
    }

    fn err(text: &str) -> YamlError {
        load_str(text, &resource()).expect_err("a failure")
    }

    /// The flattened entries as `name=value` with Java's `toString`.
    fn flat(map: &OriginTrackedMap) -> Vec<String> {
        map.iter()
            .map(|(k, v)| format!("{k}={}", v.value.to_java_string()))
            .collect()
    }

    fn value(map: &OriginTrackedMap, name: &str) -> JavaValue {
        map.get(name)
            .unwrap_or_else(|| panic!("{name} in {:?}", flat(map)))
            .value
            .clone()
    }

    fn origin(map: &OriginTrackedMap, name: &str) -> String {
        map.get(name)
            .and_then(|v| v.origin.as_ref())
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    // covers: config.yaml.001
    #[test]
    fn nested_and_dotted_keys_flatten_alike() {
        for text in [
            "hapi.fhir.default_page_size: 3\n",
            "hapi: { fhir: { default_page_size: 3 } }\n",
            "hapi.fhir: { default_page_size: 3 }\n",
            "hapi:\n  fhir:\n    default_page_size: 3\n",
        ] {
            assert_eq!(
                flat(&one(text)),
                ["hapi.fhir.default_page_size=3"],
                "{text}"
            );
            assert_eq!(
                value(&one(text), "hapi.fhir.default_page_size"),
                JavaValue::Integer(3)
            );
        }
    }

    // covers: config.yaml.002
    #[test]
    fn documents_are_returned_in_order() {
        let d =
            docs("hapi.fhir.default_page_size: 1\n---\nhapi:\n  fhir:\n    default_page_size: 2\n");
        assert_eq!(d.len(), 2);
        assert_eq!(flat(&d[0]), ["hapi.fhir.default_page_size=1"]);
        assert_eq!(flat(&d[1]), ["hapi.fhir.default_page_size=2"]);
        // Skipped documents do not count.
        let d = docs("---\n---\n~\n---\n[]\n---\n''\n---\na: 1\n---\n{}\n");
        assert_eq!(d.len(), 2);
        assert!(d[1].is_empty());
    }

    // covers: config.yaml.003
    #[test]
    fn a_duplicate_key_fails_with_both_positions() {
        let e = err("hapi:\n  fhir:\n    default_page_size: 3\n    default_page_size: 4\n");
        assert_eq!(
            e.java_class(),
            "org.yaml.snakeyaml.constructor.DuplicateKeyException"
        );
        assert_eq!(
            e.to_java_string(),
            "while constructing a mapping\n in 'reader', line 3, column 5:\n        default_page_size: 3\n        ^\nfound duplicate key default_page_size\n in 'reader', line 4, column 5:\n        default_page_size: 4\n        ^\n"
        );
        // Java's equals decides: `no` and `false` are both Boolean.FALSE...
        assert!(
            err("m:\n  no: 1\n  false: 2\n")
                .message()
                .contains("found duplicate key false")
        );
        // ...and `1`, `0x1` are both Integer 1, while "1" is a String.
        assert!(
            err("{1: a, 0x1: b}")
                .message()
                .contains("found duplicate key 1")
        );
        assert_eq!(flat(&one("{1: a, '1': b}")), ["[1]=a", "1=b"]);
        // Merge keys may repeat.
        assert_eq!(
            flat(&one("a: &a {x: 1}\nb: {<<: *a, <<: {y: 2}}\n")).len(),
            3
        );
    }

    // covers: config.yaml.004
    #[test]
    fn yaml_1_1_booleans_are_booleans() {
        let m = one(
            "l: [true, True, TRUE, false, False, FALSE, yes, Yes, YES, no, No, NO, on, On, ON, off, Off, OFF, y, Y, n, tRUE]\n",
        );
        let got: Vec<_> = (0..22).map(|i| value(&m, &format!("l[{i}]"))).collect();
        for (i, v) in got.iter().enumerate() {
            match i {
                0..=2 | 6..=8 | 12..=14 => assert_eq!(*v, JavaValue::Boolean(true), "{i}"),
                3..=5 | 9..=11 | 15..=17 => assert_eq!(*v, JavaValue::Boolean(false), "{i}"),
                _ => assert!(matches!(v, JavaValue::String(_)), "{i}"),
            }
        }
        assert_eq!(value(&m, "l[18]"), JavaValue::String("y".into()));
        assert_eq!(value(&m, "l[21]").to_java_string(), "tRUE");
    }

    // covers: config.yaml.005
    #[test]
    fn yaml_1_1_integers_read_as_java_text() {
        let m = one("l: [0x1F, 010, 0777, 0b101, 1_000, 190:20:30, 09, 0o17]\n");
        let got: Vec<_> = (0..8)
            .map(|i| value(&m, &format!("l[{i}]")).to_java_string())
            .collect();
        assert_eq!(got, ["31", "8", "511", "5", "1000", "685230", "09", "0o17"]);
        assert_eq!(value(&m, "l[6]"), JavaValue::String("09".into()));
    }

    // covers: config.yaml.006
    #[test]
    fn yaml_1_1_floats_read_as_java_doubles() {
        let m = one("l: [1.10, 1.0, .5, +.5, 1_0.5, 1e3, 1.0e+3, -.inf, .NaN, 1e7, 1e-4]\n");
        let got: Vec<_> = (0..11)
            .map(|i| value(&m, &format!("l[{i}]")).to_java_string())
            .collect();
        assert_eq!(
            got,
            [
                "1.1",
                "1.0",
                "0.5",
                "0.5",
                "10.5",
                "1000.0",
                "1000.0",
                "-Infinity",
                "NaN",
                "1.0E7",
                "1.0E-4"
            ]
        );
    }

    // covers: config.yaml.005, config.yaml.006
    #[test]
    fn big_numbers_read_as_long_biginteger_and_e_notation() {
        let m = one(
            "l: [99999999999, -9223372036854775808, 0x1_0000_0000_0000_0000, -0, 0b0, 1e7, 1.5e-4, 0.001, 9999999.0, 6.02e23, 190:20:30.15, -.Inf]\n",
        );
        let got: Vec<_> = (0..12)
            .map(|i| value(&m, &format!("l[{i}]")).to_java_string())
            .collect();
        assert_eq!(
            got,
            [
                "99999999999",
                "-9223372036854775808",
                "18446744073709551616",
                "0",
                "0",
                "1.0E7",
                "1.5E-4",
                "0.001",
                "9999999.0",
                "6.02E23",
                "685230.15",
                "-Infinity"
            ]
        );
        assert_eq!(value(&m, "l[0]"), JavaValue::Long(99_999_999_999));
        assert_eq!(
            value(&m, "l[2]"),
            JavaValue::BigInteger("18446744073709551616".into())
        );
    }

    // covers: config.coerce.013
    #[test]
    fn yaml_booleans_and_numbers_read_as_text() {
        let cases = [
            ("off", "false"),
            ("yes", "true"),
            ("1.10", "1.1"),
            ("1.0", "1.0"),
            ("0.8.0", "0.8.0"),
            ("010", "8"),
            ("0x1F", "31"),
            ("1:20", "80"),
            (".5", "0.5"),
            ("1e3", "1000.0"),
        ];
        for (scalar, text) in cases {
            let m = one(&format!("hapi.fhir.mdm_rules_json_location: {scalar}\n"));
            assert_eq!(
                value(&m, "hapi.fhir.mdm_rules_json_location").to_java_string(),
                text,
                "{scalar}"
            );
        }
        let m = one("a: off\nb: 0.8.0\nc: 1:20\nd: 1e3\n");
        assert_eq!(value(&m, "a"), JavaValue::Boolean(false));
        assert_eq!(value(&m, "b"), JavaValue::String("0.8.0".into()));
        assert_eq!(value(&m, "c"), JavaValue::Integer(80));
        assert_eq!(value(&m, "d"), JavaValue::Double(1000.0));
    }

    // covers: config.coerce.023
    #[test]
    fn yaml_sequence_elements_read_as_text_individually() {
        let m = one("hapi.fhir.supported_resource_types: [Patient, 1.10, yes, ~]\n");
        let got: Vec<_> = (0..4)
            .map(|i| {
                value(&m, &format!("hapi.fhir.supported_resource_types[{i}]")).to_java_string()
            })
            .collect();
        assert_eq!(got, ["Patient", "1.1", "true", ""]);
        assert_eq!(
            value(&m, "hapi.fhir.supported_resource_types[1]"),
            JavaValue::Double(1.1)
        );
        assert_eq!(
            value(&m, "hapi.fhir.supported_resource_types[2]"),
            JavaValue::Boolean(true)
        );
    }

    // covers: config.yaml.007
    #[test]
    fn timestamps_quoted_and_str_tagged_scalars_stay_text() {
        let m = one("a: 2026-01-02\nb: 2026-01-02T10:00:00Z\nc: \"010\"\nd: 'yes'\ne: !!str 010\n");
        for (k, v) in [
            ("a", "2026-01-02"),
            ("b", "2026-01-02T10:00:00Z"),
            ("c", "010"),
            ("d", "yes"),
            ("e", "010"),
        ] {
            assert_eq!(value(&m, k), JavaValue::String(v.into()), "{k}");
        }
        // The non-specific tag `!` resolves as if untagged, even when quoted.
        assert_eq!(value(&one("a: ! '010'\n"), "a"), JavaValue::Integer(8));
    }

    // covers: config.yaml.008
    #[test]
    fn null_tilde_and_absent_values_are_empty_strings() {
        let m = one("a:\nb: ~\nc: null\nd: Null\ne: NULL\nf: !!null x\n");
        for k in ["a", "b", "c", "d", "e", "f"] {
            assert_eq!(value(&m, k), JavaValue::String(String::new()), "{k}");
            assert!(m.get(k).unwrap().origin.is_some(), "{k}");
        }
        // An absent value starts just after its colon, as SnakeYAML's empty scalar does.
        assert_eq!(origin(&m, "a"), "URL [file:./application.yaml] - 1:3");
        assert_eq!(origin(&m, "b"), "URL [file:./application.yaml] - 2:4");
    }

    // covers: config.yaml.009
    #[test]
    fn anchors_aliases_and_merge_keys() {
        let m = one(
            "base: &b { default_page_size: 5 }\nhapi: { fhir: { <<: *b, max_page_size: 9 } }\n",
        );
        assert_eq!(
            flat(&m),
            [
                "base.default_page_size=5",
                "hapi.fhir.default_page_size=5",
                "hapi.fhir.max_page_size=9"
            ]
        );
        // An aliased value keeps its anchor's origin.
        assert_eq!(
            origin(&m, "hapi.fhir.default_page_size"),
            "URL [file:./application.yaml] - 1:31"
        );
        // Own keys win over merged ones, earlier sources over later.
        let m = one("a: &a {x: 1, y: 1}\nb: &b {x: 2, z: 2}\nc:\n  <<: [*a, *b]\n  y: 3\n");
        assert_eq!(flat(&m)[4..], ["c.x=1", "c.y=3", "c.z=2"]);
        assert!(
            err("a: {<<: 1}\n")
                .message()
                .contains("expected a mapping or list of mappings for merging, but found scalar")
        );
        assert!(
            err("a: &a [1]\nb: {<<: [*a]}\n")
                .message()
                .contains("expected a mapping for merging, but found sequence")
        );
    }

    #[test]
    fn inline_merge_sources_keep_tracked_keys() {
        // The merged key `a` of an inline source is an OriginTrackedValue, which Java's
        // equals never finds equal to the own key "a": both are kept, the later wins.
        let m = one("m: {a: 2, <<: {a: 1}}\n");
        assert_eq!(flat(&m), ["m.a=1"]);
        let m = one("m: {<<: {a: 1}, a: 2}\n");
        assert_eq!(flat(&m), ["m.a=2"]);
        // Inside a sequence such a key fails Spring's cast to String.
        let e = err("l:\n- {<<: {a: 1}}\n");
        assert_eq!(e.java_class(), "java.lang.ClassCastException");
    }

    // covers: config.yaml.010
    #[test]
    fn an_empty_sequence_is_a_value_an_empty_mapping_is_nothing() {
        let m = one("hapi.fhir.cors.allowed_origin: []\nhapi.fhir.partitioning: {}\n");
        assert_eq!(flat(&m), ["hapi.fhir.cors.allowed_origin="]);
        assert_eq!(
            origin(&m, "hapi.fhir.cors.allowed_origin"),
            "URL [file:./application.yaml] - 1:32"
        );
        // Whatever its tag.
        assert_eq!(flat(&one("a: !!omap []\n")), ["a="]);
    }

    // covers: config.yaml.011
    #[test]
    fn a_sequence_flattens_to_indexed_elements() {
        let m = one(
            "hapi:\n  fhir:\n    supported_resource_types: [Patient, Observation]\n    n:\n    - [a, []]\n    - {k: v}\n",
        );
        assert_eq!(
            flat(&m),
            [
                "hapi.fhir.supported_resource_types[0]=Patient",
                "hapi.fhir.supported_resource_types[1]=Observation",
                "hapi.fhir.n[0][0]=a",
                "hapi.fhir.n[0][1]=",
                "hapi.fhir.n[1].k=v"
            ]
        );
    }

    // covers: config.yaml.012
    #[test]
    fn non_string_keys_take_their_resolved_text() {
        let m = one(
            "hapi:\n  fhir:\n    implementationguides:\n      no:\n        name: x\n      1.5: {name: y}\n      ~: {name: z}\n",
        );
        assert_eq!(
            flat(&m),
            [
                "hapi.fhir.implementationguides[false].name=x",
                "hapi.fhir.implementationguides[1.5].name=y",
                "hapi.fhir.implementationguides[null].name=z"
            ]
        );
    }

    // covers: config.yaml.013
    #[test]
    fn bracketed_keys_keep_their_dots() {
        let m =
            one("hapi:\n  fhir:\n    implementationguides:\n      \"[a.b]\":\n        name: e\n");
        assert_eq!(flat(&m), ["hapi.fhir.implementationguides[a.b].name=e"]);
    }

    // covers: config.yaml.014
    #[test]
    fn block_scalars_fold_as_yaml_specifies() {
        let text = "hapi:\n  fhir:\n    logger:\n      format: >-\n        Path[${servletPath}] Source[${requestHeader.x-forwarded-for}]\n        Operation[${operationType} ${operationName} ${idOrResourceName}]\n        UA[${requestHeader.user-agent}] Params[${requestParameters}]\n        ResponseEncoding[${responseEncodingNoDefault}]\n";
        assert_eq!(
            value(&one(text), "hapi.fhir.logger.format"),
            JavaValue::String("Path[${servletPath}] Source[${requestHeader.x-forwarded-for}] Operation[${operationType} ${operationName} ${idOrResourceName}] UA[${requestHeader.user-agent}] Params[${requestParameters}] ResponseEncoding[${responseEncodingNoDefault}]".into())
        );
        assert_eq!(
            value(&one("a: |\n  x\n  y\n"), "a"),
            JavaValue::String("x\ny\n".into())
        );
    }

    // covers: config.yaml.015
    #[test]
    fn comments_have_no_effect() {
        let m = one(
            "hapi:\n  fhir:\n    # max_page_size: 200\n    default_page_size: 20 # comment\n#   server_address: http://hapi.fhir.org/baseR4\n",
        );
        assert_eq!(flat(&m), ["hapi.fhir.default_page_size=20"]);
    }

    // covers: config.yaml.015
    #[test]
    fn the_packaged_files_load_without_their_commented_examples() {
        let packaged = [
            include_str!("../../../../harness/config-roundtrip/packaged/application.yaml"),
            include_str!("../../../../harness/config-roundtrip/packaged/application-cds.yaml"),
            include_str!("../../../../harness/config-roundtrip/packaged/application-elastic.yaml"),
        ];
        for text in packaged {
            assert!(!docs(text).is_empty());
        }
        let app = docs(packaged[0]);
        for doc in &app {
            assert!(doc.get("hapi.fhir.max_page_size").is_none());
            assert!(doc.get("hapi.fhir.server_address").is_none());
        }
        assert!(
            app.iter()
                .any(|d| d.get("hapi.fhir.fhir_version").is_some())
        );
    }

    // covers: config.yaml.016
    #[test]
    fn a_syntax_error_fails_with_its_position() {
        let e = err(
            "hapi:\n  fhir:\n    server_address: http://x/fhir\n    upliftedRefchains_enabled: false\n    supported_resource_types: [${nope3}]\n",
        );
        assert_eq!(e.java_class(), "org.yaml.snakeyaml.parser.ParserException");
        assert_eq!(
            e.to_java_string(),
            "while parsing a flow sequence\n in 'reader', line 5, column 31:\n        supported_resource_types: [${nope3}]\n                                  ^\nexpected ',' or ']', but got {\n in 'reader', line 5, column 33:\n        supported_resource_types: [${nope3}]\n                                    ^\n"
        );
    }

    #[test]
    fn values_keep_their_java_types_and_origins() {
        let m = one(
            "a: 1\nb: 3000000000\nc: 1.5\nd: off\ne: x\nf: !!binary aGk=\ng: !!timestamp 2026-01-02\n",
        );
        assert_eq!(value(&m, "a"), JavaValue::Integer(1));
        assert_eq!(value(&m, "b"), JavaValue::Long(3_000_000_000));
        assert_eq!(value(&m, "c"), JavaValue::Double(1.5));
        assert_eq!(value(&m, "d"), JavaValue::Boolean(false));
        assert_eq!(value(&m, "e"), JavaValue::String("x".into()));
        assert!(matches!(value(&m, "f"), JavaValue::Bytes(_)));
        assert_eq!(
            value(&m, "g").to_java_string(),
            "Fri Jan 02 00:00:00 GMT 2026",
            "the image's default zone is GMT (config.yaml.024-e)"
        );
        assert_eq!(origin(&m, "e"), "URL [file:./application.yaml] - 5:4");
        assert_eq!(origin(&m, "f"), "URL [file:./application.yaml] - 6:4");
    }

    #[test]
    fn scalar_and_sequence_documents_are_the_document_property() {
        assert_eq!(flat(&one("hello\n")), ["document=hello"]);
        assert_eq!(flat(&one("- a\n- b\n")), ["document[0]=a", "document[1]=b"]);
    }

    #[test]
    fn sets_omaps_and_pairs() {
        assert_eq!(flat(&one("s: !!set {a, b}\n")), ["s[0]=a", "s[1]=b"]);
        assert_eq!(flat(&one("o: !!omap [x: 1, y: 2]\n")), ["o.x=1", "o.y=2"]);
        let m = one("p: !!pairs [x: 1]\n");
        assert!(matches!(value(&m, "p[0]"), JavaValue::ObjectArray(_)));
    }

    #[test]
    fn whitespace_paths_prefix_nothing() {
        assert_eq!(flat(&one("'': {a: 1}\n' ': [x]\n")), ["a=1", "[0]=x"]);
    }

    #[test]
    fn construction_failures() {
        assert_eq!(
            err("a: !foo x\n").to_java_string(),
            "could not determine a constructor for the tag !foo\n in 'reader', line 1, column 4:\n    a: !foo x\n       ^\n"
        );
        assert_eq!(
            err("a: !!int\n").message(),
            "while constructing an int\n in 'reader', line 1, column 4:\n    a: !!int\n       ^\nfound empty value\n in 'reader', line 1, column 4:\n    a: !!int\n       ^\n"
        );
        let e = err("a: !!int x\n");
        assert_eq!(e.java_class(), "java.lang.NumberFormatException");
        assert_eq!(
            err("a: &a [*a]\n").java_class(),
            "java.lang.StackOverflowError"
        );
        assert_eq!(
            err("a: !!seq x\n").java_class(),
            "java.lang.ClassCastException"
        );
    }

    #[test]
    fn refused_code_points_and_encodings() {
        let e = err("a: \u{1}\n");
        assert_eq!(e.java_class(), "org.yaml.snakeyaml.reader.ReaderException");
        assert_eq!(
            e.to_java_string(),
            "unacceptable code point '\u{1}' (0x1) special characters are not allowed\nin \"'reader'\", position 3"
        );
        let r = resource();
        let m = load(b"\xEF\xBB\xBFa: 1\n", &r).unwrap();
        assert_eq!(flat(&m[0]), ["a=1"]);
        assert_eq!(origin(&m[0], "a"), "URL [file:./application.yaml] - 1:4");
    }

    /// ADR 0007: only the event adapter names the parser crate, so its YAML 1.2 `Yaml`
    /// type cannot leak into resolution.
    #[test]
    fn only_the_event_adapter_names_the_parser() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(path);
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        walk(&src, &mut files);
        let crate_name = concat!("yaml", "_rust2");
        let naming: Vec<_> = files
            .iter()
            .filter(|f| std::fs::read_to_string(f).unwrap().contains(crate_name))
            .map(|f| {
                f.strip_prefix(&src)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(naming, ["yaml/events.rs"]);
    }

    #[test]
    fn put_semantics_across_spellings() {
        // Two spellings of one flattened name: the later value, the first position.
        let m = one("a.b: 1\nc: 2\na: {b: 3}\n");
        assert_eq!(flat(&m), ["a.b=3", "c=2"]);
        let v: &OriginTrackedValue = m.get("a.b").unwrap();
        assert_eq!(
            v.origin.as_ref().unwrap().to_string(),
            "URL [file:./application.yaml] - 3:8"
        );
    }
}
