//! The core-profile rows: the package's resource profiles, keyed by the type
//! they constrain.
//!
//! Task 6 of `add-server-skeleton` (design.md sections 8 and 13). The
//! CapabilityStatement's `rest.resource.supportedProfile` lists, per resource
//! type, the profiles the validation-support chain holds, and with the packaged
//! configuration that chain holds the R4 core package. The rule is HAPI's
//! `ServerCapabilityStatementProvider.getSupportedProfileMultimap`, applied to
//! every `StructureDefinition` of the package:
//!
//! - `kind` is `resource` and `url` is not blank;
//! - `baseDefinition` (empty when absent) is neither
//!   `http://hl7.org/fhir/StructureDefinition/DomainResource` nor
//!   `http://hl7.org/fhir/StructureDefinition/Resource`, which drops every
//!   base resource definition except `Resource` itself, whose
//!   `baseDefinition` is absent;
//! - the key is the first `snapshot.element.path`, or the first
//!   `differential.element.path` when the snapshot has none, and a
//!   definition with neither is skipped.
//!
//! HAPI collects the pairs into a `TreeMultimap`, so the table is sorted by
//! type and then by URL, and a repeated pair is kept once.

use std::collections::BTreeSet;

use crate::package::Package;

/// The two base definitions HAPI leaves out of the supported-profile list.
pub const EXCLUDED_BASES: [&str; 2] = [
    "http://hl7.org/fhir/StructureDefinition/DomainResource",
    "http://hl7.org/fhir/StructureDefinition/Resource",
];

/// One row of the generated table.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoreProfile {
    /// The resource type the profile is listed under.
    pub resource_type: String,
    /// `StructureDefinition.url`.
    pub url: String,
}

/// Every core profile of the package, by type and then URL.
pub fn table(package: &Package) -> Vec<CoreProfile> {
    let mut rows = BTreeSet::new();
    for definition in &package.definitions {
        if definition.kind != "resource" || definition.url.trim().is_empty() {
            continue;
        }
        let base = definition.base_definition.as_deref().unwrap_or_default();
        if EXCLUDED_BASES.contains(&base) {
            continue;
        }
        let resource_type = definition
            .snapshot
            .first()
            .map(|element| element.path.as_str())
            .filter(|path| !path.trim().is_empty())
            .or_else(|| {
                definition
                    .differential_root_path
                    .as_deref()
                    .filter(|path| !path.trim().is_empty())
            });
        if let Some(resource_type) = resource_type {
            rows.insert(CoreProfile {
                resource_type: resource_type.to_string(),
                url: definition.url.clone(),
            });
        }
    }
    rows.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package;

    fn pinned_table() -> Vec<CoreProfile> {
        table(&package::pinned().expect("the pinned R4 core package"))
    }

    #[test]
    fn the_table_is_hapis_multimap_over_the_package() {
        let package = package::pinned().expect("the pinned R4 core package");
        let rows = table(&package);
        assert_eq!(rows.len(), 44, "R4 core has 44 such resource definitions");

        let mut sorted = rows.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(rows, sorted, "TreeMultimap order, each pair once");

        for row in &rows {
            let definition = package
                .definitions
                .iter()
                .find(|d| d.url == row.url)
                .expect("every row is a package definition");
            assert_eq!(definition.kind, "resource", "{}", row.url);
            let base = definition.base_definition.as_deref().unwrap_or_default();
            assert!(!EXCLUDED_BASES.contains(&base), "{}", row.url);
            assert_eq!(definition.snapshot[0].path, row.resource_type);
        }
    }

    #[test]
    fn profiles_are_keyed_by_the_type_they_constrain() {
        let rows = pinned_table();
        let of = |ty: &str| -> Vec<&str> {
            rows.iter()
                .filter(|row| row.resource_type == ty)
                .map(|row| row.url.as_str())
                .collect()
        };
        // vitalsigns' children are on Observation, not on vitalsigns: the key
        // is the snapshot's root path, never the base definition.
        let observation = of("Observation");
        assert_eq!(observation.len(), 17);
        for url in ["vitalsigns", "bp", "bmi", "cholesterol"] {
            assert!(
                observation
                    .contains(&format!("http://hl7.org/fhir/StructureDefinition/{url}").as_str()),
                "{url}"
            );
        }
        assert!(of("vitalsigns").is_empty());
        // A base resource definition is not a supported profile...
        assert!(of("Patient").is_empty());
        assert!(of("DomainResource").is_empty());
        // ...except `Resource`, which declares no baseDefinition at all.
        assert_eq!(
            of("Resource"),
            ["http://hl7.org/fhir/StructureDefinition/Resource"]
        );
    }

    // covers: server.metadata.014
    #[test]
    fn operation_definition_has_no_core_profile() {
        // The input of server.metadata.014: no `supportedProfile` on the one
        // resource type `add-server-skeleton` wires.
        assert!(
            pinned_table()
                .iter()
                .all(|row| row.resource_type != "OperationDefinition")
        );
    }

    #[test]
    fn the_checked_in_table_is_this_table() {
        let checked_in: Vec<(&str, &str)> = frevo_model::r4::profiles::CORE_PROFILES
            .iter()
            .map(|row| (row.resource_type, row.url))
            .collect();
        let fresh = pinned_table();
        let fresh: Vec<(&str, &str)> = fresh
            .iter()
            .map(|row| (row.resource_type.as_str(), row.url.as_str()))
            .collect();
        assert_eq!(checked_in, fresh);
        assert!(frevo_model::r4::profiles::profiles_for("OperationDefinition").is_empty());
        assert_eq!(
            frevo_model::r4::profiles::profiles_for("Group"),
            [
                "http://hl7.org/fhir/StructureDefinition/actualgroup",
                "http://hl7.org/fhir/StructureDefinition/groupdefinition",
            ]
        );
    }
}
