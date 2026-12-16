//! The descriptor tables of the starter's properties classes (design.md section 5.1): the
//! types tasks 15 and 16 fill with one static table per class, and the binder of task 17
//! walks.
//!
//! A table is data, not code: per bean property its canonical name, its Java type
//! ([`JavaType`], which also drives conversion, [`crate::convert`]), how it is reached
//! ([`Access`]), its class default ([`ClassDefault`]) and its quirk if any ([`Quirk`]).
//! Every table is a `static`, so a nested class is referenced as
//! `JavaType::Bean(&CORS)` and an enum as `JavaType::Enum(&FHIR_VERSION)`.
//!
//! The binder's contract (task 17), stated here so that the tables carry what it needs:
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

/// How a bean property is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// A getter and a setter.
    GetterAndSetter,
    /// A setter only: bound, never read back by a getter (`CqlTerminologyProperties`).
    SetterOnly,
    /// A getter only. A bound value that differs from the current one fails with `No
    /// setter found for property: <name>` (config.unknown.005, .006); a collection is
    /// bound into the existing instance, which needs no setter (config.collection.006).
    GetterOnly,
    /// A getter that returns a new object on every call and has no setter: binding
    /// anything beneath it fails with `No setter found` (config.unknown.008). Not
    /// reported in the effective-configuration document.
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
    /// ArrayList<>()`).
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
}
