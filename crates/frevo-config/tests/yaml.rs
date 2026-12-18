//! config.yaml: YAML documents, SnakeYAML 2.4 resolution and Spring's flattening.

mod common;

use common::parity;
use serde_json::{Value, json};

fn srt(id: &str) -> Value {
    parity(id).get("hapi.fhir.supported-resource-types")
}

// covers: config.yaml.001
#[test]
fn nested_mappings_and_dotted_keys_are_equivalent() {
    for id in ["config.yaml.001", "config.yaml.001-b", "config.yaml.001-c"] {
        parity(id).expect("hapi.fhir.default-page-size", json!(3));
    }
}

// covers: config.yaml.002
#[test]
fn multiple_documents_in_one_file_apply_in_order() {
    parity("config.yaml.002").expect("hapi.fhir.default-page-size", json!(2));
}

// covers: config.yaml.003
#[test]
fn a_duplicate_key_in_one_mapping_fails_to_start() {
    // Finding O-5 (tasks/blockers.md): HAPI's exception line is the SnakeYAML message
    // without the `org.yaml.snakeyaml.constructor.DuplicateKeyException: ` prefix the
    // scenario quotes; the test follows the record.
    parity("config.yaml.003").expect_run_failed(&[
        "while constructing a mapping",
        " in 'reader', line 3, column 5:",
        "        default_page_size: 3",
        "found duplicate key default_page_size",
        " in 'reader', line 4, column 5:",
        "        default_page_size: 4",
    ]);
}

// covers: config.yaml.004
#[test]
fn yaml_1_1_booleans() {
    let expected: Vec<&str> =
        "true True TRUE false False FALSE yes Yes YES no No NO on On ON off Off OFF"
            .split(' ')
            .map(|b| {
                if [
                    "true", "True", "TRUE", "yes", "Yes", "YES", "on", "On", "ON",
                ]
                .contains(&b)
                {
                    "true"
                } else {
                    "false"
                }
            })
            .collect();
    assert_eq!(srt("config.yaml.004"), json!(expected));
    assert_eq!(srt("config.yaml.004-b"), json!(["y", "Y", "n", "tRUE"]));
}

// covers: config.yaml.005
#[test]
fn yaml_1_1_integers() {
    assert_eq!(
        srt("config.yaml.005"),
        json!(["31", "8", "511", "5", "1000", "685230", "09", "0o17"])
    );
}

// covers: config.yaml.006
#[test]
fn yaml_1_1_floats_render_as_java_doubles() {
    assert_eq!(
        srt("config.yaml.006"),
        json!([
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
        ])
    );
}

// covers: config.yaml.007
#[test]
fn timestamps_quoted_scalars_and_str_tags_stay_text() {
    parity("config.yaml.007")
        .expect("hapi.fhir.server-address", json!("2026-01-02"))
        .expect(
            "hapi.fhir.custom-content-path",
            json!("2026-01-02T10:00:00Z"),
        )
        .expect("hapi.fhir.mdm-rules-json-location", json!("010"))
        .expect("hapi.fhir.app-content-path", json!("yes"))
        .expect("hapi.fhir.logger.name", json!("010"));
}

// covers: config.yaml.008
#[test]
fn null_tilde_and_an_absent_value_are_the_empty_string() {
    let r = parity("config.yaml.008");
    for p in [
        "hapi.fhir.server-address",
        "hapi.fhir.custom-content-path",
        "hapi.fhir.mdm-rules-json-location",
        "hapi.fhir.binary-storage-filesystem-base-directory",
        "hapi.fhir.logger.name",
    ] {
        r.expect(p, json!(""));
    }
}

// covers: config.yaml.009
#[test]
fn anchors_aliases_and_merge_keys() {
    parity("config.yaml.009")
        .expect("hapi.fhir.default-page-size", json!(5))
        .expect("hapi.fhir.max-page-size", json!(9));
}

// covers: config.yaml.010
#[test]
fn an_empty_sequence_is_a_value_an_empty_mapping_is_nothing() {
    parity("config.yaml.010")
        .expect("hapi.fhir.cors.allowed-origin", json!([]))
        .expect("hapi.fhir.partitioning", Value::Null);
}

// covers: config.yaml.011
#[test]
fn a_sequence_flattens_to_indexed_elements() {
    parity("config.yaml.011").expect(
        "hapi.fhir.supported-resource-types",
        json!(["Patient", "Observation"]),
    );
}

// covers: config.yaml.012
#[test]
fn non_string_mapping_keys_take_their_resolved_text() {
    let r = parity("config.yaml.012");
    let igs = r.get("hapi.fhir.implementation-guides");
    assert_eq!(
        igs.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["false"]
    );
    r.expect("hapi.fhir.implementation-guides.false.name", json!("x"));
}

// covers: config.yaml.013
#[test]
fn bracketed_keys_keep_their_dots() {
    parity("config.yaml.013").expect("hapi.fhir.implementation-guides[a.b].name", json!("e"));
}

// covers: config.yaml.014
#[test]
fn block_scalars_fold_as_yaml_specifies() {
    parity("config.yaml.014").expect(
        "hapi.fhir.logger.format",
        json!("Path[${servletPath}] Source[${requestHeader.x-forwarded-for}] Operation[${operationType} ${operationName} ${idOrResourceName}] UA[${requestHeader.user-agent}] Params[${requestParameters}] ResponseEncoding[${responseEncodingNoDefault}]"),
    );
}

// covers: config.yaml.015
#[test]
fn commented_examples_in_the_packaged_file_have_no_effect() {
    let r = parity("config.source.002");
    r.expect("hapi.fhir.max-page-size", json!(2147483647))
        .expect("hapi.fhir.server-address", Value::Null);
}

// covers: config.yaml.016
#[test]
fn a_yaml_syntax_error_fails_to_start_with_its_position() {
    // Finding O-5: no exception class prefix on the first line in HAPI's output.
    parity("config.yaml.016").expect_run_failed(&[
        "while parsing a flow sequence",
        " in 'reader', line 5, column 31:",
        "        supported_resource_types: [${nope3}]",
        "expected ',' or ']', but got {",
        " in 'reader', line 5, column 33:",
    ]);
}

const SERVER: &str = "hapi.fhir.server-address";

// covers: config.yaml.017
// DEV-0038: SnakeYAML breaks lines at U+0085, U+2028 and U+2029 and cuts an error snippet at its
// 1023-character reader window; Frevo scans the three characters by YAML 1.2's rules and cuts
// the snippet only by the 75-character rule.
#[test]
fn residual_differences_from_snakeyamls_scanner() {
    for (id, ch) in [
        ("config.yaml.017", '\u{85}'),
        ("config.yaml.017-b", '\u{2028}'),
        ("config.yaml.017-c", '\u{2029}'),
    ] {
        let want = format!("a{ch}b");
        common::run(id).expect(SERVER, json!(want));
        // SnakeYAML breaks the line, so `b` is a key without `:` (DEV-0038 evidence)
        let h = common::hapi(id);
        assert_eq!(h["exit"], json!(1), "{id}: HAPI fails (DEV-0038 evidence)");
        assert!(
            common::recorded_lines(id, "config_lines")
                .iter()
                .any(|l| l == "could not find expected ':'"),
            "{id}: DEV-0038 evidence"
        );
    }
    // a syntax error past the reader window: the same failure, the snippet cut by 75 characters
    let r = common::run("config.yaml.017-d");
    r.expect_failure();
    let theirs = recorded_chain("config.yaml.017-d");
    let ours = r.chain();
    // the snippet lines are indented; SnakeYAML's window cut leaves an empty one (DEV-0038)
    let not_snippet = |v: &[String]| -> Vec<String> {
        v.iter()
            .filter(|l| !l.starts_with("    ") && !l.is_empty())
            .cloned()
            .collect()
    };
    assert_eq!(
        not_snippet(&ours),
        not_snippet(&theirs),
        "the context, problem and mark lines are HAPI's"
    );
    let snippet: Vec<&String> = ours.iter().filter(|l| l.starts_with("    ")).collect();
    assert!(!snippet.is_empty(), "the snippet is printed: {ours:#?}");
    for l in snippet {
        assert!(
            l.chars().count() <= 4 + 75,
            "a snippet line is cut by the 75-character rule: {l:?}"
        );
    }
}

/// The exception lines of a recorded run-failed output (after `Application run failed` and
/// its blank line).
fn recorded_chain(id: &str) -> Vec<String> {
    let lines = common::recorded_lines(id, "config_lines");
    let at = lines
        .iter()
        .position(|l| l.ends_with(": Application run failed"))
        .unwrap_or_else(|| panic!("{id}: the record has no run-failed output"));
    lines[at + 2..].to_vec()
}

const TAB_PROBLEM: &str =
    "found character '\\t(TAB)' that cannot start any token. (Do not use \\t(TAB) for indentation)";

// covers: config.yaml.018
#[test]
fn a_tab_where_snakeyaml_looks_for_the_next_token_is_refused() {
    parity("config.yaml.018").expect_run_failed(&[
        "while scanning for the next token",
        TAB_PROBLEM,
        " in 'reader', line 1, column 1:",
    ]);
    for id in [
        "config.yaml.018-b",
        "config.yaml.018-c",
        "config.yaml.018-d",
        "config.yaml.018-e",
        "config.yaml.018-f",
    ] {
        parity(id).expect_run_failed(&["while scanning for the next token", TAB_PROBLEM]);
    }
    // inside or after a plain scalar, inside a quoted scalar, in a comment, in a block scalar
    parity("config.yaml.018-g").expect(SERVER, json!("a\tb"));
    parity("config.yaml.018-h").expect(SERVER, json!("a\tb"));
    parity("config.yaml.018-i").expect("hapi.fhir.default-page-size", json!(3));
    parity("config.yaml.018-j").expect(SERVER, json!("a\tb\n"));
}

// covers: config.yaml.019
#[test]
fn a_comment_directly_after_a_quoted_scalar_is_accepted() {
    for id in ["config.yaml.019", "config.yaml.019-b"] {
        parity(id).expect(SERVER, json!("a"));
    }
}

// covers: config.yaml.020
#[test]
fn the_escape_slash_is_refused() {
    parity("config.yaml.020").expect_run_failed(&[
        "while scanning a double-quoted scalar",
        " in 'reader', line 1, column 27:",
        "found unknown escape character /(47)",
        " in 'reader', line 1, column 30:",
    ]);
    // a tab after the backslash, which YAML 1.2 accepts, with a literal tab in the message
    parity("config.yaml.020-b").expect_run_failed(&[
        "while scanning a double-quoted scalar",
        " in 'reader', line 1, column 27:",
        "found unknown escape character \t(9)",
        " in 'reader', line 1, column 30:",
    ]);
}

// covers: config.yaml.021
#[test]
fn keys_of_an_inline_merge_source_are_origin_tracked() {
    parity("config.yaml.021").expect("hapi.fhir.default-page-size", json!(1));
    parity("config.yaml.021-b").expect("hapi.fhir.default-page-size", json!(2));
    // with aliases: own keys win over merged ones, earlier sources over later ones
    parity("config.yaml.021-c").expect("hapi.fhir.default-page-size", json!(2));
    parity("config.yaml.021-d").expect("hapi.fhir.max-page-size", json!(1));
    parity("config.yaml.021-e").expect_run_failed(&[
        "expected a mapping or list of mappings for merging, but found scalar",
    ]);
    parity("config.yaml.021-f")
        .expect_run_failed(&["expected a mapping for merging, but found sequence"]);
}

// covers: config.yaml.022
#[test]
fn a_mapping_inside_a_sequence_needs_text_keys() {
    // the exact JVM texts (the module clause) are the record's: parity compares them
    for (id, class) in [
        ("config.yaml.022", "java.lang.Integer"),
        ("config.yaml.022-b", "java.lang.Boolean"),
    ] {
        parity(id).expect_chain_line_starting(&format!(
            "java.lang.ClassCastException: class {class} cannot be cast to class java.lang.String"
        ));
    }
    parity("config.yaml.022-c").expect_chain_line_starting("java.lang.ClassCastException: class ");
    parity("config.yaml.022-d").expect_chain_line_starting("java.lang.NullPointerException");
}

// covers: config.yaml.023
#[test]
fn empty_and_whitespace_only_keys_contribute_no_prefix() {
    for id in ["config.yaml.023", "config.yaml.023-b"] {
        parity(id).expect("hapi.fhir.max-page-size", json!(3));
    }
}

// covers: config.yaml.024
#[test]
fn explicit_tags() {
    // !!binary as text: its signed bytes joined with commas (config.coerce.037)
    parity("config.yaml.024").expect(SERVER, json!("65,66,67"));
    parity("config.yaml.024-b");
    parity("config.yaml.024-c")
        .expect("hapi.fhir.default-page-size", json!(3))
        .expect("hapi.fhir.max-page-size", json!(4));
    parity("config.yaml.024-d").expect("hapi.fhir.default-page-size", json!(3));
    // !!timestamp as text: Date.toString() in the image's time zone
    parity("config.yaml.024-e").expect(SERVER, json!("Sat Dec 15 02:59:43 GMT 2001"));
    parity("config.yaml.024-f").expect_failure();
    parity("config.yaml.024-g")
        .expect_run_failed(&["could not determine a constructor for the tag !foo"]);
    parity("config.yaml.024-h")
        .expect_run_failed(&["Global tag is not allowed: tag:yaml.org,2002:foo"]);
    // the non-specific tag ! resolves implicitly, even when quoted
    assert_eq!(srt("config.yaml.024-i"), json!(["8", "8"]));
}

// covers: config.yaml.025
#[test]
fn nesting_deeper_than_50_fails() {
    parity("config.yaml.025");
    parity("config.yaml.025-c");
    for id in ["config.yaml.025-b", "config.yaml.025-d"] {
        let r = parity(id);
        r.expect_failure();
        assert!(
            r.chain()
                .iter()
                .any(|l| l.ends_with("Nesting Depth exceeded max 50")),
            "{id}: the exception message: {:#?}",
            r.chain()
        );
    }
}
