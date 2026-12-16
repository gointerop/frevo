// Derived from spring-framework/spring-core/src/main/java/org/springframework/core/env/{PropertySource,MapPropertySource,SystemEnvironmentPropertySource,StandardEnvironment}.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522, and from
// spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/SpringApplication.java
// (configurePropertySources) and .../boot/env/{SpringApplicationJsonEnvironmentPostProcessor,SystemEnvironmentPropertySourceEnvironmentPostProcessor}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the property source class hierarchy is one struct over three
// kinds of data, and the environment is assembled by one function from the process's inputs.

//! Property sources: the ordered, named maps every lookup asks (design.md section 3.1).
//!
//! [`assemble`] builds the sources HAPI has before any configuration file is read, from
//! highest precedence:
//!
//! 1. `commandLineArgs`, the `--name=value` arguments ([`args`]), present only when there
//!    are arguments;
//! 2. `spring.application.json`, the JSON of the first source holding one ([`json`]);
//! 3. `systemProperties`, the JVM's system properties ([`jvm`]);
//! 4. `systemEnvironment`, the environment variables, as set.
//!
//! `random` ([`crate::placeholder::random`], consulted only by placeholder resolution) and
//! the configuration documents (task 11) follow. A
//! [`PropertySource`] answers literal lookups as Spring's `PropertySource.getProperty`
//! does; [`mapped::ConfigurationPropertySource`] adds the relaxed lookup the binder and
//! the named reads use.

pub mod args;
mod java_hash;
pub mod json;
pub mod jvm;
pub mod mapped;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::exception::JavaException;
use crate::name::ConfigurationPropertyName;
use crate::origin::Origin;
use crate::value::{JavaValue, OriginTrackedMap, OriginTrackedValue};

pub use args::CommandLineArgs;
pub use jvm::ProcessInfo;

/// `CommandLinePropertySource.COMMAND_LINE_PROPERTY_SOURCE_NAME`.
pub const COMMAND_LINE_ARGS: &str = "commandLineArgs";
/// `SpringApplicationJsonEnvironmentPostProcessor.SPRING_APPLICATION_JSON_PROPERTY`.
pub const SPRING_APPLICATION_JSON: &str = "spring.application.json";
/// `StandardEnvironment.SYSTEM_PROPERTIES_PROPERTY_SOURCE_NAME`.
pub const SYSTEM_PROPERTIES: &str = "systemProperties";
/// `StandardEnvironment.SYSTEM_ENVIRONMENT_PROPERTY_SOURCE_NAME`.
pub const SYSTEM_ENVIRONMENT: &str = "systemEnvironment";

/// The test seam of design.md section 11, which is not a HAPI variable and so is not in
/// the environment source.
pub const TEST_ROOT_VARIABLE: &str = "FREVO_CONFIG_TEST_ROOT";

/// A map of names to values, in insertion order; a name may have no value (a JSON
/// `null`).
#[derive(Clone, Debug, Default)]
struct Entries {
    entries: Vec<(String, Option<OriginTrackedValue>)>,
    index: HashMap<String, usize>,
}

impl Entries {
    fn put(&mut self, name: String, value: Option<OriginTrackedValue>) {
        if let Some(&i) = self.index.get(&name) {
            self.entries[i].1 = value;
        } else {
            self.index.insert(name.clone(), self.entries.len());
            self.entries.push((name, value));
        }
    }

    fn get(&self, name: &str) -> Option<&OriginTrackedValue> {
        self.index
            .get(name)
            .and_then(|&i| self.entries[i].1.as_ref())
    }

    fn contains(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }
}

fn untracked(value: JavaValue) -> OriginTrackedValue {
    OriginTrackedValue {
        value,
        origin: None,
    }
}

#[derive(Clone, Debug)]
enum Data {
    /// `SimpleCommandLinePropertySource`.
    CommandLine {
        names: Vec<String>,
        values: HashMap<String, JavaValue>,
        non_option_args: Option<JavaValue>,
    },
    /// A `MapPropertySource`: system properties, JSON, configuration documents.
    Map(Entries),
    /// `SystemEnvironmentPropertySource`.
    Environment(Entries),
}

/// How a source states its values' origins.
#[derive(Clone, Debug)]
enum OriginRule {
    /// `PropertySourceOrigin`: the name and the source's name.
    Name,
    /// The value's own origin where it has one (`OriginTrackedMapPropertySource`).
    PerValue,
    /// One origin for every value (`JsonPropertySource`: the holder's).
    Fixed(Origin),
    /// `SystemEnvironmentOrigin`.
    Environment,
}

/// One property source.
#[derive(Clone, Debug)]
pub struct PropertySource {
    name: Arc<str>,
    data: Data,
    origin: OriginRule,
    /// The relaxed view's mapped names, built on first use ([`Self::mappings`]).
    mapped: MappedCache,
}

/// A source's [`mapped::Mappings`], built once: a source has no mutator, so every name it
/// will ever list is there when the first relaxed view over it is made.
#[derive(Clone, Default)]
struct MappedCache(OnceLock<Arc<mapped::Mappings>>);

impl std::fmt::Debug for MappedCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MappedCache")
    }
}

impl PropertySource {
    /// `SimpleCommandLinePropertySource` over parsed arguments.
    #[must_use]
    pub fn command_line(args: &CommandLineArgs) -> Self {
        let names = args.option_names().to_vec();
        let values = names
            .iter()
            .filter_map(|n| args.get(n).map(|v| (n.clone(), JavaValue::String(v))))
            .collect();
        let non_option_args = args
            .get(args::NON_OPTION_ARGS_PROPERTY_NAME)
            .map(JavaValue::String);
        Self {
            name: Arc::from(COMMAND_LINE_ARGS),
            data: Data::CommandLine {
                names,
                values,
                non_option_args,
            },
            origin: OriginRule::Name,
            mapped: MappedCache::default(),
        }
    }

    /// A `MapPropertySource` of `String` values, such as `systemProperties`.
    #[must_use]
    pub fn strings(name: &str, entries: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut map = Entries::default();
        for (k, v) in entries {
            map.put(k, Some(untracked(JavaValue::String(v))));
        }
        Self {
            name: Arc::from(name),
            data: Data::Map(map),
            origin: OriginRule::Name,
            mapped: MappedCache::default(),
        }
    }

    /// `systemEnvironment` over the variables in the process's order: listed in the order
    /// of `System.getenv()`, a `HashMap` filled from the last variable to the first, so
    /// that of a name set twice the first value counts ([`java_hash`]).
    #[must_use]
    pub fn environment(variables: impl IntoIterator<Item = (String, String)>) -> Self {
        let variables: Vec<(String, String)> = variables.into_iter().collect();
        let mut values: HashMap<&str, &str> = HashMap::new();
        for (k, v) in variables.iter().rev() {
            values.insert(k, v);
        }
        let order = java_hash::iteration_order(
            variables.iter().rev().map(|(k, _)| k.as_str()),
            variables.len() + 3,
            java_hash::environment_hash,
        );
        let mut map = Entries::default();
        for k in order {
            map.put(
                k.to_owned(),
                Some(untracked(JavaValue::String(values[k].to_owned()))),
            );
        }
        Self {
            name: Arc::from(SYSTEM_ENVIRONMENT),
            data: Data::Environment(map),
            origin: OriginRule::Environment,
            mapped: MappedCache::default(),
        }
    }

    /// An `OriginTrackedMapPropertySource`: one loaded configuration document.
    #[must_use]
    pub fn document(name: &str, map: &OriginTrackedMap) -> Self {
        let mut entries = Entries::default();
        for (k, v) in map.iter() {
            entries.put(k.to_owned(), Some(v.clone()));
        }
        Self {
            name: Arc::from(name),
            data: Data::Map(entries),
            origin: OriginRule::PerValue,
            mapped: MappedCache::default(),
        }
    }

    fn json(entries: Vec<(String, json::FlatValue)>, origin: Origin) -> Self {
        let mut map = Entries::default();
        for (k, v) in entries {
            map.put(k, v.map(untracked));
        }
        Self {
            name: Arc::from(SPRING_APPLICATION_JSON),
            data: Data::Map(map),
            origin: OriginRule::Fixed(origin),
            mapped: MappedCache::default(),
        }
    }

    /// The mapped names of the relaxed view over this source, built on first use and
    /// shared by every [`mapped::ConfigurationPropertySource`] over it.
    pub(crate) fn mappings(&self) -> &Arc<mapped::Mappings> {
        self.mapped
            .0
            .get_or_init(|| Arc::new(mapped::Mappings::build(self)))
    }

    /// The source's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn name_arc(&self) -> &Arc<str> {
        &self.name
    }

    /// Whether this is the environment source (which has its own name mapper).
    #[must_use]
    pub fn is_system_environment(&self) -> bool {
        matches!(self.data, Data::Environment(_))
    }

    /// `EnumerablePropertySource.getPropertyNames()`, in the source's order.
    #[must_use]
    pub fn property_names(&self) -> Vec<&str> {
        match &self.data {
            Data::CommandLine { names, .. } => names.iter().map(String::as_str).collect(),
            Data::Map(map) | Data::Environment(map) => {
                map.entries.iter().map(|(k, _)| k.as_str()).collect()
            }
        }
    }

    /// Whether the source holds no name at all (and, for the arguments, no non-option
    /// argument): no lookup can find anything in it.
    pub(crate) fn is_empty(&self) -> bool {
        match &self.data {
            Data::CommandLine {
                names,
                non_option_args,
                ..
            } => names.is_empty() && non_option_args.is_none(),
            Data::Map(map) | Data::Environment(map) => map.entries.is_empty(),
        }
    }

    /// The value stored under exactly `name`, with no name resolution.
    pub(crate) fn get_exact(&self, name: &str) -> Option<&JavaValue> {
        match &self.data {
            Data::Map(map) | Data::Environment(map) => map.get(name).map(|v| &v.value),
            Data::CommandLine { .. } => self.get_property(name),
        }
    }

    /// `PropertySource.getProperty(name)`: for the environment, `name` as given, with `.`
    /// and `-` as `_`, then the same in upper case (config.read.004); for the arguments,
    /// `nonOptionArgs` is the non-option arguments.
    #[must_use]
    pub fn get_property(&self, name: &str) -> Option<&JavaValue> {
        match &self.data {
            Data::CommandLine {
                values,
                non_option_args,
                ..
            } => {
                if name == args::NON_OPTION_ARGS_PROPERTY_NAME {
                    non_option_args.as_ref()
                } else {
                    values.get(name)
                }
            }
            Data::Map(map) => map.get(name).map(|v| &v.value),
            Data::Environment(map) => {
                let resolved = resolve_environment_name(map, name);
                map.get(&resolved).map(|v| &v.value)
            }
        }
    }

    /// `containsProperty(name)`.
    #[must_use]
    pub fn contains_property(&self, name: &str) -> bool {
        match &self.data {
            Data::CommandLine {
                values,
                non_option_args,
                ..
            } => {
                if name == args::NON_OPTION_ARGS_PROPERTY_NAME {
                    non_option_args.is_some()
                } else {
                    values.contains_key(name)
                }
            }
            Data::Map(map) => map.contains(name),
            Data::Environment(_) => self.get_property(name).is_some(),
        }
    }

    /// `PropertySourceOrigin.get(source, name)`: where the value of `name` came from.
    #[must_use]
    pub fn origin(&self, name: &str) -> Origin {
        let by_name = || Origin::PropertySource {
            source: self.name.clone(),
            name: name.to_owned(),
        };
        match (&self.origin, &self.data) {
            (OriginRule::Fixed(origin), _) => origin.clone(),
            (OriginRule::PerValue, Data::Map(map)) => map
                .get(name)
                .and_then(|v| v.origin.clone())
                .map_or_else(by_name, Origin::Text),
            (OriginRule::Environment, Data::Environment(map)) => {
                let resolved = resolve_environment_name(map, name);
                if map.get(&resolved).is_some() {
                    Origin::SystemEnvironment(resolved)
                } else {
                    by_name()
                }
            }
            _ => by_name(),
        }
    }
}

/// `SystemEnvironmentPropertySource.resolvePropertyName`.
fn resolve_environment_name(map: &Entries, name: &str) -> String {
    let check = |name: &str| -> Option<String> {
        if map.contains(name) {
            return Some(name.to_owned());
        }
        let no_dot = name.replace('.', "_");
        if no_dot != name && map.contains(&no_dot) {
            return Some(no_dot);
        }
        let no_hyphen = name.replace('-', "_");
        if no_hyphen != name && map.contains(&no_hyphen) {
            return Some(no_hyphen);
        }
        let no_dot_no_hyphen = no_dot.replace('-', "_");
        if no_dot_no_hyphen != no_dot && map.contains(&no_dot_no_hyphen) {
            return Some(no_dot_no_hyphen);
        }
        None
    };
    if let Some(resolved) = check(name) {
        return resolved;
    }
    let upper = name.to_uppercase();
    if upper != name {
        if let Some(resolved) = check(&upper) {
            return resolved;
        }
    }
    name.to_owned()
}

/// What `frevo-config` is started with: HAPI's process inputs.
#[derive(Clone, Debug)]
pub struct ProcessInputs {
    /// The command-line arguments (after `effective`).
    pub args: Vec<String>,
    /// The environment variables, in the order the process has them.
    pub env: Vec<(String, String)>,
    /// The process-dependent system properties.
    pub process: ProcessInfo,
}

/// Why the sources cannot be assembled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceFailure {
    /// The JVM does not start: its lines are the [`Sources::stderr`]; exit status 1.
    Jvm,
    /// Spring Boot fails: the run-failed output of config.error.007 for this exception,
    /// before the application context exists (config.args.007, .009, .010).
    RunFailed(JavaException),
    /// `spring.application.json` is spelled two relaxed ways in one source (`DEV-0032`).
    Ambiguous(mapped::AmbiguousPropertyError),
}

/// The sources HAPI has before any configuration file is read.
#[derive(Clone, Debug)]
pub struct Sources {
    /// What the JVM writes to standard error first (config.source.023), and, for
    /// [`SourceFailure::Jvm`], why it stops.
    pub stderr: Vec<String>,
    /// The sources, highest precedence first, or the failure.
    pub outcome: Result<Vec<Arc<PropertySource>>, SourceFailure>,
}

/// `JsonPropertyValue.CANDIDATES`.
const JSON_CANDIDATES: [&str; 2] = [SPRING_APPLICATION_JSON, "SPRING_APPLICATION_JSON"];

/// Builds the command-line, JSON, system-property and environment sources.
#[must_use]
pub fn assemble(inputs: &ProcessInputs) -> Sources {
    let jvm = match jvm::start(&inputs.env, &inputs.process) {
        Ok(jvm) => jvm,
        Err(failure) => {
            return Sources {
                stderr: failure.stderr,
                outcome: Err(SourceFailure::Jvm),
            };
        }
    };
    let stderr = jvm.stderr;
    // `new DefaultApplicationArguments(args)`, before anything else of Spring.
    let args = match CommandLineArgs::parse(&inputs.args) {
        Ok(args) => args,
        Err(e) => {
            return Sources {
                stderr,
                outcome: Err(SourceFailure::RunFailed(e)),
            };
        }
    };
    let mut sources = Vec::new();
    // `configurePropertySources`: the arguments only when there are some.
    if !inputs.args.is_empty() {
        sources.push(PropertySource::command_line(&args));
    }
    sources.push(PropertySource::strings(
        SYSTEM_PROPERTIES,
        jvm.system_properties,
    ));
    sources.push(PropertySource::environment(
        inputs
            .env
            .iter()
            .filter(|(n, _)| n != TEST_ROOT_VARIABLE)
            .cloned(),
    ));
    match json_source(&sources) {
        Ok(Some(json)) => {
            // Above the servlet stubs HAPI has next, so just below the arguments.
            let at = usize::from(sources[0].name() == COMMAND_LINE_ARGS);
            sources.insert(at, json);
        }
        Ok(None) => {}
        Err(failure) => {
            return Sources {
                stderr,
                outcome: Err(failure),
            };
        }
    }
    Sources {
        stderr,
        outcome: Ok(sources.into_iter().map(Arc::new).collect()),
    }
}

/// `SpringApplicationJsonEnvironmentPostProcessor.postProcessEnvironment`: the first
/// source holding a non-empty `String` under a candidate name gives the JSON.
///
/// The first source Spring asks is `configurationProperties`, the relaxed view of all the
/// others that `ConfigurationPropertySources.attach` puts first: it answers
/// `spring.application.json` by the relaxed lookup (so `--Spring.Application.Json` and
/// `Spring_Application_Json` count too, with their own origins) and cannot answer
/// `SPRING_APPLICATION_JSON`, which is not a valid property name. Then each source is
/// asked for both names literally (as recorded with Spring Boot 3.5.14).
fn json_source(sources: &[PropertySource]) -> Result<Option<PropertySource>, SourceFailure> {
    let name = ConfigurationPropertyName::of(SPRING_APPLICATION_JSON).expect("a valid name");
    for source in sources {
        let mapped = mapped::ConfigurationPropertySource::new(Arc::new(source.clone()));
        let found = mapped.get(&name).map_err(SourceFailure::Ambiguous)?;
        if let Some(property) = found {
            if let JavaValue::String(text) = &property.value {
                if !text.is_empty() {
                    return process_json(text, property.origin);
                }
            }
            break;
        }
    }
    for source in sources {
        for candidate in JSON_CANDIDATES {
            if let Some(JavaValue::String(text)) = source.get_property(candidate) {
                if !text.is_empty() {
                    return process_json(text, source.origin(candidate));
                }
            }
        }
    }
    Ok(None)
}

fn process_json(text: &str, origin: Origin) -> Result<Option<PropertySource>, SourceFailure> {
    let entries = json::process(text).map_err(SourceFailure::RunFailed)?;
    Ok(entries.map(|entries| PropertySource::json(entries, origin)))
}

#[cfg(test)]
mod tests;
