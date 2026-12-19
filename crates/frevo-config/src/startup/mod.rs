// Derived from hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/{Application,AppProperties}.java,
// .../starter/annotations/{OnCorsPresent,OnImplementationGuidesPresent,OnEitherVersion}.java,
// .../starter/cdshooks/{CdsHooksConfigCondition,StarterCdsHooksConfig}.java,
// .../starter/common/{FhirServerConfigCommon,FhirServerConfigDstu2,FhirServerConfigDstu3,FhirServerConfigR4,FhirServerConfigR4B,FhirServerConfigR5,FhirTesterConfig,FhirTesterConfigCondition,OnPartitionModeEnabled,PartitionModeConfigurer,StarterJpaConfig}.java,
// .../starter/common/validation/{OnRemoteTerminologyPresent,RepositoryValidationInterceptorFactoryDstu3,RepositoryValidationInterceptorFactoryR4,RepositoryValidationInterceptorFactoryR4B,RepositoryValidationInterceptorFactoryR5}.java,
// .../starter/cr/{CrConfigCondition,CrCommonConfig,StarterCrDstu3Config,StarterCrR4Config}.java,
// .../starter/elastic/{ElasticConfigCondition,ElasticsearchBootSvcImpl,ElasticsearchConfig}.java,
// .../starter/ig/{ImplementationGuideR4OperationProvider,ImplementationGuideR5OperationProvider}.java,
// .../starter/{ips/StarterIpsConfig,mcp/McpServerConfig,mdm/MdmConfig,terminology/TerminologyConfig}.java,
// .../starter/web/{CustomContentFilesConfigurer,WebAppFilesConfigurer}.java and
// .../starter/util/EnvironmentHelper.java at 377e6eba316920082e6a90551b488e4599a71eb8; from
// hapi-fhir/hapi-fhir-jpa/src/main/java/ca/uhn/fhir/jpa/sched/BaseSchedulerServiceImpl.java
// (`isSchedulingDisabledForUnitTests`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae; from
// spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/condition/SpringBootCondition.java
// (`matches`) and .../autoconfigure/logging/ConditionEvaluationReportLogger.java at
// 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4; and from
// spring-framework/spring-context/src/main/java/org/springframework/context/annotation/{ClassPathScanningCandidateComponentProvider,ComponentScanAnnotationParser,ConfigurationClassParser,ConditionEvaluator}.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2014-present University Health Network and 2002-present the original
// author or authors, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the component scan, the configuration-class processing and
// the bean creation are reduced to the configuration reads and binds they make, in HAPI's
// order, with the exceptions HAPI's real `Application` reports for each; nothing is started.

//! The named reads and the gates (design.md section 6; config.read.001-.008,
//! config.gate.001-.024, config.placeholder.011).
//!
//! [`start`] does what HAPI's startup does with the configuration once the environment is
//! prepared, in HAPI's order, and fails where HAPI fails first:
//!
//! 1. **The component scan** of `ca.uhn.fhir.jpa.starter`, one candidate class at a time in
//!    the order of the war's `WEB-INF/classes` (by path), each with its class-level
//!    conditions in Spring's order (`@ConditionalOnProperty` before the starter's own, then
//!    declaration order, stopping at the first that does not match). A condition that
//!    throws fails the scan with `Failed to read candidate component class: URL [...]`, the
//!    cause wrapped in `Error processing condition on <class>` when the condition is a
//!    Spring Boot condition (config.placeholder.011). The scan reads
//!    `hapi.fhir.cdshooks.enabled` and `hapi.fhir.cr.enabled` strictly, then
//!    `hapi.fhir.fhir_version` (a `NullPointerException` when absent, config.gate.005),
//!    binds `AppProperties` (`common/PartitionModeConfigurer`), binds
//!    `ElasticsearchProperties` (`elastic/ElasticsearchBootSvcImpl`), and reads the
//!    `@ConditionalOnProperty` keys strictly (config.read.007).
//! 2. **The configuration classes**: `StarterJpaConfig`'s
//!    `@ComponentScan("${hapi.fhir.custom-bean-packages:}")`, resolved leniently and then
//!    each base package strictly, inside the import of `FhirServerConfig<V>`.
//! 3. **The bean registration conditions** of `FhirServerConfigCommon`'s binary storage
//!    beans.
//! 4. **The eight properties beans**, which fail with `ConfigurationPropertiesBindException`.
//! 5. **The scheduler service**, which reads `scheduling_disabled` strictly once the web
//!    server starts; with every version gate off it does not start, and the key is not
//!    read (config.read.010).
//!
//! Then the thirteen reads are reported as `Environment.getProperty` gives them, and the
//! twenty-five gates as the starter's predicates decide them ([`conditions`]). Every
//! condition reads its key again, as HAPI's do (config.read.009). A failure
//! records whether a Spring Boot condition had been evaluated before it, which decides
//! whether HAPI logs the condition-evaluation report's `INFO` line (config.error.008).

pub mod conditions;

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use crate::binder::{self, BeanBindFailure, BeanValue, BindError, Bound, BoundProperties, Handler};
use crate::exception::JavaException;
use crate::placeholder::{PlaceholderError, PropertySources};
use crate::sources::mapped::AmbiguousPropertyError;

pub use conditions::FhirVersion;
use conditions::{
    any_name_starts_with, for_version_string, java_upper_case, parse_boolean, property_matches,
};

/// `hapi.fhir.fhir_version`.
pub const FHIR_VERSION: &str = "hapi.fhir.fhir_version";
/// `hapi.fhir.cr.enabled`.
pub const CR_ENABLED: &str = "hapi.fhir.cr.enabled";
/// `hapi.fhir.cdshooks.enabled`.
pub const CDSHOOKS_ENABLED: &str = "hapi.fhir.cdshooks.enabled";
/// `hapi.fhir.mdm_enabled`.
pub const MDM_ENABLED: &str = "hapi.fhir.mdm_enabled";
/// `hapi.fhir.ips_enabled`.
pub const IPS_ENABLED: &str = "hapi.fhir.ips_enabled";
/// `hapi.fhir.ig_runtime_upload_enabled`.
pub const IG_RUNTIME_UPLOAD_ENABLED: &str = "hapi.fhir.ig_runtime_upload_enabled";
/// `hapi.fhir.binary_storage_mode`.
pub const BINARY_STORAGE_MODE: &str = "hapi.fhir.binary_storage_mode";
/// `hapi.fhir.custom_content_path`.
pub const CUSTOM_CONTENT_PATH: &str = "hapi.fhir.custom_content_path";
/// `hapi.fhir.app_content_path`.
pub const APP_CONTENT_PATH: &str = "hapi.fhir.app_content_path";
/// `hapi.fhir.enable_repository_validating_interceptor`.
pub const ENABLE_REPOSITORY_VALIDATING_INTERCEPTOR: &str =
    "hapi.fhir.enable_repository_validating_interceptor";
/// `hapi.fhir.custom-bean-packages`.
pub const CUSTOM_BEAN_PACKAGES: &str = "hapi.fhir.custom-bean-packages";
/// `spring.ai.mcp.server.enabled`.
pub const MCP_SERVER_ENABLED: &str = "spring.ai.mcp.server.enabled";
/// `scheduling_disabled` (`BaseSchedulerServiceImpl.SCHEDULING_DISABLED`).
pub const SCHEDULING_DISABLED: &str = "scheduling_disabled";

/// The thirteen keys read by name, in the document's order (config.read.001).
pub const READS: [&str; 13] = [
    FHIR_VERSION,
    CR_ENABLED,
    CDSHOOKS_ENABLED,
    MDM_ENABLED,
    IPS_ENABLED,
    IG_RUNTIME_UPLOAD_ENABLED,
    BINARY_STORAGE_MODE,
    CUSTOM_CONTENT_PATH,
    APP_CONTENT_PATH,
    ENABLE_REPOSITORY_VALIDATING_INTERCEPTOR,
    CUSTOM_BEAN_PACKAGES,
    MCP_SERVER_ENABLED,
    SCHEDULING_DISABLED,
];

/// The `reads` member: each read's text, or `None` when absent (config.read.001).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reads {
    values: Vec<Option<String>>,
}

impl Reads {
    /// The read of `name`, one of [`READS`]; `None` when absent or not a read.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        let i = READS.iter().position(|r| *r == name)?;
        self.values[i].as_deref()
    }

    /// Each read in [`READS`] order.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Option<&str>)> {
        READS
            .iter()
            .copied()
            .zip(self.values.iter().map(Option::as_deref))
    }

    /// The `reads` member of the effective-configuration document.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        for (i, (name, value)) in self.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            binder::write_json_string(&mut out, name);
            out.push(':');
            match value {
                Some(v) => binder::write_json_string(&mut out, v),
                None => out.push_str("null"),
            }
        }
        out.push('}');
        out
    }
}

/// The twenty-five gates (config.gate.001): each starter condition's answer.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gates {
    /// `OnDSTU2Condition`.
    pub fhir_dstu2: bool,
    /// `OnDSTU3Condition`.
    pub fhir_dstu3: bool,
    /// `OnR4Condition`.
    pub fhir_r4: bool,
    /// `OnR4BCondition`.
    pub fhir_r4b: bool,
    /// `OnR5Condition`.
    pub fhir_r5: bool,
    /// `OnEitherVersion`: any of the five.
    pub fhir_any: bool,
    /// `CrConfigCondition`.
    pub cr: bool,
    /// `CdsHooksConfigCondition`.
    pub cdshooks: bool,
    /// `MdmConfig`'s `@ConditionalOnProperty(prefix = "hapi.fhir", name = "mdm_enabled")`.
    pub mdm: bool,
    /// `StarterIpsConfig`'s `hapi.fhir.ips_enabled = true`.
    pub ips: bool,
    /// The IG operation providers' `hapi.fhir.ig_runtime_upload_enabled = true`.
    pub ig_runtime_upload: bool,
    /// `hapi.fhir.enable_repository_validating_interceptor = true`.
    pub repository_validating_interceptor: bool,
    /// `filesystemBinaryStorageSvc`'s `binary_storage_mode = FILESYSTEM`.
    pub binary_storage_filesystem: bool,
    /// `databaseBinaryStorageSvc`'s `binary_storage_mode = DATABASE`, on when missing.
    pub binary_storage_database: bool,
    /// `CustomContentFilesConfigurer`'s `custom_content_path`.
    pub custom_content: bool,
    /// `WebAppFilesConfigurer`'s `app_content_path`.
    pub app_content: bool,
    /// `McpServerConfig`'s `spring.ai.mcp.server.enabled = true`.
    pub mcp: bool,
    /// `mcpCdsBridge`'s `hapi.fhir.cdshooks.enabled = true`.
    pub mcp_cdshooks: bool,
    /// `OnCorsPresent`.
    pub cors: bool,
    /// `OnImplementationGuidesPresent`.
    pub implementation_guides: bool,
    /// `OnPartitionModeEnabled`.
    pub partitioning: bool,
    /// `OnRemoteTerminologyPresent`.
    pub remote_terminology: bool,
    /// `FhirTesterConfigCondition`.
    pub tester: bool,
    /// `ElasticConfigCondition`.
    pub elasticsearch: bool,
    /// `BaseSchedulerServiceImpl`'s `"true".equals(scheduling_disabled)`.
    pub scheduling_disabled: bool,
}

impl Gates {
    /// The members, in the document's order, under their document names.
    #[must_use]
    pub fn members(&self) -> [(&'static str, bool); 25] {
        [
            ("fhir-dstu2", self.fhir_dstu2),
            ("fhir-dstu3", self.fhir_dstu3),
            ("fhir-r4", self.fhir_r4),
            ("fhir-r4b", self.fhir_r4b),
            ("fhir-r5", self.fhir_r5),
            ("fhir-any", self.fhir_any),
            ("cr", self.cr),
            ("cdshooks", self.cdshooks),
            ("mdm", self.mdm),
            ("ips", self.ips),
            ("ig-runtime-upload", self.ig_runtime_upload),
            (
                "repository-validating-interceptor",
                self.repository_validating_interceptor,
            ),
            ("binary-storage-filesystem", self.binary_storage_filesystem),
            ("binary-storage-database", self.binary_storage_database),
            ("custom-content", self.custom_content),
            ("app-content", self.app_content),
            ("mcp", self.mcp),
            ("mcp-cdshooks", self.mcp_cdshooks),
            ("cors", self.cors),
            ("implementation-guides", self.implementation_guides),
            ("partitioning", self.partitioning),
            ("remote-terminology", self.remote_terminology),
            ("tester", self.tester),
            ("elasticsearch", self.elasticsearch),
            ("scheduling-disabled", self.scheduling_disabled),
        ]
    }

    /// The gate with document name `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<bool> {
        self.members()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
    }

    /// The `gates` member of the effective-configuration document.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        for (i, (name, on)) in self.members().into_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            binder::write_json_string(&mut out, name);
            let _ = write!(out, ":{on}");
        }
        out.push('}');
        out
    }
}

/// What configuration HAPI starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Started {
    /// The bound properties.
    pub properties: BoundProperties,
    /// The named reads.
    pub reads: Reads,
    /// The gates.
    pub gates: Gates,
    /// The FHIR version whose configuration class is on, if any.
    pub version: Option<FhirVersion>,
}

/// A failure while the application context refreshes (config.error.008's table).
#[derive(Clone, Debug, PartialEq)]
pub struct RefreshFailure {
    /// The exception the `WARN` line names after `cancelling refresh attempt: `, with its
    /// causes, which the run-failed output prints (config.error.007).
    pub exception: JavaException,
    /// When the failure is a binding failure, the bean that failed: its failure analysis
    /// is printed instead of the exception (config.error.002).
    pub bind: Option<BeanBindFailure>,
    /// Whether a Spring Boot condition had recorded an outcome before the failure, so that
    /// HAPI logs the condition-evaluation report's `INFO` line.
    pub condition_report: bool,
    /// The phase of the context refresh in which HAPI raises it.
    pub phase: RefreshPhase,
}

/// The phase of the context refresh in which HAPI raises a [`RefreshFailure`]
/// (add-server-skeleton, server.start.020). `frevo-server`'s start reports a failure of this
/// module in its phase, among the failures of its own (the `server.*` binding, the
/// management-port condition, the reactive context).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefreshPhase {
    /// The component scan of `Application`, while it is parsed: the scanned candidates'
    /// conditions, `AppProperties`, `ElasticsearchProperties`, then
    /// `hapi.fhir.custom-bean-packages` (step 1 and 2 of [`start`]).
    ComponentScan,
    /// The bean definitions of the parsed configuration classes, loaded once the deferred
    /// imports were processed: the bean-registration conditions (step 3).
    BeanDefinitions,
    /// `onRefresh`: the web server's creation, where the scheduler service reads
    /// `scheduling_disabled` (step 5).
    OnRefresh,
    /// The creation of the remaining singletons: the properties beans (step 4), and the
    /// reads and gates reported after them.
    Singletons,
}

impl RefreshFailure {
    /// The `WARN` line's message.
    #[must_use]
    pub fn warn_message(&self) -> String {
        format!(
            "Exception encountered during context initialization - cancelling refresh attempt: {}",
            self.exception.to_java_string()
        )
    }
}

/// Why HAPI does not start with this configuration, past the environment.
#[derive(Clone, Debug, PartialEq)]
pub enum StartupFailure {
    /// A failure during context refresh.
    Refresh(Box<RefreshFailure>),
    /// A property is spelled two relaxed ways in one source (`DEV-0032`), Frevo's own
    /// failure, wherever a read, a condition or a binding meets it.
    Ambiguous(AmbiguousPropertyError),
}

/// An exception thrown inside a step.
enum Thrown {
    Exception(JavaException),
    Bind(BeanBindFailure),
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

impl From<BeanBindFailure> for Thrown {
    fn from(f: BeanBindFailure) -> Self {
        match f.error {
            BindError::Ambiguous(a) => Self::Ambiguous(a),
            BindError::Bind(_) => Self::Bind(f),
        }
    }
}

const STARTER_PACKAGE: &str = "ca.uhn.fhir.jpa.starter";
const BEAN_DEFINITION_STORE_EXCEPTION: &str =
    "org.springframework.beans.factory.BeanDefinitionStoreException";
const ILLEGAL_STATE_EXCEPTION: &str = "java.lang.IllegalStateException";

/// The starter class at `path` beneath the package (`common/FhirServerConfigR4`).
fn class_name(path: &str) -> String {
    format!("{STARTER_PACKAGE}.{}", path.replace('/', "."))
}

/// `BindException`, as the cause a wrapper names.
fn bind_exception(f: &BeanBindFailure) -> JavaException {
    let message = match &f.error {
        BindError::Bind(e) => e.message(),
        BindError::Ambiguous(e) => e.to_string(),
    };
    JavaException::new(
        "org.springframework.boot.context.properties.bind.BindException",
        message,
    )
}

/// The ten exception lines of a strict `scheduling_disabled` failure (config.read.007),
/// with `<V>` = `suffix`.
fn scheduler_failure(suffix: &str, cause: JavaException) -> JavaException {
    let unsatisfied = "org.springframework.beans.factory.UnsatisfiedDependencyException";
    let scheduler = "Error creating bean with name 'schedulerService': Invocation of init method \
                     failed";
    let maintenance = format!(
        "Error creating bean with name 'batch2JobMaintenanceService' defined in \
         ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method \
         'batch2JobMaintenanceService' parameter 0: {scheduler}"
    );
    let everything = format!(
        "Error creating bean with name 'expungeEverythingService': Unsatisfied dependency \
         expressed through field 'myJobMaintenanceService': {maintenance}"
    );
    let expunge = format!(
        "Error creating bean with name 'expungeService': Unsatisfied dependency expressed \
         through field 'myExpungeEverythingService': {everything}"
    );
    let dao = format!(
        "Error creating bean with name 'mySystemDao{suffix}': Unsatisfied dependency expressed \
         through field 'myExpungeService': {expunge}"
    );
    let restful = format!(
        "Error creating bean with name 'restfulServer' defined in class path resource \
         [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Unsatisfied dependency \
         expressed through method 'restfulServer' parameter 1: {dao}"
    );
    let registration = format!(
        "Error creating bean with name 'hapiServletRegistration' defined in \
         ca.uhn.fhir.jpa.starter.Application: Unsatisfied dependency expressed through method \
         'hapiServletRegistration' parameter 0: {restful}"
    );
    let chain = JavaException::new(
        "org.springframework.beans.factory.BeanCreationException",
        scheduler,
    )
    .caused_by(cause);
    let chain = JavaException::new(unsatisfied, maintenance).caused_by(chain);
    let chain = JavaException::new(unsatisfied, everything).caused_by(chain);
    let chain = JavaException::new(unsatisfied, expunge).caused_by(chain);
    let chain = JavaException::new(unsatisfied, dao).caused_by(chain);
    let chain = JavaException::new(unsatisfied, restful).caused_by(chain);
    let chain = JavaException::new(unsatisfied, registration).caused_by(chain);
    let chain = JavaException::new(
        "org.springframework.boot.web.server.WebServerException",
        "Unable to start embedded Tomcat",
    )
    .caused_by(chain);
    JavaException::new(
        "org.springframework.context.ApplicationContextException",
        "Unable to start web server",
    )
    .caused_by(chain)
}

/// The five version configuration classes, in scan order, with their versions.
const VERSION_CLASSES: [FhirVersion; 5] = [
    FhirVersion::Dstu2,
    FhirVersion::Dstu3,
    FhirVersion::R4,
    FhirVersion::R4B,
    FhirVersion::R5,
];

/// One startup's state: what the environment has answered so far.
struct Run<'a> {
    sources: &'a PropertySources,
    /// A Spring Boot condition has recorded an outcome.
    report: bool,
    app: Option<Option<BeanValue>>,
    elasticsearch: Option<Option<BeanValue>>,
    /// The version configuration class registered by the scan.
    version_class: Option<FhirVersion>,
    /// The phase of the context refresh the run is in.
    phase: RefreshPhase,
}

impl<'a> Run<'a> {
    fn new(sources: &'a PropertySources) -> Self {
        Self {
            sources,
            report: false,
            app: None,
            elasticsearch: None,
            version_class: None,
            phase: RefreshPhase::ComponentScan,
        }
    }

    /// `Environment.getProperty(key)`, strict. Each condition reads its key again, as
    /// HAPI's do, so a `random.*` placeholder is drawn afresh per read (config.read.009).
    fn get(&mut self, key: &'static str) -> Result<Option<String>, Thrown> {
        Ok(self.sources.get_property(key)?)
    }

    /// `Environment.containsProperty(key)`, asked again by each condition.
    fn contains(&mut self, key: &'static str) -> Result<bool, Thrown> {
        Ok(self.sources.contains_property(key)?)
    }

    /// `scheduling_disabled`, which HAPI reads only when its scheduler service starts:
    /// with no version configuration class registered its web server never starts, so
    /// the key is not read and reports `None` (config.read.010).
    fn scheduling_disabled(&mut self) -> Result<Option<String>, Thrown> {
        if self.version_class.is_none() {
            return Ok(None);
        }
        self.get(SCHEDULING_DISABLED)
    }

    /// `@ConditionalOnProperty` on `key` (`OnPropertyCondition.Spec.collectProperties`).
    fn on_property(
        &mut self,
        key: &'static str,
        having_value: &str,
        match_if_missing: bool,
    ) -> Result<bool, Thrown> {
        if self.contains(key)? {
            Ok(property_matches(self.get(key)?.as_deref(), having_value))
        } else {
            Ok(match_if_missing)
        }
    }

    /// A Spring Boot condition on `name` (`SpringBootCondition.matches`): a runtime
    /// exception is wrapped in `Error processing condition on <name>`, and an outcome is
    /// recorded in the condition-evaluation report.
    fn boot_condition(
        &mut self,
        name: &str,
        condition: impl FnOnce(&mut Self) -> Result<bool, Thrown>,
    ) -> Result<bool, Thrown> {
        match condition(self) {
            Ok(matched) => {
                self.report = true;
                Ok(matched)
            }
            Err(Thrown::Exception(e)) => Err(Thrown::Exception(
                JavaException::new(
                    ILLEGAL_STATE_EXCEPTION,
                    format!("Error processing condition on {name}"),
                )
                .caused_by(e),
            )),
            Err(other) => Err(other),
        }
    }

    /// `hapi.fhir.fhir_version` upper-cased, as the version conditions read it.
    fn version_text(&mut self) -> Result<String, Thrown> {
        match self.get(FHIR_VERSION)? {
            Some(v) => Ok(java_upper_case(&v)),
            None => Err(Thrown::Exception(JavaException::new(
                "java.lang.NullPointerException",
                "Cannot invoke \"String.toUpperCase()\" because the return value of \
                 \"org.springframework.core.env.Environment.getProperty(String)\" is null",
            ))),
        }
    }

    /// The version condition of `version`: `forVersionString` for four, the name for
    /// `R4B` (`OnR4BCondition`).
    fn version_is(&mut self, version: FhirVersion) -> Result<bool, Thrown> {
        let text = self.version_text()?;
        Ok(if version == FhirVersion::R4B {
            text == "R4B"
        } else {
            for_version_string(&text) == Some(version)
        })
    }

    fn cr(&mut self) -> Result<bool, Thrown> {
        Ok(parse_boolean(self.get(CR_ENABLED)?.as_deref()))
    }

    fn cdshooks(&mut self) -> Result<bool, Thrown> {
        Ok(parse_boolean(self.get(CDSHOOKS_ENABLED)?.as_deref()))
    }

    /// `AppProperties` as the conditions bind it, bound once.
    fn app(&mut self) -> Result<Option<&BeanValue>, Thrown> {
        if self.app.is_none() {
            self.app = Some(binder::bind_app_condition(self.sources)?);
        }
        Ok(self.app.as_ref().and_then(Option::as_ref))
    }

    /// `ElasticsearchProperties` as `ElasticConfigCondition` binds it, bound once.
    fn elasticsearch(&mut self) -> Result<bool, Thrown> {
        if self.elasticsearch.is_none() {
            self.elasticsearch = Some(binder::bind_elasticsearch_condition(self.sources)?);
        }
        Ok(self.elasticsearch.as_ref().is_some_and(Option::is_some))
    }

    /// `AppProperties`' property `name` is not `null` (and, for a map, `non_empty`).
    fn app_has(&mut self, name: &str, non_empty: bool) -> Result<bool, Thrown> {
        Ok(match self.app()?.and_then(|a| a.get(name)) {
            None | Some(Bound::Null) => false,
            Some(Bound::Map(entries)) => !non_empty || !entries.is_empty(),
            Some(_) => true,
        })
    }

    fn tester(&self) -> bool {
        any_name_starts_with(self.sources.sources(), "hapi.fhir.tester")
    }

    /// A failure, with the condition report as it stands.
    fn refresh(&self, exception: JavaException, bind: Option<BeanBindFailure>) -> StartupFailure {
        StartupFailure::Refresh(Box::new(RefreshFailure {
            exception,
            bind,
            condition_report: self.report,
            phase: self.phase,
        }))
    }

    /// One candidate of the component scan: its conditions, a failure wrapped as
    /// `Failed to read candidate component class`.
    fn component(
        &mut self,
        path: &str,
        conditions: impl FnOnce(&mut Self) -> Result<bool, Thrown>,
    ) -> Result<bool, StartupFailure> {
        let candidate = |cause: JavaException| {
            JavaException::new(
                BEAN_DEFINITION_STORE_EXCEPTION,
                format!(
                    "Failed to read candidate component class: URL \
                     [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/{path}.class]"
                ),
            )
            .caused_by(cause)
        };
        match conditions(self) {
            Ok(matched) => Ok(matched),
            Err(Thrown::Exception(e)) => Err(self.refresh(candidate(e), None)),
            Err(Thrown::Bind(f)) => Err(self.refresh(candidate(bind_exception(&f)), Some(f))),
            Err(Thrown::Ambiguous(a)) => Err(StartupFailure::Ambiguous(a)),
        }
    }

    /// A failure outside the scan: the exception as thrown.
    fn fail(&self, thrown: Thrown) -> StartupFailure {
        match thrown {
            Thrown::Exception(e) => self.refresh(e, None),
            Thrown::Bind(f) => self.refresh(bind_exception(&f), Some(f)),
            Thrown::Ambiguous(a) => StartupFailure::Ambiguous(a),
        }
    }

    /// Step 1: the component scan's conditions, in the war's order.
    fn scan(&mut self) -> Result<(), StartupFailure> {
        self.component("cdshooks/StarterCdsHooksConfig", |r| {
            Ok(r.cdshooks()? && r.cr()?)
        })?;
        for version in VERSION_CLASSES {
            let suffix = version.class_suffix().expect("a starter version");
            if self.component(&format!("common/FhirServerConfig{suffix}"), |r| {
                r.version_is(version)
            })? && self.version_class.is_none()
            {
                self.version_class = Some(version);
            }
        }
        self.component("common/FhirTesterConfig", |r| Ok(r.tester()))?;
        self.component("common/PartitionModeConfigurer", |r| {
            r.app_has("partitioning", false)
        })?;
        for version in [
            FhirVersion::Dstu3,
            FhirVersion::R4,
            FhirVersion::R4B,
            FhirVersion::R5,
        ] {
            let suffix = version.class_suffix().expect("a starter version");
            let path = format!("common/validation/RepositoryValidationInterceptorFactory{suffix}");
            let class = class_name(&path);
            self.component(&path, |r| {
                Ok(r.boot_condition(&class, |r| {
                    r.on_property(ENABLE_REPOSITORY_VALIDATING_INTERCEPTOR, "true", false)
                })? && r.version_is(version)?)
            })?;
        }
        self.component("cr/CrCommonConfig", Self::cr)?;
        self.component("cr/StarterCrDstu3Config", |r| {
            Ok(r.version_is(FhirVersion::Dstu3)? && r.cr()?)
        })?;
        self.component("cr/StarterCrR4Config", |r| {
            Ok(r.version_is(FhirVersion::R4)? && r.cr()?)
        })?;
        self.component("elastic/ElasticsearchBootSvcImpl", Self::elasticsearch)?;
        self.component("elastic/ElasticsearchConfig", Self::elasticsearch)?;
        for version in [FhirVersion::R4, FhirVersion::R5] {
            let suffix = version.class_suffix().expect("a starter version");
            let path = format!("ig/ImplementationGuide{suffix}OperationProvider");
            let class = class_name(&path);
            self.component(&path, |r| {
                Ok(r.boot_condition(&class, |r| {
                    r.on_property(IG_RUNTIME_UPLOAD_ENABLED, "true", false)
                })? && r.version_is(version)?)
            })?;
        }
        let boot = |path: &'static str, key: &'static str, having: &'static str| {
            move |r: &mut Self| {
                r.boot_condition(&class_name(path), |r| r.on_property(key, having, false))
            }
        };
        self.component(
            "ips/StarterIpsConfig",
            boot("ips/StarterIpsConfig", IPS_ENABLED, "true"),
        )?;
        self.component(
            "mcp/McpServerConfig",
            boot("mcp/McpServerConfig", MCP_SERVER_ENABLED, "true"),
        )?;
        self.component("mdm/MdmConfig", boot("mdm/MdmConfig", MDM_ENABLED, ""))?;
        self.component("terminology/TerminologyConfig", |r| {
            r.app_has("remote-terminology-services-map", true)
        })?;
        self.component(
            "web/CustomContentFilesConfigurer",
            boot("web/CustomContentFilesConfigurer", CUSTOM_CONTENT_PATH, ""),
        )?;
        self.component(
            "web/WebAppFilesConfigurer",
            boot("web/WebAppFilesConfigurer", APP_CONTENT_PATH, ""),
        )?;
        Ok(())
    }

    /// Step 2: `StarterJpaConfig`'s `@ComponentScan(basePackages =
    /// "${hapi.fhir.custom-bean-packages:}")`: `resolvePlaceholders` (lenient), split at
    /// `,; \t\n`, then each base package through `resolveRequiredPlaceholders`
    /// (`ClassPathScanningCandidateComponentProvider.resolveBasePackage`).
    fn custom_bean_packages(&mut self) -> Result<(), StartupFailure> {
        let scan = |sources: &PropertySources| -> Result<(), PlaceholderError> {
            let packages =
                sources.resolve_placeholders_leniently("${hapi.fhir.custom-bean-packages:}")?;
            for package in packages
                .split([',', ';', ' ', '\t', '\n'])
                .map(|p| p.trim_matches(|c: char| c <= ' '))
                .filter(|p| !p.is_empty())
            {
                sources.resolve_required_placeholders(package)?;
            }
            Ok(())
        };
        let Err(e) = scan(self.sources) else {
            return Ok(());
        };
        let e = match Thrown::from(e) {
            Thrown::Exception(e) => e,
            other => return Err(self.fail(other)),
        };
        // `StarterJpaConfig` is processed inside the import of the version's
        // configuration class; with none on, as a scanned class of `Application`.
        let wrapped = match self.version_class.and_then(FhirVersion::class_suffix) {
            Some(suffix) => JavaException::new(
                BEAN_DEFINITION_STORE_EXCEPTION,
                format!(
                    "Failed to process import candidates for configuration class \
                     [{STARTER_PACKAGE}.common.FhirServerConfig{suffix}]: {}",
                    e.message.as_deref().unwrap_or("")
                ),
            ),
            None => JavaException::new(
                BEAN_DEFINITION_STORE_EXCEPTION,
                format!("Failed to parse configuration class [{STARTER_PACKAGE}.Application]"),
            ),
        };
        Err(self.refresh(wrapped.caused_by(e), None))
    }

    /// Step 3: the bean-registration conditions of `FhirServerConfigCommon`'s binary
    /// storage beans.
    fn binary_storage(&mut self) -> Result<(bool, bool), StartupFailure> {
        let common = class_name("common/FhirServerConfigCommon");
        let filesystem = self
            .boot_condition(&format!("{common}.filesystemBinaryStorageSvc"), |r| {
                r.on_property(BINARY_STORAGE_MODE, "FILESYSTEM", false)
            })
            .map_err(|t| self.fail(t))?;
        let database = self
            .boot_condition(&format!("{common}.databaseBinaryStorageSvc"), |r| {
                r.on_property(BINARY_STORAGE_MODE, "DATABASE", true)
            })
            .map_err(|t| self.fail(t))?;
        Ok((filesystem, database))
    }

    /// Step 4: the eight properties beans.
    fn beans(&mut self) -> Result<BoundProperties, StartupFailure> {
        let app = self.app.clone().flatten();
        let elasticsearch = self.elasticsearch.clone().flatten();
        binder::bind_properties_beans(self.sources, app, elasticsearch).map_err(|f| {
            if let BindError::Ambiguous(a) = f.error {
                return StartupFailure::Ambiguous(a);
            }
            debug_assert_eq!(f.handler, Handler::ConfigurationProperties);
            let exception = JavaException::new(
                "org.springframework.boot.context.properties.ConfigurationPropertiesBindException",
                format!(
                    "Error creating bean with name '{}': Could not bind properties to '{}' : \
                     prefix={}, ignoreInvalidFields=false, ignoreUnknownFields=true",
                    f.bean_name(),
                    f.simple_class_name(),
                    f.prefix
                ),
            )
            .caused_by(bind_exception(&f));
            self.refresh(exception, Some(f))
        })
    }

    /// Step 5: the scheduler service's read of `scheduling_disabled`, once the web server
    /// starts the servlet that needs it.
    fn scheduler(&mut self) -> Result<(), StartupFailure> {
        let Some(suffix) = self.version_class.and_then(FhirVersion::class_suffix) else {
            return Ok(());
        };
        match self.get(SCHEDULING_DISABLED) {
            Ok(_) => Ok(()),
            Err(Thrown::Exception(e)) => Err(self.refresh(scheduler_failure(suffix, e), None)),
            Err(other) => Err(self.fail(other)),
        }
    }
}

/// The configuration HAPI starts with over the final property sources, or the failure it
/// stops with first (config.read.007, config.gate.005, .019, .024, config.error.008).
///
/// # Errors
///
/// The first failure HAPI's startup meets: a condition, `AppProperties` or
/// `ElasticsearchProperties` while the components are scanned, the custom bean packages,
/// a properties bean, or `scheduling_disabled`; or a read HAPI's startup does not make
/// itself, as the oracle probe fails; or `DEV-0032`.
pub fn start(sources: &PropertySources) -> Result<Started, StartupFailure> {
    let mut run = Run::new(sources);
    run.scan()?;
    run.custom_bean_packages()?;
    run.phase = RefreshPhase::BeanDefinitions;
    let (binary_storage_filesystem, binary_storage_database) = run.binary_storage()?;
    run.phase = RefreshPhase::Singletons;
    let properties = run.beans()?;
    run.phase = RefreshPhase::OnRefresh;
    run.scheduler()?;
    run.phase = RefreshPhase::Singletons;

    let mut values = Vec::with_capacity(READS.len());
    for name in READS {
        let value = if name == SCHEDULING_DISABLED {
            run.scheduling_disabled()
        } else {
            run.get(name)
        };
        values.push(value.map_err(|t| run.fail(t))?);
    }
    let reads = Reads { values };
    let gates = gates(&mut run, binary_storage_filesystem, binary_storage_database)
        .map_err(|t| run.fail(t))?;
    Ok(Started {
        properties,
        reads,
        gates,
        version: run.version_class,
    })
}

fn gates(run: &mut Run<'_>, filesystem: bool, database: bool) -> Result<Gates, Thrown> {
    let fhir_dstu2 = run.version_is(FhirVersion::Dstu2)?;
    let fhir_dstu3 = run.version_is(FhirVersion::Dstu3)?;
    let fhir_r4 = run.version_is(FhirVersion::R4)?;
    let fhir_r4b = run.version_is(FhirVersion::R4B)?;
    let fhir_r5 = run.version_is(FhirVersion::R5)?;
    Ok(Gates {
        fhir_dstu2,
        fhir_dstu3,
        fhir_r4,
        fhir_r4b,
        fhir_r5,
        fhir_any: fhir_dstu2 || fhir_dstu3 || fhir_r4 || fhir_r4b || fhir_r5,
        cr: run.cr()?,
        cdshooks: run.cdshooks()?,
        mdm: run.on_property(MDM_ENABLED, "", false)?,
        ips: run.on_property(IPS_ENABLED, "true", false)?,
        ig_runtime_upload: run.on_property(IG_RUNTIME_UPLOAD_ENABLED, "true", false)?,
        repository_validating_interceptor: run.on_property(
            ENABLE_REPOSITORY_VALIDATING_INTERCEPTOR,
            "true",
            false,
        )?,
        binary_storage_filesystem: filesystem,
        binary_storage_database: database,
        custom_content: run.on_property(CUSTOM_CONTENT_PATH, "", false)?,
        app_content: run.on_property(APP_CONTENT_PATH, "", false)?,
        mcp: run.on_property(MCP_SERVER_ENABLED, "true", false)?,
        mcp_cdshooks: run.on_property(CDSHOOKS_ENABLED, "true", false)?,
        cors: run.app_has("cors", false)?,
        implementation_guides: run.app_has("implementation-guides", true)?,
        partitioning: run.app_has("partitioning", false)?,
        remote_terminology: run.app_has("remote-terminology-services-map", true)?,
        tester: run.tester(),
        elasticsearch: run.elasticsearch()?,
        scheduling_disabled: run.scheduling_disabled()?.as_deref() == Some("true"),
    })
}
