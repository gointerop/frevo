// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/diagnostics/LoggingFailureAnalysisReporter.java
// (`buildMessage`), .../boot/diagnostics/analyzer/InvalidConfigurationPropertyValueFailureAnalyzer.java,
// .../boot/logging/LoggingSystemProperties.java (`apply`) and
// spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/logging/ConditionEvaluationReportLogger.java
// (`logMessage`) at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the log events of a failed start are values rendered by
// `frevo-config`'s `failure` module; only the configuration-related events are kept
// (`DEV-0033`).

//! The log events of `frevo`'s own start-up failures (server.start.002-.007), in the shapes
//! `frevo-config`'s [`failure`](frevo_config::failure) module renders: the failure analysis of
//! config.error.002, the run-failed chain of config.error.007, and the refresh-time `WARN` and
//! `INFO` lines of config.error.008.

use frevo_config::config_data::FailureAnalysis;
use frevo_config::convert::{self, Converted, JavaType};
use frevo_config::exception::JavaException;
use frevo_config::failure::{
    CONDITION_REPORT_LOGGER, FAILURE_ANALYSIS_LOGGER, Failure, Level, LogEvent,
    SPRING_APPLICATION_LOGGER, Stage,
};
use frevo_config::placeholder::PropertySources;

/// `ConditionEvaluationReportLogger.logMessage("debug")`.
const CONDITION_REPORT_MESSAGE: &str = "\n\nError starting ApplicationContext. To display the \
     condition evaluation report re-run your application with 'debug' enabled.";

/// The prefix of the `WARN` line `AbstractApplicationContext.refresh` logs before it cancels.
const CANCELLING: &str =
    "Exception encountered during context initialization - cancelling refresh attempt: ";

/// The process id and the application fields of the console lines once logging is
/// initialised.
#[derive(Clone, Debug)]
pub struct Lines {
    /// The process id.
    pub pid: u32,
    /// The application-name and application-group fields (config.error.011, server.start.022).
    pub application: String,
}

impl Lines {
    /// `LoggingSystemProperties.apply`: `[<spring.application.name>] [<spring.application.group>] `,
    /// each unless `logging.include-application-<name|group>` is `false`, read leniently,
    /// enclosed in brackets when it has length. The configuration layer has already read the
    /// same values without failing (it fails first otherwise, server.start.001).
    #[must_use]
    pub fn new(pid: u32, resolver: &PropertySources) -> Self {
        let mut application = String::new();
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
            let included = match resolver.get_value_leniently(include) {
                Ok(Some(v)) => !matches!(
                    convert::convert(&v, &JavaType::Boolean),
                    Ok(Some(Converted::Boolean(false)))
                ),
                _ => true,
            };
            if !included {
                continue;
            }
            if let Ok(Some(value)) = resolver.get_value_leniently(property) {
                let value = value.to_java_string();
                if !value.is_empty() {
                    application.push('[');
                    application.push_str(&value);
                    application.push_str("] ");
                }
            }
        }
        Self { pid, application }
    }

    /// A failure while the environment is prepared, after logging is initialised
    /// (`SpringApplication.bindToSpringApplication`, server.start.007): the `ERROR` event
    /// alone, with the process id and the application fields, as HAPI's record holds it.
    #[must_use]
    pub fn environment(&self, event: LogEvent) -> Failure {
        Failure {
            stage: Stage::Environment,
            pid: Some(self.pid),
            application: self.application.clone(),
            events: vec![event],
        }
    }

    /// A failure while the application context is prepared, before the refresh
    /// (`SpringApplication.load`, server.start.024): the run-failed `ERROR` event alone, with
    /// the process id and the application fields.
    #[must_use]
    pub fn context(&self, event: LogEvent) -> Failure {
        Failure {
            stage: Stage::Context,
            pid: Some(self.pid),
            application: self.application.clone(),
            events: vec![event],
        }
    }

    /// One of Frevo's own refusals (server.start.011, .017; `DEV-0041`, `DEV-0044`): the
    /// failure-analysis `ERROR` event alone, with no `WARN` or `INFO` line, where HAPI would
    /// have started.
    #[must_use]
    pub fn refusal(&self, event: LogEvent) -> Failure {
        Failure {
            stage: Stage::Refresh,
            pid: Some(self.pid),
            application: self.application.clone(),
            events: vec![event],
        }
    }

    /// A refresh-time failure (config.error.008): the `WARN … cancelling refresh attempt`
    /// line of `logger` with `exception`, the condition-evaluation report's `INFO` line, then
    /// `last`.
    #[must_use]
    pub fn refresh(&self, logger: &'static str, exception: &str, last: LogEvent) -> Failure {
        Failure {
            stage: Stage::Refresh,
            pid: Some(self.pid),
            application: self.application.clone(),
            events: vec![
                LogEvent {
                    level: Level::Warn,
                    logger,
                    message: format!("{CANCELLING}{exception}"),
                    throwable: None,
                },
                LogEvent {
                    level: Level::Info,
                    logger: CONDITION_REPORT_LOGGER,
                    message: CONDITION_REPORT_MESSAGE.to_owned(),
                    throwable: None,
                },
                last,
            ],
        }
    }
}

/// `LoggingFailureAnalysisReporter.report`.
#[must_use]
pub fn analysis(analysis: &FailureAnalysis) -> LogEvent {
    let mut message = String::from(
        "\n\n***************************\nAPPLICATION FAILED TO START\n***************************\n\nDescription:\n\n",
    );
    message.push_str(&analysis.description);
    message.push('\n');
    if analysis.action.chars().any(|c| !c.is_whitespace()) {
        message.push_str("\nAction:\n\n");
        message.push_str(&analysis.action);
        message.push('\n');
    }
    LogEvent {
        level: Level::Error,
        logger: FAILURE_ANALYSIS_LOGGER,
        message,
        throwable: None,
    }
}

/// `logger.error("Application run failed", failure)` (`SpringApplication.reportFailure`).
#[must_use]
pub fn run_failed(exception: &JavaException) -> LogEvent {
    run_failed_text(exception.to_string())
}

/// The run-failed event with `chain` as its exception lines.
#[must_use]
pub fn run_failed_text(chain: String) -> LogEvent {
    LogEvent {
        level: Level::Error,
        logger: SPRING_APPLICATION_LOGGER,
        message: "Application run failed".to_owned(),
        throwable: Some(chain),
    }
}
