// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/bind/{Binder,IndexedElementsBinder,ArrayBinder,CollectionBinder,PlaceholdersResolver}.java
// and .../boot/convert/{DelimitedStringToArrayConverter,DelimitedStringToCollectionConverter,LenientObjectToEnumConverterFactory}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: only the binding config data loading does before the
// binder exists (single values and string lists, by name), with no check of unbound
// indexed children; the binder of task 17 owns that.

//! The binding config data loading needs: `spring.config.*` and `spring.profiles.*` as
//! values and lists, over a list of relaxed sources asked in order (design.md
//! section 3.1, last paragraph).
//!
//! A list is bound the way `IndexedElementsBinder` binds one: from the first source that
//! has the name itself (a comma-separated value, split and trimmed) or its `[0]` element
//! (then `[1]`, `[2]`, … from that source until one is missing).
//!
//! Every `String` value has its placeholders resolved, leniently, before it is converted
//! or split (config.placeholder.008), by the binder's [`Placeholders`]: the environment's
//! sources for the binder over the initial sources, the contributors for the binders over
//! loaded documents (`ConfigDataEnvironmentContributorPlaceholdersResolver`). A failure
//! while resolving is the cause of the bind failure of config.error.002 for the name being
//! bound (`Failed to bind properties under 'spring.config.import' to …`).

use crate::exception::JavaException;
use crate::name::ConfigurationPropertyName;
use crate::origin::Origin;
use crate::placeholder::{PlaceholderError, PropertySources};
use crate::sources::mapped::{ConfigurationProperty, ConfigurationPropertySource};
use crate::value::JavaValue;

use super::error::{BindFailure, ConfigDataFailure, InvalidValue};
use super::location::{delimited_list, java_trim};

/// Why a value's placeholders cannot be resolved while it is bound.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unresolved {
    /// An exception thrown while resolving: the cause of the `BindException`.
    Cause(JavaException),
    /// A failure that passes through the binder unchanged: an inner bind failure,
    /// `DEV-0032`, a `java.lang.StackOverflowError`.
    Fatal(ConfigDataFailure),
}

/// A binder's `PlaceholdersResolver`.
pub(crate) trait Placeholders {
    /// `resolvePlaceholders(value)`: a `String`'s placeholders resolved; any other value
    /// unchanged.
    fn resolve(&self, value: &JavaValue) -> Result<JavaValue, Unresolved>;
}

impl From<PlaceholderError> for Unresolved {
    fn from(e: PlaceholderError) -> Self {
        match e {
            PlaceholderError::Ambiguous(a) => Self::Fatal(ConfigDataFailure::Ambiguous(a)),
            other => Self::Cause(other.to_exception().expect("a Spring exception")),
        }
    }
}

/// `PropertySourcesPlaceholdersResolver`: the binder `Binder.get(environment)` makes.
impl Placeholders for PropertySources {
    fn resolve(&self, value: &JavaValue) -> Result<JavaValue, Unresolved> {
        self.resolve_placeholders(value).map_err(Unresolved::from)
    }
}

/// The root cause of an exception, as `BindFailureAnalyzer` prints it as the reason.
fn root_cause(mut e: JavaException) -> JavaException {
    while let Some(cause) = e.cause.take() {
        e = *cause;
    }
    e
}

/// `bindProperty`'s resolution of `property`, bound as `name` to `target`: a failure is the
/// `BindException` for that name.
fn resolve(
    placeholders: &dyn Placeholders,
    property: &ConfigurationProperty,
    name: &ConfigurationPropertyName,
    target: &'static str,
) -> Result<JavaValue, ConfigDataFailure> {
    placeholders.resolve(&property.value).map_err(|e| match e {
        Unresolved::Fatal(f) => f,
        Unresolved::Cause(e) => ConfigDataFailure::BindFailed(Box::new(BindFailure {
            name: name.to_string(),
            target,
            property: property.name.to_string(),
            value: property.value.to_java_string(),
            origin: property.origin.clone(),
            reason: root_cause(e),
        })),
    })
}

/// One bound element of a list.
#[derive(Clone, Debug)]
pub(crate) struct Element {
    /// The element's text.
    pub value: String,
    /// The origin of the property it came from.
    pub origin: Origin,
    /// The name of the property it came from: the list's own name for a
    /// comma-separated value, `name[i]` for an indexed element.
    pub name: ConfigurationPropertyName,
    /// That property's whole value, as a failure analysis prints it (`Value: "a b"`).
    pub property_value: String,
}

/// `ConfigurationPropertyName.of` for the fixed names config data binds.
pub(crate) fn name(text: &str) -> ConfigurationPropertyName {
    ConfigurationPropertyName::of(text).expect("a valid configuration property name")
}

fn get(
    source: &ConfigurationPropertySource,
    name: &ConfigurationPropertyName,
) -> Result<Option<ConfigurationProperty>, ConfigDataFailure> {
    source.get(name).map_err(ConfigDataFailure::Ambiguous)
}

/// The first value of `name` in `sources`.
pub(crate) fn find(
    sources: &[&ConfigurationPropertySource],
    name: &ConfigurationPropertyName,
) -> Result<Option<ConfigurationProperty>, ConfigDataFailure> {
    for source in sources {
        if let Some(property) = get(source, name)? {
            return Ok(Some(property));
        }
    }
    Ok(None)
}

/// The first value of `name` in `sources`, its placeholders resolved, as text.
pub(crate) fn bind_value(
    sources: &[&ConfigurationPropertySource],
    name: &ConfigurationPropertyName,
    placeholders: &dyn Placeholders,
    target: &'static str,
) -> Result<Option<(ConfigurationProperty, String)>, ConfigDataFailure> {
    let Some(property) = find(sources, name)? else {
        return Ok(None);
    };
    let value = resolve(placeholders, &property, name, target)?.to_java_string();
    Ok(Some((property, value)))
}

/// Binds `name` as a list of strings (`target`, of `element`s); `None` when no source has
/// it (unbound).
pub(crate) fn bind_list(
    sources: &[&ConfigurationPropertySource],
    root: &ConfigurationPropertyName,
    placeholders: &dyn Placeholders,
    target: &'static str,
    element: &'static str,
) -> Result<Option<Vec<Element>>, ConfigDataFailure> {
    for source in sources {
        if let Some(property) = get(source, root)? {
            // `bindValue`: the value's placeholders resolved, then a non-empty value
            // converted with the delimited-string converter; an empty one supplies an
            // empty list.
            let raw = property.value.to_java_string();
            let elements = match resolve(placeholders, &property, root, target)? {
                JavaValue::String(text) => delimited_list(&text, ",")
                    .iter()
                    .map(|part| Element {
                        value: java_trim(part).to_owned(),
                        origin: property.origin.clone(),
                        name: root.clone(),
                        property_value: raw.clone(),
                    })
                    .collect(),
                other => vec![Element {
                    value: other.to_java_string(),
                    origin: property.origin.clone(),
                    name: root.clone(),
                    property_value: raw,
                }],
            };
            return Ok(Some(elements));
        }
        let mut elements = Vec::new();
        for i in 0.. {
            let element_name = root
                .append_str(&format!("[{i}]"))
                .expect("an index is a valid name");
            let Some(property) = get(source, &element_name)? else {
                break;
            };
            let value = resolve(placeholders, &property, &element_name, element)?;
            elements.push(Element {
                value: value.to_java_string(),
                origin: property.origin.clone(),
                name: element_name,
                property_value: property.value.to_java_string(),
            });
        }
        if !elements.is_empty() {
            return Ok(Some(elements));
        }
    }
    Ok(None)
}

/// Binds `name` as a `Boolean` with Spring's `StringToBooleanConverter` (`true`, `on`,
/// `yes`, `1` and `false`, `off`, `no`, `0`, trimmed, in any case); `None` when no source
/// has it or its value is blank.
pub(crate) fn bind_boolean(
    sources: &[&ConfigurationPropertySource],
    name: &ConfigurationPropertyName,
    placeholders: &dyn Placeholders,
) -> Result<Option<bool>, ConfigDataFailure> {
    const BOOLEAN: &str = "java.lang.Boolean";
    let Some((property, text)) = bind_value(sources, name, placeholders, BOOLEAN)? else {
        return Ok(None);
    };
    let value = java_trim(&text).to_lowercase();
    match value.as_str() {
        "" => Ok(None),
        "true" | "on" | "yes" | "1" => Ok(Some(true)),
        "false" | "off" | "no" | "0" => Ok(Some(false)),
        _ => Err(ConfigDataFailure::InvalidValue(Box::new(InvalidValue {
            property: name.to_string(),
            value: property.value.to_java_string(),
            converted: text,
            origin: property.origin,
            target: BOOLEAN,
        }))),
    }
}

/// `LenientObjectToEnumConverterFactory`: the constant whose name equals the value, else
/// the one equal in lower-case letters and digits; `Ok(None)` for a blank value.
pub(crate) fn lenient_enum<'a>(value: &str, constants: &[&'a str]) -> Result<Option<&'a str>, ()> {
    let value = java_trim(value);
    if value.is_empty() {
        return Ok(None);
    }
    if let Some(c) = constants.iter().find(|c| **c == value) {
        return Ok(Some(c));
    }
    let canonical = |s: &str| -> String {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect()
    };
    let wanted = canonical(value);
    constants
        .iter()
        .find(|c| canonical(c) == wanted)
        .map(|c| Some(*c))
        .ok_or(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::sources::PropertySource;

    fn source(entries: &[(&str, &str)]) -> ConfigurationPropertySource {
        ConfigurationPropertySource::new(Arc::new(PropertySource::strings(
            "s",
            entries
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        )))
    }

    fn values(v: Option<Vec<Element>>) -> Option<Vec<String>> {
        v.map(|v| v.into_iter().map(|e| e.value).collect())
    }

    const LIST: &str = "java.util.List<java.lang.String>";
    const STRING: &str = "java.lang.String";

    fn bind_list(
        sources: &[&ConfigurationPropertySource],
        root: &ConfigurationPropertyName,
    ) -> Result<Option<Vec<Element>>, ConfigDataFailure> {
        super::bind_list(sources, root, &PropertySources::new(&[]), LIST, STRING)
    }

    #[test]
    fn lists_bind_from_the_first_source_that_has_them() {
        let a = source(&[
            ("spring.config.import[0]", "x"),
            ("spring.config.import[1]", "y"),
        ]);
        let b = source(&[("spring.config.import", " p , q,")]);
        let n = name("spring.config.import");
        assert_eq!(
            values(bind_list(&[&b, &a], &n).unwrap()).unwrap(),
            ["p", "q", ""]
        );
        assert_eq!(
            values(bind_list(&[&a, &b], &n).unwrap()).unwrap(),
            ["x", "y"]
        );
        let empty = source(&[("spring.config.import", "")]);
        assert_eq!(
            values(bind_list(&[&empty, &a], &n).unwrap()).unwrap(),
            Vec::<String>::new()
        );
        assert!(bind_list(&[], &n).unwrap().is_none());
    }

    // covers: config.placeholder.008
    #[test]
    fn placeholders_resolve_before_splitting_and_per_element() {
        let env = Arc::new(PropertySource::strings(
            "env",
            [
                ("LOCS".to_owned(), "a.yaml, b.yaml".to_owned()),
                ("ONE".to_owned(), "c.yaml".to_owned()),
            ],
        ));
        let placeholders = PropertySources::new(&[env]);
        let n = name("spring.config.import");
        let comma = source(&[("spring.config.import", "${LOCS},${NOPE:d.yaml}")]);
        let elements = super::bind_list(&[&comma], &n, &placeholders, LIST, STRING)
            .unwrap()
            .unwrap();
        let values: Vec<&str> = elements.iter().map(|e| e.value.as_str()).collect();
        assert_eq!(values, ["a.yaml", "b.yaml", "d.yaml"]);
        assert_eq!(elements[0].property_value, "${LOCS},${NOPE:d.yaml}");
        let indexed = source(&[("spring.config.import[0]", "${ONE}")]);
        assert_eq!(
            values_of(super::bind_list(
                &[&indexed],
                &n,
                &placeholders,
                LIST,
                STRING
            )),
            ["c.yaml"]
        );
        let flag = source(&[("spring.profiles.validate", "${NOPE:off}")]);
        assert_eq!(
            bind_boolean(&[&flag], &name("spring.profiles.validate"), &placeholders).unwrap(),
            Some(false)
        );
    }

    fn values_of(v: Result<Option<Vec<Element>>, ConfigDataFailure>) -> Vec<String> {
        values(v.unwrap()).unwrap()
    }

    // covers: config.placeholder.007
    #[test]
    fn a_resolution_failure_is_the_bind_failure_of_the_name_being_bound() {
        let doc = Arc::new(PropertySource::strings(
            "doc",
            [(
                "spring.config.import".to_owned(),
                "${spring.config.import}".to_owned(),
            )],
        ));
        let placeholders = PropertySources::new(std::slice::from_ref(&doc));
        let cps = ConfigurationPropertySource::new(doc);
        let n = name("spring.config.import");
        let Err(ConfigDataFailure::BindFailed(f)) =
            super::bind_list(&[&cps], &n, &placeholders, LIST, STRING)
        else {
            panic!("a bind failure");
        };
        assert_eq!(
            f.analysis().description,
            "Failed to bind properties under 'spring.config.import' to java.util.List<java.lang.String>:\n\n    \
             Property: spring.config.import\n    Value: \"${spring.config.import}\"\n    \
             Origin: \"spring.config.import\" from property source \"doc\"\n    \
             Reason: org.springframework.util.PlaceholderResolutionException: Circular placeholder \
             reference 'spring.config.import' in value \"${spring.config.import}\" <-- \
             \"${spring.config.import}\""
        );
        let indexed = source(&[("spring.config.import[0]", "${random.int(0)}")]);
        let Err(ConfigDataFailure::BindFailed(f)) =
            super::bind_list(&[&indexed], &n, &placeholders, LIST, STRING)
        else {
            panic!("a bind failure");
        };
        assert_eq!(f.name, "spring.config.import[0]");
        assert_eq!(f.target, STRING);
        assert_eq!(
            f.reason.to_java_string(),
            "java.lang.IllegalStateException: Bound must be positive."
        );
    }

    #[test]
    fn enums_convert_leniently() {
        let c = ["FAIL", "IGNORE"];
        assert_eq!(lenient_enum("IGNORE", &c), Ok(Some("IGNORE")));
        assert_eq!(lenient_enum(" ignore ", &c), Ok(Some("IGNORE")));
        assert_eq!(lenient_enum("", &c), Ok(None));
        assert_eq!(lenient_enum("nope", &c), Err(()));
    }
}
