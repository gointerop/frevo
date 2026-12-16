// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/bind/{Binder,IndexedElementsBinder,ArrayBinder,CollectionBinder}.java
// and .../boot/convert/{DelimitedStringToArrayConverter,DelimitedStringToCollectionConverter,LenientObjectToEnumConverterFactory}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: only the binding config data loading does before the
// binder exists (single values and string lists, by name), with no placeholder resolution
// and no check of unbound indexed children; the binder of task 17 owns both.

//! The binding config data loading needs: `spring.config.*` and `spring.profiles.*` as
//! values and lists, over a list of relaxed sources asked in order (design.md
//! section 3.1, last paragraph).
//!
//! A list is bound the way `IndexedElementsBinder` binds one: from the first source that
//! has the name itself (a comma-separated value, split and trimmed) or its `[0]` element
//! (then `[1]`, `[2]`, … from that source until one is missing).

use crate::name::ConfigurationPropertyName;
use crate::origin::Origin;
use crate::sources::mapped::{ConfigurationProperty, ConfigurationPropertySource};

use super::error::ConfigDataFailure;
use super::location::{delimited_list, java_trim};

/// One bound element of a list.
#[derive(Clone, Debug)]
pub(crate) struct Element {
    /// The element's text.
    pub value: String,
    /// The origin of the property it came from.
    pub origin: Origin,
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

/// Binds `name` as a list of strings; `None` when no source has it (unbound).
pub(crate) fn bind_list(
    sources: &[&ConfigurationPropertySource],
    root: &ConfigurationPropertyName,
) -> Result<Option<Vec<Element>>, ConfigDataFailure> {
    for source in sources {
        if let Some(property) = get(source, root)? {
            // `bindValue`: a non-empty value converted with the delimited-string
            // converter; an empty one supplies an empty list.
            let elements = match property.value.as_str() {
                Some(text) => delimited_list(text, ",")
                    .iter()
                    .map(|part| Element {
                        value: java_trim(part).to_owned(),
                        origin: property.origin.clone(),
                    })
                    .collect(),
                None => vec![Element {
                    value: property.value.to_java_string(),
                    origin: property.origin.clone(),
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
            elements.push(Element {
                value: property.value.to_java_string(),
                origin: property.origin,
            });
        }
        if !elements.is_empty() {
            return Ok(Some(elements));
        }
    }
    Ok(None)
}

/// Binds `name` as a `Set<String>`: the list, each value kept once, first position.
pub(crate) fn bind_set(
    sources: &[&ConfigurationPropertySource],
    root: &ConfigurationPropertyName,
) -> Result<Option<Vec<String>>, ConfigDataFailure> {
    Ok(bind_list(sources, root)?.map(|elements| {
        let mut set: Vec<String> = Vec::with_capacity(elements.len());
        for e in elements {
            if !set.contains(&e.value) {
                set.push(e.value);
            }
        }
        set
    }))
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
        let set = bind_set(
            &[&source(&[("spring.profiles.active", "a,b,a")])],
            &name("spring.profiles.active"),
        )
        .unwrap();
        assert_eq!(set.unwrap(), ["a", "b"]);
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
