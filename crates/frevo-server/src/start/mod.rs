// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/SpringApplication.java
// (`run`, `prepareEnvironment`, `bindToSpringApplication`),
// .../boot/context/properties/source/ConfigurationPropertySourcesPropertyResolver.java (`getProperty`),
// .../boot/diagnostics/analyzer/{InvalidConfigurationPropertyValueFailureAnalyzer,PortInUseFailureAnalyzer}.java and
// spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/ServerProperties.java
// (`Servlet.setContextPath`) at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the start is a sequence of checks over the effective
// configuration, each rendering the failure HAPI 8.12.0's `Application` prints, in HAPI's
// order; nothing is bound and no connection is opened until every check passed.

//! The start of `frevo` (design.md section 5; server.start.*).
//!
//! [`start`] runs, in this order (server.start.020):
//!
//! 1. `frevo-config`'s whole configuration layer, unchanged; its failure is `frevo`'s
//!    (server.start.001), except one of its `Refresh` stage, which is held and reported in
//!    the phase of the context refresh where HAPI raises it (server.start.020): the component
//!    scan before step 4, the bean definitions after it, `onRefresh` and the singletons after
//!    the `server.*` binding of step 5; with `none`, by the plain context, at step 3.
//! 2. `spring.main.*` bound to Spring Boot's `ApplicationProperties` through `frevo-config`'s
//!    binder, as `SpringApplication.bindToSpringApplication` binds it while the environment is
//!    prepared: a failure is the failure analysis alone, with the process id and the
//!    application fields (server.start.007, as HAPI's record holds it).
//!    Then `spring.main.sources`, while the context is prepared: Frevo has no class path, so
//!    any entry fails (server.start.024).
//! 3. With `spring.main.web-application-type: none` no `server.*` property is bound or checked:
//!    the plain context's failure is reported (server.start.008, .025).
//! 4. `server.port` as the springdoc (servlet) or Actuator (reactive) management-port
//!    condition reads it, `environment.getProperty("server.port", Integer.class)`: a value
//!    that does not convert fails with the `InvalidConfigurationPropertyValueException`
//!    analysis while the configuration classes are processed (F-17, server.start.002).
//!    With `reactive`, the reactive context's failure follows (server.start.008).
//! 5. `server.*` bound to `ServerProperties` when the web server is created: a failure is
//!    the binder's failure analysis after the `Unable to start web server` `WARN` line
//!    (server.start.004, .006); then the context path (server.start.005), the wiring
//!    failures and Frevo's refusals ([`wiring`]; server.start.011-.019).
//! 6. `spring.lifecycle.*`, bound when the `lifecycleProcessor` bean is created
//!    (server.listen.009).
//! 7. The connector's start, after every bean: a port above `65535` fails with the
//!    `webServerStartStop` chain (server.start.003); the listener's bind, in `main`, renders
//!    the port in use (server.listen.005, [`Started::connector_failure`]).

pub mod application;
pub mod convert;
pub mod lifecycle;
pub mod report;
pub mod server_properties;
pub mod wiring;

use std::net::IpAddr;
use std::sync::Arc;

use frevo_config::binder::{
    BeanValue, BindCause, BindError, BindException, BindTarget, Binder, Bound, Handler,
};
use frevo_config::config_data::profiles::CloudPlatform;
use frevo_config::config_data::{FailureAnalysis, LoadContext};
use frevo_config::convert::{self as config_convert, ConversionError, Converted, JavaType};
use frevo_config::descriptor::BeanDescriptor;
use frevo_config::exception::JavaException;
use frevo_config::failure::{self, CONTEXT_LOGGER, Effective, Failure, Held, Level};
use frevo_config::name::{ConfigurationPropertyName, Form};
use frevo_config::origin::Origin;
use frevo_config::placeholder::{PlaceholderError, PropertySources};
use frevo_config::sources::mapped::ConfigurationProperty;
use frevo_config::sources::{ProcessInputs, PropertySource};
use frevo_config::startup::RefreshPhase;
use frevo_config::value::JavaValue;

use crate::address::RemoteIpValve;

use self::application::APPLICATION_PROPERTIES;
use self::lifecycle::{LIFECYCLE_PROCESSOR_FAILURE, LIFECYCLE_PROPERTIES};
use self::report::Lines;
use self::server_properties::{SERVER_PROPERTIES, SPECIAL, Special};

/// `ReactiveWebServerApplicationContext`'s logger field, abbreviated to forty characters
/// (`AnnotationConfigReactiveWebServerApplicationContext`; server.start.008, .020).
pub const REACTIVE_CONTEXT_LOGGER: &str = "onfigReactiveWebServerApplicationContext";

/// `spring.main.web-application-type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebApplicationType {
    /// `NONE`.
    None,
    /// `SERVLET`, and the absent key: the starter's war deduces a servlet application.
    Servlet,
    /// `REACTIVE`.
    Reactive,
}

/// What `frevo` starts with once every check passed.
#[derive(Debug)]
pub struct Started {
    /// The effective configuration (`frevo-config`).
    pub effective: Box<Effective>,
    /// `spring.main.*`.
    pub application: ApplicationSettings,
    /// `server.*`.
    pub server: ServerSettings,
    /// `spring.lifecycle.*`.
    pub lifecycle: LifecycleSettings,
    /// The forwarded-header valve, when `server.*` and the active cloud platform install it
    /// (server.address.007).
    pub valve: Option<RemoteIpValve>,
    /// The process id and application fields of a failure after the checks (the port in use,
    /// server.listen.005).
    pub lines: Lines,
}

/// The `webServerStartStop` bean's failure in `finishRefresh` (server.start.003,
/// server.listen.005).
const WEB_SERVER_START_STOP: &str = "org.springframework.context.ApplicationContextException: Failed to start bean 'webServerStartStop'";

impl Started {
    /// The failure of the connector's start when binding the listener on `port` failed with
    /// `error`: `PortInUseFailureAnalyzer`'s analysis for an address in use (server.listen.005),
    /// otherwise the run-failed `webServerStartStop` chain with the bind error as its root.
    #[must_use]
    pub fn connector_failure(&self, port: u16, error: &std::io::Error) -> Failure {
        if error.kind() == std::io::ErrorKind::AddrInUse {
            return self.lines.refresh(
                CONTEXT_LOGGER,
                WEB_SERVER_START_STOP,
                report::analysis(&FailureAnalysis {
                    description: format!("Web server failed to start. Port {port} was already in use."),
                    action: format!(
                        "Identify and stop the process that's listening on port {port} or configure this application to listen on another port."
                    ),
                }),
            );
        }
        // the system's message, as the JVM's `BindException` holds it, without Rust's
        // ` (os error <n>)` (record `server.listen.005-b`)
        let mut message = error.to_string();
        if let Some(code) = error.raw_os_error() {
            if let Some(stripped) = message.strip_suffix(&format!(" (os error {code})")) {
                message = stripped.to_owned();
            }
        }
        let chain = connector_chain(JavaException::new("java.net.BindException", message));
        self.lines.refresh(
            CONTEXT_LOGGER,
            WEB_SERVER_START_STOP,
            report::run_failed(&chain),
        )
    }
}

/// `ApplicationContextException` ← `WebServerException` ← Tomcat's connector failure ←
/// `root`: how the `webServerStartStop` bean reports a connector that does not start.
fn connector_chain(root: JavaException) -> JavaException {
    JavaException::new(
        "org.springframework.context.ApplicationContextException",
        "Failed to start bean 'webServerStartStop'",
    )
    .caused_by(
        JavaException::new(
            "org.springframework.boot.web.server.WebServerException",
            "Unable to start embedded Tomcat server",
        )
        .caused_by(
            JavaException::new(
                "java.lang.IllegalArgumentException",
                "standardService.connector.startFailed",
            )
            .caused_by(
                JavaException::new(
                    "org.apache.catalina.LifecycleException",
                    "Protocol handler start failed",
                )
                .caused_by(root),
            ),
        ),
    )
}

/// `spring.lifecycle.*` as bound.
#[derive(Clone, Debug)]
pub struct LifecycleSettings {
    bean: BeanValue,
}

impl LifecycleSettings {
    /// `spring.lifecycle.timeout-per-shutdown-phase`; a negative duration waits for nothing.
    #[must_use]
    pub fn timeout_per_shutdown_phase(&self) -> std::time::Duration {
        match self.bean.get("timeout-per-shutdown-phase") {
            Some(Bound::Value(Converted::Duration(d))) => {
                let (seconds, nanos) = (d.seconds(), d.nanos());
                if seconds < 0 {
                    std::time::Duration::ZERO
                } else {
                    std::time::Duration::new(
                        u64::try_from(seconds).unwrap_or(0),
                        u32::try_from(nanos).unwrap_or(0),
                    )
                }
            }
            // `null` (an empty value): `LifecycleProperties`' own `30s` default, which the
            // empty value leaves in place
            _ => std::time::Duration::from_secs(30),
        }
    }
}

/// `server.shutdown`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shutdown {
    /// `GRACEFUL`: in-flight requests complete within the lifecycle timeout.
    Graceful,
    /// `IMMEDIATE`: the connector stops at once.
    Immediate,
}

/// `spring.main.*` as bound.
#[derive(Clone, Debug)]
pub struct ApplicationSettings {
    bean: BeanValue,
}

impl ApplicationSettings {
    /// `spring.main.web-application-type`; the absent key is a servlet application.
    #[must_use]
    pub fn web_application_type(&self) -> WebApplicationType {
        match self.bean.get("web-application-type") {
            Some(Bound::Value(Converted::Enum("NONE"))) => WebApplicationType::None,
            Some(Bound::Value(Converted::Enum("REACTIVE"))) => WebApplicationType::Reactive,
            _ => WebApplicationType::Servlet,
        }
    }

    /// `spring.main.allow-circular-references`.
    #[must_use]
    pub fn allow_circular_references(&self) -> bool {
        matches!(
            self.bean.get("allow-circular-references"),
            Some(Bound::Value(Converted::Boolean(true)))
        )
    }

    /// `spring.main.sources`, in order.
    #[must_use]
    pub fn sources(&self) -> Vec<String> {
        match self.bean.get("sources") {
            Some(Bound::Value(Converted::Set(items) | Converted::List(items))) => items
                .iter()
                .map(|i| match i {
                    Some(Converted::String(s)) => s.clone(),
                    _ => String::new(),
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// `server.*` as bound.
#[derive(Clone, Debug)]
pub struct ServerSettings {
    bean: BeanValue,
    address: Option<IpAddr>,
}

impl ServerSettings {
    /// The bound `ServerProperties`.
    #[must_use]
    pub fn bean(&self) -> &BeanValue {
        &self.bean
    }

    /// `server.port`, as bound (any Java `Integer`; its range is the connector's,
    /// server.start.003). `None` when nothing set it; the embedded server then uses `8080`.
    #[must_use]
    pub fn port(&self) -> Option<i32> {
        match self.bean.get("port") {
            Some(Bound::Value(Converted::Integer(p))) => Some(*p),
            _ => None,
        }
    }

    /// The port the connector is configured with: `server.port`, or `8080`
    /// (`AbstractConfigurableWebServerFactory`'s default).
    #[must_use]
    pub fn effective_port(&self) -> i32 {
        self.port().unwrap_or(8080)
    }

    /// `server.address`, converted as `InetAddress.getByName` converts it (server.start.004).
    #[must_use]
    pub fn address(&self) -> Option<IpAddr> {
        self.address
    }

    /// `server.servlet.context-path` as `ServerProperties.Servlet.setContextPath` stores it:
    /// a value with length is stripped, then loses one trailing `/` when it has text
    /// (server.start.005).
    #[must_use]
    pub fn context_path(&self) -> Option<String> {
        let servlet = self.bean.get("servlet").and_then(Bound::as_bean)?;
        let Some(Bound::Value(Converted::String(raw))) = servlet.get("context-path") else {
            return None;
        };
        Some(clean_context_path(raw)).flatten()
    }

    fn tomcat(&self, name: &str) -> Option<&Bound> {
        self.bean.get("tomcat").and_then(Bound::as_bean)?.get(name)
    }

    /// `server.server-header` when it has text: `TomcatServletWebServerFactory` sets the
    /// connector's `server` property only then (server.listen.013).
    #[must_use]
    pub fn server_header(&self) -> Option<&str> {
        match self.bean.get("server-header") {
            Some(Bound::Value(Converted::String(s))) if s.chars().any(|c| !c.is_whitespace()) => {
                Some(s)
            }
            _ => None,
        }
    }

    /// `server.shutdown` (default `graceful`).
    #[must_use]
    pub fn shutdown(&self) -> Shutdown {
        match self.bean.get("shutdown") {
            Some(Bound::Value(Converted::Enum("IMMEDIATE"))) => Shutdown::Immediate,
            _ => Shutdown::Graceful,
        }
    }

    /// `server.tomcat.redirect-context-root` (default `true`; `null` leaves Tomcat's `true`).
    #[must_use]
    pub fn redirect_context_root(&self) -> bool {
        !matches!(
            self.tomcat("redirect-context-root"),
            Some(Bound::Value(Converted::Boolean(false)))
        )
    }

    /// `server.tomcat.use-relative-redirects`.
    #[must_use]
    pub fn use_relative_redirects(&self) -> bool {
        matches!(
            self.tomcat("use-relative-redirects"),
            Some(Bound::Value(Converted::Boolean(true)))
        )
    }

    /// `server.tomcat.relaxed-path-chars` as `List<Character>` (server.listen.007).
    #[must_use]
    pub fn relaxed_path_chars(&self) -> Vec<char> {
        self.characters("relaxed-path-chars")
    }

    /// `server.tomcat.relaxed-query-chars` as `List<Character>` (server.listen.006).
    #[must_use]
    pub fn relaxed_query_chars(&self) -> Vec<char> {
        self.characters("relaxed-query-chars")
    }

    /// A `List<Character>` property, each element converted as the binder converted it
    /// (the binding has already rejected an element that does not convert).
    fn characters(&self, name: &str) -> Vec<char> {
        let Some(Bound::Value(Converted::List(items))) = self.tomcat(name) else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|i| match i {
                Some(Converted::String(s)) => {
                    convert::character(&JavaValue::String(s.clone()), convert::CHARACTER)
                        .ok()
                        .flatten()
                }
                _ => None,
            })
            .collect()
    }
}

/// `ServerProperties.Servlet.cleanContextPath`.
fn clean_context_path(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    // `String.strip`: Unicode white space.
    let candidate = raw.trim_matches(char::is_whitespace);
    if candidate.chars().any(|c| !c.is_whitespace()) && candidate.ends_with('/') {
        return Some(candidate[..candidate.len() - 1].to_owned());
    }
    Some(candidate.to_owned())
}

/// Starts `frevo`'s configuration over the process inputs, as HAPI 8.12.0's `Application`
/// starts, and stops at the first failure. Returns what goes to standard error first
/// (`frevo-config`'s JVM lines, config.source.023) and the outcome.
pub fn start(
    inputs: &ProcessInputs,
    context: &LoadContext,
) -> (Vec<String>, Result<Started, Failure>) {
    let launch = failure::launch(inputs, context);
    let outcome = match (launch.outcome, launch.held) {
        (Ok(effective), _) => checks(inputs, Layer::Started(effective)),
        (Err(f), Some(held)) => checks(inputs, Layer::Held(f, held)),
        (Err(f), None) => Err(f),
    };
    (launch.stderr, outcome)
}

/// What `frevo-config`'s configuration layer gave: the effective configuration, or a failure
/// of its `Refresh` stage held to be reported in the phase of the context refresh where HAPI
/// raises it (server.start.020).
enum Layer {
    Started(Box<Effective>),
    Held(Failure, Box<Held>),
}

impl Layer {
    fn sources(&self) -> &[Arc<PropertySource>] {
        match self {
            Self::Started(e) => &e.environment.sources,
            Self::Held(_, h) => &h.environment.sources,
        }
    }

    /// The held failure when it is raised in `phase` (or in any phase, for `None`), its
    /// `WARN` line written by the context's `logger`, as HAPI writes it for the application
    /// context it runs.
    fn held_in(&self, phase: Option<RefreshPhase>, logger: &'static str) -> Option<Failure> {
        let Self::Held(f, held) = self else {
            return None;
        };
        if phase.is_some_and(|p| p != held.phase) {
            return None;
        }
        let mut f = f.clone();
        for event in &mut f.events {
            if event.level == Level::Warn && event.logger == CONTEXT_LOGGER {
                event.logger = logger;
            }
        }
        Some(f)
    }
}

#[allow(clippy::too_many_lines)]
fn checks(inputs: &ProcessInputs, layer: Layer) -> Result<Started, Failure> {
    let resolver = PropertySources::environment(layer.sources()).map_err(|e| {
        Lines {
            pid: inputs.process.pid,
            application: String::new(),
        }
        .environment(report::run_failed(&e))
    })?;
    let lines = Lines::new(inputs.process.pid, &resolver);

    // 2. `spring.main.*` (server.start.007).
    let application = bind_application(&resolver).map_err(|e| lines.environment(bind_event(&e)))?;

    // `spring.main.sources`, while the context is prepared (server.start.024).
    if let Some(f) = wiring::sources(&lines, &application.sources()) {
        return Err(f);
    }

    // 3. `none`: the plain context's failure, whatever else the configuration holds
    //    (server.start.008, .025); a failure of the configuration layer, which the plain
    //    context's refresh meets first (its component scan, server.start.025-g, -h), is
    //    reported by that context.
    if application.web_application_type() == WebApplicationType::None {
        return Err(match &layer {
            Layer::Started(effective) => wiring::none(&lines, &effective.started.gates),
            Layer::Held(..) => layer
                .held_in(None, wiring::PLAIN_CONTEXT_LOGGER)
                .expect("a held failure"),
        });
    }
    let reactive = application.web_application_type() == WebApplicationType::Reactive;
    let context_logger = if reactive {
        REACTIVE_CONTEXT_LOGGER
    } else {
        CONTEXT_LOGGER
    };

    // The component scan of `Application`, `custom-bean-packages` last in it, before the
    // deferred imports' conditions (server.start.020-n, -p, .008-f).
    if let Some(f) = layer.held_in(Some(RefreshPhase::ComponentScan), context_logger) {
        return Err(f);
    }

    // 4. F-17 (server.start.002).
    if let Some(analysis) = port_condition(layer.sources(), &resolver) {
        let (logger, condition) = if reactive {
            (
                REACTIVE_CONTEXT_LOGGER,
                "org.springframework.boot.actuate.autoconfigure.web.server.ManagementContextAutoConfiguration$DifferentManagementContextConfiguration",
            )
        } else {
            (
                CONTEXT_LOGGER,
                "org.springdoc.webmvc.core.configuration.MultipleOpenApiSupportConfiguration$SpringDocWebMvcActuatorDifferentConfiguration",
            )
        };
        return Err(lines.refresh(
            logger,
            &format!(
                "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: Error processing condition on {condition}"
            ),
            report::analysis(&analysis),
        ));
    }

    // Actuator's conditions read `spring.main.cloud-platform` from the whole environment
    // (`CloudFoundryEndpointExposureOutcomeContributor`), strictly: an unresolvable value
    // fails here (server.address.007). The platform read is the one the valve's check makes
    // later over the same environment, so it is read once.
    let platform = CloudPlatform::active(&resolver)
        .map_err(|e| cloud_platform_failure(&lines, context_logger, &e))?;

    // The bean definitions of the parsed configuration classes, before `onRefresh`.
    if let Some(f) = layer.held_in(Some(RefreshPhase::BeanDefinitions), context_logger) {
        return Err(f);
    }

    // `reactive`: `ReactiveWebServerApplicationContext.onRefresh`, before any bean
    // (server.start.008, .020).
    if reactive {
        return Err(wiring::reactive(&lines));
    }

    // 5. `server.*` (server.start.004, .006).
    let unable =
        "org.springframework.context.ApplicationContextException: Unable to start web server";
    let server = bind_server(&resolver)
        .map_err(|e| lines.refresh(CONTEXT_LOGGER, unable, bind_event(&e)))?;

    // The rest of `onRefresh` (`scheduling_disabled`), then the singletons: the Cr, Cql and
    // CDS Hooks property beans (server.start.020-o).
    let effective = match layer {
        Layer::Started(effective) => effective,
        Layer::Held(f, _) => return Err(f),
    };
    let gates = &effective.started.gates;

    // The context path (server.start.005), then the wiring failures of `restfulServer`
    // (server.start.016, .015, .018, .019, .012, .013), then Frevo's own refusals
    // (server.start.017, .011).
    let failure = wiring::context_path(&lines, &server)
        .or_else(|| {
            wiring::restful_server(
                &lines,
                gates,
                application.allow_circular_references(),
                effective.started.properties.bean("hapi.fhir"),
            )
        })
        .or_else(|| wiring::unsupported_version(&lines, gates))
        .or_else(|| wiring::transport(&lines, &resolver, &server));
    if let Some(f) = failure {
        return Err(f);
    }

    // `TomcatWebServerFactoryCustomizer.customizeRemoteIpValve` (server.address.007).
    let valve = RemoteIpValve::configured(&server, || Ok::<_, std::convert::Infallible>(platform))
        .unwrap_or_else(|e| match e {});

    // 6. `spring.lifecycle.*`, when `lifecycleProcessor` is created (server.listen.009).
    let lifecycle = bind_lifecycle(&resolver)
        .map_err(|e| lines.refresh(CONTEXT_LOGGER, LIFECYCLE_PROCESSOR_FAILURE, bind_event(&e)))?;

    // 7. The connector, after every bean (server.start.003, .020).
    if server.effective_port() > 65_535 {
        let chain = connector_chain(JavaException::new(
            "java.lang.IllegalArgumentException",
            format!("port out of range:{}", server.effective_port()),
        ));
        return Err(lines.refresh(
            CONTEXT_LOGGER,
            WEB_SERVER_START_STOP,
            report::run_failed(&chain),
        ));
    }

    Ok(Started {
        effective,
        application,
        server,
        lifecycle,
        valve,
        lines,
    })
}

/// The condition Actuator's `EndpointExposureOutcomeContributor`s fail while
/// `HealthEndpointAutoConfiguration` is processed.
const HEALTH_ENDPOINT_CONDITION: &str = "Error processing condition on org.springframework.boot.actuate.autoconfigure.health.HealthEndpointAutoConfiguration";

/// The failure of reading `spring.main.cloud-platform` while Actuator's conditions are
/// evaluated (server.address.007, case `server.address.007-p`): the import-candidates failure
/// on `Application`, caused by the condition, the contributor's instantiation and the
/// placeholder failure, as HAPI's record holds it. `DEV-0032` is Frevo's own failure.
fn cloud_platform_failure(
    lines: &Lines,
    logger: &'static str,
    error: &PlaceholderError,
) -> Failure {
    let outer = format!(
        "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: {HEALTH_ENDPOINT_CONDITION}"
    );
    let last = match error.to_exception() {
        Some(cause) => report::run_failed(
            &JavaException::new(
                "org.springframework.beans.factory.BeanDefinitionStoreException",
                format!(
                    "Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: {HEALTH_ENDPOINT_CONDITION}"
                ),
            )
            .caused_by(
                JavaException::new("java.lang.IllegalStateException", HEALTH_ENDPOINT_CONDITION)
                    .caused_by(
                        JavaException::new(
                            "java.lang.IllegalArgumentException",
                            "Unable to instantiate factory class [org.springframework.boot.actuate.autoconfigure.cloudfoundry.CloudFoundryEndpointExposureOutcomeContributor] for factory type [org.springframework.boot.actuate.autoconfigure.endpoint.condition.EndpointExposureOutcomeContributor]",
                        )
                        .caused_by(
                            JavaException {
                                class: "java.lang.reflect.InvocationTargetException".to_owned(),
                                message: None,
                                cause: None,
                            }
                            .caused_by(cause),
                        ),
                    ),
            ),
        ),
        None => report::run_failed_text(match error {
            PlaceholderError::Ambiguous(a) => a.to_string(),
            other => format!("{other:?}"),
        }),
    };
    lines.refresh(logger, &outer, last)
}

/// The `ERROR` event of a binding failure: `BindFailureAnalyzer`'s analysis, or Frevo's own
/// `DEV-0032` failure in the run-failed form with its message as the only exception line.
fn bind_event(e: &BindError) -> frevo_config::failure::LogEvent {
    match e {
        BindError::Bind(b) => report::analysis(&b.analysis()),
        BindError::Ambiguous(a) => report::run_failed_text(a.to_string()),
    }
}

/// `Binder.get(environment).bind("spring.main", Bindable.ofInstance(properties))`.
fn bind_application(resolver: &PropertySources) -> Result<ApplicationSettings, BindError> {
    let bean = Binder::new(resolver)
        .bind_bean(
            "spring.main",
            &APPLICATION_PROPERTIES,
            Handler::ConfigurationProperties,
        )?
        .unwrap_or_else(|| BeanValue::new(&APPLICATION_PROPERTIES));
    Ok(ApplicationSettings { bean })
}

/// `LifecycleProperties` bound at `spring.lifecycle`.
fn bind_lifecycle(resolver: &PropertySources) -> Result<LifecycleSettings, BindError> {
    let bean = Binder::new(resolver)
        .bind_bean(
            "spring.lifecycle",
            &LIFECYCLE_PROPERTIES,
            Handler::ConfigurationProperties,
        )?
        .unwrap_or_else(|| BeanValue::new(&LIFECYCLE_PROPERTIES));
    Ok(LifecycleSettings { bean })
}

/// `ServerProperties` bound at `server`, then the properties [`SPECIAL`] converts, the first
/// failure in the binder's order reported.
fn bind_server(resolver: &PropertySources) -> Result<ServerSettings, BindError> {
    let bound = Binder::new(resolver).bind_bean(
        "server",
        &SERVER_PROPERTIES,
        Handler::ConfigurationProperties,
    );
    let order = bind_order(&SERVER_PROPERTIES, "server");
    let special = special_failure(resolver, &order);
    match (bound, special) {
        (Err(e), Some((at, s))) => {
            let binder_at = match &e {
                BindError::Bind(b) => position(&order, &b.name),
                BindError::Ambiguous(_) => usize::MAX,
            };
            Err(if at < binder_at {
                BindError::Bind(Box::new(s))
            } else {
                e
            })
        }
        (Err(e), None) => Err(e),
        (Ok(_), Some((_, s))) => Err(BindError::Bind(Box::new(s))),
        (Ok(bean), None) => {
            let bean = bean.unwrap_or_else(|| BeanValue::new(&SERVER_PROPERTIES));
            let address = find(resolver, "server.address")
                .and_then(|p| resolver.resolve_placeholders(&p.value).ok())
                .and_then(|v| convert::inet_address(&v).ok().flatten());
            Ok(ServerSettings { bean, address })
        }
    }
}

/// Every property name beneath `prefix` in the order `JavaBeanBinder` visits them, parents
/// before their properties.
fn bind_order(bean: &'static BeanDescriptor, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    for p in bean.properties {
        let name = format!("{prefix}.{}", p.name);
        out.push(name.clone());
        if let JavaType::Bean(nested) = p.ty {
            out.extend(bind_order(nested, &name));
        }
    }
    out
}

/// The position in `order` of the deepest name that is `name` or one of its ancestors.
fn position(order: &[String], name: &str) -> usize {
    let mut best: Option<(usize, usize)> = None;
    for (i, candidate) in order.iter().enumerate() {
        let matches = name == candidate
            || name
                .strip_prefix(candidate.as_str())
                .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['));
        if matches && best.is_none_or(|(_, len)| candidate.len() > len) {
            best = Some((i, candidate.len()));
        }
    }
    best.map_or(usize::MAX, |(i, _)| i)
}

/// The property the binder finds for `name`: the first source with it by the relaxed rules.
fn find(resolver: &PropertySources, name: &str) -> Option<ConfigurationProperty> {
    let name = ConfigurationPropertyName::of(name).ok()?;
    resolver
        .sources()
        .iter()
        .find_map(|s| s.get(&name).ok().flatten())
}

fn bind_exception(
    name: &str,
    target: &str,
    property: Option<ConfigurationProperty>,
    error: ConversionError,
) -> BindException {
    BindException {
        name: name.to_owned(),
        target: BindTarget {
            ty: target.to_owned(),
            supplied: true,
        },
        property,
        cause: BindCause::Conversion(error),
    }
}

/// The first property of [`SPECIAL`], in the binder's order, whose value does not convert,
/// with its position in `order`.
fn special_failure(resolver: &PropertySources, order: &[String]) -> Option<(usize, BindException)> {
    let mut specials: Vec<(usize, &str, Special)> = SPECIAL
        .iter()
        .map(|(name, kind)| (position(order, name), *name, *kind))
        .collect();
    specials.sort_by_key(|(at, _, _)| *at);
    for (at, name, kind) in specials {
        let failure = match kind {
            Special::InetAddress | Special::DataSize | Special::Charset => {
                scalar_failure(resolver, name, kind)
            }
            Special::CharacterList => character_list_failure(resolver, name),
            Special::CharsetMap => charset_map_failure(resolver, name),
        };
        if let Some(f) = failure {
            return Some((at, f));
        }
    }
    None
}

fn scalar_failure(resolver: &PropertySources, name: &str, kind: Special) -> Option<BindException> {
    let property = find(resolver, name)?;
    let value = resolver.resolve_placeholders(&property.value).ok()?;
    let (target, error) = match kind {
        Special::InetAddress => (convert::INET_ADDRESS, convert::inet_address(&value).err()?),
        Special::DataSize => (convert::DATA_SIZE, convert::data_size(&value).err()?),
        _ => (convert::CHARSET, convert::charset(&value).err()?),
    };
    Some(bind_exception(name, target, Some(property), error))
}

/// `List<Character>` as `IndexedElementsBinder` binds it, one source at a time in order until
/// one supplies the list: a value at the name itself is converted whole (comma-separated,
/// trimmed); otherwise the source's indexed elements from `[0]`, each converted, until one
/// is missing or converts to `null` (an empty value); an indexed element of the source left
/// over then fails as `UnboundConfigurationPropertiesException` (record
/// `server.listen.006-h`, `['', '{']`).
fn character_list_failure(resolver: &PropertySources, name: &str) -> Option<BindException> {
    let root = ConfigurationPropertyName::of(name).ok()?;
    for source in resolver.sources() {
        if let Some(property) = source.get(&root).ok().flatten() {
            let value = resolver.resolve_placeholders(&property.value).ok()?;
            if let JavaValue::String(text) = &value {
                // `DelimitedStringToCollectionConverter`: each trimmed element through the
                // property editor; its `ConversionFailedException` propagates as it is
                // (`ConversionUtils.invokeConverter`), naming `String` to `Character`.
                for element in text.split(',') {
                    let element = JavaValue::String(element.trim().to_owned());
                    if let Err(e) = convert::character(&element, convert::CHARACTER) {
                        return Some(bind_exception(
                            name,
                            convert::CHARACTER_LIST,
                            Some(property),
                            e,
                        ));
                    }
                }
            }
            return None;
        }
        // `getKnownIndexedChildren`: the indexed elements directly beneath the name
        let mut known: Vec<String> = Vec::new();
        for n in source.names() {
            if root.is_ancestor_of(n) {
                let chopped = n.chop(root.len() + 1);
                if chopped.is_last_element_indexed() {
                    let element = chopped.last_element(Form::Uniform);
                    if !known.contains(&element) {
                        known.push(element);
                    }
                }
            }
        }
        let mut supplied = false;
        for i in 0.. {
            let element_name = format!("{name}[{i}]");
            let n = ConfigurationPropertyName::of(&element_name).ok()?;
            let Some(property) = source.get(&n).ok().flatten() else {
                break;
            };
            let value = resolver.resolve_placeholders(&property.value).ok()?;
            match convert::character(&value, convert::CHARACTER) {
                Err(e) => {
                    return Some(bind_exception(
                        &element_name,
                        convert::CHARACTER,
                        Some(property),
                        e,
                    ));
                }
                Ok(None) => break,
                Ok(Some(_)) => {
                    supplied = true;
                    let uniform = n.last_element(Form::Uniform);
                    known.retain(|k| *k != uniform);
                }
            }
        }
        // `assertNoUnboundChildren`
        if !known.is_empty() {
            let mut unbound: Vec<ConfigurationProperty> = source
                .names()
                .iter()
                .filter(|n| {
                    root.is_ancestor_of(n) && {
                        let chopped = n.chop(root.len() + 1);
                        chopped.is_last_element_indexed()
                            && known.contains(&chopped.last_element(Form::Uniform))
                    }
                })
                .filter_map(|n| source.get(n).ok().flatten())
                .collect();
            unbound.sort_by(|a, b| a.name.cmp(&b.name));
            unbound.dedup_by(|a, b| a.name == b.name);
            if !unbound.is_empty() {
                return Some(BindException {
                    name: name.to_owned(),
                    target: BindTarget {
                        ty: convert::CHARACTER_LIST.to_owned(),
                        supplied: true,
                    },
                    property: None,
                    cause: BindCause::Unbound(unbound),
                });
            }
        }
        if supplied {
            return None;
        }
    }
    None
}

/// `Map<Locale, Charset>`: each entry's value, in the order the binder binds the entries.
fn charset_map_failure(resolver: &PropertySources, name: &str) -> Option<BindException> {
    let encoding_prefix = name.rsplit_once('.').map(|(p, _)| p)?;
    let encoding = Binder::new(resolver)
        .bind_bean(
            encoding_prefix,
            &server_properties::ENCODING,
            Handler::ConfigurationProperties,
        )
        .ok()
        .flatten()?;
    let Some(Bound::Map(entries)) = encoding.get("mapping") else {
        return None;
    };
    for (key, value) in entries {
        let Bound::Value(Converted::String(text)) = value else {
            continue;
        };
        if let Err(e) = convert::charset(&JavaValue::String(text.clone())) {
            let entry = format!("{name}.{key}");
            return Some(bind_exception(
                &entry,
                convert::CHARSET,
                find(resolver, &entry),
                e,
            ));
        }
    }
    None
}

/// F-17: `environment.getProperty("server.port", Integer.class)` as the management-port
/// condition reads it; a value that does not convert throws
/// `InvalidConfigurationPropertyValueException`, analysed by
/// `InvalidConfigurationPropertyValueFailureAnalyzer` (server.start.002).
fn port_condition(
    sources: &[Arc<PropertySource>],
    resolver: &PropertySources,
) -> Option<FailureAnalysis> {
    const NAME: &str = "server.port";
    let main = find(resolver, NAME)?;
    let value = match &main.value {
        JavaValue::String(text) => {
            JavaValue::String(resolver.resolve_required_placeholders(text).ok()?)
        }
        other => other.clone(),
    };
    match config_convert::convert(&value, &JavaType::Integer) {
        Err(ConversionError::Failed { target, .. }) => Some(invalid_value(
            sources,
            NAME,
            &main,
            &format!("Failed to convert to type {target}"),
        )),
        _ => None,
    }
}

/// `PropertySourceOrigin.getOrigin()` of an origin: `None` when the source has no origin of
/// its own.
fn own_origin(origin: &Origin) -> Option<Origin> {
    match origin {
        Origin::PropertySource { .. } => None,
        other => Some(other.clone()),
    }
}

/// `InvalidConfigurationPropertyValueFailureAnalyzer.analyze`: the value and origin of the
/// property as the environment's attached source finds it, then each other source that holds
/// the name with an origin not seen yet.
fn invalid_value(
    sources: &[Arc<PropertySource>],
    name: &str,
    main: &ConfigurationProperty,
    reason: &str,
) -> FailureAnalysis {
    let mut seen = vec![own_origin(&main.origin)];
    let mut others = Vec::new();
    for source in sources {
        if !source.contains_property(name) {
            continue;
        }
        let origin = own_origin(&source.origin(name));
        if seen.contains(&origin) {
            continue;
        }
        seen.push(origin.clone());
        let value = source
            .get_property(name)
            .map(JavaValue::to_java_string)
            .unwrap_or_else(|| "null".to_owned());
        others.push((source.name().to_owned(), value, origin));
    }
    let mut description = format!(
        "Invalid value '{}' for configuration property '{name}' (originating from '{}'). Validation failed for the following reason:\n\n{reason}",
        main.value.to_java_string(),
        main.origin
    );
    if !others.is_empty() {
        description.push_str(&format!(
            "\n\nAdditionally, this property is also set in the following property {}:\n\n",
            if others.len() > 1 {
                "sources"
            } else {
                "source"
            }
        ));
        for (source, value, origin) in others {
            description.push_str(&format!("\t- In '{source}' with the value '{value}'"));
            if let Some(origin) = origin {
                description.push_str(&format!(" (originating from '{origin}')"));
            }
            description.push_str(".\n");
        }
    }
    FailureAnalysis {
        description,
        action: "Review the value of the property with the provided reason.".to_owned(),
    }
}

/// Test support for other modules: `server.*` bound from properties.
#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;

    /// `server.*` bound from one source holding `pairs`.
    pub(crate) fn server_settings(pairs: &[(&str, &str)]) -> ServerSettings {
        let source = PropertySource::strings(
            "test",
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        );
        bind_server(&PropertySources::new(&[Arc::new(source)])).expect("server.* binds")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: server.start.005
    #[test]
    fn the_context_path_is_cleaned_as_set_context_path_cleans_it() {
        assert_eq!(clean_context_path(""), None);
        assert_eq!(clean_context_path("/").as_deref(), Some(""));
        assert_eq!(clean_context_path("/x/").as_deref(), Some("/x"));
        assert_eq!(clean_context_path(" /x ").as_deref(), Some("/x"));
        assert_eq!(clean_context_path("//").as_deref(), Some("/"));
        assert_eq!(clean_context_path("/x//").as_deref(), Some("/x/"));
        assert_eq!(clean_context_path("  ").as_deref(), Some(""));
    }

    // covers: server.start.006
    #[test]
    fn the_bind_order_visits_parents_before_their_properties() {
        let order = bind_order(&SERVER_PROPERTIES, "server");
        assert_eq!(order[0], "server.address");
        let at = |n: &str| position(&order, n);
        assert!(at("server.address") < at("server.max-http-request-header-size"));
        assert!(at("server.tomcat") < at("server.tomcat.threads.max"));
        assert!(at("server.tomcat.threads.max") < at("server.tomcat.uri-encoding"));
        assert_eq!(
            at("server.tomcat.relaxed-path-chars[0]"),
            at("server.tomcat.relaxed-path-chars")
        );
        assert_eq!(at("server.no-such-key"), usize::MAX);
    }
}
