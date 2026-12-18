//! The descriptor tables of the starter's properties classes (design.md section 5.1): the
//! types, one static table per class ([`app_properties`], task 15; [`cds_hooks`], [`cr`],
//! [`clinical_reasoning`], [`cql_translator`], [`package_installation_spec`] and
//! [`elasticsearch`], task 16), and the beans HAPI binds with their prefixes
//! ([`PROPERTIES_BEANS`], [`ELASTICSEARCH_BEAN`]), which [`crate::binder`] walks.
//!
//! A table is data, not code: per bean property its canonical name, its Java type
//! ([`JavaType`], which also drives conversion, [`crate::convert`]), how it is reached
//! ([`Access`]), its class default ([`ClassDefault`]) and its quirk if any ([`Quirk`]).
//! Every table is a `static`, so a nested class is referenced as
//! `JavaType::Bean(&CORS)` and an enum as `JavaType::Enum(&FHIR_VERSION)`.
//!
//! The binder's contract ([`crate::binder`], task 17), stated here so that the tables carry
//! what it needs:
//!
//! - It binds a [`BeanDescriptor`] at a prefix over the final property sources, asking
//!   for each property `prefix.name` (design.md section 5.2), in the order of
//!   [`BeanDescriptor::properties`], which is `JavaBeanBinder`'s: the class's declared
//!   methods sorted by name, a property first seen at its first getter or setter, then
//!   the superclass's.
//! - It resolves a found value's placeholders leniently
//!   (`crate::placeholder::PropertySources::resolve_placeholders`) and converts it with
//!   [`crate::convert::convert`] to the property's [`JavaType`]. `Ok(None)` (an empty
//!   value of a type other than text or a collection) leaves the property as it is.
//! - On [`crate::convert::ConversionError::is_converter_not_found`] for a
//!   [`JavaType::Bean`] property it binds the bean's own properties instead, and reports
//!   the conversion error only when none bound (config.object.003, .004).
//! - A failure is the failure analysis of config.error.002: `Failed to bind properties
//!   under '<name>' to <type>` (the property's [`JavaType`] as `Display` prints it, or the
//!   top-level class with [`BeanDescriptor::cglib`]'s suffix), the property, its raw
//!   value and origin, and [`crate::convert::ConversionError::reason`]; the action lists
//!   [`crate::convert::ConversionError::valid_values`] when there are any.

use crate::convert::JavaType;

pub mod app_properties;
pub mod cds_hooks;
pub mod clinical_reasoning;
pub mod cql_translator;
pub mod cr;
pub mod elasticsearch;
pub mod package_installation_spec;

#[cfg(test)]
mod tests;

/// The starter's nine `@ConfigurationProperties` beans, each with the prefix it is bound at,
/// in the order the effective-configuration document lists them (design.md section 8). The
/// prefixes overlap: a key beneath `hapi.fhir.cr.cql.compiler` binds `CrProperties`,
/// `CqlProperties` and `CqlCompilerProperties` alike (config.error.008).
pub static PROPERTIES_BEANS: [(&str, &BeanDescriptor); 9] = [
    ("hapi.fhir", &app_properties::APP_PROPERTIES),
    ("hapi.fhir.cdshooks", &cds_hooks::CDS_HOOKS_PROPERTIES),
    ("hapi.fhir.cr", &cr::CR_PROPERTIES),
    ("hapi.fhir.cr.caregaps", &cr::CARE_GAPS_PROPERTIES),
    ("hapi.fhir.cr.cql", &cr::CQL_PROPERTIES),
    ("hapi.fhir.cr.cql.compiler", &cr::CQL_COMPILER_PROPERTIES),
    ("hapi.fhir.cr.cql.runtime", &cr::CQL_RUNTIME_PROPERTIES),
    (
        "hapi.fhir.cr.cql.terminology",
        &cr::CQL_TERMINOLOGY_PROPERTIES,
    ),
    ("hapi.fhir.cr.cql.data", &cr::CQL_DATA),
];

/// Spring Boot's `ElasticsearchProperties` and its prefix, bound only by the `elasticsearch`
/// gate's condition (config.gate.020, config.gate.024) and not reported in the document.
pub static ELASTICSEARCH_BEAN: (&str, &BeanDescriptor) = (
    "spring.elasticsearch",
    &elasticsearch::ELASTICSEARCH_PROPERTIES,
);

/// One properties class: `AppProperties`, a nested class such as `AppProperties$Cors`,
/// `CrProperties`, and so on, and Spring Boot's `ElasticsearchProperties`.
#[derive(Debug, PartialEq, Eq)]
pub struct BeanDescriptor {
    /// The binary class name (`ca.uhn.fhir.jpa.starter.AppProperties$Cors`), as
    /// conversion failures print it.
    pub class: &'static str,
    /// Whether the bean HAPI binds is a CGLIB proxy of a `@Configuration` class, so a
    /// failure binding the bean itself names `<class>$$SpringCGLIB$$0`
    /// (`CqlProperties`, `CqlData`, `CqlTerminologyProperties`; config.unknown.008).
    pub cglib: bool,
    /// The bean properties, in `JavaBeanBinder`'s order.
    pub properties: &'static [PropertyDescriptor],
}

impl BeanDescriptor {
    /// The properties with a getter, which the effective-configuration document reports
    /// (config.dump.002): every property but [`Access::SetterOnly`] and
    /// [`Access::DerivedGetter`] ones, each under the name it is reported as
    /// ([`Quirk::ReportedAs`]); then, for a derived getter with [`Quirk::Flattens`], each
    /// name it lists with the setter-only property that supplies its value (design.md
    /// section 8).
    pub fn reported(&self) -> impl Iterator<Item = (&'static str, &'static PropertyDescriptor)> {
        let properties = self.properties;
        let own = properties.iter().filter_map(|p| match p.access {
            Access::GetterAndSetter | Access::GetterOnly => Some((p.reported_name(), p)),
            Access::SetterOnly | Access::DerivedGetter => None,
        });
        let flattened = properties
            .iter()
            .filter_map(|p| match p.quirk {
                Some(Quirk::Flattens(names)) => Some(names),
                _ => None,
            })
            .flatten()
            .map(move |&(reported, source)| {
                let p = properties
                    .iter()
                    .find(|p| p.name == source)
                    .unwrap_or_else(|| panic!("{source}: no such property to flatten"));
                (reported, p)
            });
        own.chain(flattened)
    }

    /// The property with canonical name `name`.
    #[must_use]
    pub fn property(&self, name: &str) -> Option<&PropertyDescriptor> {
        self.properties.iter().find(|p| p.name == name)
    }
}

/// One bean property.
#[derive(Debug, PartialEq, Eq)]
pub struct PropertyDescriptor {
    /// The canonical name: the bean property name in dashed form, from the getter or
    /// setter, not the field (`error-severity-level`, config.relaxed.004).
    pub name: &'static str,
    /// The property type, as the setter's parameter (or the getter's return type when
    /// there is no setter) declares it, primitives included.
    pub ty: JavaType,
    /// How the binder reaches it.
    pub access: Access,
    /// The value a new instance has.
    pub default: ClassDefault,
    /// Behaviour of the setter the binder must reproduce.
    pub quirk: Option<Quirk>,
}

impl PropertyDescriptor {
    /// A property with no quirk.
    #[must_use]
    pub const fn new(
        name: &'static str,
        ty: JavaType,
        access: Access,
        default: ClassDefault,
    ) -> Self {
        Self {
            name,
            ty,
            access,
            default,
            quirk: None,
        }
    }

    /// The same property with `quirk`.
    #[must_use]
    pub const fn with_quirk(self, quirk: Quirk) -> Self {
        Self {
            quirk: Some(quirk),
            ..self
        }
    }

    /// The name the effective-configuration document reports the property's getter under.
    #[must_use]
    pub fn reported_name(&self) -> &'static str {
        match self.quirk {
            Some(Quirk::ReportedAs(name)) => name,
            _ => self.name,
        }
    }
}

/// How a bean property is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// A getter and a setter.
    GetterAndSetter,
    /// A setter only: bound, never read back by a getter of its own
    /// (`CqlTerminologyProperties`; `AppProperties.remote-terminology-service`, whose field
    /// another property's getter returns, [`Quirk::ReportedAs`]).
    SetterOnly,
    /// A getter only. A bound value that differs from the current one fails with `No
    /// setter found for property: <name>` (config.unknown.005, .006); a collection is
    /// bound into the existing instance, which needs no setter (config.collection.006), and
    /// so is a nested object the getter returns every time (`ElasticsearchProperties`'
    /// `restclient`, [`ClassDefault::NewBean`]).
    GetterOnly,
    /// A getter that returns a new object on every call and has no setter: binding
    /// anything beneath it fails with `No setter found` (config.unknown.008). Not
    /// reported in the effective-configuration document, unless it has
    /// [`Quirk::Flattens`]. Its type is the [`JavaType::Bean`] it returns and its default
    /// [`ClassDefault::NewBean`], so the binder can tell whether anything beneath it binds.
    DerivedGetter,
}

/// The class default of a property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassDefault {
    /// `null`.
    Null,
    /// A `boolean` or `Boolean`.
    Boolean(bool),
    /// An `int` or `Integer`.
    Integer(i32),
    /// A `long` or `Long`.
    Long(i64),
    /// A `String`.
    String(&'static str),
    /// An enum constant, by name.
    Enum(&'static str),
    /// A `java.time.Duration` of this many milliseconds.
    DurationMillis(i64),
    /// A `List` or `Set` with these elements, in insertion order (empty for `new
    /// ArrayList<>()` and `new HashSet<>()`, whatever the element type).
    Strings(&'static [&'static str]),
    /// An empty `Map`.
    EmptyMap,
    /// A new instance of the property's [`JavaType::Bean`] (`new Cors()`), as opposed to
    /// [`ClassDefault::Null`] (config.object.005).
    NewBean,
}

/// A setter's behaviour beyond storing its argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quirk {
    /// The setter stores `null` for `0` (`setReuse_cached_search_results_millis`,
    /// config.key.008).
    ZeroIsNull,
    /// A getter with no setter that returns the field of another, setter-only property,
    /// named here: the document reports this getter's value under that name and not under
    /// its own, while binding beneath this property's own name fails as any setter-less
    /// property does (`getRemoteTerminologyServicesMap` and
    /// `setRemote_terminology_service`; keys.md section 1, config.unknown.006).
    ReportedAs(&'static str),
    /// A derived getter whose object the document reports in place of the bean's own
    /// properties: each pair is a name the object's getter reports and the setter-only
    /// property of this bean whose value it returns
    /// (`CqlTerminologyProperties.getTerminologySettings()`, whose
    /// `valueset-pre-expansion-mode` is the field of `setValueSetPreExpansionMode`;
    /// design.md section 8).
    Flattens(&'static [(&'static str, &'static str)]),
}
