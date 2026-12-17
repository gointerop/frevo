// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/config/{ConfigDataLocationResolvers,StandardConfigDataLocationResolver,StandardConfigDataReference,StandardConfigDataResource,StandardConfigDataLoader,SystemEnvironmentConfigDataLocationResolver,SystemEnvironmentConfigDataLoader,SystemEnvironmentConfigDataResource,ConfigTreeConfigDataLocationResolver,ConfigDataResolutionResult}.java
// and .../boot/env/{PropertiesPropertySourceLoader,YamlPropertySourceLoader}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the resolvers and loaders are one struct, the property
// source loaders an enum; `configtree:` locations and `.xml` files fail instead of loading
// (`DEV-0031`), and URL resources other than `file:` are not read.

//! From a location to the documents it names: Spring Boot's location resolvers and config
//! data loaders (design.md section 3.2).
//!
//! The resolvers are asked in Spring Boot's order: `configtree:` (`DEV-0031`), `env:`,
//! then the standard resolver, which takes every other location. The standard resolver
//! turns a location into *references* — for a directory (a location ending in `/`), one
//! per config name and extension, `.yaml`, `.yml`, `.xml`, `.properties` in order of
//! increasing precedence (config.source.005); for a file, the one its extension (or
//! extension hint, config.source.027) names — and each reference into the resources
//! that exist. With profiles known, each profile adds `<root>-<profile>.<ext>`
//! references (config.source.010, .026, .028, .030).

use std::sync::Arc;

use super::error::{ConfigDataFailure, NotFound};
use super::location::{ConfigDataLocation, FileExtensionHint};
use super::profiles::Profiles;
use super::resource::{
    self, FileSystem, Resource, ResourceKey, ResourceType, get_resource, get_resources,
};
use crate::exception::JavaException;
use crate::sources::PropertySource;

/// A `PropertySourceLoader`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Loader {
    /// `PropertiesPropertySourceLoader`.
    Properties,
    /// `YamlPropertySourceLoader`.
    Yaml,
}

/// `spring.factories` order.
const LOADERS: [Loader; 2] = [Loader::Properties, Loader::Yaml];

impl Loader {
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Properties => &["properties", "xml"],
            Self::Yaml => &["yml", "yaml"],
        }
    }

    fn short_name(self) -> &'static str {
        match self {
            Self::Properties => "PropertiesPropertySourceLoader",
            Self::Yaml => "YamlPropertySourceLoader",
        }
    }
}

/// `StandardConfigDataReference`.
#[derive(Clone, Debug)]
pub(crate) struct Reference {
    /// The location part that gave it.
    pub location: ConfigDataLocation,
    /// The resource location, `<root>[-<profile>][.<ext>]`.
    pub resource_location: String,
    /// The directory, for a directory location.
    pub directory: Option<String>,
    /// The profile, for a profile-specific reference.
    pub profile: Option<String>,
    pub loader: Loader,
}

impl Reference {
    fn new(
        location: &ConfigDataLocation,
        directory: Option<&str>,
        root: &str,
        profile: Option<&str>,
        extension: Option<&str>,
        loader: Loader,
    ) -> Self {
        let mut resource_location = root.to_owned();
        if let Some(profile) = profile.filter(|p| super::location::has_text(p)) {
            resource_location.push('-');
            resource_location.push_str(profile);
        }
        if let Some(extension) = extension {
            resource_location.push('.');
            resource_location.push_str(extension);
        }
        Self {
            location: location.clone(),
            resource_location,
            directory: directory.map(str::to_owned),
            profile: profile.map(str::to_owned),
            loader,
        }
    }

    /// `isSkippable()`: a missing resource is no error.
    fn is_skippable(&self) -> bool {
        self.location.is_optional() || self.directory.is_some() || self.profile.is_some()
    }
}

/// A `ConfigDataResource`.
#[derive(Clone, Debug)]
pub(crate) enum ConfigDataResource {
    /// `StandardConfigDataResource`.
    Standard {
        reference: Arc<Reference>,
        resource: Resource,
        empty_directory: bool,
    },
    /// `SystemEnvironmentConfigDataResource`.
    Environment { variable: String, loader: Loader },
}

/// A resource's identity, for the importer's set of loaded resources.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ConfigDataResourceKey {
    Standard(bool, ResourceKey),
    Environment(String, Loader),
}

impl ConfigDataResource {
    /// `toString()`.
    pub(crate) fn to_config_string(&self, fs: &FileSystem) -> String {
        match self {
            Self::Standard { resource, .. } => resource.to_config_string(fs),
            Self::Environment { variable, loader } => format!(
                "system environment variable [{variable}] content loaded using {}",
                loader.short_name()
            ),
        }
    }

    /// `equals` and `hashCode`.
    pub(crate) fn key(&self, fs: &FileSystem) -> ConfigDataResourceKey {
        match self {
            Self::Standard {
                resource,
                empty_directory,
                ..
            } => ConfigDataResourceKey::Standard(*empty_directory, resource.key(fs)),
            Self::Environment { variable, loader } => {
                ConfigDataResourceKey::Environment(variable.clone(), *loader)
            }
        }
    }
}

/// `ConfigDataResolutionResult`.
#[derive(Clone, Debug)]
pub(crate) struct ResolutionResult {
    /// The location as imported (not split).
    pub location: ConfigDataLocation,
    pub resource: ConfigDataResource,
    pub profile_specific: bool,
}

/// `ConfigData`: the documents of one resource.
#[derive(Clone, Debug, Default)]
pub(crate) struct ConfigData {
    pub sources: Vec<Arc<PropertySource>>,
    /// `ConfigData.Option.PROFILE_SPECIFIC` on every document.
    pub profile_specific: bool,
}

/// Why a location or resource gives no documents.
#[derive(Clone, Debug)]
pub(crate) enum ResolveError {
    /// A `ConfigDataNotFoundException`, which the importer handles.
    NotFound(NotFound),
    /// Anything else, which fails startup.
    Failure(ConfigDataFailure),
}

impl From<ConfigDataFailure> for ResolveError {
    fn from(f: ConfigDataFailure) -> Self {
        Self::Failure(f)
    }
}

fn illegal_state(message: impl Into<String>) -> JavaException {
    JavaException::new("java.lang.IllegalStateException", message)
}

/// The resolvers and loaders of one load.
#[derive(Clone, Debug)]
pub(crate) struct Resolvers {
    /// `spring.config.name`.
    pub config_names: Vec<String>,
    pub fs: FileSystem,
    /// The environment `env:` locations read (`System.getenv`).
    pub environment: Vec<(String, String)>,
}

const CONFIG_TREE_PREFIX: &str = "configtree:";
const ENV_PREFIX: &str = "env:";
const RESOURCE_PREFIX: &str = "resource:";

impl Resolvers {
    /// `ConfigDataLocationResolvers.resolve(context, location, profiles)`.
    pub(crate) fn resolve(
        &self,
        parent: Option<&ConfigDataResource>,
        location: &ConfigDataLocation,
        profiles: Option<&Profiles>,
    ) -> Result<Vec<ResolutionResult>, ResolveError> {
        let result = |resources: Vec<ConfigDataResource>, profile_specific: bool| {
            resources.into_iter().map(move |resource| ResolutionResult {
                location: location.clone(),
                resource,
                profile_specific,
            })
        };
        if location.has_prefix(CONFIG_TREE_PREFIX) {
            return self.resolve_config_tree(location).map(|()| Vec::new());
        }
        if location.has_prefix(ENV_PREFIX) {
            // No profile-specific resources (the interface's default method).
            return Ok(result(self.resolve_environment(location)?, false).collect());
        }
        let mut resolved: Vec<ResolutionResult> =
            result(self.resolve_standard(parent, location)?, false).collect();
        if let Some(profiles) = profiles {
            resolved.extend(result(
                self.resolve_profile_specific(parent, location, profiles)?,
                true,
            ));
        }
        Ok(resolved)
    }

    /// `ConfigTreeConfigDataLocationResolver`: not supported (`DEV-0031`); `optional:`
    /// makes the location a no-op.
    fn resolve_config_tree(&self, location: &ConfigDataLocation) -> Result<(), ResolveError> {
        if location.is_optional() {
            return Ok(());
        }
        Err(ConfigDataFailure::RunFailed(
            illegal_state(format!("Unable to load config data from '{location}'")).caused_by(
                illegal_state(format!(
                    "Config data location '{location}' is not supported: configtree: \
                     locations are not supported (DEV-0031); the supported kinds are file: \
                     and classpath: locations of .properties, .yml and .yaml files"
                )),
            ),
        )
        .into())
    }

    /// `SystemEnvironmentConfigDataLocationResolver.resolve`.
    fn resolve_environment(
        &self,
        location: &ConfigDataLocation,
    ) -> Result<Vec<ConfigDataResource>, ResolveError> {
        let value = location.non_prefixed_value(ENV_PREFIX);
        let hint = FileExtensionHint::from(value);
        let variable = FileExtensionHint::remove_from(value);
        let extension = hint.map_or(".properties", |h| h.extension);
        let extension = extension.strip_prefix('.').unwrap_or(extension);
        let loader = LOADERS
            .iter()
            .copied()
            .find(|l| {
                l.extensions()
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(extension))
            })
            .ok_or_else(|| {
                ConfigDataFailure::RunFailed(illegal_state(format!(
                    "File extension '{extension}' is not known to any PropertySourceLoader"
                )))
            })?;
        if self.environment.iter().any(|(n, _)| n == variable) {
            return Ok(vec![ConfigDataResource::Environment {
                variable: variable.to_owned(),
                loader,
            }]);
        }
        if location.is_optional() {
            return Ok(Vec::new());
        }
        Err(ResolveError::NotFound(NotFound::Location(location.clone())))
    }

    /// `StandardConfigDataLocationResolver.resolve(context, location)`.
    fn resolve_standard(
        &self,
        parent: Option<&ConfigDataResource>,
        location: &ConfigDataLocation,
    ) -> Result<Vec<ConfigDataResource>, ResolveError> {
        let mut references: Vec<Reference> = Vec::new();
        for part in location.split() {
            let resource_location = resource_location(parent, &part);
            let found = self
                .references(&part, &resource_location, None)
                .map_err(|cause| {
                    ConfigDataFailure::RunFailed(
                        illegal_state(format!("Unable to load config data from '{part}'"))
                            .caused_by(cause),
                    )
                })?;
            add_all(&mut references, found);
        }
        self.resolve_references(references)
    }

    /// `StandardConfigDataLocationResolver.resolveProfileSpecific`: profile by profile,
    /// location part by location part.
    fn resolve_profile_specific(
        &self,
        parent: Option<&ConfigDataResource>,
        location: &ConfigDataLocation,
        profiles: &Profiles,
    ) -> Result<Vec<ConfigDataResource>, ResolveError> {
        let parts = location.split();
        let mut references: Vec<Reference> = Vec::new();
        for profile in profiles.accepted() {
            for part in &parts {
                let resource_location = resource_location(parent, part);
                let found = self
                    .references(part, &resource_location, Some(profile))
                    .map_err(ConfigDataFailure::RunFailed)?;
                add_all(&mut references, found);
            }
        }
        self.resolve_references(references)
    }

    /// `getReferences(configDataLocation, resourceLocation, profile)`.
    fn references(
        &self,
        location: &ConfigDataLocation,
        resource_location: &str,
        profile: Option<&str>,
    ) -> Result<Vec<Reference>, JavaException> {
        if resource_location.ends_with('/') {
            let mut references = Vec::new();
            for name in &self.config_names {
                // `getReferencesForConfigName`: each extension pushed to the front.
                let mut for_name: Vec<Reference> = Vec::new();
                for loader in LOADERS {
                    for extension in loader.extensions() {
                        let reference = Reference::new(
                            location,
                            Some(resource_location),
                            &format!("{resource_location}{name}"),
                            profile,
                            Some(extension),
                            loader,
                        );
                        if !for_name
                            .iter()
                            .any(|r| r.resource_location == reference.resource_location)
                        {
                            for_name.insert(0, reference);
                        }
                    }
                }
                add_all(&mut references, for_name);
            }
            return Ok(references);
        }
        references_for_file(location, resource_location, profile)
    }

    /// `resolve(Set<StandardConfigDataReference>)`.
    fn resolve_references(
        &self,
        references: Vec<Reference>,
    ) -> Result<Vec<ConfigDataResource>, ResolveError> {
        let references: Vec<Arc<Reference>> = references.into_iter().map(Arc::new).collect();
        let mut resolved = Vec::new();
        for reference in &references {
            resolved.extend(self.resolve_reference(reference)?);
        }
        if resolved.is_empty() {
            resolved.extend(self.resolve_empty_directories(&references)?);
        }
        Ok(resolved)
    }

    fn resolve_reference(
        &self,
        reference: &Arc<Reference>,
    ) -> Result<Vec<ConfigDataResource>, ConfigDataFailure> {
        let standard = |resource: Resource| ConfigDataResource::Standard {
            reference: reference.clone(),
            resource,
            empty_directory: false,
        };
        if !resource::is_pattern(&reference.resource_location) {
            let resource = get_resource(&reference.resource_location)?;
            if !resource.exists(&self.fs) && reference.is_skippable() {
                return Ok(Vec::new());
            }
            return Ok(vec![standard(resource)]);
        }
        Ok(
            get_resources(&reference.resource_location, ResourceType::File, &self.fs)?
                .into_iter()
                .filter(|r| r.exists(&self.fs) || !reference.is_skippable())
                .map(standard)
                .collect(),
        )
    }

    /// `resolveEmptyDirectories`: a directory location that exists but holds none of the
    /// files still counts as loaded (config.source.028).
    fn resolve_empty_directories(
        &self,
        references: &[Arc<Reference>],
    ) -> Result<Vec<ConfigDataResource>, ResolveError> {
        let mut empty: Vec<ConfigDataResource> = Vec::new();
        let mut keys: Vec<ConfigDataResourceKey> = Vec::new();
        let mut add = |resource: ConfigDataResource, fs: &FileSystem| {
            let key = resource.key(fs);
            if !keys.contains(&key) {
                keys.push(key);
                empty.push(resource);
            }
        };
        for reference in references {
            let Some(directory) = &reference.directory else {
                continue;
            };
            let empty_directory = |resource: Resource| ConfigDataResource::Standard {
                reference: reference.clone(),
                resource,
                empty_directory: true,
            };
            if !resource::is_pattern(&reference.resource_location) {
                let resource = get_resource(directory)?;
                if !matches!(resource, Resource::ClassPath(_)) && resource.exists(&self.fs) {
                    add(empty_directory(resource), &self.fs);
                }
                continue;
            }
            let subdirectories = get_resources(directory, ResourceType::Directory, &self.fs)?;
            if !reference.location.is_optional() && subdirectories.is_empty() {
                // "Config data location '…' contains no subdirectories".
                return Err(ResolveError::NotFound(NotFound::Location(
                    reference.location.clone(),
                )));
            }
            for subdirectory in subdirectories {
                if subdirectory.exists(&self.fs) {
                    add(empty_directory(subdirectory), &self.fs);
                }
            }
        }
        Ok(empty)
    }

    /// `StandardConfigDataLoader.load` and `SystemEnvironmentConfigDataLoader.load`.
    pub(crate) fn load(
        &self,
        resource: &ConfigDataResource,
        imports: &[ConfigDataLocation],
    ) -> Result<ConfigData, ResolveError> {
        match resource {
            ConfigDataResource::Standard {
                reference,
                resource: r,
                empty_directory,
            } => {
                if *empty_directory {
                    return Ok(ConfigData::default());
                }
                let text = resource.to_config_string(&self.fs);
                if !r.exists(&self.fs) {
                    return Err(ResolveError::NotFound(NotFound::Resource {
                        resource: text,
                        location: None,
                    }));
                }
                if reference.loader == Loader::Properties && r.filename().ends_with(".xml") {
                    // `DEV-0031`: HAPI reads it with `Properties.loadFromXML`.
                    if reference.location.is_optional() {
                        return Ok(ConfigData::default());
                    }
                    return Err(ConfigDataFailure::RunFailed(
                        illegal_state(format!(
                            "Unable to load config data from '{}'",
                            reference.location
                        ))
                        .caused_by(illegal_state(format!(
                            "Config data resource '{text}' is not supported: .xml files are \
                             not supported (DEV-0031); the supported kinds are file: and \
                             classpath: locations of .properties, .yml and .yaml files"
                        ))),
                    )
                    .into());
                }
                let bytes = r.read(&self.fs).map_err(|cause| {
                    ConfigDataFailure::RunFailed(
                        illegal_state(format!(
                            "IO error on loading imports from [{}]",
                            imports
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .caused_by(cause),
                    )
                })?;
                let name = format!(
                    "Config resource '{text}' via location '{}'",
                    reference.location
                );
                let sources = documents(
                    reference.loader,
                    &bytes,
                    &name,
                    &Arc::from(r.description(&self.fs)),
                )?;
                Ok(ConfigData {
                    sources,
                    profile_specific: reference.profile.is_some(),
                })
            }
            ConfigDataResource::Environment { variable, loader } => {
                let content = self
                    .environment
                    .iter()
                    .find(|(n, _)| n == variable)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default();
                let name = capitalize(&resource.to_config_string(&self.fs));
                let sources = documents(
                    *loader,
                    content.as_bytes(),
                    &name,
                    &Arc::from("Byte array resource [resource loaded from byte array]"),
                )?;
                Ok(ConfigData {
                    sources,
                    profile_specific: false,
                })
            }
        }
    }
}

/// `StringUtils.capitalize`.
fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// A loader's documents, one property source each, named `<name> (document #i)` when
/// there are several.
fn documents(
    loader: Loader,
    bytes: &[u8],
    name: &str,
    description: &Arc<str>,
) -> Result<Vec<Arc<PropertySource>>, ConfigDataFailure> {
    let maps = match loader {
        Loader::Yaml => crate::yaml::load(bytes, description).map_err(ConfigDataFailure::Yaml)?,
        Loader::Properties => crate::properties::load(bytes, description).map_err(|e| {
            ConfigDataFailure::RunFailed(JavaException::new(e.java_class(), e.message()))
        })?,
    };
    let several = maps.len() != 1;
    Ok(maps
        .iter()
        .enumerate()
        .map(|(i, map)| {
            let name = if several {
                format!("{name} (document #{i})")
            } else {
                name.to_owned()
            };
            Arc::new(PropertySource::document(&name, map))
        })
        .collect())
}

/// `LinkedHashSet.addAll` over references, equal by resource location.
fn add_all(references: &mut Vec<Reference>, found: Vec<Reference>) {
    for reference in found {
        if !references
            .iter()
            .any(|r| r.resource_location == reference.resource_location)
        {
            references.push(reference);
        }
    }
}

/// `getResourceLocation(context, configDataLocation)`: a relative location against the
/// importing document's directory (config.source.015, .016).
fn resource_location(parent: Option<&ConfigDataResource>, location: &ConfigDataLocation) -> String {
    let value = location.non_prefixed_value(RESOURCE_PREFIX);
    if value.starts_with('/') || resource::has_url_prefix(value) {
        return value.to_owned();
    }
    if let Some(ConfigDataResource::Standard { reference, .. }) = parent {
        let parent_location = &reference.resource_location;
        let directory = &parent_location[..parent_location.rfind('/').map_or(0, |i| i + 1)];
        return format!("{directory}{value}");
    }
    value.to_owned()
}

/// `getReferencesForFile`.
fn references_for_file(
    location: &ConfigDataLocation,
    file: &str,
    profile: Option<&str>,
) -> Result<Vec<Reference>, JavaException> {
    let hint = FileExtensionHint::from(file);
    let file = match hint {
        Some(h) => format!("{}{}", h.rest, h.extension),
        None => file.to_owned(),
    };
    for loader in LOADERS {
        let Some(extension) = loader
            .extensions()
            .iter()
            .find(|e| ends_with_ignore_case(&file, e))
        else {
            continue;
        };
        // `file.substring(0, file.length() - fileExtension.length() - 1)`.
        let length = file.encode_utf16().count();
        let end = length.checked_sub(extension.len() + 1).ok_or_else(|| {
            JavaException::new(
                "java.lang.StringIndexOutOfBoundsException",
                format!(
                    "Range [0, {}) out of bounds for length {length}",
                    i64::try_from(length).unwrap_or(i64::MAX)
                        - i64::try_from(extension.len() + 1).unwrap_or(0)
                ),
            )
        })?;
        let root: String = char_prefix(&file, end);
        return Ok(vec![Reference::new(
            location,
            None,
            &root,
            profile,
            hint.is_none().then_some(*extension),
            loader,
        )]);
    }
    if location.is_optional() {
        return Ok(Vec::new());
    }
    if location.has_prefix(RESOURCE_PREFIX)
        || location.has_prefix("file:")
        || location.has_prefix("classpath:")
        || !location.to_string().contains(':')
    {
        return Err(illegal_state(
            "File extension is not known to any PropertySourceLoader. If the location is meant \
             to reference a directory, it must end in '/' or File.separator",
        ));
    }
    Err(illegal_state(
        "Incorrect ConfigDataLocationResolver chosen or file extension is not known to any \
         PropertySourceLoader. If the location is meant to reference a directory, it must end \
         in '/' or File.separator. The location is being resolved using the \
         StandardConfigDataLocationResolver, check the location prefix if a different resolver \
         is expected",
    ))
}

/// `StringUtils.endsWithIgnoreCase` for an ASCII suffix.
fn ends_with_ignore_case(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len()
        && s.is_char_boundary(s.len() - suffix.len())
        && s[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

/// The first `units` UTF-16 code units of `s`.
fn char_prefix(s: &str, units: usize) -> String {
    let mut out = String::new();
    let mut count = 0;
    for c in s.chars() {
        if count + c.len_utf16() > units {
            break;
        }
        count += c.len_utf16();
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(s: &str) -> ConfigDataLocation {
        ConfigDataLocation::of(s).unwrap()
    }

    #[test]
    fn directory_references_in_precedence_order() {
        // covers: config.source.005, config.source.011
        let r = Resolvers {
            config_names: vec!["application".into(), "frevo".into()],
            fs: FileSystem::new(None),
            environment: Vec::new(),
        };
        let refs = r.references(&location("file:./"), "file:./", None).unwrap();
        let names: Vec<_> = refs.iter().map(|r| r.resource_location.as_str()).collect();
        assert_eq!(
            names,
            [
                "file:./application.yaml",
                "file:./application.yml",
                "file:./application.xml",
                "file:./application.properties",
                "file:./frevo.yaml",
                "file:./frevo.yml",
                "file:./frevo.xml",
                "file:./frevo.properties",
            ]
        );
        let refs = r
            .references(&location("conf/"), "conf/", Some("p"))
            .unwrap();
        assert_eq!(refs[0].resource_location, "conf/application-p.yaml");
    }

    #[test]
    fn file_references() {
        // covers: config.source.020, config.source.026, config.source.027, config.source.034
        // DEV-0031
        let refs =
            references_for_file(&location("conf/noext[.yaml]"), "conf/noext[.yaml]", None).unwrap();
        assert_eq!(refs[0].resource_location, "conf/noext");
        assert_eq!(refs[0].loader, Loader::Yaml);
        let refs = references_for_file(&location("conf/extra.yaml"), "conf/extra.yaml", Some("p"))
            .unwrap();
        assert_eq!(refs[0].resource_location, "conf/extra-p.yaml");
        let refs = references_for_file(&location("x.YAML"), "x.YAML", None).unwrap();
        assert_eq!(refs[0].resource_location, "x.yaml");
        let e = references_for_file(&location("conf/noext"), "conf/noext", None).unwrap_err();
        assert_eq!(
            e.to_java_string(),
            "java.lang.IllegalStateException: File extension is not known to any \
             PropertySourceLoader. If the location is meant to reference a directory, it must \
             end in '/' or File.separator"
        );
        let e = references_for_file(&location("configserver:"), "configserver:", None).unwrap_err();
        assert!(
            e.to_java_string()
                .contains("Incorrect ConfigDataLocationResolver chosen")
        );
        assert!(
            references_for_file(&location("optional:x.txt"), "x.txt", None)
                .unwrap()
                .is_empty()
        );
        let e = references_for_file(&location("yaml"), "yaml", None).unwrap_err();
        assert_eq!(
            e.to_java_string(),
            "java.lang.StringIndexOutOfBoundsException: Range [0, -1) out of bounds for length 4"
        );
    }

    #[test]
    fn imports_resolve_against_the_importing_file() {
        // covers: config.source.015
        let parent = ConfigDataResource::Standard {
            reference: Arc::new(Reference::new(
                &location("optional:file:./config/"),
                Some("file:./config/"),
                "file:./config/application",
                None,
                Some("yaml"),
                Loader::Yaml,
            )),
            resource: get_resource("file:./config/application.yaml").unwrap(),
            empty_directory: false,
        };
        assert_eq!(
            resource_location(Some(&parent), &location("extra/x.yaml")),
            "file:./config/extra/x.yaml"
        );
        assert_eq!(
            resource_location(Some(&parent), &location("/abs/x.yaml")),
            "/abs/x.yaml"
        );
        assert_eq!(resource_location(None, &location("x.yaml")), "x.yaml");
    }
}
