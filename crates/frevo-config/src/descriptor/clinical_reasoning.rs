// Derived from clinical-reasoning at ccba474a2fba73329353b41d270f9d0001d6cb52:
// cqf-fhir-utility/src/main/java/org/opencds/cqf/fhir/utility/client/TerminologyServerClientSettings.java,
// cqf-fhir-cql/src/main/java/org/opencds/cqf/fhir/cql/engine/retrieve/RetrieveSettings.kt and
// cqf-fhir-cql/src/main/java/org/opencds/cqf/fhir/cql/engine/terminology/TerminologySettings.kt.
// Original work Copyright 2019+ Smile Digital Health and contributors, licensed under the Apache
// License, Version 2.0.
// Modified by the Frevo authors: the classes are restated as descriptor tables (bean property
// name, type, access, class default) and enum constant lists, in the order Spring Boot 3.5.14's
// `JavaBeanBinder` finds the properties; no Java or Kotlin code is translated.

//! The descriptors of the three clinical-reasoning 4.13.0 classes the starter's properties
//! classes hold (design.md section 5.1; config.key.003, config.unknown.008).
//!
//! - [`TERMINOLOGY_SERVER_CLIENT_SETTINGS`] is `CrProperties.terminology-server-client-settings`,
//!   created by `TerminologyServerClientSettings.getDefault()`. Its setters are fluent and
//!   return `this`; `withTxResourceMode` and `withMaxTxResourceCodeSystemConcepts` are not
//!   bean methods, and its no-argument constructor is package-private, which the binder
//!   never needs because the property is never `null`.
//! - [`TERMINOLOGY_SETTINGS`] is `CqlProperties.terminology` and the value of
//!   `CqlTerminologyProperties.getTerminologySettings()`.
//! - [`RETRIEVE_SETTINGS`] is the value of the derived getters `CqlData.getRetrieveSettings()`
//!   and `CqlProperties.getRetrieveSettings()` (config.unknown.008).
//!
//! The two settings classes are Kotlin: each `var` with `private set` compiles to a public
//! getter and no setter of its own, and the class declares a public fluent `set` function per
//! property, which is the setter `JavaBeanBinder` finds. A nested `enum class` has the binary
//! name `<Outer>$<NAME>`.

use super::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor};
use crate::convert::{EnumType, JavaType};

/// A property with a getter and a setter.
const fn rw(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::GetterAndSetter, default)
}

/// `org.opencds.cqf.fhir.utility.client.TerminologyServerClientSettings$TxResourceMode`.
pub static TX_RESOURCE_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.utility.client.TerminologyServerClientSettings$TxResourceMode",
    constants: &["AUTO", "ENABLED", "DISABLED"],
};

/// `org.opencds.cqf.fhir.utility.client.TerminologyServerClientSettings`.
pub static TERMINOLOGY_SERVER_CLIENT_SETTINGS: BeanDescriptor = BeanDescriptor {
    class: "org.opencds.cqf.fhir.utility.client.TerminologyServerClientSettings",
    cglib: false,
    properties: &[
        rw(
            "crmi-version",
            JavaType::String,
            ClassDefault::String("1.0.0"),
        ),
        rw(
            "expansions-per-page",
            JavaType::PrimitiveInt,
            ClassDefault::Integer(1000),
        ),
        rw(
            "max-expansion-pages",
            JavaType::PrimitiveInt,
            ClassDefault::Integer(1000),
        ),
        rw(
            "max-retry-count",
            JavaType::PrimitiveInt,
            ClassDefault::Integer(3),
        ),
        rw(
            "max-tx-resource-code-system-concepts",
            JavaType::PrimitiveInt,
            ClassDefault::Integer(1000),
        ),
        rw(
            "retry-interval-millis",
            JavaType::PrimitiveLong,
            ClassDefault::Long(1000),
        ),
        rw(
            "socket-timeout",
            JavaType::PrimitiveInt,
            ClassDefault::Integer(60),
        ),
        rw(
            "timeout-seconds",
            JavaType::PrimitiveInt,
            ClassDefault::Integer(30),
        ),
        rw(
            "tx-resource-mode",
            JavaType::Enum(&TX_RESOURCE_MODE),
            ClassDefault::Enum("AUTO"),
        ),
    ],
};

/// `org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$CODE_LOOKUP_MODE`.
pub static CODE_LOOKUP_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$CODE_LOOKUP_MODE",
    constants: &["AUTO", "USE_VALIDATE_CODE_OPERATION", "USE_CODESYSTEM_URL"],
};

/// `org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$VALUESET_EXPANSION_MODE`.
pub static VALUESET_EXPANSION_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$VALUESET_EXPANSION_MODE",
    constants: &["AUTO", "USE_EXPAND_OPERATION", "PERFORM_NAIVE_EXPANSION"],
};

/// `org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$VALUESET_MEMBERSHIP_MODE`.
pub static VALUESET_MEMBERSHIP_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$VALUESET_MEMBERSHIP_MODE",
    constants: &["AUTO", "USE_VALIDATE_CODE_OPERATION", "USE_EXPANSION"],
};

/// `org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$VALUESET_PRE_EXPANSION_MODE`.
pub static VALUESET_PRE_EXPANSION_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$VALUESET_PRE_EXPANSION_MODE",
    constants: &["REQUIRE", "USE_IF_PRESENT", "IGNORE"],
};

/// `org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings`.
pub static TERMINOLOGY_SETTINGS: BeanDescriptor = BeanDescriptor {
    class: "org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings",
    cglib: false,
    properties: &[
        rw(
            "code-lookup-mode",
            JavaType::Enum(&CODE_LOOKUP_MODE),
            ClassDefault::Enum("AUTO"),
        ),
        rw(
            "valueset-expansion-mode",
            JavaType::Enum(&VALUESET_EXPANSION_MODE),
            ClassDefault::Enum("AUTO"),
        ),
        rw(
            "valueset-membership-mode",
            JavaType::Enum(&VALUESET_MEMBERSHIP_MODE),
            ClassDefault::Enum("AUTO"),
        ),
        rw(
            "valueset-pre-expansion-mode",
            JavaType::Enum(&VALUESET_PRE_EXPANSION_MODE),
            ClassDefault::Enum("USE_IF_PRESENT"),
        ),
    ],
};

/// `org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings$PROFILE_MODE`.
pub static PROFILE_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings$PROFILE_MODE",
    constants: &["ENFORCED", "DECLARED", "OPTIONAL", "TRUST", "OFF"],
};

/// `org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings$SEARCH_FILTER_MODE`.
pub static SEARCH_FILTER_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings$SEARCH_FILTER_MODE",
    constants: &["AUTO", "USE_SEARCH_PARAMETERS", "FILTER_IN_MEMORY"],
};

/// `org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings$TERMINOLOGY_FILTER_MODE`.
pub static TERMINOLOGY_FILTER_MODE: EnumType = EnumType {
    class: "org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings$TERMINOLOGY_FILTER_MODE",
    constants: &[
        "AUTO",
        "USE_VALUE_SET_URL",
        "USE_INLINE_CODES",
        "FILTER_IN_MEMORY",
    ],
};

/// `org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings`.
pub static RETRIEVE_SETTINGS: BeanDescriptor = BeanDescriptor {
    class: "org.opencds.cqf.fhir.cql.engine.retrieve.RetrieveSettings",
    cglib: false,
    properties: &[
        rw(
            "profile-mode",
            JavaType::Enum(&PROFILE_MODE),
            ClassDefault::Enum("OFF"),
        ),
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
