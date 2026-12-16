// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/config/{Profiles,ConfigDataActivationContext,ConfigDataProperties}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: no cloud platform is ever detected (`DEV-0031`), and of
// `Profiles` only the active and default lists are computed so far.

//! The profiles config data loading activates documents and profile files with
//! (design.md section 3.2).
//!
//! Config data locations (task 11) need the accepted profiles to resolve
//! `<name>-<profile>.<ext>` files and to activate `spring.config.activate.on-profile`
//! documents. [`Profiles::bind`] computes them as Spring Boot's `Profiles` does from
//! `spring.profiles.active` and `spring.profiles.default`; `spring.profiles.include`,
//! `spring.profiles.group`, profile-name validation and profile expressions with `!`,
//! `&` and `|` are task 12's, which extends this module.

use crate::sources::mapped::ConfigurationPropertySource;

use super::bind;
use super::error::ConfigDataFailure;

/// `AbstractEnvironment.ACTIVE_PROFILES_PROPERTY_NAME`.
pub const ACTIVE_PROFILES: &str = "spring.profiles.active";
/// `AbstractEnvironment.DEFAULT_PROFILES_PROPERTY_NAME`.
pub const DEFAULT_PROFILES: &str = "spring.profiles.default";
/// `Profiles.INCLUDE_PROFILES_PROPERTY_NAME`.
pub const INCLUDE_PROFILES: &str = "spring.profiles.include";

/// Spring Boot's `Profiles`: the active and default profiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profiles {
    active: Vec<String>,
    default: Vec<String>,
}

impl Profiles {
    /// `new Profiles(environment, binder, additionalProfiles)`. The lists are bound with
    /// the `ProfilesValidator` handler, which replaces the binder's inactive-source check,
    /// so a value in a document that is not active counts.
    pub(crate) fn bind(
        sources: &[&ConfigurationPropertySource],
    ) -> Result<Self, ConfigDataFailure> {
        let active = bind::bind_set(sources, &bind::name(ACTIVE_PROFILES))?.unwrap_or_default();
        let default = bind::bind_set(sources, &bind::name(DEFAULT_PROFILES))?
            .unwrap_or_else(|| vec!["default".to_owned()]);
        Ok(Self { active, default })
    }

    /// `getActive()`, in activation order.
    #[must_use]
    pub fn active(&self) -> &[String] {
        &self.active
    }

    /// `getDefault()`.
    #[must_use]
    pub fn default_profiles(&self) -> &[String] {
        &self.default
    }

    /// `getAccepted()`: the active profiles, or the default ones when none is active.
    #[must_use]
    pub fn accepted(&self) -> &[String] {
        if self.active.is_empty() {
            &self.default
        } else {
            &self.active
        }
    }

    /// `isAccepted(profile)`.
    #[must_use]
    pub fn is_accepted(&self, profile: &str) -> bool {
        self.accepted().iter().any(|p| p == profile)
    }

    /// `org.springframework.core.env.Profiles.of(expressions).matches(this::isAccepted)`
    /// for expressions that are profile names.
    fn matches(&self, expressions: &[String]) -> bool {
        expressions.iter().any(|e| self.is_accepted(e))
    }
}

/// `ConfigDataActivationContext`: the profiles, once known. No cloud platform is ever
/// detected (`DEV-0031`).
#[derive(Clone, Debug, Default)]
pub(crate) struct ActivationContext {
    pub profiles: Option<Profiles>,
}

/// `ConfigDataProperties.Activate`: `spring.config.activate.*` of one document.
#[derive(Clone, Debug, Default)]
pub(crate) struct Activate {
    /// `on-cloud-platform`, as written.
    pub on_cloud_platform: Option<String>,
    /// `on-profile`.
    pub on_profile: Option<Vec<String>>,
}

impl Activate {
    /// `Activate.isActive(activationContext)`.
    pub(crate) fn is_active(&self, context: Option<&ActivationContext>) -> bool {
        let Some(context) = context else {
            return false;
        };
        // `DEV-0031`: an on-cloud-platform document never activates.
        if self.on_cloud_platform.is_some() {
            return false;
        }
        match &self.on_profile {
            None => true,
            Some(on_profile) if on_profile.is_empty() => true,
            Some(on_profile) => context
                .profiles
                .as_ref()
                .is_some_and(|p| p.matches(on_profile)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::sources::PropertySource;

    #[test]
    fn accepted_profiles_are_the_active_ones_or_the_default() {
        // covers: config.source.022
        let none = Profiles::bind(&[]).unwrap();
        assert!(none.active().is_empty());
        assert_eq!(none.default_profiles(), ["default"]);
        assert_eq!(none.accepted(), ["default"]);
        let s = ConfigurationPropertySource::new(Arc::new(PropertySource::strings(
            "s",
            [("spring.profiles.active".to_owned(), "p,q".to_owned())],
        )));
        let p = Profiles::bind(&[&s]).unwrap();
        assert_eq!(p.accepted(), ["p", "q"]);
        assert!(p.is_accepted("q") && !p.is_accepted("default"));
    }

    #[test]
    fn documents_activate_by_profile() {
        let on = |p: &[&str]| Activate {
            on_cloud_platform: None,
            on_profile: Some(p.iter().map(|&s| s.to_owned()).collect()),
        };
        let before = ActivationContext::default();
        assert!(!on(&["p"]).is_active(None));
        assert!(!on(&["p"]).is_active(Some(&before)));
        assert!(on(&[]).is_active(Some(&before)));
        let s = ConfigurationPropertySource::new(Arc::new(PropertySource::strings(
            "s",
            [("spring.profiles.active".to_owned(), "p".to_owned())],
        )));
        let after = ActivationContext {
            profiles: Some(Profiles::bind(&[&s]).unwrap()),
        };
        assert!(on(&["p"]).is_active(Some(&after)));
        assert!(!on(&["q"]).is_active(Some(&after)));
        let cloud = Activate {
            on_cloud_platform: Some("kubernetes".into()),
            on_profile: None,
        };
        assert!(!cloud.is_active(Some(&after)));
    }
}
