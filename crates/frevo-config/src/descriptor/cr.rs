// Derived from hapi-fhir-jpaserver-starter at 377e6eba316920082e6a90551b488e4599a71eb8:
// src/main/java/ca/uhn/fhir/jpa/starter/cr/{CrProperties,CareGapsProperties,CqlProperties,
// CqlCompilerProperties,CqlRuntimeProperties,CqlTerminologyProperties,CqlData}.java.
// Original work Copyright 2015, University Health Network, licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: the classes are restated as descriptor tables (bean property
// name, type, access, class default, quirk) in the order Spring Boot 3.5.14's `JavaBeanBinder`
// finds the properties; no Java code is translated.

//! The descriptors of the starter's seven clinical-reasoning properties classes (design.md
//! section 5.1; config.key.003, config.key.010, config.relaxed.004, config.unknown.005,
//! config.unknown.008).
//!
//! Each class is a `@ConfigurationProperties` bean of its own and is also held, as a new
//! instance, by the class above it, so a key such as `hapi.fhir.cr.cql.compiler.verify-only`
//! binds twice: `CrProperties` at `hapi.fhir.cr` (whose `CareGapsProperties` is
//! `care-gaps`), `CareGapsProperties` at `hapi.fhir.cr.caregaps` (the same keys as
//! `CrProperties.care-gaps`: a dash does not separate words in a name), `CqlProperties` at
//! `hapi.fhir.cr.cql`, `CqlCompilerProperties` at `hapi.fhir.cr.cql.compiler`,
//! `CqlRuntimeProperties` at `hapi.fhir.cr.cql.runtime`, `CqlTerminologyProperties` at
//! `hapi.fhir.cr.cql.terminology` and `CqlData` at `hapi.fhir.cr.cql.data`
//! ([`super::PROPERTIES_BEANS`]).
//!
//! The order is `JavaBeanBinder`'s (see [`super::app_properties`]). The quirks of design.md
//! section 5.1 that are these classes':
//!
//! - `CqlCompilerProperties` names its properties by its methods, not its fields:
//!   `getErrorSeverityLevel` is `error-severity-level` while the field is `error_level`, which
//!   does not bind (config.relaxed.004). Its fields are `Boolean`, but every getter returns
//!   and every setter takes `boolean`, so the properties are primitive.
//! - `CqlRuntimeProperties` declares `EnableValidation(boolean)`, which is not a setter:
//!   `enable-validation` has a getter only, and a bound value other than its current `false`
//!   fails with `No setter found` ([`Access::GetterOnly`], config.unknown.005).
//! - `CqlTerminologyProperties` has four setters and no getters of its own
//!   ([`Access::SetterOnly`]); its one getter, `getTerminologySettings()`, builds a new
//!   `TerminologySettings` from them on every call and has no setter
//!   ([`Access::DerivedGetter`]), and the document reports that object's four modes in place
//!   of the bean's ([`Quirk::Flattens`], design.md section 8). The setter
//!   `setValueSetPreExpansionMode` names its property `value-set-pre-expansion-mode`; the
//!   document reports it as `TerminologySettings` names it, `valueset-pre-expansion-mode`.
//!   Both spellings bind it, because a dash does not separate words in a property name.
//! - `CqlData.getRetrieveSettings()` and `CqlProperties.getRetrieveSettings()` build a new
//!   `RetrieveSettings` on every call and have no setter ([`Access::DerivedGetter`]): binding
//!   anything beneath `retrieve-settings` fails with `No setter found`, and the document leaves
//!   them out (config.unknown.008).
//! - `CqlProperties`, `CqlData` and `CqlTerminologyProperties` are bound as CGLIB proxies, so
//!   a failure binding the bean itself names `<class>$$SpringCGLIB$$0` (config.unknown.008).
//!   The other four never fail on the bean itself as HAPI starts them (no setter-less
//!   property of their own is reached before the bean above them fails, config.unknown.005),
//!   so the record shows no suffix for them and the tables carry none.
//! - `CrProperties.enabled` is a `Boolean` with no initialiser (`null`); `CqlProperties`'
//!   `namespaces` is a new `ConcurrentHashMap` ([`ClassDefault::EmptyMap`]).

use super::clinical_reasoning::{
    CODE_LOOKUP_MODE, PROFILE_MODE, RETRIEVE_SETTINGS, SEARCH_FILTER_MODE, TERMINOLOGY_FILTER_MODE,
    TERMINOLOGY_SERVER_CLIENT_SETTINGS, TERMINOLOGY_SETTINGS, VALUESET_EXPANSION_MODE,
    VALUESET_MEMBERSHIP_MODE, VALUESET_PRE_EXPANSION_MODE,
};
use super::cql_translator::{ERROR_SEVERITY, SIGNATURE_LEVEL, TRANSLATOR_FORMAT};
use super::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor, Quirk};
use crate::convert::JavaType;

/// A property with a getter and a setter.
const fn rw(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::GetterAndSetter, default)
}

/// A primitive `boolean` property with a getter and a setter.
const fn flag(name: &'static str, default: bool) -> PropertyDescriptor {
    rw(
        name,
        JavaType::PrimitiveBoolean,
        ClassDefault::Boolean(default),
    )
}

/// A property with a setter and no getter.
const fn wo(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::SetterOnly, default)
}

/// A getter that returns a new object on every call, with no setter.
const fn derived(name: &'static str, bean: &'static BeanDescriptor) -> PropertyDescriptor {
    PropertyDescriptor::new(
        name,
        JavaType::Bean(bean),
        Access::DerivedGetter,
        ClassDefault::NewBean,
    )
}

/// `ca.uhn.fhir.jpa.starter.cr.CrProperties`, bound at `hapi.fhir.cr`.
pub static CR_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cr.CrProperties",
    cglib: false,
    properties: &[
        rw(
            "care-gaps",
            JavaType::Bean(&CARE_GAPS_PROPERTIES),
            ClassDefault::NewBean,
        ),
        rw(
            "cql",
            JavaType::Bean(&CQL_PROPERTIES),
            ClassDefault::NewBean,
        ),
        rw("enabled", JavaType::Boolean, ClassDefault::Null),
        rw(
            "terminology-server-client-settings",
            JavaType::Bean(&TERMINOLOGY_SERVER_CLIENT_SETTINGS),
            ClassDefault::NewBean,
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.cr.CareGapsProperties`, bound at `hapi.fhir.cr.caregaps` and
/// held by `CrProperties` as `care-gaps`.
pub static CARE_GAPS_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cr.CareGapsProperties",
    cglib: false,
    properties: &[
        rw(
            "reporter",
            JavaType::String,
            ClassDefault::String("default"),
        ),
        rw(
            "section-author",
            JavaType::String,
            ClassDefault::String("default"),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.cr.CqlProperties`, bound at `hapi.fhir.cr.cql` and held by
/// `CrProperties` as `cql`.
pub static CQL_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cr.CqlProperties",
    cglib: true,
    properties: &[
        rw(
            "compiler",
            JavaType::Bean(&CQL_COMPILER_PROPERTIES),
            ClassDefault::NewBean,
        ),
        rw("data", JavaType::Bean(&CQL_DATA), ClassDefault::NewBean),
        rw(
            "namespaces",
            JavaType::Map(&JavaType::String),
            ClassDefault::EmptyMap,
        ),
        derived("retrieve-settings", &RETRIEVE_SETTINGS),
        rw(
            "runtime",
            JavaType::Bean(&CQL_RUNTIME_PROPERTIES),
            ClassDefault::NewBean,
        ),
        rw(
            "terminology",
            JavaType::Bean(&TERMINOLOGY_SETTINGS),
            ClassDefault::NewBean,
        ),
        rw(
            "use-embedded-libraries",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.cr.CqlCompilerProperties`, bound at `hapi.fhir.cr.cql.compiler`
/// and held by `CqlProperties` as `compiler`.
pub static CQL_COMPILER_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cr.CqlCompilerProperties",
    cglib: false,
    properties: &[
        flag("analyze-data-requirements", false),
        flag("collapse-data-requirements", false),
        flag("disable-default-model-info-load", false),
        flag("disable-list-demotion", false),
        flag("disable-list-promotion", false),
        flag("disable-list-traversal", false),
        flag("disable-method-invocation", false),
        flag("enable-annotations", true),
        flag("enable-date-range-optimization", true),
        flag("enable-detailed-errors", true),
        flag("enable-interval-demotion", false),
        flag("enable-interval-promotion", false),
        flag("enable-locators", true),
        flag("enable-results-type", true),
        flag("require-from-keyword", false),
        flag("validate-units", true),
        flag("verify-only", false),
        rw(
            "compatibility-level",
            JavaType::String,
            ClassDefault::String("1.5"),
        ),
        rw(
            "error-severity-level",
            JavaType::Enum(&ERROR_SEVERITY),
            ClassDefault::Enum("Info"),
        ),
        rw(
            "signature-level",
            JavaType::Enum(&SIGNATURE_LEVEL),
            ClassDefault::Enum("All"),
        ),
        rw(
            "translator-format",
            JavaType::Enum(&TRANSLATOR_FORMAT),
            ClassDefault::Enum("JSON"),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.cr.CqlRuntimeProperties`, bound at `hapi.fhir.cr.cql.runtime`
/// and held by `CqlProperties` as `runtime`.
pub static CQL_RUNTIME_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cr.CqlRuntimeProperties",
    cglib: false,
    properties: &[
        flag("debug-logging-enabled", false),
        flag("enable-expression-caching", true),
        PropertyDescriptor::new(
            "enable-validation",
            JavaType::PrimitiveBoolean,
            Access::GetterOnly,
            ClassDefault::Boolean(false),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.cr.CqlTerminologyProperties`, bound at
/// `hapi.fhir.cr.cql.terminology`. No class holds it.
pub static CQL_TERMINOLOGY_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cr.CqlTerminologyProperties",
    cglib: true,
    properties: &[
        derived("terminology-settings", &TERMINOLOGY_SETTINGS).with_quirk(Quirk::Flattens(&[
            ("code-lookup-mode", "code-lookup-mode"),
            ("valueset-expansion-mode", "valueset-expansion-mode"),
            ("valueset-membership-mode", "valueset-membership-mode"),
            (
                "valueset-pre-expansion-mode",
                "value-set-pre-expansion-mode",
            ),
        ])),
        wo(
            "code-lookup-mode",
            JavaType::Enum(&CODE_LOOKUP_MODE),
            ClassDefault::Enum("AUTO"),
        ),
        wo(
            "value-set-pre-expansion-mode",
            JavaType::Enum(&VALUESET_PRE_EXPANSION_MODE),
            ClassDefault::Enum("USE_IF_PRESENT"),
        ),
        wo(
            "valueset-expansion-mode",
            JavaType::Enum(&VALUESET_EXPANSION_MODE),
            ClassDefault::Enum("AUTO"),
        ),
        wo(
            "valueset-membership-mode",
            JavaType::Enum(&VALUESET_MEMBERSHIP_MODE),
            ClassDefault::Enum("AUTO"),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.cr.CqlData`, bound at `hapi.fhir.cr.cql.data` and held by
/// `CqlProperties` as `data`.
pub static CQL_DATA: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cr.CqlData",
    cglib: true,
    properties: &[
        rw(
            "profile-mode",
            JavaType::Enum(&PROFILE_MODE),
            ClassDefault::Enum("OFF"),
        ),
        derived("retrieve-settings", &RETRIEVE_SETTINGS),
        rw(
            "search-parameter-mode",
            JavaType::Enum(&SEARCH_FILTER_MODE),
            ClassDefault::Enum("AUTO"),
        ),
        rw(
            "terminology-parameter-mode",
            JavaType::Enum(&TERMINOLOGY_FILTER_MODE),
            ClassDefault::Enum("AUTO"),
        ),
    ],
};
