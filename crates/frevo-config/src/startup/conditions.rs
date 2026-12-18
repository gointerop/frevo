// Derived from hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/context/FhirVersionEnum.java
// (`forVersionString`, the constants' version strings) at
// 7ab4c7c7c49281496faa1b3c2498a652457669ae, from
// hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/annotations/{OnDSTU2Condition,OnDSTU3Condition,OnR4Condition,OnR4BCondition,OnR5Condition}.java,
// .../starter/util/EnvironmentHelper.java (`getPropertiesStartingWith`, `getAllProperties`)
// at 377e6eba316920082e6a90551b488e4599a71eb8, and from
// spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/condition/OnPropertyCondition.java
// (`Spec.collectProperties`, `Spec.isMatch`) at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2014-present University Health Network and 2012-present the original
// author or authors, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the predicates are pure functions of the values the
// environment gives, and Java's `String.toUpperCase` and `equalsIgnoreCase` are restated
// over Rust's Unicode case mappings.

//! The starter's condition predicates (design.md section 6; config.gate.002-.016, .021).

use crate::sources::mapped::ConfigurationPropertySource;

/// `FhirVersionEnum`'s constants, in declaration order (`values()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FhirVersion {
    /// `DSTU2`.
    Dstu2,
    /// `DSTU2_HL7ORG`.
    Dstu2Hl7Org,
    /// `DSTU2_1`.
    Dstu2_1,
    /// `DSTU3`.
    Dstu3,
    /// `R4`.
    R4,
    /// `R4B`.
    R4B,
    /// `R5`.
    R5,
}

impl FhirVersion {
    /// `values()`.
    pub const ALL: [Self; 7] = [
        Self::Dstu2,
        Self::Dstu2Hl7Org,
        Self::Dstu2_1,
        Self::Dstu3,
        Self::R4,
        Self::R4B,
        Self::R5,
    ];

    /// `getFhirVersionString()`: the version of each model in the pinned image
    /// (config.gate.002).
    #[must_use]
    pub const fn version_string(self) -> &'static str {
        match self {
            Self::Dstu2 | Self::Dstu2Hl7Org => "1.0.2",
            Self::Dstu2_1 => "1.4.0",
            Self::Dstu3 => "3.0.2",
            Self::R4 => "4.0.1",
            Self::R4B => "4.3.0",
            Self::R5 => "5.0.0",
        }
    }

    /// The suffix of the starter's and HAPI's version-specific class and bean names
    /// (`FhirServerConfig<V>`, `mySystemDao<V>`; config.read.007), for the five versions
    /// the starter has a configuration class for.
    #[must_use]
    pub const fn class_suffix(self) -> Option<&'static str> {
        match self {
            Self::Dstu2 => Some("Dstu2"),
            Self::Dstu3 => Some("Dstu3"),
            Self::R4 => Some("R4"),
            Self::R4B => Some("R4B"),
            Self::R5 => Some("R5"),
            Self::Dstu2Hl7Org | Self::Dstu2_1 => None,
        }
    }
}

/// `FhirVersionEnum.forVersionString(text)`: the text cut before its second `.` (when the
/// first `.` is not its first character), then the first constant whose version string
/// starts with it, else the names `DSTU2`, `DSTU3`, `STU3`, `R4`, `R4B`, `R5`.
#[must_use]
pub fn for_version_string(text: &str) -> Option<FhirVersion> {
    let mut version = text;
    if let Some(first) = text.find('.').filter(|&i| i > 0) {
        if let Some(second) = text[first + 1..].find('.') {
            version = &text[..first + 1 + second];
        }
    }
    if let Some(v) = FhirVersion::ALL
        .into_iter()
        .find(|v| v.version_string().starts_with(version))
    {
        return Some(v);
    }
    match text {
        "DSTU2" => Some(FhirVersion::Dstu2),
        "DSTU3" | "STU3" => Some(FhirVersion::Dstu3),
        "R4" => Some(FhirVersion::R4),
        "R4B" => Some(FhirVersion::R4B),
        "R5" => Some(FhirVersion::R5),
        _ => None,
    }
}

/// `String.toUpperCase()`.
#[must_use]
pub fn java_upper_case(text: &str) -> String {
    text.to_uppercase()
}

/// `Character.toUpperCase(char)`: the simple mapping, so a character whose upper case is
/// several characters is unchanged.
fn simple_upper(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

/// `Character.toLowerCase(char)`, the simple mapping.
fn simple_lower(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// `String.equalsIgnoreCase`: the same length in UTF-16 units, and each pair of units equal,
/// equal in upper case, or equal in the lower case of their upper case.
#[must_use]
pub fn java_equals_ignore_case(a: &str, b: &str) -> bool {
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    a.len() == b.len()
        && a.iter().zip(&b).all(|(&x, &y)| {
            if x == y {
                return true;
            }
            let (Some(x), Some(y)) = (char::from_u32(x.into()), char::from_u32(y.into())) else {
                return false;
            };
            let (ux, uy) = (simple_upper(x), simple_upper(y));
            ux == uy || simple_lower(ux) == simple_lower(uy)
        })
}

/// `Boolean.parseBoolean(text)`.
#[must_use]
pub fn parse_boolean(text: Option<&str>) -> bool {
    text.is_some_and(|t| java_equals_ignore_case(t, "true"))
}

/// `OnPropertyCondition.Spec.isMatch(value, havingValue)`: equal ignoring case to a
/// non-empty `havingValue`, else anything but `false` ignoring case (including no value).
#[must_use]
pub fn property_matches(value: Option<&str>, having_value: &str) -> bool {
    if having_value.is_empty() {
        !value.is_some_and(|v| java_equals_ignore_case(v, "false"))
    } else {
        value.is_some_and(|v| java_equals_ignore_case(having_value, v))
    }
}

/// `EnvironmentHelper.getPropertiesStartingWith(environment, prefix)` is not empty: some
/// enumerable property source has a name, as that source spells it, that starts with
/// `prefix` (`FhirTesterConfigCondition`; config.gate.016, .022). The `random` and
/// `configurationProperties` sources are not enumerable.
#[must_use]
pub fn any_name_starts_with(
    sources: &[std::sync::Arc<ConfigurationPropertySource>],
    prefix: &str,
) -> bool {
    sources.iter().any(|s| {
        s.source()
            .property_names()
            .iter()
            .any(|n| n.starts_with(prefix))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: config.gate.002, config.gate.003, config.gate.004
    // DEBT-0023
    #[test]
    fn for_version_string_as_hapi_defines_it() {
        let cases = [
            ("R4", Some(FhirVersion::R4)),
            ("R4B", Some(FhirVersion::R4B)),
            ("R5", Some(FhirVersion::R5)),
            ("DSTU2", Some(FhirVersion::Dstu2)),
            ("DSTU3", Some(FhirVersion::Dstu3)),
            ("STU3", Some(FhirVersion::Dstu3)),
            ("", Some(FhirVersion::Dstu2)),
            ("4.0", Some(FhirVersion::R4)),
            ("4.0.1", Some(FhirVersion::R4)),
            ("4.3.0", Some(FhirVersion::R4B)),
            ("1.4", Some(FhirVersion::Dstu2_1)),
            ("1", Some(FhirVersion::Dstu2)),
            ("R-4", None),
            ("DSTU2_HL7ORG", None),
            (".5.0", None),
        ];
        for (text, expected) in cases {
            assert_eq!(for_version_string(text), expected, "{text:?}");
        }
    }

    #[test]
    fn equals_ignore_case_as_java_compares() {
        assert!(java_equals_ignore_case("TRUE", "true"));
        assert!(java_equals_ignore_case("File-System", "FILE-SYSTEM"));
        // U+017F LATIN SMALL LETTER LONG S upper-cases to `S`.
        assert!(java_equals_ignore_case("fal\u{17f}e", "false"));
        assert!(!java_equals_ignore_case("yes", "true"));
        assert!(!java_equals_ignore_case("true ", "true"));
        assert!(parse_boolean(Some("tRuE")));
        assert!(!parse_boolean(Some("1")));
        assert!(!parse_boolean(None));
    }

    // covers: config.gate.007, config.gate.008, config.gate.010
    // DEBT-0022
    #[test]
    fn on_property_matches_as_spring_boot_matches() {
        assert!(property_matches(Some("no"), ""));
        assert!(property_matches(Some(""), ""));
        assert!(property_matches(None, ""));
        assert!(!property_matches(Some("FALSE"), ""));
        assert!(property_matches(Some("TRUE"), "true"));
        assert!(!property_matches(Some("yes"), "true"));
        assert!(!property_matches(None, "true"));
    }
}
