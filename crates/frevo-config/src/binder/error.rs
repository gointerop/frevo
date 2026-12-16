// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/bind/{BindException,Bindable,UnboundConfigurationPropertiesException}.java
// and .../boot/diagnostics/analyzer/{BindFailureAnalyzer,UnboundConfigurationPropertyFailureAnalyzer}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the exceptions are values, a `Bindable`'s identity hash is
// derived from the name it was bound at, and a property spelled two relaxed ways in one source
// fails instead of being picked by `HashSet` order (`DEV-0032`).

//! Why a properties object cannot be bound, and the failure analysis Spring Boot prints for
//! it (config.error.002; config.collection.002, config.object.003, config.unknown.005,
//! .006, .008).

use std::fmt;

use crate::config_data::FailureAnalysis;
use crate::convert::{ConversionError, JavaType};
use crate::exception::JavaException;
use crate::sources::mapped::{AmbiguousPropertyError, ConfigurationProperty};

/// A binding failure.
#[derive(Clone, Debug, PartialEq)]
pub enum BindError {
    /// A `BindException`: the failure analysis of config.error.002.
    Bind(Box<BindException>),
    /// A property is spelled two relaxed ways in one source (`DEV-0032`), Frevo's own failure.
    Ambiguous(AmbiguousPropertyError),
}

impl fmt::Display for BindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bind(e) => {
                let a = e.analysis();
                write!(f, "{}\n{}", a.description, a.action)
            }
            Self::Ambiguous(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for BindError {}

/// What a `BindException` was thrown for: its cause.
#[derive(Clone, Debug, PartialEq)]
pub enum BindCause {
    /// A `ConversionFailedException` or `ConverterNotFoundException`.
    Conversion(ConversionError),
    /// An exception thrown while a value's placeholders were resolved: a circular
    /// placeholder, a malformed `random.*` range (config.placeholder.007, .010).
    Placeholder(JavaException),
    /// `IllegalStateException: No setter found for property: <name>` (config.unknown.005,
    /// .006, .008).
    NoSetter(String),
    /// `UnboundConfigurationPropertiesException`: indexed elements after a gap
    /// (config.collection.002), sorted by name.
    Unbound(Vec<ConfigurationProperty>),
}

impl BindCause {
    /// The exception, as `getMessage` of the analyzer sees its root cause.
    fn root(&self) -> JavaException {
        match self {
            Self::Conversion(e) => {
                let mut root = e.to_exception();
                while let Some(cause) = root.cause.take() {
                    root = *cause;
                }
                root
            }
            Self::Placeholder(e) => {
                let mut root = e.clone();
                while let Some(cause) = root.cause.take() {
                    root = *cause;
                }
                root
            }
            Self::NoSetter(name) => JavaException::new(
                "java.lang.IllegalStateException",
                format!("No setter found for property: {name}"),
            ),
            Self::Unbound(properties) => JavaException::new(
                "org.springframework.boot.context.properties.bind.UnboundConfigurationPropertiesException",
                unbound_message(properties),
            ),
        }
    }
}

/// `UnboundConfigurationPropertiesException.buildMessage`.
fn unbound_message(properties: &[ConfigurationProperty]) -> String {
    let names: Vec<String> = properties.iter().map(|p| p.name.to_string()).collect();
    format!("The elements [{}] were left unbound.", names.join(","))
}

/// The target a `BindException` names: `Bindable.getType()` and whether it carried a value
/// supplier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindTarget {
    /// `ResolvableType.toString()`: `java.lang.Integer`, `java.util.List<java.lang.String>`,
    /// `ca.uhn.fhir.jpa.starter.cr.CqlData$$SpringCGLIB$$0`.
    pub ty: String,
    /// Whether the `Bindable` has a value supplier (the property has a getter).
    pub supplied: bool,
}

impl BindTarget {
    pub(crate) fn of(ty: JavaType, proxy: bool, supplied: bool) -> Self {
        let ty = match (ty, proxy) {
            (JavaType::Bean(bean), true) => format!("{}$$SpringCGLIB$$0", bean.class),
            (ty, _) => ty.to_string(),
        };
        Self { ty, supplied }
    }
}

/// A `BindException`.
#[derive(Clone, Debug, PartialEq)]
pub struct BindException {
    /// The name being bound, canonically (`hapi.fhir.default-page-size`).
    pub name: String,
    /// The target it was bound to.
    pub target: BindTarget,
    /// The binder context's last configuration property when it failed, if any
    /// (`Property:`, `Value:` and `Origin:`).
    pub property: Option<ConfigurationProperty>,
    /// Why.
    pub cause: BindCause,
}

impl BindException {
    /// `BindException.getMessage()`: `Failed to bind properties under '<name>' to <type>`.
    #[must_use]
    pub fn message(&self) -> String {
        let mut message = String::from("Failed to bind properties");
        if !self.name.is_empty() {
            message.push_str(&format!(" under '{}'", self.name));
        }
        message.push_str(&format!(" to {}", self.target.ty));
        message
    }

    /// `Bindable.toString()`, as `UnboundConfigurationPropertyFailureAnalyzer` prints the
    /// target. The identity hash is not reproducible (config.collection.002); Frevo writes a
    /// hash of the name.
    #[must_use]
    pub fn bindable(&self) -> String {
        let hash = self.name.bytes().fold(0x811c_9dc5_u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        });
        format!(
            "[Bindable@{hash:x} type = {}, value = '{}', annotations = array<Annotation>[[empty]], bindMethod = [null]]",
            self.target.ty,
            if self.target.supplied {
                "provided"
            } else {
                "none"
            }
        )
    }

    /// The `Reason:` text: `BindFailureAnalyzer.getMessage`.
    #[must_use]
    pub fn reason(&self) -> String {
        if let BindCause::Conversion(e) = &self.cause {
            return e.reason();
        }
        let root = self.cause.root();
        if root
            .message
            .as_deref()
            .is_some_and(crate::config_data::location::has_text)
        {
            type_and_message(&root)
        } else {
            format!(
                "org.springframework.boot.context.properties.bind.BindException: {}",
                self.message()
            )
        }
    }

    /// The valid values the action lists: an enum target's constants (config.coerce.018).
    #[must_use]
    pub fn valid_values(&self) -> Vec<&'static str> {
        match &self.cause {
            BindCause::Conversion(e) => e.valid_values(),
            _ => Vec::new(),
        }
    }

    /// The failure analysis: `UnboundConfigurationPropertyFailureAnalyzer`'s for unbound
    /// elements, `BindFailureAnalyzer`'s otherwise.
    #[must_use]
    pub fn analysis(&self) -> FailureAnalysis {
        let mut description = String::new();
        let mut action = String::from("Update your application's configuration");
        if let BindCause::Unbound(properties) = &self.cause {
            description.push_str(&format!("Binding to target {} failed:\n", self.bindable()));
            let reason = unbound_message(properties);
            for p in properties {
                describe(&mut description, Some(p));
                description.push_str(&format!("\n    Reason: {reason}"));
            }
        } else {
            description.push_str(&format!("{}:\n", self.message()));
            describe(&mut description, self.property.as_ref());
            description.push_str(&format!("\n    Reason: {}", self.reason()));
            let valid = self.valid_values();
            if !valid.is_empty() {
                action.push_str(". The following values are valid:\n");
                for v in valid {
                    action.push_str(&format!("\n    {v}"));
                }
            }
        }
        FailureAnalysis {
            description,
            action,
        }
    }
}

/// `buildDescription`.
fn describe(description: &mut String, property: Option<&ConfigurationProperty>) {
    if let Some(p) = property {
        description.push_str(&format!("\n    Property: {}", p.name));
        description.push_str(&format!("\n    Value: \"{}\"", p.value.to_java_string()));
        description.push_str(&format!("\n    Origin: {}", p.origin));
    }
}

/// `getExceptionTypeAndMessage`.
fn type_and_message(e: &JavaException) -> String {
    match e.message.as_deref() {
        Some(m) if crate::config_data::location::has_text(m) => format!("{}: {m}", e.class),
        _ => e.class.clone(),
    }
}
