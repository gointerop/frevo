// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/origin/TextResourceOrigin.java,
// .../boot/origin/PropertySourceOrigin.java and .../boot/origin/SystemEnvironmentOrigin.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the resource is carried as its description text, the three
// origin classes are one enum, and only the `toString` form a startup report prints is kept.

//! Where a configuration value came from.
//!
//! Spring Boot reports a value's origin in failure output as
//! `<resource description> - <line>:<column>` (config.error.005), for example
//! `URL [file:config/application.yaml] - 3:22` or
//! `class path resource [application.yaml] - 12:5`. The resource description is
//! built by whoever loads the resource (config data locations, task 11); this module
//! only carries it and renders the position.
//!
//! A value from a source that tracks no text position has a [`Origin::PropertySource`]
//! origin (`"hapi.fhir.default_page_size" from property source "systemProperties"`,
//! config.source.023) or, from the environment, [`Origin::SystemEnvironment`]
//! (`System Environment Property "HAPI_FHIR_DEFAULT_PAGE_SIZE"`).

use std::fmt;
use std::sync::Arc;

/// A 0-based line and column, rendered 1-based as Spring's `TextResourceOrigin.Location`
/// does (`(line + 1) + ":" + (column + 1)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Location {
    /// 0-based line.
    pub line: u32,
    /// 0-based column, in code points. A properties value that starts at a line break
    /// has Spring's column `-1` (its `CharacterReader` resets the column there), which
    /// renders as `0`.
    pub column: i32,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line + 1, self.column + 1)
    }
}

/// The origin of a value read from a text resource (a YAML or properties document).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextResourceOrigin {
    resource: Arc<str>,
    location: Option<Location>,
}

impl TextResourceOrigin {
    /// An origin in `resource` (its description, for example
    /// `URL [file:config/application.yaml]`) at `location`.
    #[must_use]
    pub fn new(resource: Arc<str>, location: Option<Location>) -> Self {
        Self { resource, location }
    }

    /// The resource description.
    #[must_use]
    pub fn resource(&self) -> &str {
        &self.resource
    }

    /// The position within the resource, if known.
    #[must_use]
    pub fn location(&self) -> Option<Location> {
        self.location
    }
}

impl fmt::Display for TextResourceOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.resource)?;
        if let Some(location) = self.location {
            write!(f, " - {location}")?;
        }
        Ok(())
    }
}

/// Where a property source says one of its values came from (`Origin.toString()`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// A position in a text resource.
    Text(TextResourceOrigin),
    /// `PropertySourceOrigin` with no origin of its own: the name and the source's name.
    PropertySource {
        /// The source's name, for example `commandLineArgs`.
        source: Arc<str>,
        /// The property's name in that source, as written.
        name: String,
    },
    /// `SystemEnvironmentOrigin`: the variable's name.
    SystemEnvironment(String),
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(origin) => origin.fmt(f),
            Self::PropertySource { source, name } => {
                write!(f, "\"{name}\" from property source \"{source}\"")
            }
            Self::SystemEnvironment(name) => write!(f, "System Environment Property \"{name}\""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_source_origins() {
        let origin = Origin::PropertySource {
            source: Arc::from("systemProperties"),
            name: "hapi.fhir.default_page_size".into(),
        };
        assert_eq!(
            origin.to_string(),
            "\"hapi.fhir.default_page_size\" from property source \"systemProperties\""
        );
        assert_eq!(
            Origin::SystemEnvironment("SPRING_APPLICATION_JSON".into()).to_string(),
            "System Environment Property \"SPRING_APPLICATION_JSON\""
        );
    }

    #[test]
    fn renders_one_based_positions() {
        let origin = TextResourceOrigin::new(
            Arc::from("URL [file:config/application.yaml]"),
            Some(Location {
                line: 2,
                column: 21,
            }),
        );
        assert_eq!(
            origin.to_string(),
            "URL [file:config/application.yaml] - 3:22"
        );
        let bare = TextResourceOrigin::new(Arc::from("class path resource [a.yaml]"), None);
        assert_eq!(bare.to_string(), "class path resource [a.yaml]");
    }
}
