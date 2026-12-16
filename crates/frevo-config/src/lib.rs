//! application.yaml-compatible configuration with the starter's hapi.fhir.* key semantics.
//!
//! Upstream reference: hapi-fhir-jpaserver-starter/.../AppProperties.java
//!
//! Capability spec: `openspec/specs/config/spec.md`; the change in flight is
//! `openspec/changes/add-config-application-yaml/` (design.md describes the layers).
//!
//! Layers, bottom up, each a module (design.md sections 3 to 6):
//!
//! - [`value`] and [`origin`]: the Java-typed, origin-tracked values a property source
//!   holds, and the ordered map one loaded document becomes.
//! - [`yaml`]: YAML documents as Spring Boot loads them (task 7).
//! - [`properties`]: `.properties` documents as Spring Boot loads them (task 9).
//! - [`java_text`]: Java's text forms of numbers and dates.
//!
//! Property sources, config data locations, profiles, placeholders, conversion, the
//! binder and the named reads and gates (tasks 9 to 18) build on these.
#![forbid(unsafe_code)]

pub mod java_text;
pub mod origin;
pub mod properties;
pub mod value;
pub mod yaml;

/// Crate identity, used by the server to report which capabilities are linked in.
pub const CRATE_NAME: &str = "frevo-config";
