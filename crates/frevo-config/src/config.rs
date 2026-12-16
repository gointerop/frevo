//! The typed, immutable configuration a consumer reads (design.md section 10).
//!
//! A [`Config`] is a successful start ([`crate::failure::Effective`]) frozen: nothing in it
//! changes, re-parses or re-binds after it is built, so it is shared by `Arc` and read
//! without locks. Its properties are read through [`Key`]s: one constant per descriptor
//! property, resolved when the crate is compiled to the slot its getter reads
//! ([`BeanValue`] holds one value per descriptor property, in the descriptor's order). A
//! read through a key is a slot load and a match on the stored variant, with no name
//! lookup and no allocation (config.perf.002):
//!
//! ```
//! # fn read(config: &frevo_config::config::Config) -> Option<i32> {
//! use frevo_config::config::app;
//! config.app().read(app::DEFAULT_PAGE_SIZE)
//! # }
//! ```
//!
//! A key states the Java type of its property ([`Kind`]); a key whose kind is not the
//! descriptor's type, or that names no property of its class, does not compile. What a
//! key's read returns is what the Java getter returns: `int` and `boolean` as `i32` and
//! `bool`, a boxed type as an `Option`, `None` for `null`.
//!
//! Keys exist so far for `AppProperties`' own properties ([`app`]); a nested class
//! (`AppProperties$Cors`, ...) or one of the other eight beans is read by name through
//! [`BeanValue::get`], or by a key a consumer declares with [`Key::new`].

use std::marker::PhantomData;

use crate::binder::{BeanValue, Bound, BoundProperties};
use crate::convert::{Converted, Duration, JavaType};
use crate::descriptor::{BeanDescriptor, PROPERTIES_BEANS, Quirk, app_properties};
use crate::failure::Effective;
use crate::startup::{Gates, Reads};

/// The configuration HAPI started with, immutable.
#[derive(Debug)]
pub struct Config {
    effective: Effective,
}

impl Config {
    /// Freezes a successful start.
    ///
    /// # Panics
    ///
    /// When the bound beans are not the nine of [`PROPERTIES_BEANS`] in its order, which
    /// [`crate::binder::bind_properties_beans`] guarantees.
    #[must_use]
    pub fn new(effective: Effective) -> Self {
        let beans = &effective.started.properties.beans;
        assert_eq!(beans.len(), PROPERTIES_BEANS.len(), "the nine beans");
        for ((prefix, bean), (expected, descriptor)) in beans.iter().zip(PROPERTIES_BEANS.iter()) {
            assert!(
                prefix == expected && std::ptr::eq(bean.descriptor(), *descriptor),
                "{prefix}: the beans are in PROPERTIES_BEANS' order"
            );
        }
        Self { effective }
    }

    /// `AppProperties`, the bean bound at `hapi.fhir`.
    #[must_use]
    pub fn app(&self) -> &BeanValue {
        &self.effective.started.properties.beans[0].1
    }

    /// The nine beans.
    #[must_use]
    pub fn properties(&self) -> &BoundProperties {
        &self.effective.started.properties
    }

    /// The named reads.
    #[must_use]
    pub fn reads(&self) -> &Reads {
        &self.effective.started.reads
    }

    /// The gates.
    #[must_use]
    pub fn gates(&self) -> &Gates {
        &self.effective.started.gates
    }

    /// The whole start: the final environment and what was bound from it.
    #[must_use]
    pub fn effective(&self) -> &Effective {
        &self.effective
    }
}

impl From<Effective> for Config {
    fn from(effective: Effective) -> Self {
        Self::new(effective)
    }
}

/// The Java type of a property, and what a read of it returns.
pub trait Kind {
    /// What the getter returns.
    type Out<'a>;
    /// The descriptor types the kind reads ([`tag`]).
    const TAGS: &'static [Tag];
    /// The getter's value from the stored one.
    fn read(bound: &Bound) -> Self::Out<'_>;
}

/// A [`JavaType`] without its parameters, comparable in a constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    /// `String`.
    String,
    /// `Boolean`.
    Boolean,
    /// `boolean`.
    PrimitiveBoolean,
    /// `Integer`.
    Integer,
    /// `int`.
    PrimitiveInt,
    /// `Long`.
    Long,
    /// `long`.
    PrimitiveLong,
    /// `byte`.
    PrimitiveByte,
    /// `byte[]`.
    ByteArray,
    /// `Duration`.
    Duration,
    /// An enum.
    Enum,
    /// `List<E>`.
    List,
    /// `Set<E>`.
    Set,
    /// `Map<String, V>`.
    Map,
    /// A properties class.
    Bean,
}

/// The tag of `ty`.
#[must_use]
pub const fn tag(ty: &JavaType) -> Tag {
    match ty {
        JavaType::String => Tag::String,
        JavaType::Boolean => Tag::Boolean,
        JavaType::PrimitiveBoolean => Tag::PrimitiveBoolean,
        JavaType::Integer => Tag::Integer,
        JavaType::PrimitiveInt => Tag::PrimitiveInt,
        JavaType::Long => Tag::Long,
        JavaType::PrimitiveLong => Tag::PrimitiveLong,
        JavaType::PrimitiveByte => Tag::PrimitiveByte,
        JavaType::ByteArray => Tag::ByteArray,
        JavaType::Duration => Tag::Duration,
        JavaType::Enum(_) => Tag::Enum,
        JavaType::List(_) => Tag::List,
        JavaType::Set(_) => Tag::Set,
        JavaType::Map(_) => Tag::Map,
        JavaType::Bean(_) => Tag::Bean,
    }
}

const fn contains(tags: &[Tag], tag: Tag) -> bool {
    let mut i = 0;
    while i < tags.len() {
        if tags[i] as u8 == tag as u8 {
            return true;
        }
        i += 1;
    }
    false
}

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn position(bean: &BeanDescriptor, name: &str) -> usize {
    let properties = bean.properties;
    let mut i = 0;
    while i < properties.len() {
        if str_eq(properties[i].name, name) {
            return i;
        }
        i += 1;
    }
    panic!("no such property in the bean's descriptor")
}

/// A stored value that is not of its property's type: the binder converts every value to
/// its property's type, so this is a defect, not a configuration error.
#[cold]
fn mistyped(kind: &str, bound: &Bound) -> ! {
    panic!("a {kind} property holds {bound:?}")
}

/// One property of one properties class, resolved to the slot its getter reads.
pub struct Key<K> {
    bean: &'static BeanDescriptor,
    slot: usize,
    name: &'static str,
    kind: PhantomData<fn() -> K>,
}

impl<K> Clone for Key<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Key<K> {}

impl<K> std::fmt::Debug for Key<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Key({} {}, slot {})",
            self.bean.class, self.name, self.slot
        )
    }
}

impl<K: Kind> Key<K> {
    /// The property `name` (canonical, `default-page-size`) of `bean`.
    ///
    /// # Panics
    ///
    /// When `bean` has no such property, or its type is not one `K` reads; in a constant
    /// that is a compile error.
    #[must_use]
    pub const fn new(bean: &'static BeanDescriptor, name: &'static str) -> Self {
        let i = position(bean, name);
        assert!(
            contains(K::TAGS, tag(&bean.properties[i].ty)),
            "the key's kind is not the property's type"
        );
        // The slot `BeanValue::current` reads: a getter that returns another property's
        // field reads that property's slot.
        let slot = match bean.properties[i].quirk {
            Some(Quirk::ReportedAs(other)) => position(bean, other),
            _ => i,
        };
        Self {
            bean,
            slot,
            name,
            kind: PhantomData,
        }
    }

    /// The canonical name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The class.
    #[must_use]
    pub const fn bean(&self) -> &'static BeanDescriptor {
        self.bean
    }
}

impl BeanValue {
    /// The value of `key`'s property, as its getter returns it.
    ///
    /// # Panics
    ///
    /// When `key` is a property of another class.
    #[inline]
    #[must_use]
    pub fn read<K: Kind>(&self, key: Key<K>) -> K::Out<'_> {
        assert!(
            std::ptr::eq(self.descriptor(), key.bean),
            "a key of another class"
        );
        K::read(self.slot_value(key.slot))
    }
}

macro_rules! kinds {
    ($(
        $(#[$doc:meta])*
        $kind:ident [$($tag:ident),+] -> $out:ty, |$b:ident| $read:expr;
    )*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug)]
        pub enum $kind {}

        impl Kind for $kind {
            type Out<'a> = $out;
            const TAGS: &'static [Tag] = &[$(Tag::$tag),+];
            #[inline]
            fn read($b: &Bound) -> Self::Out<'_> {
                $read
            }
        }
    )*};
}

kinds! {
    /// `int`.
    Int [PrimitiveInt] -> i32, |b| match b {
        Bound::Value(Converted::Integer(i)) => *i,
        other => mistyped("int", other),
    };
    /// `Integer`.
    OptInt [Integer] -> Option<i32>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::Integer(i)) => Some(*i),
        other => mistyped("Integer", other),
    };
    /// `long`.
    Long [PrimitiveLong] -> i64, |b| match b {
        Bound::Value(Converted::Long(l)) => *l,
        other => mistyped("long", other),
    };
    /// `Long`.
    OptLong [Long] -> Option<i64>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::Long(l)) => Some(*l),
        other => mistyped("Long", other),
    };
    /// `boolean`.
    Bool [PrimitiveBoolean] -> bool, |b| match b {
        Bound::Value(Converted::Boolean(v)) => *v,
        other => mistyped("boolean", other),
    };
    /// `Boolean`.
    OptBool [Boolean] -> Option<bool>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::Boolean(v)) => Some(*v),
        other => mistyped("Boolean", other),
    };
    /// `String`.
    Str [String] -> Option<&'a str>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::String(s)) => Some(s.as_str()),
        other => mistyped("String", other),
    };
    /// An enum: the constant's name.
    Enum [Enum] -> Option<&'static str>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::Enum(e)) => Some(*e),
        other => mistyped("enum", other),
    };
    /// `Duration`.
    Dur [Duration] -> Option<Duration>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::Duration(d)) => Some(*d),
        other => mistyped("Duration", other),
    };
    /// `byte[]`.
    Bytes [ByteArray] -> Option<&'a [i8]>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::Bytes(v)) => Some(v.as_slice()),
        other => mistyped("byte[]", other),
    };
    /// A `List<E>` or `Set<E>`: its elements in order, an element `None` for `null`.
    Collection [List, Set] -> Option<&'a [Option<Converted>]>, |b| match b {
        Bound::Null => None,
        Bound::Value(Converted::List(v) | Converted::Set(v)) => Some(v.as_slice()),
        other => mistyped("collection", other),
    };
    /// A `Map<String, V>`: its entries in insertion order.
    MapOf [Map] -> Option<&'a [(String, Bound)]>, |b| match b {
        Bound::Null => None,
        Bound::Map(entries) => Some(entries.as_slice()),
        other => mistyped("Map", other),
    };
    /// A properties class.
    Bean [Bean] -> Option<&'a BeanValue>, |b| match b {
        Bound::Null => None,
        Bound::Bean(bean) => Some(bean),
        other => mistyped("properties class", other),
    };
}

macro_rules! keys {
    ($bean:expr; $($key:ident: $kind:ident = $name:literal;)*) => {
        $(
            #[doc = concat!("`", $name, "`.")]
            pub const $key: Key<$kind> = Key::new(&$bean, $name);
        )*

        /// Every key of the class, in its descriptor's order.
        pub const ALL: &[&str] = &[$($name),*];
    };
}

/// The keys of `AppProperties` (`hapi.fhir.*`): one per property of its descriptor
/// ([`app_properties::APP_PROPERTIES`]), in the descriptor's order.
pub mod app {
    use super::{
        Bean, Bool, Collection, Enum, Key, MapOf, OptBool, OptInt, OptLong, Str, app_properties,
    };

    keys! {
        app_properties::APP_PROPERTIES;
        ADVANCED_LUCENE_INDEXING: Bool = "advanced-lucene-indexing";
        ALLOW_CASCADING_DELETES: OptBool = "allow-cascading-deletes";
        ALLOW_CONTAINS_SEARCHES: OptBool = "allow-contains-searches";
        ALLOW_DATABASE_VALIDATION_OVERRIDE: Bool = "allow-database-validation-override";
        ALLOW_EXTERNAL_REFERENCES: OptBool = "allow-external-references";
        ALLOW_MULTIPLE_DELETE: OptBool = "allow-multiple-delete";
        ALLOW_OVERRIDE_DEFAULT_SEARCH_PARAMS: OptBool = "allow-override-default-search-params";
        ALLOWED_BUNDLE_TYPES: Collection = "allowed-bundle-types";
        APP_CONTENT_PATH: Str = "app-content-path";
        AUTO_CREATE_PLACEHOLDER_REFERENCE_TARGETS: OptBool = "auto-create-placeholder-reference-targets";
        AUTO_VERSION_REFERENCE_AT_PATHS: Collection = "auto-version-reference-at-paths";
        BINARY_STORAGE_ENABLED: OptBool = "binary-storage-enabled";
        BINARY_STORAGE_FILESYSTEM_BASE_DIRECTORY: Str = "binary-storage-filesystem-base-directory";
        BINARY_STORAGE_MINIMUM_BINARY_SIZE: OptInt = "binary-storage-minimum-binary-size";
        BINARY_STORAGE_MODE: Enum = "binary-storage-mode";
        BULK_EXPORT_ENABLED: OptBool = "bulk-export-enabled";
        BULK_EXPORT_FILE_RETENTION_PERIOD_HOURS: OptInt = "bulk-export-file-retention-period-hours";
        BULK_IMPORT_ENABLED: OptBool = "bulk-import-enabled";
        BUNDLE_BATCH_POOL_MAX_SIZE: OptInt = "bundle-batch-pool-max-size";
        BUNDLE_BATCH_POOL_SIZE: OptInt = "bundle-batch-pool-size";
        CLIENT: Bean = "client";
        CLIENT_ID_STRATEGY: Enum = "client-id-strategy";
        CORS: Bean = "cors";
        CR_ENABLED: OptBool = "cr-enabled";
        CUSTOM_INTERCEPTOR_CLASSES: Collection = "custom-interceptor-classes";
        CUSTOM_PROVIDER_CLASSES: Collection = "custom-provider-classes";
        CUSTOM_CONTENT_PATH: Str = "custom-content-path";
        DAO_SCHEDULING_ENABLED: OptBool = "dao-scheduling-enabled";
        DEFAULT_ENCODING: Enum = "default-encoding";
        DEFAULT_PAGE_SIZE: OptInt = "default-page-size";
        DEFAULT_PRETTY_PRINT: OptBool = "default-pretty-print";
        DEFER_INDEXING_FOR_CODESYSTEMS_OF_SIZE: OptInt = "defer-indexing-for-codesystems-of-size";
        DELETE_ENABLED: Bool = "delete-enabled";
        DELETE_EXPUNGE_ENABLED: OptBool = "delete-expunge-enabled";
        ELASTICSEARCH: Bean = "elasticsearch";
        ENABLE_INDEX_CONTAINED_RESOURCE: OptBool = "enable-index-contained-resource";
        ENABLE_INDEX_MISSING_FIELDS: OptBool = "enable-index-missing-fields";
        ENABLE_INDEX_OF_TYPE: Bool = "enable-index-of-type";
        ENABLE_REPOSITORY_VALIDATING_INTERCEPTOR: OptBool = "enable-repository-validating-interceptor";
        ENABLE_TASK_PRE_EXPAND_VALUE_SETS: OptBool = "enable-task-pre-expand-value-sets";
        ENFORCE_REFERENTIAL_INTEGRITY_ON_DELETE: OptBool = "enforce-referential-integrity-on-delete";
        ENFORCE_REFERENTIAL_INTEGRITY_ON_WRITE: OptBool = "enforce-referential-integrity-on-write";
        ETAG_SUPPORT_ENABLED: OptBool = "etag-support-enabled";
        EXPUNGE_ENABLED: OptBool = "expunge-enabled";
        EXPUNGE_THREAD_COUNT: OptInt = "expunge-thread-count";
        FHIR_VERSION: Enum = "fhir-version";
        FHIRPATH_INTERCEPTOR_ENABLED: OptBool = "fhirpath-interceptor-enabled";
        FILTER_SEARCH_ENABLED: OptBool = "filter-search-enabled";
        GRAPHQL_ENABLED: OptBool = "graphql-enabled";
        IG_RUNTIME_UPLOAD_ENABLED: OptBool = "ig-runtime-upload-enabled";
        IMPLEMENTATION_GUIDES: MapOf = "implementation-guides";
        INDEX_STORAGE_OPTIMIZED: Bool = "index-storage-optimized";
        INSTALL_ADDITIONAL_RESOURCES_FROM_IG_FOLDERS: Collection = "install-additional-resources-from-ig-folders";
        INSTALL_TRANSITIVE_IG_DEPENDENCIES: Bool = "install-transitive-ig-dependencies";
        IPS_ENABLED: OptBool = "ips-enabled";
        LANGUAGE_SEARCH_PARAMETER_ENABLED: OptBool = "language-search-parameter-enabled";
        LASTN_ENABLED: OptBool = "lastn-enabled";
        LOCAL_BASE_URLS: Collection = "local-base-urls";
        LOGGER: Bean = "logger";
        LOGICAL_URLS: Collection = "logical-urls";
        MARK_RESOURCES_FOR_REINDEXING_UPON_SEARCH_PARAMETER_CHANGE: OptBool = "mark-resources-for-reindexing-upon-search-parameter-change";
        MASS_INGESTION_MODE_ENABLED: OptBool = "mass-ingestion-mode-enabled";
        MATCH_URL_CACHE_ENABLED: Bool = "match-url-cache-enabled";
        MAX_BINARY_SIZE: OptInt = "max-binary-size";
        MAX_PAGE_SIZE: OptInt = "max-page-size";
        MAXIMUM_EXPANSION_SIZE: OptInt = "maximum-expansion-size";
        MDM_ENABLED: OptBool = "mdm-enabled";
        MDM_RULES_JSON_LOCATION: Str = "mdm-rules-json-location";
        NARRATIVE_ENABLED: OptBool = "narrative-enabled";
        NORMALIZED_QUANTITY_SEARCH_LEVEL: Enum = "normalized-quantity-search-level";
        OPENAPI_ENABLED: OptBool = "openapi-enabled";
        PARTITIONING: Bean = "partitioning";
        PRE_EXPAND_VALUE_SETS: OptBool = "pre-expand-value-sets";
        PRE_EXPAND_VALUE_SETS_DEFAULT_COUNT: OptInt = "pre-expand-value-sets-default-count";
        PRE_EXPAND_VALUE_SETS_MAX_COUNT: OptInt = "pre-expand-value-sets-max-count";
        REINDEX_THREAD_COUNT: OptInt = "reindex-thread-count";
        REMOTE_TERMINOLOGY_SERVICES_MAP: MapOf = "remote-terminology-services-map";
        RESOURCE_DBHISTORY_ENABLED: OptBool = "resource-dbhistory-enabled";
        RETAIN_CACHED_SEARCHES_MINS: OptLong = "retain-cached-searches-mins";
        REUSE_CACHED_SEARCH_RESULTS_MILLIS: OptLong = "reuse-cached-search-results-millis";
        SEARCH_INDEX_FULL_TEXT_ENABLED: Bool = "search-index-full-text-enabled";
        SEARCH_PREFETCH_THRESHOLDS: Collection = "search-prefetch-thresholds";
        SERVER_ADDRESS: Str = "server-address";
        SERVER_ID_STRATEGY: Enum = "server-id-strategy";
        STORE_META_SOURCE_INFORMATION: Enum = "store-meta-source-information";
        STORE_RESOURCE_IN_LUCENE_INDEX_ENABLED: OptBool = "store-resource-in-lucene-index-enabled";
        SUBSCRIPTION: Bean = "subscription";
        SUPPORTED_RESOURCE_TYPES: Collection = "supported-resource-types";
        TESTER: MapOf = "tester";
        UPLIFTED_REFCHAINS_ENABLED: Bool = "uplifted-refchains-enabled";
        USE_APACHE_ADDRESS_STRATEGY: OptBool = "use-apache-address-strategy";
        USE_APACHE_ADDRESS_STRATEGY_HTTPS: OptBool = "use-apache-address-strategy-https";
        USER_REQUEST_RETRY_VERSION_CONFLICTS_INTERCEPTOR_ENABLED: OptBool = "user-request-retry-version-conflicts-interceptor-enabled";
        VALIDATE_RESOURCE_STATUS_FOR_PACKAGE_UPLOAD: OptBool = "validate-resource-status-for-package-upload";
        VALIDATION: Bean = "validation";
        REMOTE_TERMINOLOGY_SERVICE: MapOf = "remote-terminology-service";
    }
}

#[cfg(test)]
mod tests;
