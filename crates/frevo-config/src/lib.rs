//! application.yaml-compatible configuration with the starter's hapi.fhir.* key semantics.
//!
//! Upstream reference: hapi-fhir-jpaserver-starter/.../AppProperties.java
//!
//! Capability spec: `openspec/specs/config/spec.md`; the change in flight is
//! `openspec/changes/archive/2026-12-18-add-config-application-yaml/` (design.md describes the layers).
//!
//! Layers, bottom up, each a module (design.md sections 3 to 6):
//!
//! - [`value`] and [`origin`]: the Java-typed, origin-tracked values a property source
//!   holds, and the ordered map one loaded document becomes.
//! - [`yaml`]: YAML documents as Spring Boot loads them (task 7).
//! - [`properties`]: `.properties` documents as Spring Boot loads them (task 9).
//! - [`java_text`]: Java's text forms of numbers and dates.
//! - [`name`]: Spring Boot's `ConfigurationPropertyName`, the uniform-form property
//!   name every relaxed lookup compares (task 10).
//! - [`sources`]: the command-line, `SPRING_APPLICATION_JSON`, system-property and
//!   environment sources, and the relaxed lookup with its name mappers (task 10).
//! - [`exception`]: Java exception chains as Spring Boot's failure output prints them.
//! - [`config_data`]: the configuration files Spring Boot loads, from which locations and
//!   imports, in which order, with the packaged files as `classpath:` (task 11), and the
//!   profiles (task 12).
//! - [`placeholder`]: `${...}` resolution, lenient for the binder and strict for named
//!   reads, with the `random` source (task 13).
//! - [`convert`]: a source's value to a property's Java type, with Spring's failure texts
//!   (task 14).
//! - [`descriptor`]: the properties classes' descriptor tables, `AppProperties`' (task 15)
//!   and the other eight classes' (task 16), and the binder's contract (task 17).
//! - [`binder`]: the properties objects bound over the final sources as Spring Boot's
//!   `Binder` binds them, and their effective-configuration form (task 17).
//!
//! - [`startup`]: the thirteen named reads and the twenty-five gates, with HAPI's startup
//!   order of conditions, binds and reads, and the failure it stops with first (task 18).
//! - [`failure`]: a whole start from the process inputs, and the failure output HAPI
//!   prints when it stops: the console log lines, the failure analysis and the run-failed
//!   chain, exit status 1 (task 19).
//! - [`config`]: the typed, immutable configuration a consumer reads, one key per
//!   descriptor property (design.md section 10).
#![forbid(unsafe_code)]

pub mod binder;
pub mod config;
pub mod config_data;
pub mod convert;
pub mod descriptor;
pub mod exception;
pub mod failure;
pub mod java_text;
pub mod name;
pub mod origin;
pub mod placeholder;
pub mod properties;
pub mod sources;
pub mod startup;
pub mod value;
pub mod yaml;

/// Crate identity, used by the server to report which capabilities are linked in.
pub const CRATE_NAME: &str = "frevo-config";
