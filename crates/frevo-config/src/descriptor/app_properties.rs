// Derived from hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/AppProperties.java
// at 377e6eba316920082e6a90551b488e4599a71eb8.
// Original work Copyright 2015, University Health Network, licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: the class and its nested classes are restated as descriptor
// tables (bean property name, type, access, class default, setter quirk) in the order Spring
// Boot 3.5.14's `JavaBeanBinder` finds the properties; no Java code is translated.

//! The descriptor tables of `AppProperties`, bound at `hapi.fhir`, and its nested classes
//! (design.md section 5.1; config.key.001, .002, .008, .010, config.collection.006,
//! config.unknown.006).
//!
//! Each table lists the bean properties as `JavaBeanBinder.BeanProperties` finds them: the
//! class's methods sorted by name, every `is` getter first, then every `get` getter, then
//! every setter, a property taking its place at the first method that names it, so a
//! property with a getter is placed by its getter's name and a setter-only property comes
//! last. The name is the method name less its prefix, decapitalised and in dashed form
//! (`getUpliftedRefchains_enabled` is `uplifted-refchains-enabled`,
//! `getCustomInterceptorClasses` is `custom-interceptor-classes`), not the field name. The
//! type is the setter's parameter, or the getter's return type when there is no setter. The
//! class default is the field initialiser.
//!
//! The quirks of design.md section 5.1 that are `AppProperties`':
//!
//! - `setReuse_cached_search_results_millis` stores `null` for `0` ([`Quirk::ZeroIsNull`],
//!   config.key.008).
//! - Five collections have a getter and no setter and are bound into the instance their
//!   field holds ([`Access::GetterOnly`] with an empty default, config.collection.006).
//! - `getRemoteTerminologyServicesMap()` has no setter and returns the field that the
//!   setter-only `setRemote_terminology_service` writes: binding beneath
//!   `remote-terminology-services-map` fails with `No setter found` (config.unknown.006),
//!   `remote-terminology-service` binds, and the document reports the getter's value under
//!   `remote-terminology-service` ([`Quirk::ReportedAs`]).
//! - Objects that are `null` until something beneath them binds (`cors`, `partitioning`,
//!   `elasticsearch`, `subscription.email`, the maps) as opposed to instances
//!   (`validation`, `logger`, `subscription`, `client`) ([`ClassDefault::Null`],
//!   [`ClassDefault::NewBean`], config.object.005).
//! - `Partitioning` has both `isRequest_tenant_partitioning_mode()` and
//!   `getRequest_tenant_partitioning_mode()`: the property is its first, and the `get`
//!   getter is the one used.
//! - Two getters return `boolean` where the setter takes `Boolean`
//!   (`mark-resources-for-reindexing-upon-search-parameter-change`,
//!   `store-resource-in-lucene-index-enabled`); the property type is the setter's.
//!
//! Setter behaviour the binder cannot observe is not a quirk here: the `Cors` list getters
//! return their default for a `null` field and `Subscription.setCross_partition_enabled`
//! stores `Boolean.TRUE.equals(value)`, but the binder never sets `null`.
//!
//! `implementation-guides` holds [`PACKAGE_INSTALLATION_SPEC`], which is hapi-fhir's class
//! and is described in its own module (task 16).

use super::package_installation_spec::PACKAGE_INSTALLATION_SPEC;
use super::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor, Quirk};
use crate::convert::{EnumType, JavaType};

/// A property with a getter and a setter.
const fn rw(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::GetterAndSetter, default)
}

/// A property with a getter and no setter.
const fn ro(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::GetterOnly, default)
}

/// A property with a setter and no getter.
const fn wo(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::SetterOnly, default)
}

/// `ca.uhn.fhir.context.FhirVersionEnum` (`hapi.fhir.fhir_version`, `Tester.fhir_version`).
pub static FHIR_VERSION: EnumType = EnumType {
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

/// `ca.uhn.fhir.rest.api.EncodingEnum`.
pub static ENCODING: EnumType = EnumType {
    class: "ca.uhn.fhir.rest.api.EncodingEnum",
    constants: &["JSON", "XML", "RDF", "NDJSON"],
};

/// `ca.uhn.fhir.jpa.api.config.JpaStorageSettings$ClientIdStrategyEnum`.
pub static CLIENT_ID_STRATEGY: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.api.config.JpaStorageSettings$ClientIdStrategyEnum",
    constants: &["NOT_ALLOWED", "ALPHANUMERIC", "ANY"],
};

/// `ca.uhn.fhir.jpa.api.config.JpaStorageSettings$IdStrategyEnum`.
pub static ID_STRATEGY: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.api.config.JpaStorageSettings$IdStrategyEnum",
    constants: &["SEQUENTIAL_NUMERIC", "UUID"],
};

/// `ca.uhn.fhir.jpa.api.config.JpaStorageSettings$StoreMetaSourceInformationEnum`.
pub static STORE_META_SOURCE_INFORMATION: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.api.config.JpaStorageSettings$StoreMetaSourceInformationEnum",
    constants: &[
        "NONE",
        "SOURCE_URI",
        "REQUEST_ID",
        "SOURCE_URI_AND_REQUEST_ID",
    ],
};

/// `ca.uhn.fhir.jpa.model.entity.NormalizedQuantitySearchLevel`.
pub static NORMALIZED_QUANTITY_SEARCH_LEVEL: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.model.entity.NormalizedQuantitySearchLevel",
    constants: &[
        "NORMALIZED_QUANTITY_SEARCH_NOT_SUPPORTED",
        "NORMALIZED_QUANTITY_STORAGE_SUPPORTED",
        "NORMALIZED_QUANTITY_SEARCH_SUPPORTED",
    ],
};

/// `org.hl7.fhir.r4.model.Bundle$BundleType` (`hapi.fhir.allowed_bundle_types`).
pub static BUNDLE_TYPE: EnumType = EnumType {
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

/// `ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode`.
pub static BINARY_STORAGE_MODE: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode",
    constants: &["DATABASE", "FILESYSTEM"],
};

static BUNDLE_TYPE_ELEMENT: JavaType = JavaType::Enum(&BUNDLE_TYPE);
static TESTER_VALUE: JavaType = JavaType::Bean(&TESTER);
static REMOTE_SYSTEM_VALUE: JavaType = JavaType::Bean(&REMOTE_SYSTEM);
static PACKAGE_INSTALLATION_SPEC_VALUE: JavaType = JavaType::Bean(&PACKAGE_INSTALLATION_SPEC);

/// `Logger.format`'s default, `AppProperties.java:970-971` verbatim, its second half
/// repeating its first (config.key.002).
const LOGGER_FORMAT: &str = concat!(
    "Path[${servletPath}] Source[${requestHeader.x-forwarded-for}] ",
    "Operation[${operationType} ${operationName} ${idOrResourceName}] ",
    "UA[${requestHeader.user-agent}] Params[${requestParameters}] ",
    "ResponseEncoding[${responseEncodingNoDefault}] ",
    "Operation[${operationType} ${operationName} ${idOrResourceName}] ",
    "UA[${requestHeader.user-agent}] Params[${requestParameters}] ",
    "ResponseEncoding[${responseEncodingNoDefault}]",
);

/// `ca.uhn.fhir.jpa.starter.AppProperties`.
pub static APP_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties",
    cglib: false,
    properties: &[
        rw(
            "advanced-lucene-indexing",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "allow-cascading-deletes",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "allow-contains-searches",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "allow-database-validation-override",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "allow-external-references",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "allow-multiple-delete",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "allow-override-default-search-params",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "allowed-bundle-types",
            JavaType::List(&BUNDLE_TYPE_ELEMENT),
            ClassDefault::Null,
        ),
        rw("app-content-path", JavaType::String, ClassDefault::Null),
        rw(
            "auto-create-placeholder-reference-targets",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        // The five getter-only collections are bound into the instance the field holds
        // (config.collection.006).
        ro(
            "auto-version-reference-at-paths",
            JavaType::Set(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw(
            "binary-storage-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "binary-storage-filesystem-base-directory",
            JavaType::String,
            ClassDefault::Null,
        ),
        rw(
            "binary-storage-minimum-binary-size",
            JavaType::Integer,
            ClassDefault::Null,
        ),
        rw(
            "binary-storage-mode",
            JavaType::Enum(&BINARY_STORAGE_MODE),
            ClassDefault::Enum("DATABASE"),
        ),
        rw(
            "bulk-export-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "bulk-export-file-retention-period-hours",
            JavaType::Integer,
            ClassDefault::Integer(2),
        ),
        rw(
            "bulk-import-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "bundle-batch-pool-max-size",
            JavaType::Integer,
            ClassDefault::Integer(100),
        ),
        rw(
            "bundle-batch-pool-size",
            JavaType::Integer,
            ClassDefault::Integer(20),
        ),
        rw("client", JavaType::Bean(&CLIENT), ClassDefault::NewBean),
        rw(
            "client-id-strategy",
            JavaType::Enum(&CLIENT_ID_STRATEGY),
            ClassDefault::Enum("ALPHANUMERIC"),
        ),
        rw("cors", JavaType::Bean(&CORS), ClassDefault::Null),
        rw(
            "cr-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        // `getCustomInterceptorClasses` and `getCustomProviderClasses` sort before
        // `getCustom_content_path` (`I` and `P` before `_`).
        ro(
            "custom-interceptor-classes",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        ro(
            "custom-provider-classes",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw("custom-content-path", JavaType::String, ClassDefault::Null),
        rw(
            "dao-scheduling-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "default-encoding",
            JavaType::Enum(&ENCODING),
            ClassDefault::Enum("JSON"),
        ),
        rw(
            "default-page-size",
            JavaType::Integer,
            ClassDefault::Integer(20),
        ),
        rw(
            "default-pretty-print",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "defer-indexing-for-codesystems-of-size",
            JavaType::Integer,
            ClassDefault::Integer(100),
        ),
        rw(
            "delete-enabled",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "delete-expunge-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "elasticsearch",
            JavaType::Bean(&ELASTICSEARCH),
            ClassDefault::Null,
        ),
        rw(
            "enable-index-contained-resource",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "enable-index-missing-fields",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "enable-index-of-type",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "enable-repository-validating-interceptor",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "enable-task-pre-expand-value-sets",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "enforce-referential-integrity-on-delete",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "enforce-referential-integrity-on-write",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "etag-support-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "expunge-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "expunge-thread-count",
            JavaType::Integer,
            ClassDefault::Null,
        ),
        rw(
            "fhir-version",
            JavaType::Enum(&FHIR_VERSION),
            ClassDefault::Enum("R4"),
        ),
        rw(
            "fhirpath-interceptor-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "filter-search-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "graphql-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "ig-runtime-upload-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "implementation-guides",
            JavaType::Map(&PACKAGE_INSTALLATION_SPEC_VALUE),
            ClassDefault::Null,
        ),
        rw(
            "index-storage-optimized",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "install-additional-resources-from-ig-folders",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw(
            "install-transitive-ig-dependencies",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "ips-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "language-search-parameter-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "lastn-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        ro(
            "local-base-urls",
            JavaType::Set(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw("logger", JavaType::Bean(&LOGGER), ClassDefault::NewBean),
        ro(
            "logical-urls",
            JavaType::Set(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        // The getter returns `boolean`, the setter takes `Boolean`: the type is the setter's.
        rw(
            "mark-resources-for-reindexing-upon-search-parameter-change",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "mass-ingestion-mode-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "match-url-cache-enabled",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw("max-binary-size", JavaType::Integer, ClassDefault::Null),
        rw(
            "max-page-size",
            JavaType::Integer,
            ClassDefault::Integer(i32::MAX),
        ),
        rw(
            "maximum-expansion-size",
            JavaType::Integer,
            ClassDefault::Integer(1000),
        ),
        rw(
            "mdm-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "mdm-rules-json-location",
            JavaType::String,
            ClassDefault::String("mdm-rules.json"),
        ),
        rw(
            "narrative-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "normalized-quantity-search-level",
            JavaType::Enum(&NORMALIZED_QUANTITY_SEARCH_LEVEL),
            ClassDefault::Enum("NORMALIZED_QUANTITY_SEARCH_NOT_SUPPORTED"),
        ),
        rw(
            "openapi-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "partitioning",
            JavaType::Bean(&PARTITIONING),
            ClassDefault::Null,
        ),
        rw(
            "pre-expand-value-sets",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "pre-expand-value-sets-default-count",
            JavaType::Integer,
            ClassDefault::Integer(1000),
        ),
        rw(
            "pre-expand-value-sets-max-count",
            JavaType::Integer,
            ClassDefault::Integer(1000),
        ),
        rw(
            "reindex-thread-count",
            JavaType::Integer,
            ClassDefault::Null,
        ),
        // `getRemoteTerminologyServicesMap` returns the field `setRemote_terminology_service`
        // writes, and has no setter of its own (config.unknown.006).
        ro(
            "remote-terminology-services-map",
            JavaType::Map(&REMOTE_SYSTEM_VALUE),
            ClassDefault::Null,
        )
        .with_quirk(Quirk::ReportedAs("remote-terminology-service")),
        rw(
            "resource-dbhistory-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "retain-cached-searches-mins",
            JavaType::Long,
            ClassDefault::Long(60),
        ),
        // `setReuse_cached_search_results_millis` stores `null` for `0` (config.key.008).
        rw(
            "reuse-cached-search-results-millis",
            JavaType::Long,
            ClassDefault::Long(60000),
        )
        .with_quirk(Quirk::ZeroIsNull),
        rw(
            "search-index-full-text-enabled",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "search-prefetch-thresholds",
            JavaType::List(&JavaType::Integer),
            ClassDefault::Strings(&[]),
        ),
        rw("server-address", JavaType::String, ClassDefault::Null),
        rw(
            "server-id-strategy",
            JavaType::Enum(&ID_STRATEGY),
            ClassDefault::Null,
        ),
        rw(
            "store-meta-source-information",
            JavaType::Enum(&STORE_META_SOURCE_INFORMATION),
            ClassDefault::Enum("NONE"),
        ),
        // The getter returns `boolean`, the setter takes `Boolean`: the type is the setter's.
        rw(
            "store-resource-in-lucene-index-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "subscription",
            JavaType::Bean(&SUBSCRIPTION),
            ClassDefault::NewBean,
        ),
        rw(
            "supported-resource-types",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw("tester", JavaType::Map(&TESTER_VALUE), ClassDefault::Null),
        rw(
            "uplifted-refchains-enabled",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "use-apache-address-strategy",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "use-apache-address-strategy-https",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "user-request-retry-version-conflicts-interceptor-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "validate-resource-status-for-package-upload",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "validation",
            JavaType::Bean(&VALIDATION),
            ClassDefault::NewBean,
        ),
        // Setter only, so last: properties first seen at a setter follow every getter.
        wo(
            "remote-terminology-service",
            JavaType::Map(&REMOTE_SYSTEM_VALUE),
            ClassDefault::Null,
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Client`.
pub static CLIENT: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Client",
    cglib: false,
    properties: &[
        rw(
            "connect-timeout",
            JavaType::Integer,
            ClassDefault::Integer(10000),
        ),
        rw(
            "connection-request-timeout",
            JavaType::Integer,
            ClassDefault::Integer(10000),
        ),
        rw(
            "connection-ttl",
            JavaType::Integer,
            ClassDefault::Integer(5000),
        ),
        rw(
            "pool-max-per-route",
            JavaType::Integer,
            ClassDefault::Integer(20),
        ),
        rw(
            "pool-max-total",
            JavaType::Integer,
            ClassDefault::Integer(20),
        ),
        rw(
            "socket-timeout",
            JavaType::Integer,
            ClassDefault::Integer(10000),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Cors`.
pub static CORS: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Cors",
    cglib: false,
    properties: &[
        // The list getters return `defaultIfNull(field, DEFAULT_...)`; the binder never sets
        // `null`, so they return the field.
        rw(
            "allow-credentials",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "allowed-headers",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[
                "Origin",
                "Accept",
                "Content-Type",
                "Authorization",
                "Cache-Control",
                "If-Match",
                "If-None-Match",
                "x-fhir-starter",
                "X-Requested-With",
                "Prefer",
            ]),
        ),
        rw(
            "allowed-methods",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&["GET", "POST", "PUT", "DELETE", "OPTIONS", "PATCH", "HEAD"]),
        ),
        rw(
            "allowed-origin",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&["*"]),
        ),
        rw(
            "exposed-headers",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[
                "Location",
                "Content-Location",
                "ETag",
                "Date",
                "Retry-After",
                "X-Correlation-Id",
                "X-Progress",
                "X-Request-Id",
            ]),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Elasticsearch`.
pub static ELASTICSEARCH: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Elasticsearch",
    cglib: false,
    properties: &[rw(
        "index-prefix",
        JavaType::String,
        ClassDefault::String(""),
    )],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Logger`.
pub static LOGGER: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Logger",
    cglib: false,
    properties: &[
        rw(
            "error-format",
            JavaType::String,
            ClassDefault::String("ERROR - ${requestVerb} ${requestUrl}"),
        ),
        rw(
            "format",
            JavaType::String,
            ClassDefault::String(LOGGER_FORMAT),
        ),
        rw(
            "log-exceptions",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "name",
            JavaType::String,
            ClassDefault::String("fhirtest.access"),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Partitioning`.
pub static PARTITIONING: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Partitioning",
    cglib: false,
    properties: &[
        // First: `isRequest_tenant_partitioning_mode` is seen in the `is` pass, before every
        // `get` getter; `getRequest_tenant_partitioning_mode` then replaces it as the getter.
        rw(
            "request-tenant-partitioning-mode",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "allow-references-across-partitions",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "conditional-create-duplicate-identifiers-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "database-partition-mode-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "default-partition-id",
            JavaType::Integer,
            ClassDefault::Integer(0),
        ),
        rw(
            "partitioning-include-in-search-hashes",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "patient-id-partitioning-mode",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$RemoteSystem`.
pub static REMOTE_SYSTEM: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$RemoteSystem",
    cglib: false,
    properties: &[
        rw("system", JavaType::String, ClassDefault::Null),
        rw("url", JavaType::String, ClassDefault::Null),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Subscription`.
pub static SUBSCRIPTION: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Subscription",
    cglib: false,
    properties: &[
        // The setter stores `Boolean.TRUE.equals(value)`; the binder never passes `null`, so
        // the stored value is the bound one.
        rw(
            "cross-partition-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw("email", JavaType::Bean(&EMAIL), ClassDefault::Null),
        rw(
            "immediately-queued",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw("polling-interval-ms", JavaType::Integer, ClassDefault::Null),
        rw(
            "resthook-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "websocket-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Subscription$Email`.
pub static EMAIL: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Subscription$Email",
    cglib: false,
    properties: &[
        rw("auth", JavaType::Boolean, ClassDefault::Boolean(false)),
        rw("from", JavaType::String, ClassDefault::Null),
        rw("host", JavaType::String, ClassDefault::Null),
        rw("password", JavaType::String, ClassDefault::Null),
        rw("port", JavaType::Integer, ClassDefault::Integer(25)),
        rw("quit-wait", JavaType::Boolean, ClassDefault::Boolean(false)),
        rw(
            "start-tls-enable",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "start-tls-required",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw("username", JavaType::String, ClassDefault::Null),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Tester`.
pub static TESTER: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Tester",
    cglib: false,
    properties: &[
        rw(
            "fhir-version",
            JavaType::Enum(&FHIR_VERSION),
            ClassDefault::Enum("R4"),
        ),
        rw("name", JavaType::String, ClassDefault::Null),
        rw(
            "refuse-to-fetch-third-party-urls",
            JavaType::Boolean,
            ClassDefault::Boolean(true),
        ),
        rw("server-address", JavaType::String, ClassDefault::Null),
    ],
};

/// `ca.uhn.fhir.jpa.starter.AppProperties$Validation`.
pub static VALIDATION: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.AppProperties$Validation",
    cglib: false,
    properties: &[
        rw(
            "requests-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "responses-enabled",
            JavaType::Boolean,
            ClassDefault::Boolean(false),
        ),
    ],
};
