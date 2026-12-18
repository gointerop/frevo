// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/config/{ConfigDataNotFoundFailureAnalyzer,ConfigDataLocationNotFoundException,ConfigDataResourceNotFoundException,InactiveConfigDataAccessException,InvalidConfigDataPropertyException}.java
// and .../boot/diagnostics/analyzer/BindFailureAnalyzer.java at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the exceptions are values, and a not-found exception is
// carried as the failure analysis Spring Boot prints for it.

//! Why config data cannot be loaded.

use std::fmt;

use super::location::{ConfigDataLocation, OPTIONAL_PREFIX};
use crate::convert::{EnumType, JavaType, convert};
use crate::exception::JavaException;
use crate::origin::Origin;
use crate::sources::mapped::AmbiguousPropertyError;
use crate::value::JavaValue;
use crate::yaml::YamlError;

/// A startup failure while config data is loaded, before the application context exists
/// (config.error.008's environment-preparation kind).
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigDataFailure {
    /// The failure-analysis form of config.error.002: a missing location or resource
    /// (config.source.008, .016, .017, .028).
    NotFound(FailureAnalysis),
    /// The run-failed form of config.error.007 (config.source.020, .027, .029).
    RunFailed(JavaException),
    /// A YAML document cannot be loaded; the run-failed form prints the exception's own
    /// text (config.yaml.003, .016).
    Yaml(YamlError),
    /// A relaxed name is spelled two ways in one source (`DEV-0032`).
    Ambiguous(AmbiguousPropertyError),
    /// A configuration-data property has a value its type does not accept.
    InvalidValue(Box<InvalidValue>),
    /// A bind handler rejected a bound value: the failure-analysis form of
    /// config.error.002 that `BindFailureAnalyzer` prints (config.profile.015).
    BindFailed(Box<BindFailure>),
}

impl fmt::Display for ConfigDataFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(analysis) => {
                write!(f, "{}\n{}", analysis.description, analysis.action)
            }
            Self::RunFailed(e) => e.fmt(f),
            Self::Yaml(e) => e.fmt(f),
            Self::Ambiguous(e) => e.fmt(f),
            Self::InvalidValue(e) => e.fmt(f),
            Self::BindFailed(e) => {
                let analysis = e.analysis();
                write!(f, "{}\n{}", analysis.description, analysis.action)
            }
        }
    }
}

impl std::error::Error for ConfigDataFailure {}

/// The description and action of a `FailureAnalysis`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureAnalysis {
    /// The `Description:` text.
    pub description: String,
    /// The `Action:` text.
    pub action: String,
}

/// A configuration-data property whose value its type does not accept (a
/// `spring.config.on-not-found` that is not a `ConfigDataNotFoundAction`, say).
#[derive(Clone, Debug, PartialEq)]
pub struct InvalidValue {
    /// The property, canonically (`spring.config.on-not-found`).
    pub property: String,
    /// The value as written (the failure analysis's `Value:`).
    pub value: String,
    /// The value after its placeholders are resolved: what conversion was given.
    pub converted: String,
    /// Where it was written.
    pub origin: Origin,
    /// The Java type it should convert to.
    pub target: &'static str,
}

/// `ConfigDataNotFoundAction`, as the converter sees it.
static NOT_FOUND_ACTION: EnumType = EnumType {
    class: "org.springframework.boot.context.config.ConfigDataNotFoundAction",
    constants: &["FAIL", "IGNORE"],
};

/// `CloudPlatform`, as the converter sees it.
static CLOUD_PLATFORM: EnumType = EnumType {
    class: "org.springframework.boot.cloud.CloudPlatform",
    constants: &super::profiles::CloudPlatform::NAMES,
};

impl InvalidValue {
    /// The type conversion was asked for.
    fn java_type(&self) -> Option<JavaType> {
        match self.target {
            "java.lang.Boolean" => Some(JavaType::Boolean),
            t if t == NOT_FOUND_ACTION.class => Some(JavaType::Enum(&NOT_FOUND_ACTION)),
            t if t == CLOUD_PLATFORM.class => Some(JavaType::Enum(&CLOUD_PLATFORM)),
            _ => None,
        }
    }

    /// `BindFailureAnalyzer.analyzeGenericBindException` for the `BindException` whose
    /// cause is the `ConversionFailedException` of the resolved value: the failure-analysis
    /// form of config.error.002, with the enum action for an enum target.
    #[must_use]
    pub fn analysis(&self) -> FailureAnalysis {
        let error = self
            .java_type()
            .and_then(|t| convert(&JavaValue::String(self.converted.clone()), &t).err());
        let (reason, valid) = match &error {
            Some(e) => (e.reason(), e.valid_values()),
            None => (
                format!(
                    "org.springframework.boot.context.properties.bind.BindException: Failed to \
                     bind properties under '{}' to {}",
                    self.property, self.target
                ),
                Vec::new(),
            ),
        };
        let mut action = String::from("Update your application's configuration");
        if !valid.is_empty() {
            action.push_str(". The following values are valid:\n");
            for v in valid {
                action.push_str(&format!("\n    {v}"));
            }
        }
        FailureAnalysis {
            description: format!(
                "Failed to bind properties under '{}' to {}:\n\n    Property: {}\n    Value: \"{}\"\n    Origin: {}\n    Reason: {reason}",
                self.property, self.target, self.property, self.value, self.origin
            ),
            action,
        }
    }
}

impl fmt::Display for InvalidValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Failed to bind properties under '{}' to {}: value \"{}\" from {}",
            self.property, self.target, self.value, self.origin
        )
    }
}

/// A `BindException` whose cause is not a conversion failure, as `BindFailureAnalyzer`
/// reports it: the profile validator's rejection of a profile name.
#[derive(Clone, Debug, PartialEq)]
pub struct BindFailure {
    /// The name being bound when the handler failed (`spring.profiles.active`, or
    /// `spring.profiles.active[1]` for an indexed element).
    pub name: String,
    /// The Java type it was bound to (`java.util.Set<java.lang.String>`).
    pub target: &'static str,
    /// The property the value came from, canonically.
    pub property: String,
    /// That property's value.
    pub value: String,
    /// Where it was written.
    pub origin: Origin,
    /// The root cause, printed as `Reason:`.
    pub reason: JavaException,
}

impl BindFailure {
    /// `BindFailureAnalyzer.analyzeGenericBindException`.
    #[must_use]
    pub fn analysis(&self) -> FailureAnalysis {
        FailureAnalysis {
            description: format!(
                "Failed to bind properties under '{}' to {}:\n\n    Property: {}\n    Value: \"{}\"\n    Origin: {}\n    Reason: {}",
                self.name,
                self.target,
                self.property,
                self.value,
                self.origin,
                self.reason.to_java_string()
            ),
            action: "Update your application's configuration".to_owned(),
        }
    }
}

/// A `ConfigDataNotFoundException`.
#[derive(Clone, Debug)]
pub(crate) enum NotFound {
    /// `ConfigDataLocationNotFoundException`.
    Location(ConfigDataLocation),
    /// `ConfigDataResourceNotFoundException`: the resource's text and, once the importer
    /// attaches it, the location that named it.
    Resource {
        resource: String,
        location: Option<ConfigDataLocation>,
    },
}

impl NotFound {
    /// `ConfigDataNotFoundFailureAnalyzer.analyze`.
    pub(crate) fn analysis(&self) -> FailureAnalysis {
        let (reference, location) = match self {
            Self::Location(location) => (format!("location '{location}'"), Some(location)),
            Self::Resource { resource, location } => {
                let mut reference = format!("resource '{resource}'");
                if let Some(location) = location {
                    reference.push_str(&format!(" via location '{location}'"));
                }
                (reference, location.as_ref())
            }
        };
        let mut action = String::from("Check that the value ");
        if let Some(location) = location {
            action.push_str(&format!("'{location}' "));
            if let Some(origin) = location.origin() {
                action.push_str(&format!("at {origin} "));
            }
        }
        action.push_str("is correct");
        if location.is_some_and(|l| !l.is_optional()) {
            action.push_str(&format!(", or prefix it with '{OPTIONAL_PREFIX}'"));
        }
        FailureAnalysis {
            description: format!("Config data {reference} does not exist"),
            action,
        }
    }

    pub(crate) fn into_failure(self) -> ConfigDataFailure {
        ConfigDataFailure::NotFound(self.analysis())
    }
}

/// `org.springframework.boot.context.config.InactiveConfigDataAccessException`'s class.
pub(crate) const INACTIVE_ACCESS: &str =
    "org.springframework.boot.context.config.InactiveConfigDataAccessException";

/// `org.springframework.boot.context.config.InactiveConfigDataAccessException`, thrown.
pub(crate) fn inactive_access(
    source: &str,
    resource: Option<&str>,
    property: &str,
    origin: Option<&Origin>,
) -> ConfigDataFailure {
    ConfigDataFailure::RunFailed(inactive_exception(source, resource, property, origin))
}

/// `new InactiveConfigDataAccessException(propertySource, location, propertyName, origin)`.
pub(crate) fn inactive_exception(
    source: &str,
    resource: Option<&str>,
    property: &str,
    origin: Option<&Origin>,
) -> JavaException {
    let mut message = format!("Inactive property source '{source}");
    if let Some(resource) = resource {
        message.push_str(&format!("' imported from location '{resource}"));
    }
    message.push_str(&format!("' cannot contain property '{property}'"));
    if let Some(origin) = origin {
        message.push_str(&format!(" [origin: {origin}]"));
    }
    JavaException::new(INACTIVE_ACCESS, message)
}

/// `catch (BindException ex) { if (ex.getCause() instanceof InactiveConfigDataAccessException
/// inactive) throw inactive; }`: where Spring Boot rethrows an inactive access that a
/// binder wrapped (`createActivationContext`, `withProfiles`).
pub(crate) fn unwrap_inactive(failure: ConfigDataFailure) -> ConfigDataFailure {
    match failure {
        ConfigDataFailure::BindFailed(f) if f.reason.class == INACTIVE_ACCESS => {
            ConfigDataFailure::RunFailed(f.reason)
        }
        other => other,
    }
}

/// `org.springframework.boot.context.config.InvalidConfigDataPropertyException`.
pub(crate) fn invalid_property(
    property: &str,
    profile_specific: bool,
    replacement: Option<&str>,
    resource: Option<&str>,
    origin: &Origin,
) -> ConfigDataFailure {
    let mut message = format!("Property '{property}");
    if let Some(resource) = resource {
        message.push_str(&format!("' imported from location '{resource}"));
    }
    message.push_str("' is invalid");
    if profile_specific {
        message.push_str(" in a profile specific resource");
    }
    if let Some(replacement) = replacement {
        message.push_str(&format!(" and should be replaced with '{replacement}'"));
    }
    message.push_str(&format!(" [origin: {origin}]"));
    ConfigDataFailure::RunFailed(JavaException::new(
        "org.springframework.boot.context.config.InvalidConfigDataPropertyException",
        message,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyses_as_spring_boot_prints_them() {
        // covers: config.source.008, config.source.028
        let location = ConfigDataLocation::of("file:./nope.yaml").unwrap();
        let a = NotFound::Resource {
            resource: "file [nope.yaml]".into(),
            location: Some(location),
        }
        .analysis();
        assert_eq!(
            a.description,
            "Config data resource 'file [nope.yaml]' via location 'file:./nope.yaml' does not exist"
        );
        assert_eq!(
            a.action,
            "Check that the value 'file:./nope.yaml' is correct, or prefix it with 'optional:'"
        );
        let a = NotFound::Location(ConfigDataLocation::of("conf/").unwrap()).analysis();
        assert_eq!(a.description, "Config data location 'conf/' does not exist");
        let optional = ConfigDataLocation::of("optional:conf/").unwrap();
        assert_eq!(
            NotFound::Location(optional).analysis().action,
            "Check that the value 'optional:conf/' is correct"
        );
    }
}
