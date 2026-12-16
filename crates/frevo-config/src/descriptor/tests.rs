//! Unit tests of the descriptor tables, against the bean-property schema of the pinned
//! image's classes (`harness/config-roundtrip/schema.tsv`, printed by `Schema.java` from the
//! image's own `WEB-INF/classes` and `WEB-INF/lib`) and against the `config-roundtrip`
//! record (`harness/config-roundtrip/hapi-8.12.0-results.json`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Map, Value, json};

use super::app_properties::{
    APP_PROPERTIES, CORS, ELASTICSEARCH, EMAIL, PARTITIONING, REMOTE_SYSTEM, TESTER,
};
use super::*;
use crate::config_data::tests::hapi;
use crate::convert::EnumType;

/// One schema row: the type as `Type.getTypeName()` prints the getter's return type,
/// `setter` or `no-setter`, and an enum's constants as `Arrays.toString` prints them.
type Row = (String, &'static str, String);

fn schema() -> BTreeMap<String, (String, String, String)> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harness/config-roundtrip/schema.tsv");
    let text = std::fs::read_to_string(path).expect("schema.tsv");
    let mut rows = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut cols = line.trim_end_matches('\r').split('\t');
        let key = cols.next().expect("path").to_owned();
        let row = (
            cols.next().expect("type").to_owned(),
            cols.next().expect("setter").to_owned(),
            cols.next().unwrap_or("").to_owned(),
        );
        // `Partitioning` has an `is` and a `get` getter of one property: two equal rows.
        if let Some(previous) = rows.insert(key.clone(), row.clone()) {
            assert_eq!(previous, row, "two different schema rows for {key}");
        }
    }
    rows
}

fn enum_of(ty: JavaType) -> Option<&'static EnumType> {
    match ty {
        JavaType::Enum(e) => Some(e),
        JavaType::List(t) | JavaType::Set(t) | JavaType::Map(t) => match *t {
            JavaType::Enum(e) => Some(e),
            _ => None,
        },
        _ => None,
    }
}

/// The rows `Schema.java` prints for a bean: every property with a getter, its nested beans
/// and the values of its maps of beans (`<key>`).
fn walk(prefix: &str, bean: &BeanDescriptor, out: &mut BTreeMap<String, Row>) {
    for p in bean.properties {
        if p.access == Access::SetterOnly {
            continue;
        }
        let path = format!("{prefix}.{}", p.name);
        let setter = if p.access == Access::GetterAndSetter {
            "setter"
        } else {
            "no-setter"
        };
        let constants = enum_of(p.ty)
            .map(|e| format!("[{}]", e.constants.join(", ")))
            .unwrap_or_default();
        out.insert(path.clone(), (p.ty.to_string(), setter, constants));
        match p.ty {
            JavaType::Bean(b) => walk(&path, b, out),
            JavaType::Map(&JavaType::Bean(b)) => walk(&format!("{path}.<key>"), b, out),
            _ => {}
        }
    }
}

/// Whether a schema path is `AppProperties`' own: not `CdsHooksProperties`' or
/// `CrProperties`', and not `PackageInstallationSpec`'s (task 16).
fn app_properties_path(path: &str) -> bool {
    path.starts_with("hapi.fhir.")
        && !path.starts_with("hapi.fhir.cr.")
        && !path.starts_with("hapi.fhir.cdshooks.")
        && !path.starts_with("hapi.fhir.implementation-guides.<key>.")
}

// covers: config.key.001, config.key.002
#[test]
fn app_properties_agrees_with_the_image_schema() {
    let schema: BTreeMap<_, _> = schema()
        .into_iter()
        .filter(|(k, _)| app_properties_path(k))
        .collect();
    let mut ours = BTreeMap::new();
    walk("hapi.fhir", &APP_PROPERTIES, &mut ours);
    ours.retain(|k, _| app_properties_path(k));

    let theirs: BTreeSet<_> = schema.keys().collect();
    let mine: BTreeSet<_> = ours.keys().collect();
    assert_eq!(
        mine.difference(&theirs).collect::<Vec<_>>(),
        Vec::<&&String>::new(),
        "properties the image does not have"
    );
    assert_eq!(
        theirs.difference(&mine).collect::<Vec<_>>(),
        Vec::<&&String>::new(),
        "properties the tables miss"
    );

    let mut type_differs = Vec::new();
    for (path, (ty, setter, constants)) in &ours {
        let (s_ty, s_setter, s_constants) = &schema[path];
        assert_eq!(setter, s_setter, "{path}: setter");
        assert_eq!(constants, s_constants, "{path}: enum constants");
        if ty != s_ty {
            type_differs.push((path.as_str(), ty.as_str(), s_ty.as_str()));
        }
    }
    // The schema prints the getter's return type; the binder uses the setter's parameter.
    // These two getters return `boolean` while their setters take `Boolean`.
    assert_eq!(
        type_differs,
        [
            (
                "hapi.fhir.mark-resources-for-reindexing-upon-search-parameter-change",
                "java.lang.Boolean",
                "boolean"
            ),
            (
                "hapi.fhir.store-resource-in-lucene-index-enabled",
                "java.lang.Boolean",
                "boolean"
            ),
        ]
    );
}

fn default_value(p: &PropertyDescriptor) -> Value {
    match p.default {
        ClassDefault::Null => Value::Null,
        ClassDefault::Boolean(b) => json!(b),
        ClassDefault::Integer(i) => json!(i),
        ClassDefault::Long(l) => json!(l),
        ClassDefault::String(s) | ClassDefault::Enum(s) => json!(s),
        ClassDefault::DurationMillis(ms) => panic!("{}: no Duration here ({ms})", p.name),
        ClassDefault::Strings(elements) => {
            let mut elements = elements.to_vec();
            // The document sorts sets (config.dump.004).
            if matches!(p.ty, JavaType::Set(_)) {
                elements.sort_unstable();
            }
            json!(elements)
        }
        ClassDefault::EmptyMap => json!({}),
        ClassDefault::NewBean => match p.ty {
            JavaType::Bean(b) => defaults(b),
            other => panic!("{}: a new instance of {other}", p.name),
        },
    }
}

/// The effective-configuration document of a new instance (config.dump.002).
fn defaults(bean: &BeanDescriptor) -> Value {
    let mut out = Map::new();
    for (name, p) in bean.reported() {
        assert!(
            out.insert(name.to_owned(), default_value(p)).is_none(),
            "{}: {name} reported twice",
            bean.class
        );
    }
    Value::Object(out)
}

fn hapi_fhir(case: &str) -> &'static Value {
    let case = hapi(case);
    assert_eq!(case["exit"], json!(0), "the recorded case starts");
    &case["document"]["properties"]["hapi.fhir"]
}

// covers: config.key.001
#[test]
fn app_properties_class_defaults_are_hapis() {
    // `--spring.config.location=optional:file:./none.yaml --hapi.fhir.fhir_version=R4`:
    // nothing binds but the version, which is its class default.
    assert_eq!(defaults(&APP_PROPERTIES), *hapi_fhir("config.key.001-v"));
}

// covers: config.key.002
#[test]
fn nested_class_defaults_are_hapis() {
    // Each object created by one key beneath it; where that key's value is not the class
    // default, the member is left out of the comparison.
    let doc = hapi_fhir("config.key.002");
    let cases: [(&BeanDescriptor, &Value, Option<&str>); 6] = [
        (&CORS, &doc["cors"], None),
        (&PARTITIONING, &doc["partitioning"], None),
        (&ELASTICSEARCH, &doc["elasticsearch"], None),
        (&EMAIL, &doc["subscription"]["email"], Some("host")),
        (&TESTER, &doc["tester"]["t"], Some("name")),
        (
            &REMOTE_SYSTEM,
            &doc["remote-terminology-service"]["r"],
            Some("url"),
        ),
    ];
    for (bean, recorded, set) in cases {
        let mut expected = defaults(bean);
        let mut recorded = recorded.clone();
        if let Some(key) = set {
            let bound = recorded.as_object_mut().expect("an object").remove(key);
            assert!(bound.is_some_and(|v| v.is_string()), "{key} was bound");
            expected.as_object_mut().expect("an object").remove(key);
        }
        assert_eq!(expected, recorded, "{}", bean.class);
    }
}

fn beans() -> Vec<&'static BeanDescriptor> {
    fn add(bean: &'static BeanDescriptor, out: &mut Vec<&'static BeanDescriptor>) {
        if out.iter().any(|b| std::ptr::eq(*b, bean)) {
            return;
        }
        out.push(bean);
        for p in bean.properties {
            match p.ty {
                JavaType::Bean(b) | JavaType::Map(&JavaType::Bean(b)) => add(b, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    add(&APP_PROPERTIES, &mut out);
    out
}

#[test]
fn every_default_fits_its_type() {
    for bean in beans() {
        let mut names = BTreeSet::new();
        for p in bean.properties {
            assert!(names.insert(p.name), "{}: {} twice", bean.class, p.name);
            let fits = match (p.default, p.ty) {
                (ClassDefault::Null, ty) => !ty.is_primitive(),
                (ClassDefault::Boolean(_), JavaType::Boolean | JavaType::PrimitiveBoolean)
                | (ClassDefault::Integer(_), JavaType::Integer | JavaType::PrimitiveInt)
                | (ClassDefault::Long(_), JavaType::Long | JavaType::PrimitiveLong)
                | (ClassDefault::String(_), JavaType::String)
                | (ClassDefault::DurationMillis(_), JavaType::Duration)
                | (ClassDefault::EmptyMap, JavaType::Map(_))
                | (ClassDefault::NewBean, JavaType::Bean(_)) => true,
                (ClassDefault::Enum(c), JavaType::Enum(e)) => e.constants.contains(&c),
                (ClassDefault::Strings(elements), JavaType::List(t) | JavaType::Set(t)) => {
                    elements.is_empty() || *t == JavaType::String
                }
                _ => false,
            };
            assert!(
                fits,
                "{}: {} = {:?} for {}",
                bean.class, p.name, p.default, p.ty
            );
        }
    }
}

// covers: config.key.008
#[test]
fn zero_cache_reuse_millis_is_null() {
    let p = APP_PROPERTIES
        .property("reuse-cached-search-results-millis")
        .expect("the property");
    assert_eq!(p.quirk, Some(Quirk::ZeroIsNull));
    assert_eq!(
        (p.ty, p.default),
        (JavaType::Long, ClassDefault::Long(60_000))
    );
    let others: Vec<_> = beans()
        .into_iter()
        .flat_map(|b| b.properties)
        .filter(|q| q.quirk == Some(Quirk::ZeroIsNull))
        .map(|q| q.name)
        .collect();
    assert_eq!(others, ["reuse-cached-search-results-millis"]);
}

// covers: config.collection.006, config.unknown.006
#[test]
fn the_getter_only_properties() {
    let getter_only: Vec<_> = beans()
        .into_iter()
        .flat_map(|b| b.properties.iter().map(move |p| (b.class, p)))
        .filter(|(_, p)| p.access == Access::GetterOnly)
        .map(|(class, p)| (class, p.name, p.ty.to_string(), p.default))
        .collect();
    let app = "ca.uhn.fhir.jpa.starter.AppProperties";
    let set = "java.util.Set<java.lang.String>".to_owned();
    let list = "java.util.List<java.lang.String>".to_owned();
    let empty = ClassDefault::Strings(&[]);
    assert_eq!(
        getter_only,
        [
            (app, "auto-version-reference-at-paths", set.clone(), empty),
            (app, "custom-interceptor-classes", list.clone(), empty),
            (app, "custom-provider-classes", list, empty),
            (app, "local-base-urls", set.clone(), empty),
            (app, "logical-urls", set, empty),
            (
                app,
                "remote-terminology-services-map",
                "java.util.Map<java.lang.String, ca.uhn.fhir.jpa.starter.AppProperties$RemoteSystem>"
                    .to_owned(),
                ClassDefault::Null
            ),
        ]
    );
}

// covers: config.unknown.006
#[test]
fn the_remote_terminology_map_is_reported_under_its_setters_name() {
    let getter = APP_PROPERTIES
        .property("remote-terminology-services-map")
        .expect("the getter's property");
    let setter = APP_PROPERTIES
        .property("remote-terminology-service")
        .expect("the setter's property");
    assert_eq!(
        getter.quirk,
        Some(Quirk::ReportedAs("remote-terminology-service"))
    );
    assert_eq!((setter.access, setter.quirk), (Access::SetterOnly, None));
    assert_eq!(getter.ty, setter.ty);
    assert!(
        matches!(setter.ty, JavaType::Map(&JavaType::Bean(b)) if std::ptr::eq(b, &REMOTE_SYSTEM)),
        "{}",
        setter.ty
    );
    let reported: Vec<_> = APP_PROPERTIES
        .reported()
        .filter(|(name, _)| name.starts_with("remote-terminology"))
        .map(|(name, p)| (name, p.name))
        .collect();
    assert_eq!(
        reported,
        [(
            "remote-terminology-service",
            "remote-terminology-services-map"
        )]
    );
    // A setter-only property is first seen in the setter pass, after every getter.
    assert_eq!(
        APP_PROPERTIES.properties.last().map(|p| p.name),
        Some("remote-terminology-service")
    );
}

// covers: config.key.010
#[test]
fn bound_keys_the_starter_never_reads_are_bound() {
    let subscription = match APP_PROPERTIES.property("subscription").map(|p| p.ty) {
        Some(JavaType::Bean(b)) => b,
        other => panic!("subscription is {other:?}"),
    };
    assert!(matches!(
        subscription.property("email").map(|p| p.ty),
        Some(JavaType::Bean(b)) if std::ptr::eq(b, &EMAIL)
    ));
    for (bean, name) in [
        (&APP_PROPERTIES, "cr-enabled"),
        (
            &APP_PROPERTIES,
            "install-additional-resources-from-ig-folders",
        ),
        (&EMAIL, "auth"),
        (&EMAIL, "quit-wait"),
        (&EMAIL, "start-tls-required"),
    ] {
        let p = bean.property(name).expect(name);
        assert_eq!(p.access, Access::GetterAndSetter, "{name}");
    }
}

#[test]
fn objects_null_until_bound_and_instances() {
    let null: Vec<_> = APP_PROPERTIES
        .properties
        .iter()
        .filter(|p| matches!(p.ty, JavaType::Bean(_) | JavaType::Map(_)))
        .map(|p| (p.name, p.default))
        .collect();
    assert_eq!(
        null,
        [
            ("client", ClassDefault::NewBean),
            ("cors", ClassDefault::Null),
            ("elasticsearch", ClassDefault::Null),
            ("implementation-guides", ClassDefault::Null),
            ("logger", ClassDefault::NewBean),
            ("partitioning", ClassDefault::Null),
            ("remote-terminology-services-map", ClassDefault::Null),
            ("subscription", ClassDefault::NewBean),
            ("tester", ClassDefault::Null),
            ("validation", ClassDefault::NewBean),
            ("remote-terminology-service", ClassDefault::Null),
        ]
    );
}

#[test]
fn properties_are_in_java_bean_binder_order() {
    // `isRequest_tenant_partitioning_mode` is found before every `get` getter.
    assert_eq!(
        PARTITIONING.properties.first().map(|p| (p.name, p.ty)),
        Some((
            "request-tenant-partitioning-mode",
            JavaType::PrimitiveBoolean
        ))
    );
    // Method names sort by UTF-16 unit: `getCustomInterceptorClasses` before
    // `getCustom_content_path`, `getUpliftedRefchains_enabled` before
    // `getUse_apache_address_strategy`, `getRemoteTerminologyServicesMap` before
    // `getResource_dbhistory_enabled`.
    let position = |name| {
        APP_PROPERTIES
            .properties
            .iter()
            .position(|p| p.name == name)
            .expect(name)
    };
    for (before, after) in [
        ("custom-interceptor-classes", "custom-content-path"),
        ("custom-provider-classes", "custom-content-path"),
        ("uplifted-refchains-enabled", "use-apache-address-strategy"),
        (
            "remote-terminology-services-map",
            "resource-dbhistory-enabled",
        ),
        ("client", "client-id-strategy"),
    ] {
        assert!(
            position(before) < position(after),
            "{before} before {after}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Task 16: the other eight classes, `PackageInstallationSpec` and `ElasticsearchProperties`.
// ---------------------------------------------------------------------------------------

use super::cds_hooks::CDS_HOOKS_PROPERTIES;
use super::clinical_reasoning::{RETRIEVE_SETTINGS, TERMINOLOGY_SETTINGS};
use super::cql_translator::ERROR_SEVERITY;
use super::cr::{
    CQL_COMPILER_PROPERTIES, CQL_DATA, CQL_PROPERTIES, CQL_RUNTIME_PROPERTIES,
    CQL_TERMINOLOGY_PROPERTIES, CR_PROPERTIES,
};
use super::elasticsearch::ELASTICSEARCH_PROPERTIES;
use super::package_installation_spec::PACKAGE_INSTALLATION_SPEC;

/// Every table reachable from the nine beans and `ElasticsearchProperties`.
fn all_beans() -> Vec<&'static BeanDescriptor> {
    fn add(bean: &'static BeanDescriptor, out: &mut Vec<&'static BeanDescriptor>) {
        if out.iter().any(|b| std::ptr::eq(*b, bean)) {
            return;
        }
        out.push(bean);
        for p in bean.properties {
            match p.ty {
                JavaType::Bean(b) | JavaType::Map(&JavaType::Bean(b)) => add(b, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for (_, bean) in PROPERTIES_BEANS.iter().chain([&ELASTICSEARCH_BEAN]) {
        add(bean, &mut out);
    }
    out
}

// covers: config.key.003, config.key.009
#[test]
fn the_other_classes_agree_with_the_image_schema() {
    // Every schema row `AppProperties`' own test leaves out: `CdsHooksProperties`,
    // `CrProperties` and what it holds, and `PackageInstallationSpec` beneath
    // `implementation-guides`.
    let schema: BTreeMap<_, _> = schema()
        .into_iter()
        .filter(|(k, _)| !app_properties_path(k))
        .collect();
    let mut ours = BTreeMap::new();
    walk("hapi.fhir.cdshooks", &CDS_HOOKS_PROPERTIES, &mut ours);
    walk("hapi.fhir.cr", &CR_PROPERTIES, &mut ours);
    let mut app = BTreeMap::new();
    walk("hapi.fhir", &APP_PROPERTIES, &mut app);
    ours.extend(app.into_iter().filter(|(k, _)| !app_properties_path(k)));

    let theirs: BTreeSet<_> = schema.keys().collect();
    let mine: BTreeSet<_> = ours.keys().collect();
    assert_eq!(
        mine.difference(&theirs).collect::<Vec<_>>(),
        Vec::<&&String>::new(),
        "properties the image does not have"
    );
    assert_eq!(
        theirs.difference(&mine).collect::<Vec<_>>(),
        Vec::<&&String>::new(),
        "properties the tables miss"
    );
    for (path, (ty, setter, constants)) in &ours {
        let (s_ty, s_setter, s_constants) = &schema[path];
        // Here every setter takes the type its getter returns.
        assert_eq!(ty, s_ty, "{path}: type");
        assert_eq!(setter, s_setter, "{path}: setter");
        assert_eq!(constants, s_constants, "{path}: enum constants");
    }
}

fn document(case: &str) -> &'static Value {
    let case = hapi(case);
    assert_eq!(case["exit"], json!(0), "the recorded case starts");
    &case["document"]["properties"]
}

// covers: config.key.003, config.unknown.005
// DEBT-0026
#[test]
fn the_other_beans_class_defaults_are_hapis() {
    let properties = document("config.key.001-v");
    let recorded: BTreeSet<_> = properties
        .as_object()
        .expect("properties")
        .keys()
        .map(String::as_str)
        .collect();
    let ours: BTreeSet<_> = PROPERTIES_BEANS.iter().map(|(prefix, _)| *prefix).collect();
    assert_eq!(ours, recorded, "the document's beans");
    for (prefix, bean) in &PROPERTIES_BEANS[1..] {
        assert_eq!(defaults(bean), properties[*prefix], "{prefix}");
    }
}

// covers: config.key.009
#[test]
fn implementation_guide_defaults_are_hapis() {
    // `hapi.fhir.implementationguides.x.name: x`.
    let mut recorded =
        document("config.key.009")["hapi.fhir"]["implementation-guides"]["x"].clone();
    let name = recorded.as_object_mut().expect("an entry").remove("name");
    assert_eq!(name, Some(json!("x")));
    let mut expected = defaults(&PACKAGE_INSTALLATION_SPEC);
    assert_eq!(
        expected.as_object_mut().expect("an object").remove("name"),
        Some(Value::Null)
    );
    assert_eq!(expected, recorded);
    // `installResourceTypes`, `fetch_dependencies` and `reloadExisting` have setters.
    for name in [
        "install-resource-types",
        "fetch-dependencies",
        "reload-existing",
    ] {
        let p = PACKAGE_INSTALLATION_SPEC.property(name).expect(name);
        assert_eq!(p.access, Access::GetterAndSetter, "{name}");
    }
}

// covers: config.key.012
#[test]
fn package_contents_is_a_byte_array() {
    let p = PACKAGE_INSTALLATION_SPEC
        .property("package-contents")
        .expect("package-contents");
    assert_eq!(
        (p.ty, p.access, p.default),
        (
            JavaType::ByteArray,
            Access::GetterAndSetter,
            ClassDefault::Null
        )
    );
    assert_eq!(p.ty.to_string(), "byte[]");
    let doc = &document("config.key.012")["hapi.fhir"]["implementation-guides"]["x"];
    assert_eq!(doc["package-contents"], json!([65, 66]));
}

// covers: config.relaxed.004
// DEBT-0025
#[test]
fn compiler_properties_are_named_by_their_methods() {
    assert!(CQL_COMPILER_PROPERTIES.property("error-level").is_none());
    let p = CQL_COMPILER_PROPERTIES
        .property("error-severity-level")
        .expect("error-severity-level");
    assert_eq!(p.ty, JavaType::Enum(&ERROR_SEVERITY));
    assert_eq!(p.default, ClassDefault::Enum("Info"));
    assert_eq!(ERROR_SEVERITY.constants, ["Info", "Warning", "Error"]);
    // The `Boolean` fields are reached through `boolean` getters and setters.
    for p in CQL_COMPILER_PROPERTIES.properties {
        assert!(
            matches!(
                p.ty,
                JavaType::PrimitiveBoolean | JavaType::String | JavaType::Enum(_)
            ),
            "{}: {}",
            p.name,
            p.ty
        );
    }
}

// covers: config.unknown.005
// DEBT-0026
#[test]
fn enable_validation_has_no_setter() {
    let p = CQL_RUNTIME_PROPERTIES
        .property("enable-validation")
        .expect("enable-validation");
    assert_eq!(
        (p.ty, p.access, p.default, p.quirk),
        (
            JavaType::PrimitiveBoolean,
            Access::GetterOnly,
            ClassDefault::Boolean(false),
            None
        )
    );
    assert!(!CQL_RUNTIME_PROPERTIES.cglib);
    assert!(
        CQL_RUNTIME_PROPERTIES
            .reported()
            .any(|(name, _)| name == "enable-validation")
    );
}

// covers: config.unknown.008
#[test]
fn the_derived_getters() {
    let derived: Vec<_> = all_beans()
        .into_iter()
        .flat_map(|b| b.properties.iter().map(move |p| (b, p)))
        .filter(|(_, p)| p.access == Access::DerivedGetter)
        .map(|(b, p)| (b.class, b.cglib, p.name, p.ty.to_string(), p.default))
        .collect();
    let retrieve = RETRIEVE_SETTINGS.class.to_owned();
    let terminology = TERMINOLOGY_SETTINGS.class.to_owned();
    assert_eq!(
        derived,
        [
            (
                "ca.uhn.fhir.jpa.starter.cr.CqlProperties",
                true,
                "retrieve-settings",
                retrieve.clone(),
                ClassDefault::NewBean
            ),
            (
                "ca.uhn.fhir.jpa.starter.cr.CqlData",
                true,
                "retrieve-settings",
                retrieve,
                ClassDefault::NewBean
            ),
            (
                "ca.uhn.fhir.jpa.starter.cr.CqlTerminologyProperties",
                true,
                "terminology-settings",
                terminology,
                ClassDefault::NewBean
            ),
        ]
    );
    // Not reported, except through `Quirk::Flattens`.
    for bean in [&CQL_PROPERTIES, &CQL_DATA, &CQL_TERMINOLOGY_PROPERTIES] {
        assert!(
            bean.reported()
                .all(|(name, _)| !name.ends_with("-settings")),
            "{}",
            bean.class
        );
    }
    // Exactly these three classes are bound as CGLIB proxies.
    let proxied: Vec<_> = all_beans()
        .into_iter()
        .filter(|b| b.cglib)
        .map(|b| b.class)
        .collect();
    assert_eq!(
        proxied,
        [
            "ca.uhn.fhir.jpa.starter.cr.CqlProperties",
            "ca.uhn.fhir.jpa.starter.cr.CqlData",
            "ca.uhn.fhir.jpa.starter.cr.CqlTerminologyProperties",
        ]
    );
}

#[test]
fn terminology_properties_flatten_their_settings() {
    // The document reports what `getTerminologySettings()` returns: `TerminologySettings`'
    // four getters, each the value of one of the four setter-only properties.
    let Some(Quirk::Flattens(pairs)) = CQL_TERMINOLOGY_PROPERTIES
        .property("terminology-settings")
        .and_then(|p| p.quirk)
    else {
        panic!("terminology-settings flattens");
    };
    let settings: Vec<_> = TERMINOLOGY_SETTINGS.reported().map(|(n, _)| n).collect();
    assert_eq!(
        pairs
            .iter()
            .map(|(reported, _)| *reported)
            .collect::<Vec<_>>(),
        settings
    );
    let setter_only: BTreeSet<_> = CQL_TERMINOLOGY_PROPERTIES
        .properties
        .iter()
        .filter(|p| p.access == Access::SetterOnly)
        .map(|p| p.name)
        .collect();
    assert_eq!(
        pairs
            .iter()
            .map(|(_, source)| *source)
            .collect::<BTreeSet<_>>(),
        setter_only
    );
    for &(reported, source) in pairs {
        let wrapped = TERMINOLOGY_SETTINGS.property(reported).expect(reported);
        let own = CQL_TERMINOLOGY_PROPERTIES.property(source).expect(source);
        assert_eq!(
            (own.ty, own.default),
            (wrapped.ty, wrapped.default),
            "{source}"
        );
    }
    assert_eq!(
        pairs[3],
        (
            "valueset-pre-expansion-mode",
            "value-set-pre-expansion-mode"
        )
    );
    let reported: Vec<_> = CQL_TERMINOLOGY_PROPERTIES
        .reported()
        .map(|(name, p)| (name, p.name))
        .collect();
    assert_eq!(reported.len(), 4);
}

// covers: config.key.010
#[test]
fn bound_cql_keys_the_starter_never_reads_are_bound() {
    for (bean, name) in [
        (&CQL_COMPILER_PROPERTIES, "translator-format"),
        (&CQL_PROPERTIES, "use-embedded-libraries"),
    ] {
        let p = bean.property(name).expect(name);
        assert_eq!(p.access, Access::GetterAndSetter, "{name}");
    }
}

/// `(path, type, default)` of every property beneath `bean`.
fn flat(prefix: &str, bean: &BeanDescriptor, out: &mut Vec<(String, String, ClassDefault)>) {
    for p in bean.properties {
        let path = format!("{prefix}.{}", p.name);
        match p.ty {
            JavaType::Bean(b) => flat(&path, b, out),
            ty => out.push((path, ty.to_string(), p.default)),
        }
    }
}

// covers: config.gate.024
#[test]
fn elasticsearch_properties_and_defaults() {
    let (prefix, bean) = ELASTICSEARCH_BEAN;
    assert_eq!(prefix, "spring.elasticsearch");
    assert_eq!(
        bean.class,
        "org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties"
    );
    let mut ours = Vec::new();
    flat(prefix, bean, &mut ours);
    ours.sort_by(|a, b| a.0.cmp(&b.0));
    let s = |path: &str, ty: &str, default| {
        (
            format!("spring.elasticsearch.{path}"),
            ty.to_owned(),
            default,
        )
    };
    let duration = "java.time.Duration";
    let mut expected = vec![
        s(
            "uris",
            "java.util.List<java.lang.String>",
            ClassDefault::Strings(&["http://localhost:9200"]),
        ),
        s("username", "java.lang.String", ClassDefault::Null),
        s("password", "java.lang.String", ClassDefault::Null),
        s(
            "connection-timeout",
            duration,
            ClassDefault::DurationMillis(1_000),
        ),
        s(
            "socket-timeout",
            duration,
            ClassDefault::DurationMillis(30_000),
        ),
        s("socket-keep-alive", "boolean", ClassDefault::Boolean(false)),
        s("path-prefix", "java.lang.String", ClassDefault::Null),
        s(
            "restclient.sniffer.interval",
            duration,
            ClassDefault::DurationMillis(300_000),
        ),
        s(
            "restclient.sniffer.delay-after-failure",
            duration,
            ClassDefault::DurationMillis(60_000),
        ),
        s(
            "restclient.ssl.bundle",
            "java.lang.String",
            ClassDefault::Null,
        ),
    ];
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(ours, expected);
    // `restclient`, `sniffer` and `ssl` are final fields: bound into, never set.
    let nested: Vec<_> = all_beans()
        .into_iter()
        .flat_map(|b| b.properties)
        .filter(|p| p.access == Access::GetterOnly && matches!(p.ty, JavaType::Bean(_)))
        .map(|p| (p.name, p.default))
        .collect();
    assert_eq!(
        nested,
        [
            ("restclient", ClassDefault::NewBean),
            ("sniffer", ClassDefault::NewBean),
            ("ssl", ClassDefault::NewBean),
        ]
    );
}

#[test]
fn every_default_of_every_table_fits_its_type() {
    for bean in all_beans() {
        let mut names = BTreeSet::new();
        for p in bean.properties {
            assert!(names.insert(p.name), "{}: {} twice", bean.class, p.name);
            let fits = match (p.default, p.ty) {
                (ClassDefault::Null, ty) => !ty.is_primitive(),
                (ClassDefault::Boolean(_), JavaType::Boolean | JavaType::PrimitiveBoolean)
                | (ClassDefault::Integer(_), JavaType::Integer | JavaType::PrimitiveInt)
                | (ClassDefault::Long(_), JavaType::Long | JavaType::PrimitiveLong)
                | (ClassDefault::String(_), JavaType::String)
                | (ClassDefault::DurationMillis(_), JavaType::Duration)
                | (ClassDefault::EmptyMap, JavaType::Map(_))
                | (ClassDefault::NewBean, JavaType::Bean(_)) => true,
                (ClassDefault::Enum(c), JavaType::Enum(e)) => e.constants.contains(&c),
                (ClassDefault::Strings(elements), JavaType::List(t) | JavaType::Set(t)) => {
                    elements.is_empty() || *t == JavaType::String
                }
                _ => false,
            };
            assert!(
                fits,
                "{}: {} = {:?} for {}",
                bean.class, p.name, p.default, p.ty
            );
        }
    }
}

#[test]
fn the_other_tables_are_in_java_bean_binder_order() {
    let names = |bean: &BeanDescriptor| bean.properties.iter().map(|p| p.name).collect::<Vec<_>>();
    // `is` getters, then `get` getters, then setter-only properties, each sorted by method
    // name (`setValueSetPreExpansionMode` before `setValuesetExpansionMode`: `S` < `s`).
    assert_eq!(
        names(&CQL_TERMINOLOGY_PROPERTIES),
        [
            "terminology-settings",
            "code-lookup-mode",
            "value-set-pre-expansion-mode",
            "valueset-expansion-mode",
            "valueset-membership-mode",
        ]
    );
    assert_eq!(
        names(&CDS_HOOKS_PROPERTIES),
        ["enabled", "client-id-header-name"]
    );
    assert_eq!(
        names(&CQL_PROPERTIES),
        [
            "compiler",
            "data",
            "namespaces",
            "retrieve-settings",
            "runtime",
            "terminology",
            "use-embedded-libraries",
        ]
    );
    assert_eq!(
        names(&PACKAGE_INSTALLATION_SPEC)[..5],
        [
            "dry-run",
            "fetch-dependencies",
            "overwrite-content-not-present-code-systems",
            "reload-existing",
            "additional-resource-folders",
        ]
    );
    assert_eq!(
        names(&CQL_COMPILER_PROPERTIES)[16..],
        [
            "verify-only",
            "compatibility-level",
            "error-severity-level",
            "signature-level",
            "translator-format",
        ]
    );
    assert_eq!(
        names(&ELASTICSEARCH_PROPERTIES)[..2],
        ["socket-keep-alive", "connection-timeout"]
    );
    // A setter-only property is first seen in the setter pass, after every getter.
    for bean in all_beans() {
        let first = bean
            .properties
            .iter()
            .position(|p| p.access == Access::SetterOnly)
            .unwrap_or(bean.properties.len());
        assert!(
            bean.properties[first..]
                .iter()
                .all(|p| p.access == Access::SetterOnly),
            "{}: setter-only properties come last",
            bean.class
        );
    }
}
