// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/config/{ConfigDataEnvironment,ConfigDataEnvironmentContributors,ConfigDataEnvironmentContributor,ConfigDataImporter,ConfigDataProperties,ConfigDataLocationBindHandler,ConfigDataNotFoundAction,ConfigDataEnvironmentContributorPlaceholdersResolver}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the immutable contributor tree is an arena mutated in place
// (Spring replaces a node by an equal one with new children), there is no bootstrap context,
// and no cloud platform activates an `on-cloud-platform` document other than `none`
// (`DEV-0031`).

//! Configuration data: the files Spring Boot loads, from which locations, in which order
//! (design.md section 3.2; config.source.001-.022, .026-.030).
//!
//! [`load`] takes the sources HAPI has before any file is read
//! ([`crate::sources::assemble`]) and returns them followed by every loaded document,
//! highest precedence first, with the profiles. It is Spring Boot's
//! `ConfigDataEnvironment.processAndApply`:
//!
//! 1. the initial contributors: `spring.config.import`, then each
//!    `spring.config.additional-location`, then each `spring.config.location` (default
//!    `optional:classpath:/;optional:classpath:/config/` and
//!    `optional:file:./;optional:file:./config/;optional:file:./config/*/`), all read
//!    from the arguments, JSON, system properties and environment, the later in each
//!    list ranking higher (config.source.007, .012-.014);
//! 2. every location is resolved and loaded, then every loaded document's own
//!    `spring.config.import`, relative to it and ranking just above it
//!    (config.source.015, .016), repeatedly, first with no activation context and then
//!    with one;
//! 3. the profiles are computed from everything loaded, and each location is resolved
//!    again for its profile-specific files, which rank above the location's base files
//!    (config.source.010, .026, .028, .030);
//! 4. invalid properties and mandatory locations that loaded nothing fail startup
//!    (config.source.008, .016, .028), and the active documents are appended.
//!
//! The contributor tree is iterated as Spring's `ContributorIterator` does: for each
//! contributor, its children imported after profile activation, then those imported
//! before, then itself. That order is the precedence of the documents.
//!
//! Every `spring.config.*` and `spring.profiles.*` value has its placeholders resolved
//! before it is used. The initial locations, `spring.config.name` and
//! `spring.config.on-not-found` resolve against the sources HAPI has before any file is
//! read; a document's own properties, the profiles and the cloud platform resolve against
//! the contributors as `ConfigDataEnvironmentContributorPlaceholdersResolver` does: the
//! relaxed view of the initial sources, then each contributor literally in precedence
//! order, the first value winning, where a value in a document that is not active fails
//! with `InactiveConfigDataAccessException` ([`ContributorPlaceholders`]).
//! `Environment.getProperty` of `spring.profiles.active`, `.default` and
//! `spring.main.cloud-platform` resolves strictly.

pub mod bind;
pub mod error;
pub mod location;
pub mod profiles;
pub mod resolver;
pub mod resource;

#[cfg(test)]
pub(crate) mod tests;

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use crate::exception::JavaException;
use crate::name::ConfigurationPropertyName;
use crate::placeholder::{self, ParseError, PlaceholderParser, PropertySources};
use crate::sources::mapped::ConfigurationPropertySource;
use crate::sources::{PropertySource, TEST_ROOT_VARIABLE};
use crate::value::JavaValue;

pub use error::{BindFailure, ConfigDataFailure, FailureAnalysis, InvalidValue};
pub use location::ConfigDataLocation;
pub use profiles::Profiles;
pub use resource::FileSystem;

use bind::{Placeholders, Unresolved};
use error::NotFound;
use profiles::{Activate, ActivationContext, CloudPlatform, ProfilesValidator};
use resolver::{ConfigData, ConfigDataResource, ConfigDataResourceKey, ResolveError, Resolvers};

/// `spring.config.location`.
pub const LOCATION_PROPERTY: &str = "spring.config.location";
/// `spring.config.additional-location`.
pub const ADDITIONAL_LOCATION_PROPERTY: &str = "spring.config.additional-location";
/// `spring.config.import`.
pub const IMPORT_PROPERTY: &str = "spring.config.import";
/// `spring.config.on-not-found`.
pub const ON_NOT_FOUND_PROPERTY: &str = "spring.config.on-not-found";
/// `spring.config.name`.
pub const CONFIG_NAME_PROPERTY: &str = "spring.config.name";

/// The Java types config data binds to, as bind failures name them.
const STRING: &str = "java.lang.String";
const STRING_ARRAY: &str = "java.lang.String[]";
const LOCATION: &str = "org.springframework.boot.context.config.ConfigDataLocation";
const LOCATION_ARRAY: &str = "org.springframework.boot.context.config.ConfigDataLocation[]";
const LOCATION_LIST: &str =
    "java.util.List<org.springframework.boot.context.config.ConfigDataLocation>";
const NOT_FOUND_ACTION: &str = "org.springframework.boot.context.config.ConfigDataNotFoundAction";
const CLOUD_PLATFORM: &str = "org.springframework.boot.cloud.CloudPlatform";

/// `ConfigDataEnvironment.DEFAULT_SEARCH_LOCATIONS`.
const DEFAULT_SEARCH_LOCATIONS: [&str; 2] = [
    "optional:classpath:/;optional:classpath:/config/",
    "optional:file:./;optional:file:./config/;optional:file:./config/*/",
];

/// What loading reads besides the sources: the file system and, for `env:` locations,
/// the environment.
#[derive(Clone, Debug)]
pub struct LoadContext {
    /// The file system, with the test root of design.md section 11 when set.
    pub fs: FileSystem,
    /// The environment variables, as `System.getenv` has them.
    pub environment: Vec<(String, String)>,
}

impl LoadContext {
    /// The context of a process with these environment variables:
    /// `FREVO_CONFIG_TEST_ROOT` sets the test root and is not itself a variable HAPI sees.
    #[must_use]
    pub fn new(environment: &[(String, String)]) -> Self {
        let test_root = environment
            .iter()
            .find(|(n, _)| n == TEST_ROOT_VARIABLE)
            .map(|(_, v)| PathBuf::from(v));
        Self {
            fs: FileSystem::new(test_root),
            environment: environment
                .iter()
                .filter(|(n, _)| n != TEST_ROOT_VARIABLE)
                .cloned()
                .collect(),
        }
    }
}

/// The environment once configuration data is applied.
#[derive(Clone, Debug)]
pub struct ConfigDataEnvironment {
    /// Every property source, highest precedence first: the sources given to [`load`],
    /// then the active documents.
    pub sources: Vec<Arc<PropertySource>>,
    /// The profiles (`profiles` of config.dump.001).
    pub profiles: Profiles,
}

/// Loads the configuration data for the sources HAPI has before any file is read.
///
/// # Errors
///
/// The startup failure Spring Boot reports while it prepares the environment: a missing
/// mandatory location or resource, an unloadable location, a malformed document, an
/// invalid configuration-data property.
pub fn load(
    sources: &[Arc<PropertySource>],
    context: &LoadContext,
) -> Result<ConfigDataEnvironment, ConfigDataFailure> {
    Environment::new(sources, context)?.process_and_apply(sources)
}

/// `ConfigDataNotFoundAction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotFoundAction {
    Fail,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Root,
    InitialImport,
    Existing,
    UnboundImport,
    BoundImport,
    EmptyLocation,
}

/// `ImportPhase`, as an index into a contributor's children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    BeforeProfileActivation = 0,
    AfterProfileActivation = 1,
}

impl Phase {
    fn get(context: Option<&ActivationContext>) -> Self {
        if context.is_some_and(|c| c.profiles.is_some()) {
            Self::AfterProfileActivation
        } else {
            Self::BeforeProfileActivation
        }
    }
}

/// `ConfigDataProperties`: a document's `spring.config.import` and
/// `spring.config.activate.*`.
#[derive(Clone, Debug, Default)]
struct DataProperties {
    imports: Vec<ConfigDataLocation>,
    activate: Option<Activate>,
}

/// `ConfigDataEnvironmentContributor`.
#[derive(Clone, Debug)]
struct Contributor {
    kind: Kind,
    location: Option<ConfigDataLocation>,
    resource: Option<ConfigDataResource>,
    from_profile_specific_import: bool,
    source: Option<Arc<PropertySource>>,
    configuration_source: Option<Arc<ConfigurationPropertySource>>,
    properties: Option<DataProperties>,
    /// `ConfigData.Option.PROFILE_SPECIFIC`.
    profile_specific: bool,
    /// `ConfigData.Option.IGNORE_IMPORTS`.
    ignore_imports: bool,
    /// The children by phase; `None` where the phase was never processed.
    children: [Option<Vec<usize>>; 2],
}

impl Contributor {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            location: None,
            resource: None,
            from_profile_specific_import: false,
            source: None,
            configuration_source: None,
            properties: None,
            profile_specific: false,
            ignore_imports: false,
            children: [None, None],
        }
    }

    /// `isActive(activationContext)`; fails on a malformed `on-profile` expression.
    fn is_active(&self, context: Option<&ActivationContext>) -> Result<bool, ConfigDataFailure> {
        if self.kind == Kind::UnboundImport {
            return Ok(false);
        }
        match self.properties.as_ref().and_then(|p| p.activate.as_ref()) {
            None => Ok(true),
            Some(activate) => activate.is_active(context),
        }
    }

    fn imports(&self) -> &[ConfigDataLocation] {
        self.properties.as_ref().map_or(&[], |p| &p.imports)
    }

    fn has_unprocessed_imports(&self, phase: Phase) -> bool {
        !self.imports().is_empty() && self.children[phase as usize].is_none()
    }
}

/// `ConfigDataImporter`.
struct Importer {
    not_found_action: NotFoundAction,
    loaded: HashSet<ConfigDataResourceKey>,
    loaded_locations: HashSet<ConfigDataLocation>,
}

impl Importer {
    /// `resolveAndLoad`: the documents of `locations`, in the order they become children
    /// (highest precedence first).
    fn resolve_and_load(
        &mut self,
        resolvers: &Resolvers,
        context: Option<&ActivationContext>,
        parent: Option<&ConfigDataResource>,
        locations: &[ConfigDataLocation],
    ) -> Result<Vec<(resolver::ResolutionResult, ConfigData)>, ConfigDataFailure> {
        let profiles = context.and_then(|c| c.profiles.as_ref());
        let mut resolved = Vec::new();
        for location in locations {
            match resolvers.resolve(parent, location, profiles) {
                Ok(results) => resolved.extend(results),
                Err(ResolveError::NotFound(e)) => self.handle(e, location)?,
                Err(ResolveError::Failure(f)) => return Err(f),
            }
        }
        let mut result = Vec::new();
        for candidate in resolved.into_iter().rev() {
            let key = candidate.resource.key(&resolvers.fs);
            if self.loaded.contains(&key) {
                self.loaded_locations.insert(candidate.location.clone());
                continue;
            }
            match resolvers.load(&candidate.resource, locations) {
                Ok(data) => {
                    self.loaded.insert(key);
                    self.loaded_locations.insert(candidate.location.clone());
                    result.push((candidate, data));
                }
                Err(ResolveError::NotFound(e)) => self.handle(e, &candidate.location)?,
                Err(ResolveError::Failure(f)) => return Err(f),
            }
        }
        Ok(result)
    }

    /// `handle(ex, location, resource)`: an `optional:` location ignores it, otherwise
    /// `spring.config.on-not-found` decides.
    fn handle(&self, e: NotFound, location: &ConfigDataLocation) -> Result<(), ConfigDataFailure> {
        let e = match e {
            NotFound::Resource { resource, .. } => NotFound::Resource {
                resource,
                location: Some(location.clone()),
            },
            other @ NotFound::Location(_) => other,
        };
        if location.is_optional() || self.not_found_action == NotFoundAction::Ignore {
            return Ok(());
        }
        Err(e.into_failure())
    }
}

/// `ConfigDataEnvironment` with its contributors.
struct Environment {
    nodes: Vec<Contributor>,
    resolvers: Resolvers,
    importer: Importer,
    /// The initial sources, for placeholders: the binder's resolver, and the attached
    /// relaxed source the contributors' resolver asks first.
    initial: PropertySources,
    /// The initial sources as `Environment.getProperty` reads them.
    environment: PropertySources,
    /// The unbound imports whose properties are being bound, innermost last.
    binding: RefCell<Vec<usize>>,
}

const ROOT: usize = 0;

/// The `ConfigurationPropertySource`s of `sources`.
fn configuration_sources(sources: &[Arc<PropertySource>]) -> Vec<Arc<ConfigurationPropertySource>> {
    sources
        .iter()
        .map(|s| Arc::new(ConfigurationPropertySource::new(s.clone())))
        .collect()
}

/// `ConfigDataLocation.of` of a bound element (trimmed when it was one part of a
/// comma-separated value, as written when it was an indexed element).
fn location_of(element: &bind::Element) -> Option<ConfigDataLocation> {
    ConfigDataLocation::of(&element.value)
}

impl Environment {
    /// The `ConfigDataEnvironment` constructor.
    fn new(
        sources: &[Arc<PropertySource>],
        context: &LoadContext,
    ) -> Result<Self, ConfigDataFailure> {
        let existing = configuration_sources(sources);
        let initial: Vec<&ConfigurationPropertySource> =
            existing.iter().map(AsRef::as_ref).collect();
        // `new ApplicationServletEnvironment()`: its property resolver reads the default
        // escape character first.
        let environment =
            PropertySources::environment(sources).map_err(ConfigDataFailure::RunFailed)?;
        // `Binder.get(environment)`: placeholders resolved against the initial sources.
        let placeholders = PropertySources::of_configuration_sources(existing.clone());
        let not_found_action = not_found_action(&initial, &placeholders)?;
        let resolvers = Resolvers {
            config_names: config_names(&initial, &placeholders)?,
            fs: context.fs.clone(),
            environment: context.environment.clone(),
        };
        let mut nodes = vec![Contributor::new(Kind::Root)];
        let mut children = Vec::new();
        for (source, configuration_source) in sources.iter().zip(&existing) {
            let mut c = Contributor::new(Kind::Existing);
            c.source = Some(source.clone());
            c.configuration_source = Some(configuration_source.clone());
            children.push(nodes.len());
            nodes.push(c);
        }
        let mut initial_import = |locations: Vec<ConfigDataLocation>,
                                  nodes: &mut Vec<Contributor>| {
            if !locations.is_empty() {
                let mut c = Contributor::new(Kind::InitialImport);
                c.properties = Some(DataProperties {
                    imports: locations,
                    activate: None,
                });
                children.push(nodes.len());
                nodes.push(c);
            }
        };
        initial_import(
            initial_locations(&initial, &placeholders, IMPORT_PROPERTY, &[])?,
            &mut nodes,
        );
        for property in [ADDITIONAL_LOCATION_PROPERTY, LOCATION_PROPERTY] {
            let default: &[&str] = if property == LOCATION_PROPERTY {
                &DEFAULT_SEARCH_LOCATIONS
            } else {
                &[]
            };
            for location in initial_locations(&initial, &placeholders, property, default)?
                .into_iter()
                .rev()
            {
                initial_import(vec![location], &mut nodes);
            }
        }
        nodes[ROOT].children[Phase::BeforeProfileActivation as usize] = Some(children);
        Ok(Self {
            nodes,
            resolvers,
            importer: Importer {
                not_found_action,
                loaded: HashSet::new(),
                loaded_locations: HashSet::new(),
            },
            initial: placeholders,
            environment,
            binding: RefCell::new(Vec::new()),
        })
    }

    /// `new ConfigDataEnvironmentContributorPlaceholdersResolver(contributors,
    /// activationContext, activeContributor, failOnResolveFromInactiveContributor)` over
    /// the contributors in `order`.
    fn placeholders<'a>(
        &'a self,
        order: &[usize],
        context: Option<&'a ActivationContext>,
        active: Option<usize>,
        fail_on_inactive: bool,
    ) -> ContributorPlaceholders<'a> {
        ContributorPlaceholders {
            env: self,
            order: order.to_vec(),
            context,
            active,
            fail_on_inactive,
        }
    }

    /// The contributors in `ContributorIterator` order.
    fn iterate(&self) -> Vec<usize> {
        let mut order = Vec::with_capacity(self.nodes.len());
        self.iterate_from(ROOT, &mut order);
        order
    }

    fn iterate_from(&self, id: usize, order: &mut Vec<usize>) {
        for phase in [
            Phase::AfterProfileActivation,
            Phase::BeforeProfileActivation,
        ] {
            if let Some(children) = &self.nodes[id].children[phase as usize] {
                for &child in children {
                    self.iterate_from(child, order);
                }
            }
        }
        order.push(id);
    }

    /// `processAndApply()`.
    fn process_and_apply(
        mut self,
        sources: &[Arc<PropertySource>],
    ) -> Result<ConfigDataEnvironment, ConfigDataFailure> {
        // processInitial, then createActivationContext, whose cloud-platform deduction
        // binds `spring.main.cloud-platform` with the inactive-source check, then
        // processWithoutProfiles.
        self.process_imports(None)?;
        let cloud_platform = {
            let order = self.iterate();
            let name = bind::name(profiles::CLOUD_PLATFORM_PROPERTY);
            let placeholders = self.placeholders(&order, None, None, true);
            let enforced =
                bind::bind_value(&self.binder_sources(&order), &name, &placeholders, STRING)
                    .and_then(|bound| {
                        self.check_inactive(&order, None, &name)?;
                        Ok(bound)
                    })
                    .map_err(error::unwrap_inactive)?
                    .map(|(_, value)| value);
            let property = self
                .environment
                .get_property(profiles::CLOUD_PLATFORM_PROPERTY)
                .map_err(profiles::environment_failure)?;
            CloudPlatform::deduce(enforced.as_deref(), property.as_deref(), sources)
        };
        let initial = ActivationContext {
            cloud_platform,
            profiles: None,
        };
        self.process_imports(Some(&initial))?;
        // withProfiles: everything loaded so far, inactive documents included. The
        // included profiles come first, each document's from it alone; then only
        // `spring.profiles.validate` is bound with the binder's inactive-source check
        // (`ProfilesValidator.get`), and the profile lists are bound with the validator as
        // their handler, which replaces it. A rejected name fails here, before any
        // profile-specific file is resolved (config.profile.015).
        let profiles = {
            let order = self.iterate();
            let placeholders = self.placeholders(&order, Some(&initial), None, true);
            let bound = (|| {
                let included = self.included_profiles(&order, &initial, &placeholders)?;
                let binder_sources = self.binder_sources(&order);
                let validator = ProfilesValidator::get(&binder_sources, &placeholders)?;
                self.check_inactive(
                    &order,
                    Some(&initial),
                    &bind::name(profiles::VALIDATE_PROFILES),
                )?;
                Profiles::bind(
                    &self.environment,
                    &binder_sources,
                    &placeholders,
                    &included,
                    validator,
                )
            })();
            bound.map_err(error::unwrap_inactive)?
        };
        let with_profiles = ActivationContext {
            cloud_platform,
            profiles: Some(profiles),
        };
        self.process_imports(Some(&with_profiles))?;
        self.apply(sources, with_profiles)
    }

    /// The configuration property sources of the contributors in `order`: a binder over
    /// every contributor, inactive ones included.
    fn binder_sources(&self, order: &[usize]) -> Vec<&ConfigurationPropertySource> {
        order
            .iter()
            .filter_map(|&id| self.nodes[id].configuration_source.as_deref())
            .collect()
    }

    /// `getIncludedProfiles`: `spring.profiles.include` of every contributor, bound from it
    /// alone with a validator of its own `spring.profiles.validate`; a document that is not
    /// active must not set it.
    fn included_profiles(
        &self,
        order: &[usize],
        context: &ActivationContext,
        placeholders: &ContributorPlaceholders<'_>,
    ) -> Result<Vec<String>, ConfigDataFailure> {
        let include = bind::name(profiles::INCLUDE_PROFILES);
        let mut result: Vec<String> = Vec::new();
        for &id in order {
            let c = &self.nodes[id];
            let Some(cps) = c.configuration_source.as_deref() else {
                continue;
            };
            let sources = [cps];
            let validator = ProfilesValidator::get(&sources, placeholders)?;
            let Some(includes) =
                validator.bind_list(&sources, &include, placeholders, profiles::LIST_OF_STRING)?
            else {
                continue;
            };
            if !c.is_active(Some(context))? {
                for name in [include.clone(), bind::name("spring.profiles.include[0]")] {
                    if let Some(property) = cps.get(&name).map_err(ConfigDataFailure::Ambiguous)? {
                        return Err(error::inactive_access(
                            c.source.as_ref().map_or("", |s| s.name()),
                            c.resource
                                .as_ref()
                                .map(|r| r.to_config_string(&self.resolvers.fs))
                                .as_deref(),
                            &name.to_string(),
                            Some(&property.origin),
                        ));
                    }
                }
            }
            result = profiles::unique(result.into_iter().chain(includes));
        }
        Ok(result)
    }

    /// `InactiveSourceChecker.onSuccess`, for a binder over every contributor: when some
    /// source has `name`, a document that is not active must not.
    fn check_inactive(
        &self,
        order: &[usize],
        context: Option<&ActivationContext>,
        name: &ConfigurationPropertyName,
    ) -> Result<(), ConfigDataFailure> {
        if bind::find(&self.binder_sources(order), name)?.is_none() {
            return Ok(());
        }
        for &id in order {
            let c = &self.nodes[id];
            if c.is_active(context)? {
                continue;
            }
            let Some(cps) = &c.configuration_source else {
                continue;
            };
            if let Some(property) = cps.get(name).map_err(ConfigDataFailure::Ambiguous)? {
                return Err(error::inactive_access(
                    c.source.as_ref().map_or("", |s| s.name()),
                    c.resource
                        .as_ref()
                        .map(|r| r.to_config_string(&self.resolvers.fs))
                        .as_deref(),
                    &name.to_string(),
                    Some(&property.origin),
                ));
            }
        }
        Ok(())
    }

    /// `ConfigDataEnvironmentContributors.withProcessedImports(importer, context)`.
    fn process_imports(
        &mut self,
        context: Option<&ActivationContext>,
    ) -> Result<(), ConfigDataFailure> {
        let phase = Phase::get(context);
        loop {
            // `getNextToProcess`: `isActive` is asked before `hasUnprocessedImports`.
            let mut next = None;
            for id in self.iterate() {
                let c = &self.nodes[id];
                if c.kind == Kind::UnboundImport
                    || (c.is_active(context)? && c.has_unprocessed_imports(phase))
                {
                    next = Some(id);
                    break;
                }
            }
            let Some(id) = next else {
                return Ok(());
            };
            if self.nodes[id].kind == Kind::UnboundImport {
                self.bind_properties(id, context)?;
                continue;
            }
            let imports = self.nodes[id].imports().to_vec();
            let parent = self.nodes[id].resource.clone();
            let imported = self.importer.resolve_and_load(
                &self.resolvers,
                context,
                parent.as_ref(),
                &imports,
            )?;
            let children = self.as_contributors(imported);
            self.with_children(id, phase, children);
        }
    }

    /// `asContributors(imported)`: a resource's documents, the last first.
    fn as_contributors(
        &mut self,
        imported: Vec<(resolver::ResolutionResult, ConfigData)>,
    ) -> Vec<usize> {
        let mut ids = Vec::new();
        for (result, data) in imported {
            if data.sources.is_empty() {
                let mut c = Contributor::new(Kind::EmptyLocation);
                c.location = Some(result.location);
                c.from_profile_specific_import = result.profile_specific;
                c.ignore_imports = true;
                ids.push(self.nodes.len());
                self.nodes.push(c);
                continue;
            }
            for source in data.sources.iter().rev() {
                let mut c = Contributor::new(Kind::UnboundImport);
                c.location = Some(result.location.clone());
                c.resource = Some(result.resource.clone());
                c.from_profile_specific_import = result.profile_specific;
                c.source = Some(source.clone());
                c.configuration_source =
                    Some(Arc::new(ConfigurationPropertySource::new(source.clone())));
                c.profile_specific = data.profile_specific;
                ids.push(self.nodes.len());
                self.nodes.push(c);
            }
        }
        ids
    }

    /// `withBoundProperties`: binds the document's `spring.config.*` from it alone, its
    /// placeholders resolved against the contributors with this one active.
    fn bind_properties(
        &mut self,
        id: usize,
        context: Option<&ActivationContext>,
    ) -> Result<(), ConfigDataFailure> {
        let properties = self.bound_properties(id, context)?;
        let c = &mut self.nodes[id];
        c.kind = Kind::BoundImport;
        c.properties = properties;
        c.children = [None, None];
        Ok(())
    }

    /// The `ConfigDataProperties` `withBoundProperties` binds for an unbound import.
    ///
    /// Binding resolves placeholders, which may ask whether another unbound import is
    /// active, which binds that one too. Where two imports ask each other, Spring Boot
    /// recurses until the stack overflows; Frevo fails as it does.
    fn bound_properties(
        &self,
        id: usize,
        context: Option<&ActivationContext>,
    ) -> Result<Option<DataProperties>, ConfigDataFailure> {
        if self.binding.borrow().contains(&id) {
            return Err(ConfigDataFailure::RunFailed(JavaException {
                class: "java.lang.StackOverflowError".to_owned(),
                message: None,
                cause: None,
            }));
        }
        self.binding.borrow_mut().push(id);
        let result = self.bind_data_properties(id, context);
        self.binding.borrow_mut().pop();
        result
    }

    /// `ConfigDataProperties.get(binder)` over the contributor's own source.
    fn bind_data_properties(
        &self,
        id: usize,
        context: Option<&ActivationContext>,
    ) -> Result<Option<DataProperties>, ConfigDataFailure> {
        let ignore_imports = self.nodes[id].ignore_imports;
        let cps = self.nodes[id]
            .configuration_source
            .clone()
            .expect("an import has a property source");
        let order = self.iterate();
        let placeholders = self.placeholders(&order, context, Some(id), true);
        let sources = [cps.as_ref()];
        let imports = bind::bind_list(
            &sources,
            &bind::name(IMPORT_PROPERTY),
            &placeholders,
            LOCATION_LIST,
            LOCATION,
        )?
        .map(|elements| {
            elements
                .iter()
                .filter_map(|e| location_of(e).map(|l| l.with_origin(Some(e.origin.clone()))))
                .collect::<Vec<_>>()
        });
        let on_profile = bind::bind_list(
            &sources,
            &bind::name("spring.config.activate.on-profile"),
            &placeholders,
            STRING_ARRAY,
            STRING,
        )?
        .map(|elements| elements.into_iter().map(|e| e.value).collect::<Vec<_>>());
        let on_cloud_platform = match bind::bind_value(
            &sources,
            &bind::name("spring.config.activate.on-cloud-platform"),
            &placeholders,
            CLOUD_PLATFORM,
        )? {
            None => None,
            Some((p, value)) => match bind::lenient_enum(&value, &CloudPlatform::NAMES) {
                Ok(name) => name.and_then(CloudPlatform::of),
                Err(()) => {
                    return Err(ConfigDataFailure::InvalidValue(Box::new(InvalidValue {
                        property: "spring.config.activate.on-cloud-platform".to_owned(),
                        value: p.value.to_java_string(),
                        converted: value,
                        origin: p.origin,
                        target: CLOUD_PLATFORM,
                    })));
                }
            },
        };
        let activate = (on_profile.is_some() || on_cloud_platform.is_some()).then_some(Activate {
            on_cloud_platform,
            on_profile,
        });
        Ok(
            (imports.is_some() || activate.is_some()).then(|| DataProperties {
                imports: if ignore_imports {
                    Vec::new()
                } else {
                    imports.unwrap_or_default()
                },
                activate,
            }),
        )
    }

    /// `withChildren(importPhase, children)`.
    fn with_children(&mut self, id: usize, phase: Phase, children: Vec<usize>) {
        self.nodes[id].children[phase as usize] = Some(children);
        if phase == Phase::AfterProfileActivation {
            self.move_profile_specific(id);
        }
    }

    /// `moveProfileSpecific`: profile-specific documents imported by a base document move
    /// up to rank with the profile-specific files (config.profile.003).
    fn move_profile_specific(&mut self, id: usize) {
        let before = self.nodes[id].children[Phase::BeforeProfileActivation as usize]
            .clone()
            .unwrap_or_default();
        let any = before.iter().any(|&c| {
            self.nodes[c]
                .children
                .iter()
                .flatten()
                .flatten()
                .any(|&g| self.nodes[g].profile_specific)
        });
        if !any {
            return;
        }
        let mut moved = Vec::new();
        for &c in &before {
            for phase in [
                Phase::BeforeProfileActivation,
                Phase::AfterProfileActivation,
            ] {
                let kids = self.nodes[c].children[phase as usize]
                    .clone()
                    .unwrap_or_default();
                let mut kept = Vec::with_capacity(kids.len());
                for g in kids {
                    if self.nodes[g].profile_specific {
                        self.nodes[g].profile_specific = false;
                        moved.push(g);
                    } else {
                        kept.push(g);
                    }
                }
                self.with_children(c, phase, kept);
            }
        }
        moved.extend(
            self.nodes[id].children[Phase::AfterProfileActivation as usize]
                .clone()
                .unwrap_or_default(),
        );
        self.nodes[id].children[Phase::BeforeProfileActivation as usize] = Some(before);
        self.nodes[id].children[Phase::AfterProfileActivation as usize] = Some(moved);
    }

    /// `applyToEnvironment`.
    fn apply(
        self,
        sources: &[Arc<PropertySource>],
        context: ActivationContext,
    ) -> Result<ConfigDataEnvironment, ConfigDataFailure> {
        let order = self.iterate();
        self.check_for_invalid_properties(&order)?;
        self.check_mandatory_locations(&order, &context)?;
        let mut all: Vec<Arc<PropertySource>> = sources.to_vec();
        for &id in &order {
            let c = &self.nodes[id];
            if c.kind == Kind::BoundImport && c.is_active(Some(&context))? {
                if let Some(source) = &c.source {
                    all.push(source.clone());
                }
            }
        }
        // `setDefaultProfiles`, `setActiveProfiles`, after the contributors are applied.
        let profiles = context.profiles.expect("profiles are known");
        profiles.apply_to_environment()?;
        Ok(ConfigDataEnvironment {
            sources: all,
            profiles,
        })
    }

    /// `checkForInvalidProperties`: `InvalidConfigDataPropertyException.throwIfPropertyFound`
    /// for every contributor (config.profile.012, .017, .018).
    fn check_for_invalid_properties(&self, order: &[usize]) -> Result<(), ConfigDataFailure> {
        const ERRORS: [(&str, &str); 2] = [
            ("spring.profiles", "spring.config.activate.on-profile"),
            ("spring.profiles[0]", "spring.config.activate.on-profile"),
        ];
        const PROFILE_SPECIFIC_ERRORS: [&str; 6] = [
            "spring.profiles.include",
            "spring.profiles.include[0]",
            "spring.profiles.active",
            "spring.profiles.active[0]",
            "spring.profiles.default",
            "spring.profiles.default[0]",
        ];
        for &id in order {
            let c = &self.nodes[id];
            let Some(cps) = &c.configuration_source else {
                continue;
            };
            let resource = c
                .resource
                .as_ref()
                .map(|r| r.to_config_string(&self.resolvers.fs));
            for (name, replacement) in ERRORS {
                if let Some(p) = cps
                    .get(&bind::name(name))
                    .map_err(ConfigDataFailure::Ambiguous)?
                {
                    return Err(error::invalid_property(
                        name,
                        false,
                        Some(replacement),
                        resource.as_deref(),
                        &p.origin,
                    ));
                }
            }
            if c.from_profile_specific_import {
                for name in PROFILE_SPECIFIC_ERRORS {
                    if let Some(p) = cps
                        .get(&bind::name(name))
                        .map_err(ConfigDataFailure::Ambiguous)?
                    {
                        return Err(error::invalid_property(
                            name,
                            true,
                            None,
                            resource.as_deref(),
                            &p.origin,
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// `checkMandatoryLocations`: a non-optional import that loaded nothing
    /// (config.source.028).
    fn check_mandatory_locations(
        &self,
        order: &[usize],
        context: &ActivationContext,
    ) -> Result<(), ConfigDataFailure> {
        let mut mandatory: Vec<ConfigDataLocation> = Vec::new();
        for &id in order {
            let c = &self.nodes[id];
            if c.is_active(Some(context))? {
                for location in c.imports() {
                    if !location.is_optional() && !mandatory.contains(location) {
                        mandatory.push(location.clone());
                    }
                }
            }
        }
        let used: HashSet<&ConfigDataLocation> = order
            .iter()
            .filter_map(|&id| self.nodes[id].location.as_ref())
            .collect();
        mandatory.retain(|l| !used.contains(l) && !self.importer.loaded_locations.contains(l));
        match mandatory.into_iter().next() {
            Some(location) if self.importer.not_found_action == NotFoundAction::Fail => {
                Err(NotFound::Location(location).into_failure())
            }
            _ => Ok(()),
        }
    }
}

/// `binder.bind("spring.config.on-not-found", ConfigDataNotFoundAction.class)`.
fn not_found_action(
    sources: &[&ConfigurationPropertySource],
    placeholders: &dyn Placeholders,
) -> Result<NotFoundAction, ConfigDataFailure> {
    let Some((property, value)) = bind::bind_value(
        sources,
        &bind::name(ON_NOT_FOUND_PROPERTY),
        placeholders,
        NOT_FOUND_ACTION,
    )?
    else {
        return Ok(NotFoundAction::Fail);
    };
    match bind::lenient_enum(&value, &["FAIL", "IGNORE"]) {
        Ok(Some("IGNORE")) => Ok(NotFoundAction::Ignore),
        Ok(_) => Ok(NotFoundAction::Fail),
        Err(()) => Err(ConfigDataFailure::InvalidValue(Box::new(InvalidValue {
            property: ON_NOT_FOUND_PROPERTY.to_owned(),
            value: property.value.to_java_string(),
            converted: value,
            origin: property.origin,
            target: NOT_FOUND_ACTION,
        }))),
    }
}

/// `StandardConfigDataLocationResolver.getConfigNames(binder)`.
fn config_names(
    sources: &[&ConfigurationPropertySource],
    placeholders: &dyn Placeholders,
) -> Result<Vec<String>, ConfigDataFailure> {
    let Some(elements) = bind::bind_list(
        sources,
        &bind::name(CONFIG_NAME_PROPERTY),
        placeholders,
        STRING_ARRAY,
        STRING,
    )?
    else {
        return Ok(vec!["application".to_owned()]);
    };
    let names: Vec<String> = elements.into_iter().map(|e| e.value).collect();
    if let Some(name) = names.iter().find(|n| n.contains('*')) {
        // Thrown by the resolver's constructor, which `SpringFactoriesLoader` wraps.
        return Err(ConfigDataFailure::RunFailed(
            JavaException::new(
                "java.lang.IllegalArgumentException",
                "Unable to instantiate factory class \
                 [org.springframework.boot.context.config.StandardConfigDataLocationResolver] \
                 for factory type [org.springframework.boot.context.config.ConfigDataLocationResolver]",
            )
            .caused_by(JavaException {
                class: "java.lang.reflect.InvocationTargetException".to_owned(),
                message: None,
                cause: Some(Box::new(JavaException::new(
                    "java.lang.IllegalStateException",
                    format!("Config name '{name}' cannot contain '*'"),
                ))),
            }),
        ));
    }
    Ok(names)
}

/// `binder.bind(name, ConfigDataLocation[].class).orElse(default)`, without the location
/// bind handler (so with no origins).
fn initial_locations(
    sources: &[&ConfigurationPropertySource],
    placeholders: &dyn Placeholders,
    property: &str,
    default: &[&str],
) -> Result<Vec<ConfigDataLocation>, ConfigDataFailure> {
    let Some(elements) = bind::bind_list(
        sources,
        &bind::name(property),
        placeholders,
        LOCATION_ARRAY,
        LOCATION,
    )?
    else {
        return Ok(default
            .iter()
            .filter_map(|l| ConfigDataLocation::of(l))
            .collect());
    };
    // An element with no text converts to `null`, which `List.of` refuses.
    elements
        .iter()
        .map(|e| {
            location_of(e).ok_or_else(|| {
                ConfigDataFailure::RunFailed(JavaException {
                    class: "java.lang.NullPointerException".to_owned(),
                    message: None,
                    cause: None,
                })
            })
        })
        .collect()
}

/// `ConfigDataEnvironmentContributorPlaceholdersResolver`: placeholders in config data
/// properties, resolved leniently against the contributors.
///
/// A placeholder's value is, in this order, the first of: the relaxed view of the initial
/// sources (the attached `configurationProperties` source, which is the first existing
/// contributor), then each contributor's source literally, in precedence order, with
/// `random` after `systemEnvironment`. A contributor that is not active does not count;
/// when `fail_on_inactive`, one that has the name at all fails with
/// `InactiveConfigDataAccessException`, wherever it ranks. An import not yet bound is
/// active if, bound with itself as the active contributor, its `spring.config.activate.*`
/// says so.
struct ContributorPlaceholders<'a> {
    env: &'a Environment,
    order: Vec<usize>,
    context: Option<&'a ActivationContext>,
    active: Option<usize>,
    fail_on_inactive: bool,
}

impl ContributorPlaceholders<'_> {
    /// `resolvePlaceholder(placeholder)`.
    fn lookup(&self, placeholder: &str) -> Result<Option<String>, Unresolved> {
        let env = self.env;
        let mut result: Option<JavaValue> =
            match ConfigurationPropertyName::of_if_valid(placeholder) {
                Some(name) => env.initial.find_relaxed(&name)?,
                None => None,
            };
        // `random` ranks after `systemEnvironment`, or after the last existing source.
        let existing: Vec<usize> = self
            .order
            .iter()
            .copied()
            .filter(|&id| env.nodes[id].kind == Kind::Existing)
            .collect();
        let random_after = existing
            .iter()
            .copied()
            .find(|&id| {
                env.nodes[id]
                    .source
                    .as_ref()
                    .is_some_and(|s| s.is_system_environment())
            })
            .or_else(|| existing.last().copied());
        for &id in &self.order {
            let c = &env.nodes[id];
            if let Some(source) = &c.source {
                let mut value = source.get_property(placeholder).cloned();
                if value.is_some() && !self.is_active(id)? {
                    if self.fail_on_inactive {
                        let resource = c
                            .resource
                            .as_ref()
                            .map(|r| r.to_config_string(&env.resolvers.fs));
                        return Err(Unresolved::Cause(error::inactive_exception(
                            source.name(),
                            resource.as_deref(),
                            placeholder,
                            Some(&source.origin(placeholder)),
                        )));
                    }
                    value = None;
                }
                if result.is_none() {
                    result = value;
                }
            }
            if Some(id) == random_after {
                let value = placeholder::random_value(placeholder)?;
                if result.is_none() {
                    result = value;
                }
            }
        }
        Ok(result.map(|v| v.to_java_string()))
    }

    /// `isActive(contributor)`.
    fn is_active(&self, id: usize) -> Result<bool, Unresolved> {
        if Some(id) == self.active {
            return Ok(true);
        }
        let c = &self.env.nodes[id];
        let active = if c.kind == Kind::UnboundImport {
            let properties = self
                .env
                .bound_properties(id, self.context)
                .map_err(Unresolved::Fatal)?;
            match properties.as_ref().and_then(|p| p.activate.as_ref()) {
                None => Ok(true),
                Some(activate) => activate.is_active(self.context),
            }
        } else {
            c.is_active(self.context)
        };
        // A malformed profile expression is thrown inside the binder, which wraps it.
        active.map_err(|e| match e {
            ConfigDataFailure::RunFailed(e) => Unresolved::Cause(e),
            other => Unresolved::Fatal(other),
        })
    }
}

impl Placeholders for ContributorPlaceholders<'_> {
    fn resolve(&self, value: &JavaValue) -> Result<JavaValue, Unresolved> {
        let JavaValue::String(text) = value else {
            return Ok(value.clone());
        };
        let mut resolver = |key: &str| self.lookup(key);
        PlaceholderParser::lenient()
            .replace_placeholders(text, &mut resolver)
            .map(JavaValue::String)
            .map_err(|e| match e {
                ParseError::Resolution(e) => Unresolved::Cause(e.to_exception()),
                ParseError::Resolver(e) => e,
            })
    }
}
