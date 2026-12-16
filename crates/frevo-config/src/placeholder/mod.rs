// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/bind/PropertySourcesPlaceholdersResolver.java
// and .../boot/context/properties/source/{ConfigurationPropertySourcesPropertySource,ConfigurationPropertySourcesPropertyResolver}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4, and from
// spring-framework/spring-core/src/main/java/org/springframework/core/env/{AbstractPropertyResolver,PropertySourcesPropertyResolver}.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present and 2012-present the original author or authors,
// licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the attached `configurationProperties` source is a first
// relaxed pass over the sources instead of a property source of its own, the `random`
// source is consulted where Spring Boot adds it instead of being held in the list, and a
// name two relaxed spellings in one source hold fails instead of being ignored
// (`DEV-0032`).

//! Placeholder resolution against the property sources (design.md section 3.5;
//! config.placeholder.001-.013).
//!
//! [`parser`] parses and resolves `${...}` as Spring Framework does; this module gives it
//! the values, as Spring Boot's environment does, in two ways:
//!
//! - [`PropertySources::resolve_placeholders`] is the binder's resolver
//!   (`PropertySourcesPlaceholdersResolver`): lenient, so an unresolvable placeholder
//!   stays as written and may then fail conversion (config.placeholder.004, .005). A
//!   placeholder's name is looked up first by the relaxed rules over every source, when it
//!   is a valid configuration property name (so `${hapi.fhir.mdm-rules-json-location}`
//!   finds `hapi.fhir.mdm_rules_json_location`, config.placeholder.003), then literally in
//!   each source in turn (`${MY_BASE}`, `${PID}`, `${requestVerb}`).
//! - [`PropertySources::get_property`] is `Environment.getProperty(key)`, the starter's
//!   named reads and conditions (`ConfigurationPropertySourcesPropertyResolver`): a valid
//!   name is looked up by the relaxed rules only, any other literally only; the value's
//!   placeholders are resolved strictly, so an unresolvable one fails
//!   (config.placeholder.011), with the escape character the JVM's
//!   `spring.placeholder.escapeCharacter.default` sets ([`default_escape_character`]).
//!
//! Both see the `random` source ([`random`]) just after the environment variables, and
//! the JVM's system properties of design.md section 3.6 (config.placeholder.012, .013).
//! A value that is not a `String` is a placeholder's value as `String.valueOf` gives it.

pub mod parser;
pub mod random;

use std::sync::Arc;

use crate::exception::JavaException;
use crate::name::ConfigurationPropertyName;
use crate::sources::mapped::{AmbiguousPropertyError, ConfigurationPropertySource};
use crate::sources::{PropertySource, SYSTEM_PROPERTIES};
use crate::value::JavaValue;

pub use parser::{ParseError, PlaceholderParser, PlaceholderResolutionException};
pub use random::RandomValuePropertySource;

/// `AbstractPropertyResolver.DEFAULT_PLACEHOLDER_ESCAPE_CHARACTER_PROPERTY_NAME`.
pub const ESCAPE_CHARACTER_PROPERTY: &str = "spring.placeholder.escapeCharacter.default";

/// Why a value's placeholders cannot be resolved.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaceholderError {
    /// `PlaceholderResolutionException`: a circular placeholder, or an unresolvable one
    /// where resolution is strict.
    Resolution(PlaceholderResolutionException),
    /// A source failed to give a value: a malformed `random.int(…)` range.
    Source(JavaException),
    /// A placeholder's name is spelled two relaxed ways in one source (`DEV-0032`).
    Ambiguous(AmbiguousPropertyError),
}

impl PlaceholderError {
    /// The exception Spring throws, for the failure output; `None` for `DEV-0032`, which
    /// is Frevo's own failure.
    #[must_use]
    pub fn to_exception(&self) -> Option<JavaException> {
        match self {
            Self::Resolution(e) => Some(e.to_exception()),
            Self::Source(e) => Some(e.clone()),
            Self::Ambiguous(_) => None,
        }
    }
}

impl From<ParseError<PlaceholderError>> for PlaceholderError {
    fn from(e: ParseError<PlaceholderError>) -> Self {
        match e {
            ParseError::Resolution(e) => Self::Resolution(e),
            ParseError::Resolver(e) => e,
        }
    }
}

/// `AbstractPropertyResolver.getDefaultEscapeCharacter()`: the JVM's system property
/// `spring.placeholder.escapeCharacter.default` (from `JAVA_TOOL_OPTIONS` or
/// `JDK_JAVA_OPTIONS`) sets the escape character of the environment's own resolution:
/// unset is `\`, empty is none, one character is that character.
///
/// # Errors
///
/// The `IllegalArgumentException` with which HAPI fails to start for a value of more than
/// one character, or for the character U+0000.
pub fn default_escape_character(
    system_properties: &PropertySource,
) -> Result<Option<char>, JavaException> {
    let Some(value) = system_properties.get_property(ESCAPE_CHARACTER_PROPERTY) else {
        return Ok(Some(parser::ESCAPE_CHARACTER));
    };
    let value = value.to_java_string();
    if value.is_empty() {
        return Ok(None);
    }
    let mut units = value.encode_utf16();
    match (units.next(), units.next()) {
        (Some(0), None) => Err(JavaException::new(
            "java.lang.IllegalArgumentException",
            format!(
                "Value for property [{ESCAPE_CHARACTER_PROPERTY}] must not be Character.MIN_VALUE"
            ),
        )),
        (Some(_), None) => Ok(value.chars().next()),
        _ => Err(JavaException::new(
            "java.lang.IllegalArgumentException",
            format!(
                "Value [{value}] for property [{ESCAPE_CHARACTER_PROPERTY}] must be a single \
                 character or an empty string"
            ),
        )),
    }
}

/// The environment's property sources, highest precedence first, as placeholder
/// resolution and the environment's named reads see them.
#[derive(Clone, Debug)]
pub struct PropertySources {
    sources: Vec<Arc<ConfigurationPropertySource>>,
    /// Where `random` ranks: before the source at this index.
    random_at: usize,
    escape: Option<char>,
}

impl PropertySources {
    /// The sources, with `random` after `systemEnvironment` (or last) and the escape
    /// character `\`.
    #[must_use]
    pub fn new(sources: &[Arc<PropertySource>]) -> Self {
        Self::of_configuration_sources(
            sources
                .iter()
                .map(|s| Arc::new(ConfigurationPropertySource::new(s.clone())))
                .collect(),
        )
    }

    /// The same over sources already mapped for relaxed lookup.
    #[must_use]
    pub fn of_configuration_sources(sources: Vec<Arc<ConfigurationPropertySource>>) -> Self {
        let random_at = random_position(sources.iter().map(|s| s.source()));
        Self {
            sources,
            random_at,
            escape: Some(parser::ESCAPE_CHARACTER),
        }
    }

    /// The environment as HAPI builds it: the escape character of its own resolution set
    /// by the system properties ([`default_escape_character`]).
    ///
    /// # Errors
    ///
    /// As [`default_escape_character`].
    pub fn environment(sources: &[Arc<PropertySource>]) -> Result<Self, JavaException> {
        let mut this = Self::new(sources);
        if let Some(system) = sources.iter().find(|s| s.name() == SYSTEM_PROPERTIES) {
            this.escape = default_escape_character(system)?;
        }
        Ok(this)
    }

    /// The sources.
    #[must_use]
    pub fn sources(&self) -> &[Arc<ConfigurationPropertySource>] {
        &self.sources
    }

    /// `ConfigurationPropertySourcesPropertySource.findConfigurationProperty(name)`'s
    /// value: the first source with the name by the relaxed rules.
    ///
    /// # Errors
    ///
    /// `DEV-0032`, as [`ConfigurationPropertySource::get`].
    pub fn find_relaxed(
        &self,
        name: &ConfigurationPropertyName,
    ) -> Result<Option<JavaValue>, PlaceholderError> {
        for (i, source) in self.sources.iter().enumerate() {
            if i == self.random_at {
                if let Some(value) = random_value(&name.to_string())? {
                    return Ok(Some(value));
                }
            }
            if let Some(property) = source.get(name).map_err(PlaceholderError::Ambiguous)? {
                return Ok(Some(property.value));
            }
        }
        if self.random_at == self.sources.len() {
            return random_value(&name.to_string());
        }
        Ok(None)
    }

    /// `PropertySourcesPropertyResolver.getProperty(key)`'s raw value: the first source
    /// that has exactly `key` (an environment variable by the environment's own rules,
    /// config.read.004).
    ///
    /// # Errors
    ///
    /// A malformed `random.*` range.
    pub fn find_literal(&self, key: &str) -> Result<Option<JavaValue>, PlaceholderError> {
        for (i, source) in self.sources.iter().enumerate() {
            if i == self.random_at {
                if let Some(value) = random_value(key)? {
                    return Ok(Some(value));
                }
            }
            if let Some(value) = source.source().get_property(key) {
                return Ok(Some(value.clone()));
            }
        }
        if self.random_at == self.sources.len() {
            return random_value(key);
        }
        Ok(None)
    }

    /// `PropertySourcesPlaceholdersResolver.resolvePlaceholder(placeholder)`: the
    /// attached relaxed source first, then each source literally.
    fn placeholder_value(&self, placeholder: &str) -> Result<Option<String>, PlaceholderError> {
        if let Some(name) = ConfigurationPropertyName::of_if_valid(placeholder) {
            if let Some(value) = self.find_relaxed(&name)? {
                return Ok(Some(value.to_java_string()));
            }
        }
        Ok(self.find_literal(placeholder)?.map(|v| v.to_java_string()))
    }

    /// `PropertySourcesPlaceholdersResolver.resolvePlaceholders(value)`, the binder's: a
    /// `String`'s placeholders resolved leniently, with the escape character `\`; any other
    /// value unchanged.
    ///
    /// # Errors
    ///
    /// A circular placeholder, a malformed `random.*` range, `DEV-0032`.
    pub fn resolve_placeholders(&self, value: &JavaValue) -> Result<JavaValue, PlaceholderError> {
        let JavaValue::String(text) = value else {
            return Ok(value.clone());
        };
        let mut resolver = |key: &str| self.placeholder_value(key);
        Ok(JavaValue::String(
            PlaceholderParser::lenient().replace_placeholders(text, &mut resolver)?,
        ))
    }

    /// `ConfigurationPropertySourcesPropertyResolver.findPropertyValue(key)`: a valid name
    /// by the relaxed rules only, any other literally only.
    fn property_value(&self, key: &str) -> Result<Option<JavaValue>, PlaceholderError> {
        match ConfigurationPropertyName::of_if_valid(key) {
            Some(name) => self.find_relaxed(&name),
            None => self.find_literal(key),
        }
    }

    /// `Environment.getProperty(key)`: the value as text, its placeholders resolved
    /// strictly.
    ///
    /// # Errors
    ///
    /// An unresolvable or circular placeholder, a malformed `random.*` range, `DEV-0032`.
    pub fn get_property(&self, key: &str) -> Result<Option<String>, PlaceholderError> {
        let Some(value) = self.property_value(key)? else {
            return Ok(None);
        };
        match value {
            JavaValue::String(text) => self.resolve_required_placeholders(&text).map(Some),
            other => Ok(Some(other.to_java_string())),
        }
    }

    /// `PropertySourcesPropertyResolver.getProperty(key)` with
    /// `setIgnoreUnresolvableNestedPlaceholders(true)`, as `LoggingSystemProperties` reads
    /// `spring.application.name`: the raw value, a `String`'s placeholders resolved
    /// leniently, any other value unchanged.
    ///
    /// # Errors
    ///
    /// A circular placeholder, a malformed `random.*` range, `DEV-0032`.
    pub fn get_value_leniently(&self, key: &str) -> Result<Option<JavaValue>, PlaceholderError> {
        match self.property_value(key)? {
            Some(JavaValue::String(text)) => Ok(Some(JavaValue::String(
                self.resolve_placeholders_leniently(&text)?,
            ))),
            other => Ok(other),
        }
    }

    /// `resolveRequiredPlaceholders(text)`: strict, each placeholder's value as
    /// `getPropertyAsRawString` gives it.
    ///
    /// # Errors
    ///
    /// As [`Self::get_property`].
    pub fn resolve_required_placeholders(&self, text: &str) -> Result<String, PlaceholderError> {
        self.resolve_environment(text, false)
    }

    /// `Environment.resolvePlaceholders(text)`: the environment's own resolution, lenient,
    /// so an unresolvable placeholder stays as written (the component scan's base packages,
    /// `ComponentScanAnnotationParser.parse`).
    ///
    /// # Errors
    ///
    /// A circular placeholder, a malformed `random.*` range, `DEV-0032`.
    pub fn resolve_placeholders_leniently(&self, text: &str) -> Result<String, PlaceholderError> {
        self.resolve_environment(text, true)
    }

    fn resolve_environment(&self, text: &str, lenient: bool) -> Result<String, PlaceholderError> {
        if text.is_empty() {
            return Ok(String::new());
        }
        let mut resolver = |key: &str| -> Result<Option<String>, PlaceholderError> {
            Ok(self.property_value(key)?.map(|v| v.to_java_string()))
        };
        Ok(PlaceholderParser::new(self.escape, lenient)
            .replace_placeholders(text, &mut resolver)?)
    }

    /// `Environment.containsProperty(key)`
    /// (`ConfigurationPropertySourcesPropertyResolver.containsProperty`): a valid name found by
    /// the relaxed rules, else any source that holds exactly `key`, even with no value (a JSON
    /// `null`), as `@ConditionalOnProperty` asks before it reads the value.
    ///
    /// # Errors
    ///
    /// `DEV-0032`; a malformed `random.*` range.
    pub fn contains_property(&self, key: &str) -> Result<bool, PlaceholderError> {
        if let Some(name) = ConfigurationPropertyName::of_if_valid(key) {
            if self.find_relaxed(&name)?.is_some() {
                return Ok(true);
            }
        }
        for (i, source) in self.sources.iter().enumerate() {
            if i == self.random_at && random_value(key)?.is_some() {
                return Ok(true);
            }
            if source.source().contains_property(key) {
                return Ok(true);
            }
        }
        Ok(self.random_at == self.sources.len() && random_value(key)?.is_some())
    }
}

/// Where `RandomValuePropertySource.addToEnvironment` puts `random`: after
/// `systemEnvironment`, or last.
pub(crate) fn random_position<'a>(sources: impl Iterator<Item = &'a PropertySource>) -> usize {
    let mut count = 0;
    let mut at = None;
    for (i, source) in sources.enumerate() {
        count = i + 1;
        if at.is_none() && source.is_system_environment() {
            at = Some(i + 1);
        }
    }
    at.unwrap_or(count)
}

/// The `random` source's value for `key`.
pub(crate) fn random_value(key: &str) -> Result<Option<JavaValue>, PlaceholderError> {
    RandomValuePropertySource
        .get_property(key)
        .transpose()
        .map_err(PlaceholderError::Source)
}

#[cfg(test)]
mod tests;
