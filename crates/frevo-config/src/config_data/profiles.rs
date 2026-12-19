// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/config/{Profiles,ProfilesValidator,ConfigDataActivationContext,ConfigDataProperties}.java
// and .../boot/cloud/CloudPlatform.java at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4,
// and spring-framework/spring-core/src/main/java/org/springframework/core/env/{ProfilesParser,AbstractEnvironment}.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present and 2012-present the original author or authors,
// licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: there are no programmatically set profiles and
// no additional profiles from `SpringApplication`; a profile expression is parsed into a
// tree instead of nested predicates.

//! The profiles config data loading activates documents and profile files with
//! (design.md section 3.2; config.profile.001-.018).
//!
//! [`Profiles::bind`] computes them as Spring Boot's `Profiles` does: the included
//! profiles first, then `spring.profiles.active` (or none), each expanded through
//! `spring.profiles.group`; and `spring.profiles.default` (or `default`), expanded the
//! same way. Every name is checked by the `ProfilesValidator` unless
//! `spring.profiles.validate` is `false`. `Activate` decides whether a document with
//! `spring.config.activate.*` applies, evaluating `on-profile` expressions with `!`, `&`,
//! `|` and parentheses as Spring Framework's `ProfilesParser` does.

use std::sync::{Arc, OnceLock};

use regex::Regex;

use crate::exception::JavaException;
use crate::name::{ConfigurationPropertyName, Form};
use crate::placeholder::{PlaceholderError, PropertySources};
use crate::sources::PropertySource;
use crate::sources::mapped::{ConfigurationPropertySource, PropertyState};

use super::bind::{self, Placeholders};
use super::error::{BindFailure, ConfigDataFailure};
use super::location::{delimited_list, has_text, is_java_whitespace, java_trim};

/// `AbstractEnvironment.ACTIVE_PROFILES_PROPERTY_NAME`.
pub const ACTIVE_PROFILES: &str = "spring.profiles.active";
/// `AbstractEnvironment.DEFAULT_PROFILES_PROPERTY_NAME`.
pub const DEFAULT_PROFILES: &str = "spring.profiles.default";
/// `Profiles.INCLUDE_PROFILES_PROPERTY_NAME`.
pub const INCLUDE_PROFILES: &str = "spring.profiles.include";
/// The profile groups.
pub const GROUP_PROFILES: &str = "spring.profiles.group";
/// The switch of the profile-name validator.
pub const VALIDATE_PROFILES: &str = "spring.profiles.validate";
/// `CloudPlatform.PROPERTY_NAME`.
pub const CLOUD_PLATFORM_PROPERTY: &str = "spring.main.cloud-platform";

const SET_OF_STRING: &str = "java.util.Set<java.lang.String>";
pub(crate) const LIST_OF_STRING: &str = "java.util.List<java.lang.String>";
const STRING: &str = "java.lang.String";
const MULTI_VALUE_MAP: &str =
    "org.springframework.util.MultiValueMap<java.lang.String, java.lang.String>";
const ILLEGAL_STATE: &str = "java.lang.IllegalStateException";
const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";

/// `StringUtils.trimAllWhitespace`.
fn trim_all_whitespace(s: &str) -> String {
    s.chars().filter(|&c| !is_java_whitespace(c)).collect()
}

/// A `LinkedHashSet` of `items`, as a list: each name once, at its first position.
pub(crate) fn unique(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

/// `Character.isLetterOrDigit(codePoint)`: general categories `L*` and `Nd`.
pub(crate) fn is_letter_or_digit(code_point: u32) -> bool {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    let Some(c) = char::from_u32(code_point) else {
        return false;
    };
    let pattern = PATTERN.get_or_init(|| Regex::new(r"^[\p{L}\p{Nd}]$").expect("a valid pattern"));
    let mut buf = [0u8; 4];
    pattern.is_match(c.encode_utf8(&mut buf))
}

/// `ProfilesValidator`: the bind handler that checks profile names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProfilesValidator {
    validate: bool,
}

impl ProfilesValidator {
    /// `ProfilesValidator.get(binder)`: `spring.profiles.validate` from `sources`, `true`
    /// when unset.
    pub(crate) fn get(
        sources: &[&ConfigurationPropertySource],
        placeholders: &dyn Placeholders,
    ) -> Result<Self, ConfigDataFailure> {
        Ok(Self {
            validate: bind::bind_boolean(sources, &bind::name(VALIDATE_PROFILES), placeholders)?
                .unwrap_or(true),
        })
    }

    /// `validate(profile)` for one name: the `IllegalStateException` it throws.
    fn check(self, profile: &str) -> Result<(), JavaException> {
        if !self.validate {
            return Ok(());
        }
        if !has_text(profile) {
            return Err(JavaException::new(ILLEGAL_STATE, "Invalid empty profile"));
        }
        // `codePointAt(i)` at every UTF-16 index, as Java iterates.
        let units: Vec<u16> = profile.encode_utf16().collect();
        let len = units.len();
        for i in 0..len {
            let code_point = match (units[i], units.get(i + 1)) {
                (high @ 0xD800..=0xDBFF, Some(&low @ 0xDC00..=0xDFFF)) => {
                    0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(low) - 0xDC00)
                }
                (unit, _) => u32::from(unit),
            };
            let allowed = matches!(code_point, 0x2D | 0x5F | 0x2E | 0x2B | 0x40);
            let letter_or_digit = is_letter_or_digit(code_point);
            if !(allowed || letter_or_digit) {
                return Err(JavaException::new(
                    ILLEGAL_STATE,
                    format!(
                        "Profile '{profile}' must contain a letter, digit or allowed char \
                         ('-', '_', '.', '+', '@')"
                    ),
                ));
            }
            if !((i > 0 && i < len - 1) || letter_or_digit) {
                return Err(JavaException::new(
                    ILLEGAL_STATE,
                    format!("Profile '{profile}' must start and end with a letter or digit"),
                ));
            }
        }
        Ok(())
    }

    /// `validate(value, wrappedExceptionMessage)`: the run-failed form of config.error.007
    /// (config.profile.015's `-x`, `a/b`, `x!` and `a,,b`).
    fn validate_wrapped(
        self,
        profiles: &[String],
        message: impl FnOnce() -> String,
    ) -> Result<(), ConfigDataFailure> {
        for profile in profiles {
            if let Err(e) = self.check(profile) {
                return Err(ConfigDataFailure::RunFailed(
                    JavaException::new(ILLEGAL_STATE, message()).caused_by(e),
                ));
            }
        }
        Ok(())
    }

    /// `binder.bind(root, List<String> or Set<String>, validator)`: the list, each indexed
    /// element checked as it binds and then the whole, so that a rejected name fails as
    /// `BindFailureAnalyzer` reports it (config.profile.015's `a b`).
    pub(crate) fn bind_list(
        self,
        sources: &[&ConfigurationPropertySource],
        root: &ConfigurationPropertyName,
        placeholders: &dyn Placeholders,
        target: &'static str,
    ) -> Result<Option<Vec<String>>, ConfigDataFailure> {
        let Some(elements) = bind::bind_list(sources, root, placeholders, target, STRING)? else {
            return Ok(None);
        };
        let failure = |e: &bind::Element, name: String, target: &'static str, reason| {
            ConfigDataFailure::BindFailed(Box::new(BindFailure {
                name,
                target,
                property: e.name.to_string(),
                value: e.property_value.clone(),
                origin: e.origin.clone(),
                reason,
            }))
        };
        // Indexed elements are bound one by one, each through the handler.
        for e in elements.iter().filter(|e| &e.name != root) {
            if let Err(reason) = self.check(&e.value) {
                return Err(failure(e, e.name.to_string(), STRING, reason));
            }
        }
        for e in &elements {
            if let Err(reason) = self.check(&e.value) {
                return Err(failure(e, root.to_string(), target, reason));
            }
        }
        Ok(Some(elements.into_iter().map(|e| e.value).collect()))
    }

    /// `binder.bind("spring.profiles.group", MultiValueMap<String, String>, validator)`:
    /// each group's key from the first source that names it, its members bound as a list
    /// over every source.
    fn bind_groups(
        self,
        sources: &[&ConfigurationPropertySource],
        placeholders: &dyn Placeholders,
    ) -> Result<Vec<(String, Vec<String>)>, ConfigDataFailure> {
        let root = bind::name(GROUP_PROFILES);
        // `MapBinder.bindAggregate`: with nothing beneath the name anywhere, a value set on
        // the name itself is converted to the map, for which there is no converter.
        let has_descendants = sources
            .iter()
            .any(|s| s.contains_descendant_of(&root) == PropertyState::Present);
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for source in sources {
            if !has_descendants {
                if let Some(p) = source.get(&root).map_err(ConfigDataFailure::Ambiguous)? {
                    return Err(ConfigDataFailure::BindFailed(Box::new(BindFailure {
                        name: GROUP_PROFILES.to_owned(),
                        target: MULTI_VALUE_MAP,
                        property: GROUP_PROFILES.to_owned(),
                        value: p.value.to_java_string(),
                        origin: p.origin,
                        reason: JavaException::new(
                            "org.springframework.core.convert.ConverterNotFoundException",
                            format!(
                                "No converter found capable of converting from type [{}] to \
                                 type [{MULTI_VALUE_MAP}]",
                                p.value.java_class()
                            ),
                        ),
                    })));
                }
            }
            for name in source.names() {
                if !root.is_ancestor_of(name) {
                    continue;
                }
                let entry = name.chop(root.len() + 1);
                let key = entry.element(root.len(), Form::Original);
                if groups.iter().any(|(k, _)| *k == key) {
                    continue;
                }
                if let Some(members) =
                    self.bind_list(sources, &entry, placeholders, LIST_OF_STRING)?
                {
                    groups.push((key, members));
                }
            }
        }
        Ok(groups)
    }
}

/// `Profiles.Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Type {
    Active,
    Default,
}

impl Type {
    fn name(self) -> &'static str {
        match self {
            Self::Active => ACTIVE_PROFILES,
            Self::Default => DEFAULT_PROFILES,
        }
    }

    fn default_value(self) -> Vec<String> {
        match self {
            Self::Active => Vec::new(),
            Self::Default => vec!["default".to_owned()],
        }
    }
}

/// Spring Boot's `Profiles`: the active and default profiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profiles {
    groups: Vec<(String, Vec<String>)>,
    active: Vec<String>,
    default: Vec<String>,
}

impl Profiles {
    /// `new Profiles(environment, binder, additionalProfiles)`.
    ///
    /// `environment` is the sources HAPI has before any file is read, which
    /// `Environment.getProperty` asks (resolving placeholders strictly); `binder` is every
    /// contributor, inactive documents included, with its `placeholders`: the lists are
    /// bound with the validator as their handler, which replaces the binder's
    /// inactive-source check. `additional` is the included profiles.
    pub(crate) fn bind(
        environment: &PropertySources,
        binder: &[&ConfigurationPropertySource],
        placeholders: &dyn Placeholders,
        additional: &[String],
        validator: ProfilesValidator,
    ) -> Result<Self, ConfigDataFailure> {
        validator.validate_wrapped(additional, || {
            "Invalid profile property value found in additional profiles".to_owned()
        })?;
        let mut profiles = Self {
            groups: validator.bind_groups(binder, placeholders)?,
            active: Vec::new(),
            default: Vec::new(),
        };
        let active = Self::profiles(environment, binder, placeholders, validator, Type::Active)?;
        profiles.active = profiles.expand(unique(additional.iter().cloned().chain(active)));
        let default = Self::profiles(environment, binder, placeholders, validator, Type::Default)?;
        profiles.default = profiles.expand(unique(default));
        Ok(profiles)
    }

    /// `getProfiles(environment, binder, validator, type)`.
    fn profiles(
        environment: &PropertySources,
        binder: &[&ConfigurationPropertySource],
        placeholders: &dyn Placeholders,
        validator: ProfilesValidator,
        kind: Type,
    ) -> Result<Vec<String>, ConfigDataFailure> {
        let name = bind::name(kind.name());
        let value = environment
            .get_property(kind.name())
            .map_err(environment_failure)?;
        let has_length = value.as_deref().is_some_and(|v| !v.is_empty());
        let property_profiles = match value.as_deref() {
            Some(v) if has_length => unique(delimited_list(&trim_all_whitespace(v), ",")),
            _ => Vec::new(),
        };
        validator.validate_wrapped(&property_profiles, || {
            format!(
                "Invalid profile property value found in Environment under '{}'",
                kind.name()
            )
        })?;
        let bound = validator
            .bind_list(binder, &name, placeholders, SET_OF_STRING)?
            .map(unique);
        // `type.get(environment)` is the type's default here: HAPI's
        // `ApplicationServletEnvironment` returns `null` from `doGetActiveProfilesProperty`
        // and `doGetDefaultProfilesProperty`, and nothing has set a profile on the
        // environment yet, so `hasProgrammaticallySetProfiles` is false and the bound
        // profiles (or the default) are the result. The environment checks the names only
        // when they are applied to it ([`Profiles::apply_to_environment`]).
        Ok(bound.unwrap_or_else(|| kind.default_value()))
    }

    /// `expandProfiles(profiles)`: each profile followed by its group's members, depth
    /// first, each name once.
    fn expand(&self, profiles: Vec<String>) -> Vec<String> {
        let mut stack: Vec<String> = profiles.into_iter().rev().collect();
        let mut expanded: Vec<String> = Vec::new();
        while let Some(current) = stack.pop() {
            if !expanded.contains(&current) {
                if let Some((_, members)) = self.groups.iter().find(|(k, _)| *k == current) {
                    stack.extend(members.iter().rev().cloned());
                }
                expanded.push(current);
            }
        }
        expanded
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

    /// `org.springframework.core.env.Profiles.of(expressions).matches(this::isAccepted)`:
    /// every expression is parsed, then any one matching suffices.
    ///
    /// # Errors
    ///
    /// An expression `ProfilesParser` rejects, as its `IllegalArgumentException`.
    pub fn matches(&self, expressions: &[String]) -> Result<bool, ConfigDataFailure> {
        let parsed = expressions
            .iter()
            .map(|e| Expression::parse(e))
            .collect::<Result<Vec<_>, _>>()
            .map_err(ConfigDataFailure::RunFailed)?;
        Ok(parsed.iter().any(|e| e.matches(&|p| self.is_accepted(p))))
    }
}

/// A failure of `Environment.getProperty`, thrown out of config data loading: the run-failed
/// form, or `DEV-0032`.
pub(crate) fn environment_failure(e: PlaceholderError) -> ConfigDataFailure {
    match e {
        PlaceholderError::Ambiguous(a) => ConfigDataFailure::Ambiguous(a),
        other => ConfigDataFailure::RunFailed(other.to_exception().expect("a Spring exception")),
    }
}

impl Profiles {
    /// `applyToEnvironment`'s `setDefaultProfiles(getDefault())` then
    /// `setActiveProfiles(getActive())`: `AbstractEnvironment.validateProfile` refuses an
    /// empty name or one starting with `!`, even with `spring.profiles.validate` off and
    /// wherever the name came from (`a,,b` in `application.yaml` too), in the run-failed
    /// form.
    ///
    /// # Errors
    ///
    /// The first name refused, defaults first.
    pub(crate) fn apply_to_environment(&self) -> Result<(), ConfigDataFailure> {
        for profile in self.default.iter().chain(&self.active) {
            let reason = if !has_text(profile) {
                "must contain text"
            } else if profile.starts_with('!') {
                "must not begin with ! operator"
            } else {
                continue;
            };
            return Err(ConfigDataFailure::RunFailed(JavaException::new(
                ILLEGAL_ARGUMENT,
                format!("Invalid profile [{profile}]: {reason}"),
            )));
        }
        Ok(())
    }
}

/// A parsed profile expression (`ProfilesParser`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Expression {
    Equals(String),
    Not(Box<Expression>),
    And(Vec<Expression>),
    Or(Vec<Expression>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operator {
    And,
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Context {
    None,
    Negate,
    Parenthesis,
}

/// `new StringTokenizer(expression, "()&|!", true)`.
fn tokenize(expression: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start = 0;
    for (i, c) in expression.char_indices() {
        if matches!(c, '(' | ')' | '&' | '|' | '!') {
            if start < i {
                tokens.push(&expression[start..i]);
            }
            tokens.push(&expression[i..=i]);
            start = i + 1;
        }
    }
    if start < expression.len() {
        tokens.push(&expression[start..]);
    }
    tokens
}

impl Expression {
    /// `parseExpression(expression)`.
    fn parse(expression: &str) -> Result<Self, JavaException> {
        if !has_text(expression) {
            return Err(JavaException::new(
                ILLEGAL_ARGUMENT,
                format!("Invalid profile expression [{expression}]: must contain text"),
            ));
        }
        let mut tokens = tokenize(expression).into_iter();
        Self::parse_tokens(expression, &mut tokens, Context::None)
    }

    fn malformed(expression: &str) -> JavaException {
        JavaException::new(
            ILLEGAL_ARGUMENT,
            format!("Malformed profile expression [{expression}]"),
        )
    }

    fn parse_tokens<'a>(
        expression: &str,
        tokens: &mut impl Iterator<Item = &'a str>,
        context: Context,
    ) -> Result<Self, JavaException> {
        let mut elements: Vec<Self> = Vec::new();
        let mut operator: Option<Operator> = None;
        while let Some(token) = tokens.next() {
            let token = java_trim(token);
            match token {
                "" => {}
                "(" => {
                    let contents = Self::parse_tokens(expression, tokens, Context::Parenthesis)?;
                    if context == Context::Negate {
                        return Ok(contents);
                    }
                    elements.push(contents);
                }
                "&" | "|" => {
                    let this = if token == "&" {
                        Operator::And
                    } else {
                        Operator::Or
                    };
                    if operator.is_some_and(|o| o != this) {
                        return Err(Self::malformed(expression));
                    }
                    operator = Some(this);
                }
                "!" => {
                    let negated = Self::parse_tokens(expression, tokens, Context::Negate)?;
                    elements.push(Self::Not(Box::new(negated)));
                }
                ")" => {
                    let merged = Self::merge(expression, std::mem::take(&mut elements), operator)?;
                    if context == Context::Parenthesis {
                        return Ok(merged);
                    }
                    elements.push(merged);
                    operator = None;
                }
                _ => {
                    let value = Self::Equals(token.to_owned());
                    if context == Context::Negate {
                        return Ok(value);
                    }
                    elements.push(value);
                }
            }
        }
        Self::merge(expression, elements, operator)
    }

    fn merge(
        expression: &str,
        mut elements: Vec<Self>,
        operator: Option<Operator>,
    ) -> Result<Self, JavaException> {
        match elements.len() {
            0 => Err(Self::malformed(expression)),
            1 => Ok(elements.remove(0)),
            _ if operator == Some(Operator::And) => Ok(Self::And(elements)),
            _ => Ok(Self::Or(elements)),
        }
    }

    fn matches(&self, accepted: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Self::Equals(p) => accepted(p),
            Self::Not(e) => !e.matches(accepted),
            Self::And(es) => es.iter().all(|e| e.matches(accepted)),
            Self::Or(es) => es.iter().any(|e| e.matches(accepted)),
        }
    }
}

/// `org.springframework.boot.cloud.CloudPlatform`, in declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudPlatform {
    /// `NONE`.
    None,
    /// `CLOUD_FOUNDRY`.
    CloudFoundry,
    /// `HEROKU`.
    Heroku,
    /// `SAP`.
    Sap,
    /// `NOMAD`.
    Nomad,
    /// `KUBERNETES`.
    Kubernetes,
    /// `AZURE_APP_SERVICE`.
    AzureAppService,
}

impl CloudPlatform {
    /// `values()`.
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::CloudFoundry,
        Self::Heroku,
        Self::Sap,
        Self::Nomad,
        Self::Kubernetes,
        Self::AzureAppService,
    ];

    /// The constants' names, in the same order.
    pub const NAMES: [&'static str; 7] = [
        "NONE",
        "CLOUD_FOUNDRY",
        "HEROKU",
        "SAP",
        "NOMAD",
        "KUBERNETES",
        "AZURE_APP_SERVICE",
    ];

    /// `name()`.
    #[must_use]
    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    /// The constant named exactly `name`.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| Self::ALL[i])
    }

    /// `isEnforced(platform)`: `name().equalsIgnoreCase(platform)`.
    fn is_enforced(self, platform: Option<&str>) -> bool {
        platform.is_some_and(|p| java_equals_ignore_case(self.name(), p))
    }

    /// `isDetected(environment)`: `contains` is the environment's `containsProperty`, and
    /// `system_environment` its `systemEnvironment` source, the only one Kubernetes reads.
    fn is_detected<E>(
        self,
        contains: &dyn Fn(&str) -> Result<bool, E>,
        system_environment: Option<&PropertySource>,
    ) -> Result<bool, E> {
        Ok(match self {
            Self::None => false,
            Self::CloudFoundry => contains("VCAP_APPLICATION")? || contains("VCAP_SERVICES")?,
            Self::Heroku => contains("DYNO")?,
            Self::Sap => contains("HC_LANDSCAPE")?,
            Self::Nomad => contains("NOMAD_ALLOC_ID")?,
            Self::Kubernetes => {
                let Some(env) = system_environment else {
                    return Ok(false);
                };
                if env.contains_property("KUBERNETES_SERVICE_HOST")
                    && env.contains_property("KUBERNETES_SERVICE_PORT")
                {
                    return Ok(true);
                }
                env.property_names().iter().any(|name| {
                    name.strip_suffix("_SERVICE_HOST").is_some_and(|service| {
                        env.get_property(&format!("{service}_SERVICE_PORT"))
                            .is_some()
                    })
                })
            }
            Self::AzureAppService => {
                for name in [
                    "WEBSITE_SITE_NAME",
                    "WEBSITE_INSTANCE_ID",
                    "WEBSITE_RESOURCE_GROUP",
                    "WEBSITE_SKU",
                ] {
                    if !contains(name)? {
                        return Ok(false);
                    }
                }
                true
            }
        })
    }

    /// `isUsingForwardHeaders()`: every platform but `NONE`.
    #[must_use]
    pub fn is_using_forward_headers(self) -> bool {
        self != Self::None
    }

    /// `ConfigDataActivationContext.deduceCloudPlatform`: the platform `enforced` names
    /// (`spring.main.cloud-platform` bound from every contributor), else
    /// `CloudPlatform.getActive(environment)`, where `property` is
    /// `spring.main.cloud-platform` as the environment alone has it and `environment` the
    /// sources HAPI has before any file is read.
    pub(crate) fn deduce(
        enforced: Option<&str>,
        property: Option<&str>,
        environment: &[Arc<PropertySource>],
    ) -> Option<Self> {
        if let Some(platform) = Self::ALL.into_iter().find(|p| p.is_enforced(enforced)) {
            return Some(platform);
        }
        let contains = |name: &str| -> Result<bool, std::convert::Infallible> {
            Ok(environment.iter().any(|s| s.contains_property(name)))
        };
        let system = environment
            .iter()
            .find(|s| s.is_system_environment())
            .map(AsRef::as_ref);
        Self::ALL.into_iter().find(|p| {
            p.is_enforced(property)
                || (property.is_none()
                    && p.is_detected(&contains, system)
                        .unwrap_or_else(|e| match e {}))
        })
    }

    /// `CloudPlatform.getActive(environment)` over a whole environment, such as the
    /// application's once every configuration file has loaded: the first constant whose
    /// `isActive(environment)` holds, `None` (Java's `null`) when none does.
    ///
    /// `isActive` reads `spring.main.cloud-platform` with `Environment.getProperty`, so its
    /// placeholders are resolved strictly. When it has a value the platform is the
    /// constant whose name equals it ignoring case, with no detection (a value naming no
    /// constant gives `None`); otherwise the platforms are detected in declaration order,
    /// each through `containsProperty` of the whole environment, except Kubernetes, which
    /// reads only the `systemEnvironment` source.
    ///
    /// This is the port `TomcatWebServerFactoryCustomizer` calls to decide whether the
    /// forwarded-header valve is installed (server.address.007); config data's own decision
    /// of which `on-cloud-platform` documents apply is made earlier, over fewer sources
    /// (config.profile.019).
    ///
    /// # Errors
    ///
    /// `spring.main.cloud-platform`'s read failing: an unresolvable or circular placeholder
    /// (`PlaceholderResolutionException`), a malformed `random.*` range, `DEV-0032`.
    pub fn active(environment: &PropertySources) -> Result<Option<Self>, PlaceholderError> {
        let property = environment.get_property(CLOUD_PLATFORM_PROPERTY)?;
        let contains = |name: &str| environment.contains_property(name);
        let system = environment
            .sources()
            .iter()
            .map(|s| s.source())
            .find(|s| s.is_system_environment());
        for platform in Self::ALL {
            if platform.is_enforced(property.as_deref())
                || (property.is_none() && platform.is_detected(&contains, system)?)
            {
                return Ok(Some(platform));
            }
        }
        Ok(None)
    }
}

/// `String.equalsIgnoreCase`: each UTF-16 unit equal, or equal upper-cased, or equal
/// lower-cased after that (`Character.toUpperCase(char)` and `toLowerCase(char)`, which
/// map one character to one).
fn java_equals_ignore_case(a: &str, b: &str) -> bool {
    fn single(c: char, mapped: impl Iterator<Item = char>) -> char {
        let mapped: Vec<char> = mapped.collect();
        if mapped.len() == 1 { mapped[0] } else { c }
    }
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    a.len() == b.len()
        && a.iter().zip(&b).all(|(&x, &y)| {
            if x == y {
                return true;
            }
            let (Some(x), Some(y)) = (char::from_u32(x.into()), char::from_u32(y.into())) else {
                return false;
            };
            let (ux, uy) = (single(x, x.to_uppercase()), single(y, y.to_uppercase()));
            ux == uy || single(ux, ux.to_lowercase()) == single(uy, uy.to_lowercase())
        })
}

/// `ConfigDataActivationContext`: the cloud platform, and the profiles once known.
#[derive(Clone, Debug, Default)]
pub(crate) struct ActivationContext {
    /// The deduced platform; `None` is Java's `null`, no platform.
    pub cloud_platform: Option<CloudPlatform>,
    /// The profiles, after `withProfiles`.
    pub profiles: Option<Profiles>,
}

/// `ConfigDataProperties.Activate`: `spring.config.activate.*` of one document.
#[derive(Clone, Debug, Default)]
pub(crate) struct Activate {
    /// `on-cloud-platform`.
    pub on_cloud_platform: Option<CloudPlatform>,
    /// `on-profile`.
    pub on_profile: Option<Vec<String>>,
}

impl Activate {
    /// `Activate.isActive(activationContext)`.
    pub(crate) fn is_active(
        &self,
        context: Option<&ActivationContext>,
    ) -> Result<bool, ConfigDataFailure> {
        let Some(context) = context else {
            return Ok(false);
        };
        let platform = context.cloud_platform.unwrap_or(CloudPlatform::None);
        let on_platform = match self.on_cloud_platform {
            None => true,
            Some(on_platform) => on_platform == platform,
        };
        if !on_platform {
            return Ok(false);
        }
        match &self.on_profile {
            None => Ok(true),
            Some(on_profile) if on_profile.is_empty() => Ok(true),
            Some(on_profile) => match &context.profiles {
                None => Ok(false),
                Some(profiles) => profiles.matches(on_profile),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(entries: &[(&str, &str)]) -> ConfigurationPropertySource {
        ConfigurationPropertySource::new(Arc::new(PropertySource::strings(
            "s",
            entries
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        )))
    }

    fn validator(validate: bool) -> ProfilesValidator {
        ProfilesValidator { validate }
    }

    fn no_placeholders() -> PropertySources {
        PropertySources::new(&[])
    }

    fn bind(binder: &[&ConfigurationPropertySource], additional: &[&str]) -> Profiles {
        let additional: Vec<String> = additional.iter().map(|&s| s.to_owned()).collect();
        let none = no_placeholders();
        let v = ProfilesValidator::get(binder, &none).unwrap();
        Profiles::bind(&none, binder, &none, &additional, v).unwrap()
    }

    fn environment(entries: &[(&str, &str)]) -> PropertySources {
        PropertySources::new(&[Arc::new(PropertySource::strings(
            "s",
            entries
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        ))])
    }

    #[test]
    fn accepted_profiles_are_the_active_ones_or_the_default() {
        // covers: config.source.022, config.profile.007
        let none = bind(&[], &[]);
        assert!(none.active().is_empty());
        assert_eq!(none.default_profiles(), ["default"]);
        assert_eq!(none.accepted(), ["default"]);
        let s = source(&[("spring.profiles.active", "p,q")]);
        let p = bind(&[&s], &[]);
        assert_eq!(p.accepted(), ["p", "q"]);
        assert!(p.is_accepted("q") && !p.is_accepted("default"));
        // Bound as a `Set<String>`: each name once, at its first position.
        let repeated = source(&[("spring.profiles.active", "a,b,a")]);
        assert_eq!(bind(&[&repeated], &[]).active(), ["a", "b"]);
    }

    #[test]
    fn included_profiles_come_first_and_groups_expand_in_place() {
        // covers: config.profile.009, config.profile.011
        let s = source(&[("spring.profiles.active", "cds")]);
        assert_eq!(bind(&[&s], &["b"]).active(), ["b", "cds"]);
        assert_eq!(bind(&[&s], &["cds", "b"]).active(), ["cds", "b"]);
        let g = source(&[
            ("spring.profiles.active", "g,x"),
            ("spring.profiles.group.g", "b,a"),
            ("spring.profiles.group.a", "c,g"),
        ]);
        assert_eq!(bind(&[&g], &[]).active(), ["g", "b", "a", "c", "x"]);
        let d = source(&[
            ("spring.profiles.default", "dd"),
            ("spring.profiles.group.dd", "e"),
        ]);
        let p = bind(&[&d], &[]);
        assert_eq!(p.default_profiles(), ["dd", "e"]);
        assert!(p.is_accepted("e"));
    }

    #[test]
    fn profile_names_are_validated() {
        // covers: config.profile.015, config.profile.016
        let on = validator(true);
        for good in ["a", "a.b+c@d_e", "a-b", "\u{e9}1"] {
            assert_eq!(on.check(good), Ok(()), "{good}");
        }
        let message = |p: &str| on.check(p).unwrap_err().message.unwrap();
        assert_eq!(
            message("-x"),
            "Profile '-x' must start and end with a letter or digit"
        );
        assert_eq!(
            message("x."),
            "Profile 'x.' must start and end with a letter or digit"
        );
        assert_eq!(
            message("a/b"),
            "Profile 'a/b' must contain a letter, digit or allowed char ('-', '_', '.', '+', '@')"
        );
        assert_eq!(
            message("x!"),
            "Profile 'x!' must contain a letter, digit or allowed char ('-', '_', '.', '+', '@')"
        );
        assert_eq!(message(""), "Invalid empty profile");
        assert_eq!(message("  "), "Invalid empty profile");
        assert_eq!(validator(false).check("-x"), Ok(()));
    }

    #[test]
    fn the_environment_refuses_empty_and_negated_names_when_they_are_applied() {
        // AbstractEnvironment refuses these even with the validator off, wherever they
        // were written: in the environment's sources or only in a file the binder reads.
        for (value, line) in [
            (
                "a,,b",
                "java.lang.IllegalArgumentException: Invalid profile []: must contain text",
            ),
            (
                "!x",
                "java.lang.IllegalArgumentException: Invalid profile [!x]: must not begin with ! operator",
            ),
        ] {
            let file = source(&[("spring.profiles.active", value)]);
            for resolver in [
                environment(&[("spring.profiles.active", value)]),
                environment(&[]),
            ] {
                let p = Profiles::bind(&resolver, &[&file], &resolver, &[], validator(false))
                    .expect("bound with the validator off");
                let Err(ConfigDataFailure::RunFailed(e)) = p.apply_to_environment() else {
                    panic!("{value} fails");
                };
                assert_eq!(e.chain(), [line]);
            }
        }
        let env = source(&[("spring.profiles.active", " a , b ")]);
        let resolver = environment(&[("spring.profiles.active", " a , b ")]);
        let p = Profiles::bind(&resolver, &[&env], &resolver, &[], validator(true)).unwrap();
        assert_eq!(p.active(), ["a", "b"]);
        assert_eq!(p.apply_to_environment(), Ok(()));
    }

    // covers: config.placeholder.001, config.placeholder.011
    #[test]
    fn profile_values_resolve_their_placeholders() {
        let entries = [
            ("spring.profiles.active", "${P:a},b"),
            ("P", "x"),
            ("spring.profiles.default", "${D:dd}"),
        ];
        let env = source(&entries);
        let resolver = environment(&entries);
        let p = Profiles::bind(&resolver, &[&env], &resolver, &[], validator(true)).unwrap();
        assert_eq!(p.active(), ["x", "b"]);
        assert_eq!(p.default_profiles(), ["dd"]);
        // the environment's own read is strict
        let entries = [("spring.profiles.active", "${nope}")];
        let env = source(&entries);
        let resolver = environment(&entries);
        let Err(ConfigDataFailure::RunFailed(e)) =
            Profiles::bind(&resolver, &[&env], &resolver, &[], validator(true))
        else {
            panic!("fails");
        };
        assert_eq!(
            e.chain(),
            [
                "org.springframework.util.PlaceholderResolutionException: Could not resolve \
              placeholder 'nope' in value \"${nope}\""
            ]
        );
    }

    #[test]
    fn indexed_elements_fail_under_their_own_name() {
        let s = source(&[
            ("spring.profiles.active[0]", "a"),
            ("spring.profiles.active[1]", "b c"),
        ]);
        let Err(ConfigDataFailure::BindFailed(f)) = validator(true).bind_list(
            &[&s],
            &bind::name(ACTIVE_PROFILES),
            &no_placeholders(),
            SET_OF_STRING,
        ) else {
            panic!("fails");
        };
        assert_eq!(f.name, "spring.profiles.active[1]");
        assert_eq!(f.target, "java.lang.String");
        assert_eq!(f.property, "spring.profiles.active[1]");
        assert_eq!(f.value, "b c");
    }

    #[test]
    fn a_group_value_that_is_not_a_map_fails_to_convert() {
        let s = source(&[("spring.profiles.group", "x")]);
        let Err(ConfigDataFailure::BindFailed(f)) =
            validator(true).bind_groups(&[&s], &no_placeholders())
        else {
            panic!("fails");
        };
        assert_eq!(f.name, "spring.profiles.group");
        assert_eq!(
            f.reason.to_java_string(),
            "org.springframework.core.convert.ConverterNotFoundException: No converter found \
             capable of converting from type [java.lang.String] to type \
             [org.springframework.util.MultiValueMap<java.lang.String, java.lang.String>]"
        );
        // Ignored when some source has a group beneath it.
        let g = source(&[("spring.profiles.group.g", "a")]);
        let groups = validator(true)
            .bind_groups(&[&s, &g], &no_placeholders())
            .unwrap();
        assert_eq!(groups, [("g".to_owned(), vec!["a".to_owned()])]);
    }

    fn matches(expression: &str, accepted: &[&str]) -> Result<bool, String> {
        Expression::parse(expression)
            .map(|e| e.matches(&|p| accepted.contains(&p)))
            .map_err(|e| e.to_java_string())
    }

    #[test]
    fn expressions_parse_as_profiles_parser_parses_them() {
        // covers: config.profile.006
        assert_eq!(matches("a", &["a"]), Ok(true));
        assert_eq!(matches("!a", &[]), Ok(true));
        assert_eq!(matches("!a", &["a"]), Ok(false));
        assert_eq!(matches("a & b", &["a"]), Ok(false));
        assert_eq!(matches("a & b", &["a", "b"]), Ok(true));
        assert_eq!(matches("a | b", &["b"]), Ok(true));
        assert_eq!(matches("(a | b) & !c", &["b"]), Ok(true));
        assert_eq!(matches("(a | b) & !c", &["b", "c"]), Ok(false));
        assert_eq!(matches("!(a & b)", &["a", "b"]), Ok(false));
        assert_eq!(matches("!(a & b)", &["a"]), Ok(true));
        assert_eq!(matches("(a)(b)", &["b"]), Ok(true));
        assert_eq!(matches("a b", &["a b"]), Ok(true));
        // A trailing operator after one element leaves that element.
        assert_eq!(matches("a &", &["a"]), Ok(true));
        let malformed = |e: &str| {
            Err(format!(
                "java.lang.IllegalArgumentException: Malformed profile expression [{e}]"
            ))
        };
        assert_eq!(matches("a & b | c", &[]), malformed("a & b | c"));
        assert_eq!(matches("()", &[]), malformed("()"));
        assert_eq!(
            matches(" ", &[]),
            Err(
                "java.lang.IllegalArgumentException: Invalid profile expression [ ]: must contain text"
                    .into()
            )
        );
    }

    #[test]
    fn documents_activate_by_profile_and_platform() {
        // covers: config.profile.006, config.profile.014
        let on = |p: &[&str]| Activate {
            on_cloud_platform: None,
            on_profile: Some(p.iter().map(|&s| s.to_owned()).collect()),
        };
        let before = ActivationContext::default();
        assert!(!on(&["p"]).is_active(None).unwrap());
        assert!(!on(&["p"]).is_active(Some(&before)).unwrap());
        assert!(on(&[]).is_active(Some(&before)).unwrap());
        let s = source(&[("spring.profiles.active", "p")]);
        let after = ActivationContext {
            cloud_platform: None,
            profiles: Some(bind(&[&s], &[])),
        };
        assert!(on(&["p"]).is_active(Some(&after)).unwrap());
        assert!(!on(&["q"]).is_active(Some(&after)).unwrap());
        assert!(on(&["q", "p"]).is_active(Some(&after)).unwrap());
        // Every expression is parsed before any is matched.
        assert!(on(&["p", "a & | b"]).is_active(Some(&after)).is_err());
        let platform = |p: CloudPlatform| Activate {
            on_cloud_platform: Some(p),
            on_profile: None,
        };
        let kubernetes = ActivationContext {
            cloud_platform: Some(CloudPlatform::Kubernetes),
            profiles: after.profiles.clone(),
        };
        // A real platform's document matches exactly when that platform is the decided one
        // (DEV-0031 item (3) retired, add-server-skeleton task 29).
        let k8s = platform(CloudPlatform::Kubernetes);
        assert!(!k8s.is_active(Some(&after)).unwrap());
        assert!(k8s.is_active(Some(&kubernetes)).unwrap());
        assert!(
            !platform(CloudPlatform::Heroku)
                .is_active(Some(&kubernetes))
                .unwrap()
        );
        // `none` matches when no platform is detected, as HAPI does.
        let none = platform(CloudPlatform::None);
        assert!(none.is_active(Some(&after)).unwrap());
        assert!(!none.is_active(Some(&kubernetes)).unwrap());
    }

    #[test]
    fn cloud_platforms_are_deduced_as_spring_boot_deduces_them() {
        let env = |vars: &[(&str, &str)]| {
            vec![Arc::new(PropertySource::environment(
                vars.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
            ))]
        };
        assert_eq!(CloudPlatform::deduce(None, None, &env(&[])), None);
        let k8s = env(&[
            ("KUBERNETES_SERVICE_HOST", "h"),
            ("KUBERNETES_SERVICE_PORT", "1"),
        ]);
        let kubernetes = Some(CloudPlatform::Kubernetes);
        assert_eq!(CloudPlatform::deduce(None, None, &k8s), kubernetes);
        let service = env(&[("DB_SERVICE_HOST", "h"), ("DB_SERVICE_PORT", "1")]);
        assert_eq!(CloudPlatform::deduce(None, None, &service), kubernetes);
        assert_eq!(
            CloudPlatform::deduce(None, None, &env(&[("DYNO", "web.1")])),
            Some(CloudPlatform::Heroku)
        );
        // An enforced platform wins; a set but unknown property turns detection off.
        assert_eq!(
            CloudPlatform::deduce(Some("none"), None, &k8s),
            Some(CloudPlatform::None)
        );
        assert_eq!(CloudPlatform::deduce(None, Some("nope"), &k8s), None);
        assert_eq!(
            CloudPlatform::deduce(Some("Cloud_Foundry"), None, &[]),
            Some(CloudPlatform::CloudFoundry)
        );
        assert_eq!(
            CloudPlatform::deduce(Some("cloud-foundry"), None, &[]),
            None
        );
        // `equalsIgnoreCase` maps the dotless i to I.
        assert_eq!(
            CloudPlatform::deduce(Some("azure_app_serv\u{131}ce"), None, &[]),
            Some(CloudPlatform::AzureAppService)
        );
        assert_eq!(CloudPlatform::of("KUBERNETES"), kubernetes);
    }

    /// The whole environment as `CloudPlatform.getActive` reads it: `vars` as the
    /// `systemEnvironment` source, below a configuration document holding `file`.
    fn whole(file: &[(&str, &str)], vars: &[(&str, &str)]) -> PropertySources {
        let strings = |e: &[(&str, &str)]| {
            e.iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect::<Vec<_>>()
        };
        PropertySources::new(&[
            Arc::new(PropertySource::environment(strings(vars))),
            Arc::new(PropertySource::strings(
                "Config resource 'file [application.yaml]'",
                strings(file),
            )),
        ])
    }

    // covers: server.address.007
    #[test]
    fn the_active_platform_is_read_from_the_whole_environment() {
        let active = |file: &[(&str, &str)], vars: &[(&str, &str)]| {
            CloudPlatform::active(&whole(file, vars)).unwrap()
        };
        let k8s = [
            ("KUBERNETES_SERVICE_HOST", "10.0.0.1"),
            ("KUBERNETES_SERVICE_PORT", "443"),
        ];
        let kubernetes = Some(CloudPlatform::Kubernetes);
        assert_eq!(active(&[], &[]), None);
        assert_eq!(active(&[], &k8s), kubernetes);
        // both variables, or any `<X>_SERVICE_HOST` with its `<X>_SERVICE_PORT`
        assert_eq!(active(&[], &k8s[..1]), None);
        assert_eq!(
            active(
                &[],
                &[("DB_SERVICE_HOST", "10.0.0.2"), ("DB_SERVICE_PORT", "5432")]
            ),
            kubernetes
        );
        // Kubernetes reads only the system environment; the others the whole environment,
        // configuration files included
        assert_eq!(active(&k8s, &[]), None);
        assert_eq!(active(&[("DYNO", "1")], &[]), Some(CloudPlatform::Heroku));
        assert_eq!(
            active(&[], &[("VCAP_APPLICATION", "{}")]),
            Some(CloudPlatform::CloudFoundry)
        );
        assert_eq!(
            active(&[], &[("HC_LANDSCAPE", "x")]),
            Some(CloudPlatform::Sap)
        );
        assert_eq!(
            active(&[], &[("NOMAD_ALLOC_ID", "x")]),
            Some(CloudPlatform::Nomad)
        );
        let azure = [
            ("WEBSITE_SITE_NAME", "a"),
            ("WEBSITE_INSTANCE_ID", "b"),
            ("WEBSITE_RESOURCE_GROUP", "c"),
            ("WEBSITE_SKU", "d"),
        ];
        assert_eq!(active(&[], &azure), Some(CloudPlatform::AzureAppService));
        assert_eq!(active(&[], &azure[..2]), None);
        // declaration order: Cloud Foundry before Heroku before Kubernetes
        let mut many = k8s.to_vec();
        many.extend([("DYNO", "1"), ("VCAP_SERVICES", "{}")]);
        assert_eq!(active(&[], &many), Some(CloudPlatform::CloudFoundry));
        // a value, from any source, decides without detection, ignoring case
        let set = |v: &'static str| [("spring.main.cloud-platform", v)];
        assert_eq!(active(&set("kubernetes"), &[]), kubernetes);
        assert_eq!(active(&set("none"), &k8s), Some(CloudPlatform::None));
        assert_eq!(
            active(&set("CLOUD_FOUNDRY"), &[]),
            Some(CloudPlatform::CloudFoundry)
        );
        assert_eq!(
            active(&set("azure_app_service"), &[]),
            Some(CloudPlatform::AzureAppService)
        );
        for unknown in ["foo", "", "cloud-foundry", "azure-app-service"] {
            assert_eq!(active(&set(unknown), &k8s), None, "{unknown:?}");
        }
        assert_eq!(
            active(
                &[],
                &[k8s[0], k8s[1], ("SPRING_MAIN_CLOUD_PLATFORM", "foo")]
            ),
            None
        );
        // every platform but none uses forward headers
        for p in CloudPlatform::ALL {
            assert_eq!(p.is_using_forward_headers(), p != CloudPlatform::None);
        }
    }

    // covers: server.address.007
    #[test]
    fn the_platform_property_is_resolved_strictly() {
        let e = CloudPlatform::active(&whole(&[("spring.main.cloud-platform", "${nope}")], &[]))
            .unwrap_err();
        assert_eq!(
            e.to_exception().unwrap().to_java_string(),
            "org.springframework.util.PlaceholderResolutionException: Could not resolve placeholder 'nope' in value \"${nope}\""
        );
        let resolved = whole(
            &[
                ("spring.main.cloud-platform", "${platform}"),
                ("platform", "heroku"),
            ],
            &[],
        );
        assert_eq!(
            CloudPlatform::active(&resolved).unwrap(),
            Some(CloudPlatform::Heroku)
        );
    }
}
