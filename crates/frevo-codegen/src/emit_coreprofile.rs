//! Writing `profiles.rs`: the generated R4 core-profile table.
//!
//! [`crate::coreprofile`] builds the rows; this module writes them out as
//! calls of a `const fn`. Every R4 call is wider than `rustfmt`'s
//! `fn_call_width`, so [`crate::rustsrc::array_statement`] lays each one out
//! an argument per line, as `rustfmt` does, and `codegen.output.004` holds the
//! two to the same bytes.

use std::collections::BTreeSet;

use crate::coreprofile::CoreProfile;
use crate::emit::{GeneratedFile, header};
use crate::pin::PackagePin;
use crate::rustsrc::{Item, array_statement, quote};

/// The core-profile table: `profiles.rs`.
pub fn profiles_file(pin: &PackagePin, rows: &[CoreProfile]) -> GeneratedFile {
    let mut source = header(pin);
    source.push_str(&doc(rows));
    source.push_str(PREAMBLE);
    let items: Vec<Item> = rows
        .iter()
        .map(|row| Item::call("p", vec![quote(&row.resource_type), quote(&row.url)]))
        .collect();
    source.push_str(&format!(
        "\n/// Every core profile, by resource type and then URL, which is the order of\n\
         /// HAPI's `TreeMultimap`. There are {}.\n",
        rows.len()
    ));
    source.push_str(&array_statement(
        0,
        "pub const CORE_PROFILES: &[CoreProfile] = ",
        &items,
        ";",
    ));
    source.push_str(LOOKUP);
    GeneratedFile::new("profiles.rs", &source)
}

fn doc(rows: &[CoreProfile]) -> String {
    let types: BTreeSet<&str> = rows.iter().map(|row| row.resource_type.as_str()).collect();
    format!(
        "\n//! The generated R4 core-profile table.\n\
         //!\n\
         //! {rows} resource-kind StructureDefinitions of the package over {types}\n\
         //! resource types: every one whose `baseDefinition` is neither\n\
         //! `DomainResource` nor `Resource`, keyed by its first snapshot element's\n\
         //! path. That is the rule of HAPI's\n\
         //! `ServerCapabilityStatementProvider.getSupportedProfileMultimap`, and\n\
         //! the input of a CapabilityStatement's `rest.resource.supportedProfile`.\n\
         //! `Resource` itself declares no `baseDefinition`, so the rule keeps it.\n",
        rows = rows.len(),
        types = types.len(),
    )
}

const PREAMBLE: &str = "\n\
/// One profile, under the resource type it constrains.\n\
#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n\
pub struct CoreProfile {\n\
\x20   /// The resource type the profile is listed under.\n\
\x20   pub resource_type: &'static str,\n\
\x20   /// `StructureDefinition.url`.\n\
\x20   pub url: &'static str,\n\
}\n\
\n\
/// One row.\n\
const fn p(resource_type: &'static str, url: &'static str) -> CoreProfile {\n\
\x20   CoreProfile { resource_type, url }\n\
}\n";

const LOOKUP: &str = "\n\
/// The core profiles listed under one resource type, in URL order; empty for a\n\
/// type the package profiles nowhere.\n\
pub fn profiles_for(resource_type: &str) -> Vec<&'static str> {\n\
\x20   CORE_PROFILES\n\
\x20       .iter()\n\
\x20       .filter(|row| row.resource_type == resource_type)\n\
\x20       .map(|row| row.url)\n\
\x20       .collect()\n\
}\n";
