use super::*;
use crate::config_data::LoadContext;
use crate::descriptor::cr;
use crate::sources::{ProcessInfo, ProcessInputs};

/// A start with `args` on the command line, the packaged files and no environment.
fn started(args: &[&str]) -> Config {
    let inputs = ProcessInputs {
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        env: Vec::new(),
        process: ProcessInfo::current(),
    };
    match crate::failure::launch(&inputs, &LoadContext::new(&[])).outcome {
        Ok(effective) => Config::new(*effective),
        Err(f) => panic!("the configuration starts:\n{}", f.stdout()),
    }
}

#[test]
fn every_app_properties_property_has_a_key_in_descriptor_order() {
    let names: Vec<&str> = app_properties::APP_PROPERTIES
        .properties
        .iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(app::ALL, names.as_slice());
}

#[test]
fn a_key_reads_what_the_getter_returns() {
    let config = started(&[
        "--hapi.fhir.default_page_size=33",
        "--hapi.fhir.fhir_version=R5",
        "--hapi.fhir.supported_resource_types=Patient,Observation",
    ]);
    let app = config.app();
    assert_eq!(app.read(app::DEFAULT_PAGE_SIZE), Some(33));
    assert_eq!(app.read(app::FHIR_VERSION), Some("R5"));
    assert_eq!(
        app.read(app::SUPPORTED_RESOURCE_TYPES),
        Some(
            &[
                Some(Converted::String("Patient".to_owned())),
                Some(Converted::String("Observation".to_owned())),
            ][..]
        )
    );
    // Every key reads the value its getter (BeanValue::get) returns.
    macro_rules! same {
        ($($key:ident),*) => {$(
            assert_eq!(
                Some(app.slot_value(app::$key.slot)),
                app.get(app::$key.name()),
                stringify!($key)
            );
        )*};
    }
    same!(
        DEFAULT_PAGE_SIZE,
        MAX_PAGE_SIZE,
        FHIR_VERSION,
        CORS,
        SUPPORTED_RESOURCE_TYPES,
        REMOTE_TERMINOLOGY_SERVICES_MAP,
        ADVANCED_LUCENE_INDEXING
    );
    for name in app::ALL {
        assert!(app.get(name).is_some(), "{name}");
    }
}

#[test]
fn a_getter_that_returns_another_field_reads_its_slot() {
    let key = app::REMOTE_TERMINOLOGY_SERVICES_MAP;
    let own = app_properties::APP_PROPERTIES
        .properties
        .iter()
        .position(|p| p.name == key.name())
        .expect("the property");
    let field = app_properties::APP_PROPERTIES
        .properties
        .iter()
        .position(|p| p.name == "remote-terminology-service")
        .expect("the setter-only property");
    assert_ne!(own, field);
    assert_eq!(key.slot, field);
}

#[test]
fn a_property_left_alone_reads_its_class_default() {
    let bean = BeanValue::new(&app_properties::APP_PROPERTIES);
    assert_eq!(bean.read(app::DEFAULT_PAGE_SIZE), Some(20));
    assert!(!bean.read(app::ADVANCED_LUCENE_INDEXING));
    assert!(bean.read(app::CORS).is_none());
}

#[test]
#[should_panic(expected = "a key of another class")]
fn a_key_of_another_class_is_refused() {
    let bean = BeanValue::new(&cr::CR_PROPERTIES);
    let _ = bean.read(app::DEFAULT_PAGE_SIZE);
}
