// Derived from hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java
// (`restfulServer`, `loggingInterceptor`, `registerCustomInterceptors`, `registerCustomProviders`)
// and .../starter/validation/VersionedUrlFallbackConfig.java at
// 377e6eba316920082e6a90551b488e4599a71eb8; from
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/LoggingInterceptor.java
// (`setLoggerName`, `setMessageFormat`, `setErrorMessageFormat`) and
// .../rest/server/HardcodedServerAddressStrategy.java (the constructor's `Validate.notBlank`) at
// 7ab4c7c7c49281496faa1b3c2498a652457669ae; from
// spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/SpringApplication.java
// (`load`), .../boot/BeanDefinitionLoader.java (`load(CharSequence)`),
// .../boot/web/servlet/server/AbstractServletWebServerFactory.java (`checkContextPath`),
// .../boot/web/server/WebServerSslBundle.java (`get`, `createKeyStore`, `createTrustStore`),
// .../boot/web/reactive/context/ReactiveWebServerApplicationContext.java (`onRefresh`),
// .../boot/diagnostics/analyzer/BeanCurrentlyInCreationFailureAnalyzer.java,
// .../boot/web/context/MissingWebServerFactoryBeanFailureAnalyzer.java and
// spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/diagnostics/analyzer/NoSuchBeanDefinitionFailureAnalyzer.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2014-present University Health Network and 2012-present the original
// author or authors, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: no bean is created; each failure HAPI 8.12.0's `Application`
// reports while it creates its beans is a function of the effective configuration and gates
// that renders the recorded failure.

//! The start-up failures of HAPI's bean creation and Frevo's own refusals (design.md section
//! 5, steps 4 to 6; server.start.005, .008, .011-.019, .024, .025).
//!
//! Each function returns the failure HAPI's record holds for a configuration, or `None` when
//! that check passes. The order in which they are called is [`super::start`]'s
//! (server.start.020).

use frevo_config::binder::{BeanValue, Bound};
use frevo_config::config::app as keys;
use frevo_config::config_data::FailureAnalysis;
use frevo_config::convert::Converted;
use frevo_config::exception::JavaException;
use frevo_config::failure::{CONTEXT_LOGGER, Failure};
use frevo_config::placeholder::PropertySources;
use frevo_config::startup::{FhirVersion, Gates};

use super::report::{self, Lines};
use super::{REACTIVE_CONTEXT_LOGGER, ServerSettings, find};

/// `org.springframework.context.annotation.AnnotationConfigApplicationContext`, abbreviated,
/// the context of `web-application-type: none` (server.start.008, .025).
pub const PLAIN_CONTEXT_LOGGER: &str = "s.c.a.AnnotationConfigApplicationContext";

const UNABLE_TO_START: &str =
    "org.springframework.context.ApplicationContextException: Unable to start web server";
const APPLICATION_CONTEXT_EXCEPTION: &str =
    "org.springframework.context.ApplicationContextException";
const WEB_SERVER_EXCEPTION: &str = "org.springframework.boot.web.server.WebServerException";
const UNSATISFIED: &str = "org.springframework.beans.factory.UnsatisfiedDependencyException";
const BEAN_CREATION: &str = "org.springframework.beans.factory.BeanCreationException";
const BEAN_INSTANTIATION: &str = "org.springframework.beans.BeanInstantiationException";
const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";
const STARTER_JPA_CONFIG: &str =
    "class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]";
const SERVLET_REGISTRATION: &str = "Error creating bean with name 'hapiServletRegistration' defined in ca.uhn.fhir.jpa.starter.Application: Unsatisfied dependency expressed through method 'hapiServletRegistration' parameter 0: ";

/// `SpringApplication.load`: each `spring.main.sources` entry is loaded as a class, a
/// resource or a package; Frevo has no class path, so the first entry fails
/// (server.start.024, `DEV-0042`).
///
/// The empty name is not a class, and is the class path's root as a resource, which
/// `BeanDefinitionLoader.load(CharSequence)` hands to the XML reader: its parse fails
/// (server.start.026, record `server.start.026-i`).
pub fn sources(lines: &Lines, sources: &[String]) -> Option<Failure> {
    let first = sources.first()?;
    if first.is_empty() {
        return Some(lines.context(report::run_failed(
            &JavaException::new(
                "org.springframework.beans.factory.xml.XmlBeanDefinitionStoreException",
                "Line 1 in XML document from class path resource [] is invalid",
            )
            .caused_by(JavaException {
                // `SAXParseException.toString()`, which has no `: ` before its message
                class: "org.xml.sax.SAXParseException; lineNumber: 1; columnNumber: 1; Content is not allowed in prolog.".to_owned(),
                message: None,
                cause: None,
            }),
        )));
    }
    Some(lines.context(report::run_failed(&JavaException::new(
        ILLEGAL_ARGUMENT,
        format!("Invalid source '{first}'"),
    ))))
}

/// `web-application-type: none`: the plain context's first unsatisfied dependency
/// (server.start.008, .025): `VersionedUrlFallbackConfig`'s `ValidationSupportChain` when a
/// version gate is on, `entityManagerFactory`'s `FhirContext` when none is.
pub fn none(lines: &Lines, gates: &Gates) -> Failure {
    let (exception, analysis) = if gates.fhir_any {
        (
            "org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'versionedUrlFallbackConfig' defined in URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/validation/VersionedUrlFallbackConfig.class]: Unsatisfied dependency expressed through constructor parameter 1: No qualifying bean of type 'org.hl7.fhir.common.hapi.validation.support.ValidationSupportChain' available: expected at least 1 bean which qualifies as autowire candidate. Dependency annotations: {}",
            missing_bean(
                "Parameter 1 of constructor in ca.uhn.fhir.jpa.starter.validation.VersionedUrlFallbackConfig",
                "org.hl7.fhir.common.hapi.validation.support.ValidationSupportChain",
            ),
        )
    } else {
        (
            "org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'entityManagerFactory' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Unsatisfied dependency expressed through method 'entityManagerFactory' parameter 4: No qualifying bean of type 'ca.uhn.fhir.context.FhirContext' available: expected at least 1 bean which qualifies as autowire candidate. Dependency annotations: {}",
            missing_bean(
                "Parameter 4 of method entityManagerFactory in ca.uhn.fhir.jpa.starter.common.StarterJpaConfig",
                "ca.uhn.fhir.context.FhirContext",
            ),
        )
    };
    lines.refresh(PLAIN_CONTEXT_LOGGER, exception, report::analysis(&analysis))
}

/// `web-application-type: reactive`: `ReactiveWebServerApplicationContext.onRefresh` finds no
/// `ReactiveWebServerFactory`, analysed by `MissingWebServerFactoryBeanFailureAnalyzer`
/// (server.start.008).
pub fn reactive(lines: &Lines) -> Failure {
    lines.refresh(
        REACTIVE_CONTEXT_LOGGER,
        "org.springframework.context.ApplicationContextException: Unable to start reactive web server",
        report::analysis(&FailureAnalysis {
            description: "Web application could not be started as there was no org.springframework.boot.web.reactive.server.ReactiveWebServerFactory bean defined in the context.".to_owned(),
            action: "Check your application's dependencies for a supported reactive web server.\nCheck the configured web application type.".to_owned(),
        }),
    )
}

/// `AbstractServletWebServerFactory.checkContextPath` on the cleaned context path, while
/// `tomcatServletWebServerFactory` is created (server.start.005).
pub fn context_path(lines: &Lines, server: &ServerSettings) -> Option<Failure> {
    let path = server.context_path()?;
    let message = if path.is_empty() {
        return None;
    } else if path == "/" {
        "Root ContextPath must be specified using an empty string"
    } else if !path.starts_with('/') || path.ends_with('/') {
        "ContextPath must start with '/' and not end with '/'"
    } else {
        return None;
    };
    let chain = JavaException::new(APPLICATION_CONTEXT_EXCEPTION, "Unable to start web server")
        .caused_by(
            JavaException::new(
                BEAN_CREATION,
                format!(
                    "Error creating bean with name 'tomcatServletWebServerFactory' defined in class path resource [org/springframework/boot/autoconfigure/web/servlet/ServletWebServerFactoryConfiguration$EmbeddedTomcat.class]: {message}"
                ),
            )
            .caused_by(JavaException::new(ILLEGAL_ARGUMENT, message)),
        );
    Some(lines.refresh(CONTEXT_LOGGER, UNABLE_TO_START, report::run_failed(&chain)))
}

/// The wiring failures of the `restfulServer` bean, in the order its creation meets them
/// (server.start.020): no version gate (F-18, .016), the bean cycle (F-20, .015), the logging
/// interceptor (F-3, .018, .019), an origin pattern Java refuses (server.cors.008), a blank
/// `server_address` (server.start.026), the
/// interceptor classes (F-1, .012) and the provider classes (.013).
pub fn restful_server(
    lines: &Lines,
    gates: &Gates,
    allow_circular_references: bool,
    app: Option<&BeanValue>,
) -> Option<Failure> {
    if !gates.fhir_any {
        return Some(lines.refresh(
            CONTEXT_LOGGER,
            UNABLE_TO_START,
            report::analysis(&missing_bean(
                "Parameter 0 of method restfulServer in ca.uhn.fhir.jpa.starter.common.StarterJpaConfig",
                "ca.uhn.fhir.context.FhirContext",
            )),
        ));
    }
    if !allow_circular_references {
        let suffix = version(gates).and_then(FhirVersion::class_suffix)?;
        return Some(lines.refresh(
            CONTEXT_LOGGER,
            UNABLE_TO_START,
            report::analysis(&cycle(suffix)),
        ));
    }
    let app = app?;
    if let Some(message) = logger(app) {
        return Some(lines.refresh(
            CONTEXT_LOGGER,
            UNABLE_TO_START,
            report::run_failed(&logger_chain(message)),
        ));
    }
    // `corsInterceptor` (parameter 15), with gate `cors` on: an origin pattern Java's
    // `Pattern.compile` refuses (server.cors.008, record `server.cors.008-d`).
    if gates.cors {
        if let Some(message) = crate::cors::Cors::from_app(Some(app))
            .as_ref()
            .and_then(crate::cors::Cors::pattern_syntax_error)
        {
            return Some(lines.refresh(
                CONTEXT_LOGGER,
                UNABLE_TO_START,
                report::run_failed(&cors_chain(message)),
            ));
        }
    }
    // `new HardcodedServerAddressStrategy(serverAddress)` for an address that is not null or
    // empty: `Validate.notBlank` (`StarterJpaConfig.java:445-447`,
    // `HardcodedServerAddressStrategy.java:37-39`; record `server.start.026-a`).
    if app
        .read(keys::SERVER_ADDRESS)
        .is_some_and(|a| !a.is_empty() && a.chars().all(java_whitespace))
    {
        let message = "theValue must not be null or empty";
        return Some(lines.refresh(
            CONTEXT_LOGGER,
            UNABLE_TO_START,
            report::run_failed(&factory_chain(
                message,
                JavaException::new(ILLEGAL_ARGUMENT, message),
            )),
        ));
    }
    for (property, kind) in [
        ("custom-interceptor-classes", "Interceptor"),
        ("custom-provider-classes", "Provider"),
    ] {
        if let Some(class) = strings(app.get(property)).into_iter().next() {
            return Some(lines.refresh(
                CONTEXT_LOGGER,
                UNABLE_TO_START,
                report::run_failed(&class_chain(kind, &class)),
            ));
        }
    }
    None
}

/// The version gate that is on, in `FhirVersionEnum` order.
fn version(gates: &Gates) -> Option<FhirVersion> {
    [
        (gates.fhir_dstu2, FhirVersion::Dstu2),
        (gates.fhir_dstu3, FhirVersion::Dstu3),
        (gates.fhir_r4, FhirVersion::R4),
        (gates.fhir_r4b, FhirVersion::R4B),
        (gates.fhir_r5, FhirVersion::R5),
    ]
    .into_iter()
    .find_map(|(on, v)| on.then_some(v))
}

/// `NoSuchBeanDefinitionFailureAnalyzer`'s analysis of a required bean of `ty` that could not
/// be found by `what`.
fn missing_bean(what: &str, ty: &str) -> FailureAnalysis {
    FailureAnalysis {
        description: format!("{what} required a bean of type '{ty}' that could not be found.\n"),
        action: format!("Consider defining a bean of type '{ty}' in your configuration."),
    }
}

/// `BeanCurrentlyInCreationFailureAnalyzer`'s analysis of the starter's bean cycle, through
/// `mySystemDao<V>` (server.start.015).
fn cycle(suffix: &str) -> FailureAnalysis {
    FailureAnalysis {
        description: format!(
            "The dependencies of some of the beans in the application context form a cycle:\n\
             \n   hapiServletRegistration defined in ca.uhn.fhir.jpa.starter.Application\
             \n      \u{2193}\
             \n   restfulServer defined in {STARTER_JPA_CONFIG}\
             \n      \u{2193}\
             \n   mySystemDao{suffix} (field protected ca.uhn.fhir.rest.server.util.ISearchParamRegistry ca.uhn.fhir.jpa.dao.BaseStorageDao.mySearchParamRegistry)\
             \n\u{250c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}\
             \n|  searchParamRegistry (field private ca.uhn.fhir.jpa.cache.IResourceChangeListenerRegistry ca.uhn.fhir.jpa.searchparam.registry.SearchParamRegistryImpl.myResourceChangeListenerRegistry)\
             \n\u{2191}     \u{2193}\
             \n|  resourceChangeListenerRegistry defined in class path resource [ca/uhn/fhir/jpa/searchparam/config/SearchParamConfig.class]\
             \n\u{2191}     \u{2193}\
             \n|  inMemoryResourceMatcher (field ca.uhn.fhir.rest.server.util.ISearchParamRegistry ca.uhn.fhir.jpa.searchparam.matcher.InMemoryResourceMatcher.mySearchParamRegistry)\
             \n\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}\n"
        ),
        action: "Relying upon circular references is discouraged and they are prohibited by default. Update your application to remove the dependency cycle between beans. As a last resort, it may be possible to break the cycle automatically by setting spring.main.allow-circular-references to true.".to_owned(),
    }
}

/// `StarterJpaConfig.loggingInterceptor`: `setLoggerName`, `setMessageFormat` and
/// `setErrorMessageFormat` each `Validate.notBlank` their value (server.start.018, .019).
fn logger(app: &BeanValue) -> Option<&'static str> {
    let logger = app.get("logger").and_then(Bound::as_bean)?;
    let blank = |name: &str| match logger.get(name) {
        Some(Bound::Value(Converted::String(s))) => s.chars().all(java_whitespace),
        Some(Bound::Value(_)) | Some(Bound::Map(_)) | Some(Bound::Bean(_)) => false,
        Some(Bound::Null) | None => true,
    };
    if blank("name") {
        Some("Logger name can not be null/empty")
    } else if blank("format") || blank("error-format") {
        Some("Message format can not be null/empty")
    } else {
        None
    }
}

/// `Character.isWhitespace`: a Unicode space, line or paragraph separator other than the
/// non-breaking ones, or one of the ASCII controls `\t`, `\n`, `\u000B`, `\f`, `\r`,
/// `\u001C` to `\u001F`.
fn java_whitespace(c: char) -> bool {
    match c {
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | '\u{001C}'..='\u{001F}' => true,
        '\u{00A0}' | '\u{2007}' | '\u{202F}' => false,
        ' '
        | '\u{1680}'
        | '\u{2000}'..='\u{200A}'
        | '\u{2028}'
        | '\u{2029}'
        | '\u{205F}'
        | '\u{3000}' => true,
        _ => false,
    }
}

fn logger_chain(message: &str) -> JavaException {
    dependency_chain(
        12,
        "loggingInterceptor",
        "ca.uhn.fhir.rest.server.interceptor.LoggingInterceptor",
        message,
        JavaException::new(ILLEGAL_ARGUMENT, message),
    )
}

/// `corsInterceptor`'s factory method failing with the `PatternSyntaxException` of an origin
/// pattern (server.cors.008).
fn cors_chain(message: &str) -> JavaException {
    dependency_chain(
        15,
        "corsInterceptor",
        "ca.uhn.fhir.rest.server.interceptor.CorsInterceptor",
        message,
        JavaException::new("java.util.regex.PatternSyntaxException", message),
    )
}

/// The `restfulServer` bean failing on its dependency `bean` (method parameter `parameter`),
/// whose factory method threw `cause` with `message`.
fn dependency_chain(
    parameter: u32,
    bean: &str,
    class: &str,
    message: &str,
    cause: JavaException,
) -> JavaException {
    let creating = format!(
        "Error creating bean with name '{bean}' defined in {STARTER_JPA_CONFIG}: Failed to instantiate [{class}]: Factory method '{bean}' threw exception with message: {message}"
    );
    let restful = format!(
        "Error creating bean with name 'restfulServer' defined in {STARTER_JPA_CONFIG}: Unsatisfied dependency expressed through method 'restfulServer' parameter {parameter}: {creating}"
    );
    servlet_chain(
        &restful,
        JavaException::new(UNSATISFIED, restful.clone()).caused_by(
            JavaException::new(BEAN_CREATION, creating).caused_by(
                JavaException::new(
                    BEAN_INSTANTIATION,
                    format!(
                        "Failed to instantiate [{class}]: Factory method '{bean}' threw exception with message: {message}"
                    ),
                )
                .caused_by(cause),
            ),
        ),
    )
}

/// `registerCustomInterceptors` or `registerCustomProviders`: `Class.forName` of the first
/// entry fails (server.start.012, .013; `DEV-0042`).
fn class_chain(kind: &str, class: &str) -> JavaException {
    let message = format!("{kind} class was not found on classpath: {class}");
    factory_chain(
        &message,
        JavaException::new(
            "ca.uhn.fhir.context.ConfigurationException",
            message.clone(),
        )
        .caused_by(JavaException::new(
            "java.lang.ClassNotFoundException",
            class,
        )),
    )
}

/// The `restfulServer` factory method throwing `cause`, whose message is `message`, while
/// `hapiServletRegistration` is created.
fn factory_chain(message: &str, cause: JavaException) -> JavaException {
    let instantiate = format!(
        "Failed to instantiate [ca.uhn.fhir.rest.server.RestfulServer]: Factory method 'restfulServer' threw exception with message: {message}"
    );
    let restful = format!(
        "Error creating bean with name 'restfulServer' defined in {STARTER_JPA_CONFIG}: {instantiate}"
    );
    servlet_chain(
        &restful,
        JavaException::new(BEAN_CREATION, restful.clone())
            .caused_by(JavaException::new(BEAN_INSTANTIATION, instantiate).caused_by(cause)),
    )
}

/// The embedded Tomcat's start failing while `hapiServletRegistration` is created.
fn servlet_chain(restful: &str, cause: JavaException) -> JavaException {
    JavaException::new(APPLICATION_CONTEXT_EXCEPTION, "Unable to start web server").caused_by(
        JavaException::new(WEB_SERVER_EXCEPTION, "Unable to start embedded Tomcat").caused_by(
            JavaException::new(UNSATISFIED, format!("{SERVLET_REGISTRATION}{restful}"))
                .caused_by(cause),
        ),
    )
}

/// The elements of a bound `List<String>`, a `null` element as the empty string.
fn strings(bound: Option<&Bound>) -> Vec<String> {
    match bound {
        Some(Bound::Value(Converted::List(items) | Converted::Set(items))) => items
            .iter()
            .map(|i| match i {
                Some(Converted::String(s)) => s.clone(),
                _ => String::new(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A version HAPI serves and this build does not (server.start.017, `DEV-0041`): the
/// failure-analysis form with no `WARN` or `INFO` line.
pub fn unsupported_version(lines: &Lines, gates: &Gates) -> Option<Failure> {
    let name = match version(gates)? {
        FhirVersion::R4 => return None,
        FhirVersion::Dstu2 | FhirVersion::Dstu2Hl7Org | FhirVersion::Dstu2_1 => "DSTU2",
        FhirVersion::Dstu3 => "DSTU3",
        FhirVersion::R4B => "R4B",
        FhirVersion::R5 => "R5",
    };
    Some(lines.refusal(report::analysis(&FailureAnalysis {
        description: format!(
            "The FHIR version selected by hapi.fhir.fhir_version is {name}; this build of Frevo serves R4 only."
        ),
        action: format!(
            "Set hapi.fhir.fhir_version to R4, or use a build of Frevo that serves {name}."
        ),
    })))
}

/// Whether the bound `server.ssl` names an SSL bundle or holds key or trust material, as
/// `WebServerSslBundle.get` and `createKeyStore`/`createTrustStore` look for it: a PEM
/// certificate (with or without its private key: server.start.011 refuses either), a key store (or a `PKCS11` key store type), a trust
/// certificate, a trust store (or a `PKCS11` trust store type).
fn ssl_material(server: &BeanValue) -> bool {
    let Some(ssl) = server.get("ssl").and_then(Bound::as_bean) else {
        return false;
    };
    let text = |name: &str| match ssl.get(name) {
        Some(Bound::Value(Converted::String(s))) => Some(s.as_str()),
        _ => None,
    };
    text("bundle").is_some_and(|b| b.chars().any(|c| !c.is_whitespace()))
        || text("certificate").is_some()
        || text("key-store").is_some()
        || text("key-store-type") == Some("PKCS11")
        || text("trust-certificate").is_some()
        || text("trust-store").is_some()
        || text("trust-store-type") == Some("PKCS11")
}

/// Transport settings this build does not implement (server.start.011, `DEV-0044`): the first
/// of `server.ssl.*` (SSL on: `enabled`, else a key store or a certificate),
/// `server.http2.enabled`, `server.compression.enabled`, `server.forward-headers-strategy:
/// framework` and `server.max-http-request-header-size` bound to a value other than Spring
/// Boot's default.
pub fn transport(
    lines: &Lines,
    resolver: &PropertySources,
    server: &ServerSettings,
) -> Option<Failure> {
    let bean = server.bean();
    let enabled = |name: &str| {
        matches!(
            bean.get(name)
                .and_then(Bound::as_bean)
                .and_then(|b| b.get("enabled")),
            Some(Bound::Value(Converted::Boolean(true)))
        )
    };
    if enabled("ssl") && !ssl_material(bean) {
        // `WebServerSslBundle.WebServerSslStoreBundle`: `Ssl.isEnabled` with neither key nor
        // trust material, while `TomcatServletWebServerFactory.customizeSsl` configures the
        // connector (record `server.start.011-c`, `server.ssl.protocol: TLS` alone).
        let chain = JavaException::new(APPLICATION_CONTEXT_EXCEPTION, "Unable to start web server")
            .caused_by(JavaException::new(
                "java.lang.IllegalStateException",
                "SSL is enabled but no trust material is configured for the default host",
            ));
        return Some(lines.refresh(CONTEXT_LOGGER, UNABLE_TO_START, report::run_failed(&chain)));
    }
    let mut candidates: Vec<&str> = Vec::new();
    if enabled("ssl") {
        candidates.extend([
            "server.ssl.enabled",
            "server.ssl.key-store",
            "server.ssl.certificate",
        ]);
    }
    if enabled("http2") {
        candidates.push("server.http2.enabled");
    }
    if enabled("compression") {
        candidates.push("server.compression.enabled");
    }
    if matches!(
        bean.get("forward-headers-strategy"),
        Some(Bound::Value(Converted::Enum("FRAMEWORK")))
    ) {
        candidates.push("server.forward-headers-strategy");
    }
    let header_size = find(resolver, "server.max-http-request-header-size")
        .and_then(|p| resolver.resolve_placeholders(&p.value).ok())
        .and_then(|v| super::convert::data_size(&v).ok().flatten());
    if header_size.is_some_and(|bytes| bytes != 8 * 1024) {
        candidates.push("server.max-http-request-header-size");
    }
    let (name, value) = candidates.into_iter().find_map(|name| {
        let property = find(resolver, name)?;
        let value = resolver
            .resolve_placeholders(&property.value)
            .map_or_else(|_| property.value.to_java_string(), |v| v.to_java_string());
        Some((name, value))
    })?;
    Some(lines.refusal(report::analysis(&FailureAnalysis {
        description: format!(
            "The configuration property '{name}' is set to '{value}', which this build of Frevo does not implement."
        ),
        action: "Remove the property, or use a build of Frevo that implements it.".to_owned(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: server.start.018
    #[test]
    fn java_whitespace_is_character_is_whitespace() {
        assert!(java_whitespace(' '));
        assert!(java_whitespace('\t'));
        assert!(java_whitespace('\u{001F}'));
        assert!(java_whitespace('\u{2003}'));
        assert!(!java_whitespace('\u{00A0}'));
        assert!(!java_whitespace('\u{202F}'));
        assert!(!java_whitespace('x'));
    }

    // covers: server.start.015
    #[test]
    fn the_cycle_names_the_version_suffix() {
        let a = cycle("Dstu3");
        assert!(a.description.contains("   mySystemDaoDstu3 (field "));
        assert!(a.description.ends_with("\u{2518}\n"));
    }

    // covers: server.start.017
    #[test]
    fn r4_is_not_refused() {
        let lines = Lines {
            pid: 1,
            application: String::new(),
        };
        let gates = Gates {
            fhir_r4: true,
            fhir_any: true,
            ..Gates::default()
        };
        assert!(unsupported_version(&lines, &gates).is_none());
        let gates = Gates {
            fhir_r5: true,
            fhir_any: true,
            ..Gates::default()
        };
        assert!(unsupported_version(&lines, &gates).is_some());
    }
}
