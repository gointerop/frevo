// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/SpringApplication.java
// (`reportFailure`), .../boot/diagnostics/LoggingFailureAnalysisReporter.java (`buildMessage`),
// .../boot/logging/{LoggingSystemProperties,LoggingSystemProperty}.java (`apply`,
// `setSystemProperty`), .../boot/logging/logback/{EnclosedInSquareBracketsConverter,ExtendedWhitespaceThrowableProxyConverter}.java,
// spring-boot/spring-boot-project/spring-boot/src/main/resources/org/springframework/boot/logging/logback/defaults.xml
// (`CONSOLE_LOG_PATTERN`) and
// spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/logging/ConditionEvaluationReportLogger.java
// (`logMessage`) at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4; and from
// spring-framework/spring-context/src/main/java/org/springframework/context/support/AbstractApplicationContext.java
// (`refresh`), spring-core/src/main/java/org/springframework/core/convert/ConversionFailedException.java
// and spring-core/src/main/java/org/springframework/util/{ObjectUtils,StringUtils}.java
// (`nullSafeConciseToString`, `truncate`) at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the console appender's pattern is fixed to the one the
// starter's `logback.xml` uses, the log events of a failed start are values, and only the
// configuration-related events are kept (`DEV-0033`): no stack frames, no other log line, no
// logback status line.

//! A start, from HAPI's process inputs to the effective configuration or to the failure
//! output HAPI prints (design.md section 6a; config.error.001-.010, config.dump.006).
//!
//! [`launch`] runs every layer in HAPI's order and stops at the first failure: the JVM's
//! option variables, the command-line arguments and `SPRING_APPLICATION_JSON`
//! ([`sources::assemble`]), the config data ([`config_data::load`]), the logging system's
//! application name, then the application context ([`startup::start`]). Nothing else is
//! started, so a failure happens before any connection is opened or any socket is bound
//! (config.error.001).
//!
//! A [`Failure`] is what the process writes: [`Launch::stderr`] first (the JVM's lines),
//! then [`Failure::stdout`], and exit status [`Failure::EXIT_STATUS`]. Standard output holds
//! the log lines of the starter's logback console appender (config.error.008), each in the
//! console pattern of Spring Boot's `defaults.xml`:
//!
//! ```text
//! <timestamp> <level> <pid> --- [<application name>] [<thread>] <logger> : <message>
//! ```
//!
//! - the timestamp is `yyyy-MM-dd'T'HH:mm:ss.SSSXXX`, written in UTC (`Z`);
//! - the level right-aligned in five characters;
//! - the process id, empty when the failure precedes the logging system's initialisation
//!   (the environment-preparation kind of config.error.008);
//! - `[<spring.application.name>] ` and `[<spring.application.group>] ` as
//!   `LoggingSystemProperties` and `EnclosedInSquareBracketsConverter` give them, absent
//!   before the logging system is initialised;
//! - the thread `main`, right-aligned in fifteen characters;
//! - the logger name abbreviated to forty characters, as HAPI prints the four loggers
//!   involved;
//! - then the message and, for `Application run failed`, the exception chain between blank
//!   lines (`%wEx`), with no stack frames.
//!
//! The failure kinds and the lines each writes are config.error.008's table:
//!
//! | Stage | Lines |
//! |---|---|
//! | [`Stage::Jvm`] | none: the JVM's own lines are on standard error |
//! | [`Stage::Environment`] | the `ERROR` line, no process id and no application name, with the failure analysis of config.error.002 or the run-failed chain of config.error.007 |
//! | [`Stage::Context`] | the `ERROR` line with the process id and the application name, with the run-failed chain of config.error.007 |
//! | [`Stage::Refresh`] | the `WARN … cancelling refresh attempt` line, the condition-evaluation report's `INFO` line when a Spring Boot condition had recorded an outcome, then the `ERROR` line |
//!
//! A property spelled two relaxed ways in one source (`DEV-0032`) is Frevo's own failure:
//! it is written in the run-failed form with Frevo's message as its only exception line, and
//! no `WARN` or `INFO` line, because HAPI has no failure to imitate there.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config_data::{
    self, ConfigDataEnvironment, ConfigDataFailure, FailureAnalysis, LoadContext,
};
use crate::convert::{self, ConversionError, Converted, JavaType};
use crate::exception::JavaException;
use crate::java_text::civil_from_days;
use crate::placeholder::{PlaceholderError, PropertySources};
use crate::sources::mapped::AmbiguousPropertyError;
use crate::sources::{self, ProcessInputs, PropertySource, SourceFailure};
use crate::startup::{self, RefreshFailure, RefreshPhase, Started, StartupFailure};
use crate::value::JavaValue;
use crate::yaml::YamlError;

#[cfg(test)]
mod tests;

/// `o.s.boot.SpringApplication`, as the console pattern abbreviates
/// `org.springframework.boot.SpringApplication`.
pub const SPRING_APPLICATION_LOGGER: &str = "o.s.boot.SpringApplication";
/// `org.springframework.boot.diagnostics.LoggingFailureAnalysisReporter`, abbreviated.
pub const FAILURE_ANALYSIS_LOGGER: &str = "o.s.b.d.LoggingFailureAnalysisReporter";
/// `org.springframework.boot.web.servlet.context.AnnotationConfigServletWebServerApplicationContext`,
/// abbreviated, as HAPI's `Application` prints it for every refresh-time failure.
pub const CONTEXT_LOGGER: &str = "ConfigServletWebServerApplicationContext";
/// `org.springframework.boot.autoconfigure.logging.ConditionEvaluationReportLogger`,
/// abbreviated.
pub const CONDITION_REPORT_LOGGER: &str = ".s.b.a.l.ConditionEvaluationReportLogger";

/// `ConditionEvaluationReportLogger.logMessage("debug")`: the crash report's `INFO` message
/// when the report is logged at `DEBUG`, its default.
const CONDITION_REPORT_MESSAGE: &str = "\n\nError starting ApplicationContext. To display the \
     condition evaluation report re-run your application with 'debug' enabled.";

/// The thread every startup line is logged on.
const THREAD: &str = "main";

/// A log level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// `ERROR`.
    Error,
    /// `WARN`.
    Warn,
    /// `INFO`.
    Info,
}

impl Level {
    /// The level's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
        }
    }
}

/// One logging event of a failed start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEvent {
    /// The level.
    pub level: Level,
    /// The logger, as the console pattern prints it (at most forty characters).
    pub logger: &'static str,
    /// The message; it may span lines.
    pub message: String,
    /// The exception's chain, as `%wEx` prints it without its frames: each exception's
    /// `toString()`, the causes led by `Caused by: `, one per line (a `toString()` may span
    /// lines).
    pub throwable: Option<String>,
}

impl LogEvent {
    fn new(level: Level, logger: &'static str, message: impl Into<String>) -> Self {
        Self {
            level,
            logger,
            message: message.into(),
            throwable: None,
        }
    }

    /// `logger.error("Application run failed", failure)` (`SpringApplication.reportFailure`).
    fn run_failed(chain: String) -> Self {
        Self {
            throwable: Some(chain),
            ..Self::new(
                Level::Error,
                SPRING_APPLICATION_LOGGER,
                "Application run failed",
            )
        }
    }

    /// `LoggingFailureAnalysisReporter.report`.
    fn analysis(analysis: &FailureAnalysis) -> Self {
        Self::new(
            Level::Error,
            FAILURE_ANALYSIS_LOGGER,
            analysis_message(analysis),
        )
    }
}

/// `LoggingFailureAnalysisReporter.buildMessage`.
fn analysis_message(analysis: &FailureAnalysis) -> String {
    let mut message = String::from(
        "\n\n***************************\nAPPLICATION FAILED TO START\n***************************\n\nDescription:\n\n",
    );
    message.push_str(&analysis.description);
    message.push('\n');
    if crate::config_data::location::has_text(&analysis.action) {
        message.push_str("\nAction:\n\n");
        message.push_str(&analysis.action);
        message.push('\n');
    }
    message
}

/// Where a start failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The JVM refused its option variables; it writes to standard error only.
    Jvm,
    /// While the environment was prepared, before the logging system was initialised: the
    /// arguments, `SPRING_APPLICATION_JSON`, the config data, the application name.
    Environment,
    /// While the application context was prepared, after the logging system was
    /// initialised and before the refresh: the context id (config.error.011).
    Context,
    /// While the application context refreshed.
    Refresh,
}

/// A failed start: the log lines HAPI writes to standard output for it, and exit status 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// Where it failed.
    pub stage: Stage,
    /// The process id field; `None` before the logging system is initialised.
    pub pid: Option<u32>,
    /// The application-name and application-group fields (`[name] [group] `), empty when
    /// neither is known.
    pub application: String,
    /// The log events, in order.
    pub events: Vec<LogEvent>,
}

impl Failure {
    /// The process's exit status (`SpringApplication.exit` after a failed `run`).
    pub const EXIT_STATUS: i32 = 1;

    fn environment(event: LogEvent) -> Self {
        Self {
            stage: Stage::Environment,
            pid: None,
            application: String::new(),
            events: vec![event],
        }
    }

    /// The failure's standard output, timestamped now.
    #[must_use]
    pub fn stdout(&self) -> String {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        self.stdout_at(millis)
    }

    /// The failure's standard output with every line timestamped at `epoch_millis`.
    #[must_use]
    pub fn stdout_at(&self, epoch_millis: i64) -> String {
        let timestamp = timestamp(epoch_millis);
        let pid = self.pid.map(|p| p.to_string()).unwrap_or_default();
        let mut out = String::new();
        for event in &self.events {
            let _ = writeln!(
                out,
                "{timestamp} {:>5} {pid} --- {}[{THREAD:>15}] {:<40} : {}",
                event.level.name(),
                self.application,
                event.logger,
                event.message
            );
            if let Some(chain) = &event.throwable {
                // `ExtendedWhitespaceThrowableProxyConverter`: a line separator, each
                // exception's line (its frames are not reproduced, `DEV-0033`), a line
                // separator.
                out.push('\n');
                out.push_str(chain);
                out.push_str("\n\n");
            }
        }
        out
    }
}

/// `yyyy-MM-dd'T'HH:mm:ss.SSSXXX` in UTC.
fn timestamp(epoch_millis: i64) -> String {
    let days = epoch_millis.div_euclid(86_400_000);
    let ms = epoch_millis.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let secs = ms / 1000;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60,
        ms % 1000
    )
}

/// What configuration HAPI starts with.
#[derive(Clone, Debug)]
pub struct Effective {
    /// The environment once configuration data is applied: the final sources and the
    /// profiles.
    pub environment: ConfigDataEnvironment,
    /// The bound properties, the reads and the gates.
    pub started: Started,
}

impl Effective {
    /// The effective-configuration document of `frevo-config effective` (config.dump.001):
    /// one JSON object with `profiles` (`active` in activation order, `default`),
    /// `properties` (the nine beans, the e-mail password redacted; config.dump.002-.005),
    /// `reads` and `gates`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let profiles = &self.environment.profiles;
        let mut out = String::from("{\"profiles\":{\"active\":");
        string_array(&mut out, profiles.active());
        out.push_str(",\"default\":");
        string_array(&mut out, profiles.default_profiles());
        out.push_str("},\"properties\":");
        out.push_str(&self.started.properties.to_json());
        out.push_str(",\"reads\":");
        out.push_str(&self.started.reads.to_json());
        out.push_str(",\"gates\":");
        out.push_str(&self.started.gates.to_json());
        out.push('}');
        out
    }
}

fn string_array(out: &mut String, items: &[String]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        crate::binder::write_json_string(out, item);
    }
    out.push(']');
}

/// A start's result.
#[derive(Clone, Debug)]
pub struct Launch {
    /// What the process writes to standard error first, whatever the outcome: the
    /// JVM-option notices of config.source.023 and, for [`Stage::Jvm`], why the JVM
    /// stopped. Nothing else goes there (config.dump.006, config.error.007).
    pub stderr: Vec<String>,
    /// The effective configuration, or the failure to print.
    pub outcome: Result<Box<Effective>, Failure>,
    /// For a failure in [`Stage::Refresh`] other than `DEV-0032`'s: the environment it
    /// failed in and the phase of the context refresh in which HAPI raises it, so that a
    /// caller that models the rest of the refresh reports it in that phase
    /// (add-server-skeleton, server.start.020).
    pub held: Option<Box<Held>>,
}

/// A [`Stage::Refresh`] failure's environment and phase ([`Launch::held`]).
#[derive(Clone, Debug)]
pub struct Held {
    /// The environment once configuration data is applied.
    pub environment: ConfigDataEnvironment,
    /// The phase of the context refresh in which HAPI raises the failure.
    pub phase: RefreshPhase,
}

/// Starts HAPI's configuration layer over the process inputs, as HAPI 8.12.0 starts.
#[must_use]
pub fn launch(inputs: &ProcessInputs, context: &LoadContext) -> Launch {
    let assembled = sources::assemble(inputs);
    let (outcome, held) = match start(inputs, context, assembled.outcome) {
        Ok(effective) => (Ok(effective), None),
        Err((failure, held)) => (Err(failure), held),
    };
    Launch {
        stderr: assembled.stderr,
        outcome,
        held,
    }
}

fn start(
    inputs: &ProcessInputs,
    context: &LoadContext,
    sources: Result<Vec<Arc<PropertySource>>, SourceFailure>,
) -> Result<Box<Effective>, (Failure, Option<Box<Held>>)> {
    let unheld = |f: Failure| (f, None);
    let sources = sources
        .map_err(|f| match f {
            SourceFailure::Jvm => Failure {
                stage: Stage::Jvm,
                pid: None,
                application: String::new(),
                events: Vec::new(),
            },
            SourceFailure::RunFailed(e) => {
                Failure::environment(LogEvent::run_failed(e.to_string()))
            }
            SourceFailure::Ambiguous(a) => Failure::environment(ambiguous(&a)),
        })
        .map_err(unheld)?;
    let environment = config_data::load(&sources, context)
        .map_err(|f| unheld(Failure::environment(config_data_event(&f))))?;
    let resolver = PropertySources::environment(&environment.sources)
        .map_err(|e| unheld(Failure::environment(LogEvent::run_failed(e.to_string()))))?;
    let application =
        logged_application(&resolver).map_err(|e| unheld(Failure::environment(thrown_event(e))))?;
    // `ContextIdApplicationContextInitializer.getApplicationId`, in `prepareContext`:
    // `environment.getProperty("spring.application.name")`, strict, so a placeholder that
    // the logging system left as written fails here (config.error.011-b).
    if let Err(e) = resolver.get_property("spring.application.name") {
        return Err(unheld(Failure {
            stage: Stage::Context,
            pid: Some(inputs.process.pid),
            application,
            events: vec![thrown_event(e.into())],
        }));
    }
    let refresh = |events: Vec<LogEvent>| Failure {
        stage: Stage::Refresh,
        pid: Some(inputs.process.pid),
        application: application.clone(),
        events,
    };
    let outcome = startup::start(&resolver);
    match outcome {
        Ok(started) => Ok(Box::new(Effective {
            environment,
            started,
        })),
        Err(StartupFailure::Refresh(f)) => Err((
            refresh(refresh_events(&f)),
            Some(Box::new(Held {
                environment,
                phase: f.phase,
            })),
        )),
        Err(StartupFailure::Ambiguous(a)) => Err(unheld(refresh(vec![ambiguous(&a)]))),
    }
}

/// The `ERROR` event of a config data failure (config.error.008's environment-preparation
/// kind).
fn config_data_event(failure: &ConfigDataFailure) -> LogEvent {
    match failure {
        ConfigDataFailure::NotFound(analysis) => LogEvent::analysis(analysis),
        ConfigDataFailure::RunFailed(e) => LogEvent::run_failed(e.to_string()),
        ConfigDataFailure::Yaml(e) => LogEvent::run_failed(yaml_chain(e)),
        ConfigDataFailure::Ambiguous(a) => ambiguous(a),
        ConfigDataFailure::InvalidValue(v) => LogEvent::analysis(&v.analysis()),
        ConfigDataFailure::BindFailed(b) => LogEvent::analysis(&b.analysis()),
    }
}

/// A YAML resource's failure: SnakeYAML's `toString()` alone (config.yaml.003, .016).
fn yaml_chain(e: &YamlError) -> String {
    e.to_java_string()
}

/// `DEV-0032`: Frevo's own failure, in the run-failed form with its message as the only
/// exception line.
fn ambiguous(a: &AmbiguousPropertyError) -> LogEvent {
    LogEvent::run_failed(a.to_string())
}

/// The events of a refresh-time failure (config.error.008's table).
fn refresh_events(f: &RefreshFailure) -> Vec<LogEvent> {
    let mut events = vec![LogEvent::new(Level::Warn, CONTEXT_LOGGER, f.warn_message())];
    if f.condition_report {
        events.push(LogEvent::new(
            Level::Info,
            CONDITION_REPORT_LOGGER,
            CONDITION_REPORT_MESSAGE,
        ));
    }
    events.push(match f.bind.as_ref().map(|b| &b.error) {
        Some(crate::binder::BindError::Bind(e)) => LogEvent::analysis(&e.analysis()),
        _ => LogEvent::run_failed(f.exception.to_string()),
    });
    events
}

/// What the logging system's initialisation throws.
enum Thrown {
    Exception(JavaException),
    Ambiguous(AmbiguousPropertyError),
}

impl From<PlaceholderError> for Thrown {
    fn from(e: PlaceholderError) -> Self {
        match e {
            PlaceholderError::Ambiguous(a) => Self::Ambiguous(a),
            other => Self::Exception(other.to_exception().expect("a Spring exception")),
        }
    }
}

fn thrown_event(t: Thrown) -> LogEvent {
    match t {
        Thrown::Exception(e) => LogEvent::run_failed(e.to_string()),
        Thrown::Ambiguous(a) => ambiguous(&a),
    }
}

/// The application-name and application-group fields of the console pattern
/// (`%esb(){APPLICATION_NAME}%esb{APPLICATION_GROUP}`), as `LoggingSystemProperties.apply`
/// sets them once the environment is prepared: for each, unless
/// `logging.include-application-<name|group>` is `false`, `spring.application.<name|group>`
/// read leniently, enclosed in brackets when it has length.
fn logged_application(resolver: &PropertySources) -> Result<String, Thrown> {
    let mut fields = String::new();
    for (include, property) in [
        (
            "logging.include-application-name",
            "spring.application.name",
        ),
        (
            "logging.include-application-group",
            "spring.application.group",
        ),
    ] {
        if !include_flag(resolver, include)? {
            continue;
        }
        if let Some(value) = resolver.get_value_leniently(property)? {
            let value = value.to_java_string();
            if !value.is_empty() {
                let _ = write!(fields, "[{value}] ");
            }
        }
    }
    Ok(fields)
}

/// `resolver.getProperty(name, Boolean.class, Boolean.TRUE)`.
fn include_flag(resolver: &PropertySources, name: &str) -> Result<bool, Thrown> {
    let Some(value) = resolver.get_value_leniently(name)? else {
        return Ok(true);
    };
    match convert::convert(&value, &JavaType::Boolean) {
        Ok(Some(Converted::Boolean(b))) => Ok(b),
        Ok(_) => Ok(true),
        Err(e) => Err(Thrown::Exception(conversion_exception(&e, &value))),
    }
}

/// The exception `GenericConversionService.convert` throws for `value`:
/// `ConversionFailedException`, whose message names the value, or
/// `ConverterNotFoundException`.
fn conversion_exception(e: &ConversionError, value: &JavaValue) -> JavaException {
    match e {
        ConversionError::Failed {
            source,
            target,
            cause,
            ..
        } => JavaException::new(
            "org.springframework.core.convert.ConversionFailedException",
            format!(
                "Failed to convert from type [{source}] to type [{target}] for value [{}]",
                concise(&value.to_java_string())
            ),
        )
        .caused_by(cause.clone()),
        ConversionError::NotFound { .. } => e.to_exception(),
    }
}

/// `ObjectUtils.nullSafeConciseToString` of a `CharSequence`: `StringUtils.truncate`, at 100
/// UTF-16 units.
fn concise(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() > 100 {
        format!("{} (truncated)...", String::from_utf16_lossy(&units[..100]))
    } else {
        text.to_owned()
    }
}
