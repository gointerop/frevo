//! The descriptor of hapi-fhir's `ca.uhn.fhir.jpa.packages.PackageInstallationSpec`, the
//! value type of `hapi.fhir.implementation-guides` (design.md section 5.1).
//!
//! Its properties (fluent setters returning `this`, `packageContents` as `byte[]`; from
//! `hapi-fhir` `7ab4c7c7`) are task 16's, with the other eight classes' tables
//! (config.key.009, .012). Until then the table names the class and has no properties,
//! which is all `AppProperties`' table (task 15) needs to refer to it.

use super::BeanDescriptor;

/// `ca.uhn.fhir.jpa.packages.PackageInstallationSpec`.
pub static PACKAGE_INSTALLATION_SPEC: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.packages.PackageInstallationSpec",
    cglib: false,
    properties: &[],
};
