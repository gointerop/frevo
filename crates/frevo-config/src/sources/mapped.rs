// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/source/{SpringConfigurationPropertySource,SpringIterableConfigurationPropertySource,DefaultPropertyMapper,SystemEnvironmentPropertyMapper,PropertyMapper,ConfigurationPropertyState}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the mapping cache is built once (every source here is
// immutable once assembled), and where Spring would pick one of several spellings by
// `HashSet` order the lookup fails instead (`DEV-0032`).

//! Relaxed lookup in one property source: Spring Boot's
//! `SpringIterableConfigurationPropertySource` with its name mappers (design.md
//! section 3.4).
//!
//! Every source name is mapped to a [`ConfigurationPropertyName`]:
//!
//! - by `DefaultPropertyMapper`, splitting at `.` (documents, arguments, JSON, system
//!   properties, and environment variables the next mapper cannot map);
//! - for the environment, first by `SystemEnvironmentPropertyMapper`: split at `_`, each
//!   element lower-cased, an all-digit element an index (`HAPI_FHIR_LOGICAL_URLS_0` is
//!   `hapi.fhir.logical.urls[0]`). A name with an element that is itself dotted
//!   (`hapi.fhir.default_page_size`, `--spring.config.location`) falls to the dotted
//!   mapper (config.env.003, .014).
//!
//! A property is looked up in a source in this order, the first value found winning:
//!
//! 1. for the environment, under the four names
//!    `SystemEnvironmentPropertyMapper.map` gives it, exactly: the uniform form and the
//!    legacy form (dashes as `_`) in upper case, then both in lower case
//!    (`HAPI_FHIR_DEFAULTPAGESIZE`, `HAPI_FHIR_DEFAULT_PAGE_SIZE`,
//!    `hapi_fhir_defaultpagesize`, `hapi_fhir_default_page_size`; config.env.001, .002,
//!    .004);
//! 2. under its canonical kebab-case name exactly (`hapi.fhir.default-page-size`), which
//!    is why that spelling wins over the others in one source (config.relaxed.006);
//! 3. under every source name that maps to a name equal to it (config.relaxed.001,
//!    .003, config.env.003). If two of those hold a value, HAPI takes one by `HashSet`
//!    iteration order; Frevo fails instead, naming both (`DEV-0032`,
//!    config.relaxed.007).
//!
//! A source name whose mapping holds no element (`--`, `__`, the empty name) is never
//! found. Mixed-case variables (`Hapi_Fhir_Default_Page_Size`) map to a name with one
//! element per word, so they bind nothing (config.env.004), and a doubled `_` drops an
//! element (`HAPI_FHIR__DEFAULT_PAGE_SIZE` is `hapi.fhir.default.page.size`).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use super::PropertySource;
use crate::name::{ConfigurationPropertyName, ToStringFormat};
use crate::origin::Origin;
use crate::value::JavaValue;

/// `ConfigurationPropertyState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyState {
    /// The source has at least one name beneath the one asked for.
    Present,
    /// It has none.
    Absent,
    /// It cannot tell (a source that cannot list its names).
    Unknown,
}

/// A value found for a property: `ConfigurationProperty`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigurationProperty {
    /// The property's name, as asked for.
    pub name: ConfigurationPropertyName,
    /// The name it is stored under in the source.
    pub source_name: String,
    /// The value.
    pub value: JavaValue,
    /// Where it came from.
    pub origin: Origin,
    /// The source's name.
    pub source: Arc<str>,
}

/// Two spellings of one property in one source, neither the canonical one (`DEV-0032`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmbiguousPropertyError {
    /// The property's canonical name.
    pub property: String,
    /// The source's name.
    pub source: String,
    /// Each spelling with its origin, in the source's order.
    pub spellings: Vec<(String, Origin)>,
}

impl fmt::Display for AmbiguousPropertyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Property '{}' is set more than once in property source \"{}\", by spellings that \
             are neither its canonical name nor each other:",
            self.property, self.source
        )?;
        for (spelling, origin) in &self.spellings {
            write!(f, "\n    \"{spelling}\" from {origin}")?;
        }
        Ok(())
    }
}

impl std::error::Error for AmbiguousPropertyError {}

/// `SystemEnvironmentPropertyMapper.map(String)`: `None` where Spring's mapper returns
/// `EMPTY` (an element that is itself several elements).
fn map_environment_name(name: &str) -> Option<ConfigurationPropertyName> {
    let process = |value: &str| {
        let lower = value.to_lowercase();
        if is_number(&lower) {
            format!("[{lower}]")
        } else {
            lower
        }
    };
    ConfigurationPropertyName::adapt_with(name, '_', Some(&process))
}

/// `string.chars().allMatch(Character::isDigit)` over Java `char`s: decimal digits of the
/// Basic Multilingual Plane (Unicode category `Nd`).
fn is_number(s: &str) -> bool {
    s.encode_utf16().all(is_java_digit)
}

/// `Character.isDigit(char)`: the BMP's `Nd` blocks of ten (Unicode 15, JDK 21).
fn is_java_digit(c: u16) -> bool {
    java_digit(c).is_some()
}

/// `Character.digit(char, 10)`: the value of a BMP decimal digit (Unicode category `Nd`),
/// `None` for any other `char`.
pub(crate) fn java_digit(c: u16) -> Option<u32> {
    const ZEROS: &[u16] = &[
        0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66,
        0x0CE6, 0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946,
        0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0,
        0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    ];
    ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&c))
        .map(|&zero| u32::from(c - zero))
}

/// `SystemEnvironmentPropertyMapper.map(ConfigurationPropertyName)`.
fn environment_candidates(name: &ConfigurationPropertyName) -> Vec<String> {
    let mut mapped: Vec<String> = Vec::with_capacity(4);
    for (format, upper) in [
        (ToStringFormat::SystemEnvironment, true),
        (ToStringFormat::LegacySystemEnvironment, true),
        (ToStringFormat::SystemEnvironment, false),
        (ToStringFormat::LegacySystemEnvironment, false),
    ] {
        let candidate = name.to_string_format(format, upper);
        if !mapped.contains(&candidate) {
            mapped.push(candidate);
        }
    }
    mapped
}

/// `SystemEnvironmentPropertyMapper.isAncestorOf`.
fn environment_is_ancestor_of(
    name: &ConfigurationPropertyName,
    candidate: &ConfigurationPropertyName,
) -> bool {
    if name.is_ancestor_of(candidate) {
        return true;
    }
    if !name.has_dashed_element() {
        return false;
    }
    name.as_system_environment_legacy_name()
        .is_some_and(|legacy| legacy.is_ancestor_of(candidate))
}

/// The mapped names of one source: `SpringIterableConfigurationPropertySource`'s
/// `Mappings`. A [`PropertySource`] is immutable once assembled, so it is built once per
/// source, on first use, and shared by every [`ConfigurationPropertySource`] over it
/// (`PropertySource::mappings`).
#[derive(Debug)]
pub(crate) struct Mappings {
    /// Mapped name to the source names that map to it, in source order.
    mappings: HashMap<ConfigurationPropertyName, Vec<String>>,
    /// The mapped names, in Spring's stream order.
    names: Vec<ConfigurationPropertyName>,
    /// Every proper ancestor of a mapped name (sources without the environment mapper).
    descendants: Option<HashSet<ConfigurationPropertyName>>,
}

impl Mappings {
    /// Maps every name of `source`.
    pub(crate) fn build(source: &PropertySource) -> Self {
        let is_env = source.is_system_environment();
        let property_names: Vec<&str> = source.property_names();
        // `Cache.tryUpdate`: each name is mapped by the first mapper that maps it to a
        // non-empty name, mapper by mapper.
        let mut reverse: Vec<(&str, ConfigurationPropertyName)> = Vec::new();
        let mut mapped: HashSet<&str> = HashSet::new();
        if is_env {
            for &n in &property_names {
                if let Some(name) = map_environment_name(n).filter(|m| !m.is_empty()) {
                    reverse.push((n, name));
                    mapped.insert(n);
                }
            }
        }
        for &n in &property_names {
            if mapped.contains(n) {
                continue;
            }
            let name = ConfigurationPropertyName::adapt(n, '.');
            if !name.is_empty() {
                reverse.push((n, name));
            }
        }
        let mut mappings: HashMap<ConfigurationPropertyName, Vec<String>> = HashMap::new();
        for (n, name) in &reverse {
            mappings
                .entry(name.clone())
                .or_default()
                .push((*n).to_owned());
        }
        let mut names: Vec<ConfigurationPropertyName> = Vec::with_capacity(reverse.len());
        if is_env {
            // Immutable: the mappings in the order they were made.
            names.extend(reverse.iter().map(|(_, name)| name.clone()));
        } else {
            let by_source: HashMap<&str, &ConfigurationPropertyName> =
                reverse.iter().map(|(n, name)| (*n, name)).collect();
            names.extend(
                property_names
                    .iter()
                    .filter_map(|n| by_source.get(n).map(|&name| name.clone())),
            );
        }
        let descendants = (!is_env).then(|| {
            let mut set = HashSet::new();
            for (_, name) in &reverse {
                let mut parent = name.parent();
                while !parent.is_empty() {
                    if !set.insert(parent.clone()) {
                        break;
                    }
                    parent = parent.parent();
                }
            }
            set
        });
        Self {
            mappings,
            names,
            descendants,
        }
    }
}

/// One property source with Spring's relaxed lookup.
#[derive(Clone, Debug)]
pub struct ConfigurationPropertySource {
    source: Arc<PropertySource>,
    /// The source's mapped names, shared with every other view of it.
    index: Arc<Mappings>,
}

impl ConfigurationPropertySource {
    /// `SpringConfigurationPropertySource.from(source)`.
    #[must_use]
    pub fn new(source: Arc<PropertySource>) -> Self {
        let index = source.mappings().clone();
        Self { source, index }
    }

    /// The underlying source.
    #[must_use]
    pub fn source(&self) -> &PropertySource {
        &self.source
    }

    /// The mapped names, in Spring's order (`stream()`); a name two spellings map to
    /// appears twice.
    #[must_use]
    pub fn names(&self) -> &[ConfigurationPropertyName] {
        &self.index.names
    }

    fn property(
        &self,
        name: &ConfigurationPropertyName,
        candidate: &str,
        value: &JavaValue,
    ) -> ConfigurationProperty {
        ConfigurationProperty {
            name: name.clone(),
            source_name: candidate.to_owned(),
            value: value.clone(),
            origin: self.source.origin(candidate),
            source: self.source.name_arc().clone(),
        }
    }

    /// `getConfigurationProperty(name)`.
    ///
    /// # Errors
    ///
    /// When the property is found only through relaxed matching and two spellings in
    /// this source hold a value (`DEV-0032`).
    pub fn get(
        &self,
        name: &ConfigurationPropertyName,
    ) -> Result<Option<ConfigurationProperty>, AmbiguousPropertyError> {
        self.get_canonical(name, &name.canonical())
    }

    /// [`Self::get`] with `name`'s canonical form already built, so that a caller asking
    /// several sources for one name builds it once.
    ///
    /// # Errors
    ///
    /// As [`Self::get`].
    pub(crate) fn get_canonical(
        &self,
        name: &ConfigurationPropertyName,
        canonical: &str,
    ) -> Result<Option<ConfigurationProperty>, AmbiguousPropertyError> {
        // Every candidate of the empty name is "", for which `PropertySourceOrigin`
        // throws, which Spring swallows; and no source name maps to it. A source with no
        // names has no value under any candidate.
        if name.is_empty() || self.source.is_empty() {
            return Ok(None);
        }
        if self.source.is_system_environment() {
            for candidate in environment_candidates(name) {
                if let Some(value) = self.source.get_exact(&candidate) {
                    return Ok(Some(self.property(name, &candidate, value)));
                }
            }
        }
        // `DefaultPropertyMapper.map(name)`: the canonical form.
        if let Some(value) = self.source.get_exact(canonical) {
            return Ok(Some(self.property(name, canonical, value)));
        }
        let Some(candidates) = self.index.mappings.get(name) else {
            return Ok(None);
        };
        let found: Vec<(&String, &JavaValue)> = candidates
            .iter()
            .filter_map(|c| self.source.get_exact(c).map(|v| (c, v)))
            .collect();
        match found.as_slice() {
            [] => Ok(None),
            [(candidate, value)] => Ok(Some(self.property(name, candidate, value))),
            _ => Err(AmbiguousPropertyError {
                property: canonical.to_owned(),
                source: self.source.name().to_owned(),
                spellings: found
                    .iter()
                    .map(|(c, _)| ((*c).clone(), self.source.origin(c)))
                    .collect(),
            }),
        }
    }

    /// `containsDescendantOf(name)`.
    #[must_use]
    pub fn contains_descendant_of(&self, name: &ConfigurationPropertyName) -> PropertyState {
        if let Some(descendants) = &self.index.descendants {
            if name.is_empty() && !descendants.is_empty() {
                return PropertyState::Present;
            }
            return if descendants.contains(name) {
                PropertyState::Present
            } else {
                PropertyState::Absent
            };
        }
        let present = self.index.names.iter().any(|candidate| {
            environment_is_ancestor_of(name, candidate) || name.is_ancestor_of(candidate)
        });
        if present {
            PropertyState::Present
        } else {
            PropertyState::Absent
        }
    }
}
