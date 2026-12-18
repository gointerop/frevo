//! Unit tests of conversion: against a recording of Spring Boot 3.5.14's `Binder` on JDK 21
//! (`testdata/spring-conversions-3.5.14.tsv`), and against the `config-roundtrip` record
//! (`harness/config-roundtrip/hapi-8.12.0-results.json`) for every `config.coerce.*` case.

use std::sync::Arc;

use serde_json::{Value, json};

use super::*;
use crate::config_data::tests::hapi;
use crate::yaml;

static FHIR_VERSION: EnumType = EnumType {
    class: "ca.uhn.fhir.context.FhirVersionEnum",
    constants: &[
        "DSTU2",
        "DSTU2_HL7ORG",
        "DSTU2_1",
        "DSTU3",
        "R4",
        "R4B",
        "R5",
    ],
};
static PROFILE_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings$PROFILE_MODE",
    constants: &["ENFORCED", "DECLARED", "OPTIONAL", "TRUST", "OFF"],
};
static BUNDLE_TYPE: EnumType = EnumType {
    class: "org.hl7.fhir.r4.model.Bundle$BundleType",
    constants: &[
        "DOCUMENT",
        "MESSAGE",
        "TRANSACTION",
        "TRANSACTIONRESPONSE",
        "BATCH",
        "BATCHRESPONSE",
        "HISTORY",
        "SEARCHSET",
        "COLLECTION",
        "NULL",
    ],
};
static BINARY_STORAGE_MODE: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode",
    constants: &["DATABASE", "FILESYSTEM"],
};
static ERROR_SEVERITY: EnumType = EnumType {
    class: "org.cqframework.cql.cql2elm.CqlCompilerException$ErrorSeverity",
    constants: &["Info", "Warning", "Error"],
};
static CLIENT_ID_STRATEGY: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.api.config.JpaStorageSettings$ClientIdStrategyEnum",
    constants: &["NOT_ALLOWED", "ALPHANUMERIC", "ANY"],
};
static INSTALL_MODE: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.packages.PackageInstallationSpec$InstallModeEnum",
    constants: &["STORE_ONLY", "STORE_AND_INSTALL", "INSTALL_ONLY"],
};
static STRING: JavaType = JavaType::String;
static INTEGER: JavaType = JavaType::Integer;
static BUNDLE_TYPE_ELEMENT: JavaType = JavaType::Enum(&BUNDLE_TYPE);

fn java_type(name: &str) -> JavaType {
    match name {
        "java.lang.Boolean" => JavaType::Boolean,
        "boolean" => JavaType::PrimitiveBoolean,
        "java.lang.Integer" => JavaType::Integer,
        "int" => JavaType::PrimitiveInt,
        "java.lang.Long" => JavaType::Long,
        "long" => JavaType::PrimitiveLong,
        "java.lang.String" => JavaType::String,
        "byte[]" => JavaType::ByteArray,
        "java.time.Duration" => JavaType::Duration,
        "java.util.List<java.lang.String>" => JavaType::List(&STRING),
        "java.util.List<java.lang.Integer>" => JavaType::List(&INTEGER),
        "java.util.List<org.hl7.fhir.r4.model.Bundle$BundleType>" => {
            JavaType::List(&BUNDLE_TYPE_ELEMENT)
        }
        "java.util.Set<java.lang.String>" => JavaType::Set(&STRING),
        other => JavaType::Enum(
            [
                &FHIR_VERSION,
                &PROFILE_MODE,
                &BUNDLE_TYPE,
                &BINARY_STORAGE_MODE,
                &ERROR_SEVERITY,
            ]
            .into_iter()
            .find(|e| e.class == other)
            .unwrap_or_else(|| panic!("type {other}")),
        ),
    }
}

/// The recording's escapes: `\uXXXX`, `\n`, `\t` and `\\`.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).expect("hex")).expect("BMP"));
            }
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn java_value(kind: &str, v: &str) -> JavaValue {
    match kind {
        "string" => JavaValue::String(v.to_owned()),
        "int" => JavaValue::Integer(v.parse().expect("int")),
        "long" => JavaValue::Long(v.parse().expect("long")),
        "bigint" => JavaValue::BigInteger(v.to_owned()),
        "double" => JavaValue::Double(v.parse().expect("double")),
        "bool" => JavaValue::Boolean(v == "true"),
        "bytes" => JavaValue::Bytes(
            v.split(',')
                .filter(|p| !p.is_empty())
                .map(|p| p.parse::<i8>().expect("byte").to_ne_bytes()[0])
                .collect::<Vec<u8>>()
                .into(),
        ),
        "emptylist" => JavaValue::EmptyList,
        "emptymap" => JavaValue::EmptyMap,
        "date" => JavaValue::Date(v.parse().expect("millis")),
        other => panic!("kind {other}"),
    }
}

/// The probe's rendering of a bound value: `Class:toString` for a scalar, the name for an
/// enum, `Arrays.toString` for a `byte[]`, a collection's elements in brackets.
fn render(v: Option<&Converted>) -> String {
    let Some(v) = v else {
        return "null".into();
    };
    let elements = |items: &[Option<Converted>]| {
        let parts: Vec<String> = items.iter().map(|e| render(e.as_ref())).collect();
        format!("[{}]", parts.join(", "))
    };
    match v {
        Converted::String(s) => format!("String:{s}"),
        Converted::Boolean(b) => format!("Boolean:{b}"),
        Converted::Integer(i) => format!("Integer:{i}"),
        Converted::Long(l) => format!("Long:{l}"),
        Converted::Byte(b) => format!("Byte:{b}"),
        Converted::Bytes(b) => {
            let parts: Vec<String> = b.iter().map(ToString::to_string).collect();
            format!("[{}]", parts.join(", "))
        }
        Converted::Duration(d) => format!("Duration:{d}"),
        Converted::Enum(c) => (*c).to_owned(),
        Converted::List(items) | Converted::Set(items) => elements(items),
        Converted::Map(_) => "{}".into(),
    }
}

fn outcome(result: &Result<Option<Converted>, ConversionError>) -> String {
    match result {
        Ok(Some(v)) => format!("ok\t{}", render(Some(v))),
        Ok(None) => "unbound".into(),
        Err(e) => format!("fail\t{}\t{}", e.reason(), e.valid_values().join(",")),
    }
}

/// Every row of the recording: Spring's `Binder.bind("x", Bindable.of(type))` over a map
/// holding one value of a Java class, bound or not, or the failure analysis's reason and
/// valid values.
// covers: config.coerce.001, config.coerce.002, config.coerce.003, config.coerce.004
// covers: config.coerce.005, config.coerce.006, config.coerce.007, config.coerce.008
// covers: config.coerce.009, config.coerce.010, config.coerce.011, config.coerce.013
// covers: config.coerce.014, config.coerce.015, config.coerce.016, config.coerce.017
// covers: config.coerce.018, config.coerce.019, config.coerce.020, config.coerce.021
// covers: config.coerce.022, config.coerce.024, config.coerce.026, config.coerce.027
#[test]
fn conversions_agree_with_spring_boot() {
    let path = format!(
        "{}/src/convert/testdata/spring-conversions-3.5.14.tsv",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).expect("the recording");
    let mut rows = 0;
    let mut differ = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let fields: Vec<&str> = line.splitn(4, '\t').collect();
        let [ty, kind, value, want] = fields[..] else {
            panic!("row {line}");
        };
        let got = outcome(&convert(
            &java_value(kind, &unescape(value)),
            &java_type(ty),
        ));
        if got != unescape(want) {
            differ.push(format!(
                "{ty} {kind} {value:?}\n  want {}\n  got  {got}",
                unescape(want)
            ));
        }
        rows += 1;
    }
    assert!(rows > 400, "{rows} rows");
    assert!(
        differ.is_empty(),
        "{} of {rows} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}

/// The property type of a `config.coerce.*` key, by its last elements in uniform form.
fn property_type(key: &str) -> JavaType {
    static LIST_OF_STRING: JavaType = JavaType::List(&STRING);
    static SET_OF_STRING: JavaType = JavaType::Set(&STRING);
    let uniform: String = key
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !matches!(c, '-' | '_'))
        .collect();
    let uniform = uniform.split('[').next().expect("a name");
    let table: [(&str, JavaType); 29] = [
        // config.coerce.028, .031: the setter's parameter type, primitive or wrapper
        ("hapi.fhir.deleteenabled", JavaType::PrimitiveBoolean),
        ("hapi.fhir.cdshooks.enabled", JavaType::PrimitiveBoolean),
        (
            "hapi.fhir.cr.cql.compiler.verifyonly",
            JavaType::PrimitiveBoolean,
        ),
        (
            "terminologyserverclientsettings.maxretrycount",
            JavaType::PrimitiveInt,
        ),
        (
            "terminologyserverclientsettings.retryintervalmillis",
            JavaType::PrimitiveLong,
        ),
        ("storeresourceinluceneindexenabled", JavaType::Boolean),
        (
            "markresourcesforreindexinguponsearchparameterchange",
            JavaType::Boolean,
        ),
        ("hapi.fhir.cr.cql.useembeddedlibraries", JavaType::Boolean),
        ("fetchdependencies", JavaType::PrimitiveBoolean),
        // config.coerce.034, .035: PackageInstallationSpec.packageContents
        ("packagecontents", JavaType::ByteArray),
        // config.coerce.029, .036: ElasticsearchProperties.connectionTimeout
        ("spring.elasticsearch.connectiontimeout", JavaType::Duration),
        ("graphqlenabled", JavaType::Boolean),
        ("etagsupportenabled", JavaType::Boolean),
        ("defaultpagesize", JavaType::Integer),
        ("maxbinarysize", JavaType::Integer),
        ("retaincachedsearchesmins", JavaType::Long),
        ("email.port", JavaType::Integer),
        ("email.username", JavaType::String),
        ("mdmrulesjsonlocation", JavaType::String),
        ("serveraddress", JavaType::String),
        ("fhirversion", JavaType::Enum(&FHIR_VERSION)),
        ("installmode", JavaType::Enum(&INSTALL_MODE)),
        ("profilemode", JavaType::Enum(&PROFILE_MODE)),
        ("searchprefetchthresholds", JavaType::List(&INTEGER)),
        ("allowedbundletypes", JavaType::List(&BUNDLE_TYPE_ELEMENT)),
        ("additionalresourcefolders", SET_OF_STRING),
        ("binarystoragemode", JavaType::Enum(&BINARY_STORAGE_MODE)),
        ("clientidstrategy", JavaType::Enum(&CLIENT_ID_STRATEGY)),
        ("supportedresourcetypes", LIST_OF_STRING),
    ];
    if uniform.starts_with("hapi.fhir.cors.") {
        return LIST_OF_STRING;
    }
    table
        .iter()
        .find(|(suffix, _)| uniform.ends_with(suffix))
        .map(|(_, t)| *t)
        .unwrap_or_else(|| panic!("no type for {key}"))
}

/// The bound value at the canonical `path` in HAPI's document: the longest bean prefix,
/// then the remaining elements (a map key as written).
fn document_value<'a>(document: &'a Value, path: &str) -> &'a Value {
    let properties = document["properties"].as_object().expect("properties");
    let prefix = properties
        .keys()
        .filter(|p| path.starts_with(&format!("{p}.")))
        .max_by_key(|p| p.len())
        .expect("a bean prefix");
    let mut v = &properties[prefix];
    for element in path[prefix.len() + 1..].split('.') {
        v = &v[element];
    }
    v
}

/// The canonical path of a key HAPI binds, for the keys of the coerce cases.
fn canonical(key: &str) -> String {
    let key = key.split('[').next().expect("a name");
    key.split('.')
        .map(|e| match e {
            "implementationguides" => "implementation-guides".to_owned(),
            "x" => "x".to_owned(),
            "installMode" => "install-mode".to_owned(),
            other => other.replace('_', "-"),
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn to_json(v: &Converted) -> Value {
    match v {
        Converted::String(s) => json!(s),
        Converted::Boolean(b) => json!(b),
        Converted::Integer(i) => json!(i),
        Converted::Long(l) => json!(l),
        Converted::Byte(b) => json!(b),
        Converted::Bytes(b) => json!(b),
        Converted::Duration(d) => json!(d.to_string()),
        Converted::Enum(c) => json!(c),
        Converted::List(items) | Converted::Set(items) => Value::Array(
            items
                .iter()
                .map(|e| e.as_ref().map_or(Value::Null, to_json))
                .collect(),
        ),
        Converted::Map(_) => json!({}),
    }
}

/// The class defaults the coerce cases keep (keys.md section 1).
fn class_default(path: &str) -> Value {
    match path {
        "hapi.fhir.etag-support-enabled" => json!(true),
        "hapi.fhir.default-page-size" => json!(20),
        "hapi.fhir.max-binary-size" => Value::Null,
        "hapi.fhir.subscription.email.port" => json!(25),
        "hapi.fhir.fhir-version" => json!("R4"),
        "hapi.fhir.graphql-enabled" => json!(false),
        "hapi.fhir.client-id-strategy" => json!("ALPHANUMERIC"),
        "hapi.fhir.store-resource-in-lucene-index-enabled" => json!(false),
        "hapi.fhir.cr.cql.use-embedded-libraries" => json!(true),
        other => panic!("no default for {other}"),
    }
}

/// Every `config.coerce.*` case of the record: the case's `application.yaml` loaded, each
/// property (a YAML sequence as the array of its elements) converted to the property's
/// type and compared with HAPI's bound value, or with the `Reason:` line and the valid
/// values of HAPI's failure.
// covers: config.coerce.001, config.coerce.002, config.coerce.003, config.coerce.004
// covers: config.coerce.005, config.coerce.006, config.coerce.007, config.coerce.008
// covers: config.coerce.009, config.coerce.010, config.coerce.011, config.coerce.012
// covers: config.coerce.013, config.coerce.014, config.coerce.015, config.coerce.016
// covers: config.coerce.017, config.coerce.018, config.coerce.019, config.coerce.020
// covers: config.coerce.021, config.coerce.022, config.coerce.023, config.coerce.024
// covers: config.coerce.025, config.coerce.026, config.coerce.027, config.coerce.028
// covers: config.coerce.029, config.coerce.030, config.coerce.031, config.coerce.032
// covers: config.coerce.033, config.coerce.034, config.coerce.035, config.coerce.036
// covers: config.coerce.037
#[test]
fn coerce_cases_agree_with_hapi() {
    let cases = crate::config_data::tests::record()["cases"]
        .as_object()
        .expect("cases");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../harness/config-roundtrip/cases");
    let mut checked = 0;
    for id in cases.keys().filter(|k| k.starts_with("config.coerce.")) {
        // The case's application.yaml, or, for the cases that have none (config.coerce.028-f,
        // .037 to .037-d), its SPRING_APPLICATION_JSON flattened as Spring flattens it.
        let file = dir.join(id).join("files/application.yaml");
        let entries: Vec<(String, JavaValue)> = match std::fs::read_to_string(&file) {
            Ok(text) => yaml::load_str(&text, &Arc::from("application.yaml"))
                .expect("YAML")
                .iter()
                .flat_map(|d| d.iter())
                .map(|(name, v)| (name.to_owned(), v.value.clone()))
                .collect(),
            Err(_) => {
                let env = std::fs::read_to_string(dir.join(id).join("env")).expect("env");
                let json = env
                    .lines()
                    .find_map(|l| l.strip_prefix("SPRING_APPLICATION_JSON="))
                    .unwrap_or_else(|| panic!("{id}: no application.yaml and no JSON"));
                crate::sources::json::process(json)
                    .expect("JSON")
                    .expect("entries")
                    .into_iter()
                    .map(|(name, v)| (name, v.expect("no JSON null in a coerce case")))
                    .collect()
            }
        };
        // Group indexed elements under their property, in order.
        let mut properties: Vec<(String, Vec<JavaValue>, bool)> = Vec::new();
        for (name, v) in entries {
            let (base, indexed) = match name.find('[') {
                Some(i) => (name[..i].to_owned(), true),
                None => (name.clone(), false),
            };
            match properties.iter_mut().find(|(n, _, _)| *n == base) {
                Some((_, values, _)) => values.push(v),
                None => properties.push((base, vec![v], indexed)),
            }
        }
        let record = hapi(id);
        for (key, values, indexed) in properties {
            let ty = property_type(&key);
            let value = if indexed {
                JavaValue::ObjectArray(values)
            } else {
                values.into_iter().next().expect("a value")
            };
            let path = canonical(&key);
            let result = convert(&value, &ty);
            if record["exit"] == 0 && path.starts_with("spring.elasticsearch.") {
                // HAPI's document has no spring.elasticsearch bean (config.dump.002), so the
                // bound Duration is not recorded; HAPI starts, so the conversion succeeds
                // (config.coerce.036-h).
                assert!(
                    result.is_ok(),
                    "{id} {key}: {:?}",
                    result.err().map(|e| e.reason())
                );
            } else if record["exit"] == 0 {
                let want = document_value(&record["document"], &path);
                let got = match &result {
                    Ok(Some(v)) => to_json(v),
                    Ok(None) => class_default(&path),
                    Err(e) => panic!("{id} {key}: {}", e.reason()),
                };
                assert_eq!(&got, want, "{id} {key}");
            } else {
                let lines: Vec<&str> = record["config_lines"]
                    .as_array()
                    .expect("lines")
                    .iter()
                    .map(|l| l.as_str().expect("a line"))
                    .collect();
                let reason = lines
                    .iter()
                    .find_map(|l| l.strip_prefix("    Reason: "))
                    .expect("a reason");
                let e = result.expect_err(id);
                assert_eq!(e.reason(), reason, "{id}");
                let valid: Vec<&str> = lines
                    .iter()
                    .skip_while(|l| !l.ends_with("The following values are valid:"))
                    .skip(1)
                    .filter_map(|l| l.strip_prefix("    "))
                    .collect();
                assert_eq!(e.valid_values(), valid, "{id}");
            }
            checked += 1;
        }
    }
    assert!(checked >= 86, "{checked} properties");
}

// covers: config.coerce.018, config.coerce.027
#[test]
fn enum_failures_name_the_canonical_class_and_list_the_constants() {
    let e = convert(
        &JavaValue::Integer(7),
        &JavaType::Enum(&BINARY_STORAGE_MODE),
    )
    .unwrap_err();
    assert_eq!(
        e.reason(),
        "failed to convert java.lang.Integer to ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode \
         (caused by java.lang.ArrayIndexOutOfBoundsException: Index 7 out of bounds for length 2)"
    );
    assert_eq!(e.valid_values(), ["DATABASE", "FILESYSTEM"]);
    assert_eq!(ERROR_SEVERITY.valid_values(), ["Error", "Info", "Warning"]);
    let e = convert(&JavaValue::Long(1), &JavaType::Enum(&FHIR_VERSION)).unwrap_err();
    assert!(e.is_converter_not_found());
    assert!(e.valid_values().is_empty());
}

#[test]
fn type_names_print_as_spring_prints_them() {
    static MAP_OF_STRING: JavaType = JavaType::Map(&STRING);
    assert_eq!(
        JavaType::List(&STRING).to_string(),
        "java.util.List<java.lang.String>"
    );
    assert_eq!(
        MAP_OF_STRING.to_string(),
        "java.util.Map<java.lang.String, java.lang.String>"
    );
    assert_eq!(JavaType::PrimitiveInt.to_string(), "int");
    assert_eq!(JavaType::ByteArray.to_string(), "byte[]");
}
