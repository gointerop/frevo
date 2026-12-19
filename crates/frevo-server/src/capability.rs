// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/provider/ServerCapabilityStatementProvider.java
// (`getServerConformance`, `conformanceDate`, `getSupportedProfileMultimap`,
// `transformRelativeUrls`, `getHl7BaseUrl`),
// hapi-fhir/hapi-fhir-jpaserver-base/src/main/java/ca/uhn/fhir/jpa/provider/JpaCapabilityStatementProvider.java
// (`postProcess`, `postProcessRestResource`),
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServerConfiguration.java
// (`collectMethodBindings`) and
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/util/ResourceSearchParams.java
// (`makeCopy`),
// hapi-fhir/hapi-fhir-jpaserver-searchparam/src/main/java/ca/uhn/fhir/jpa/searchparam/registry/ReadOnlySearchParamCache.java
// (the registry's insertion order) and
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/context/RuntimeResourceDefinition.java
// (`getResourceProfile`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae, and
// hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java
// (`setImplementationDescription`) and .../common/FhirServerConfigCommon.java
// (`setAllowMultipleDelete`) at 377e6eba316920082e6a90551b488e4599a71eb8.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., and Copyright 2014-present University
// Health Network, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the statement is written as compact JSON bytes in the
// resource's element order from a template made once at start-up, over Frevo's wiring
// registry and `frevo-model`'s generated search-parameter table; the identity strings are
// Frevo's (DEV-0040) and the formats the encodings Frevo writes (DEV-0039); no Java code is
// translated.

//! The CapabilityStatement (design.md section 8; server.metadata.002-.014, .019).
//!
//! Two pieces:
//!
//! - **The wiring registry** ([`Wiring`]): the bindings the server serves, the one list that
//!   both routing ([`crate::route`]) and the statement describe, so the statement cannot claim
//!   what is not served. This change registers the conformance provider's `OperationDefinition`
//!   read alone (server.metadata.002, .003, .014; server.route.010); each later change appends
//!   its bindings.
//! - **The generator** ([`Generator`]): `ServerCapabilityStatementProvider.getServerConformance`
//!   with `JpaCapabilityStatementProvider`'s post-processing, as HAPI 8.12.0 generates it for a
//!   `RestfulServer` holding exactly that wiring. Everything that does not change between two
//!   generations (all but the `id` and `implementation.url`) is encoded once, when the
//!   generator is built; a generation writes a fresh version-4 UUID and the request's server
//!   address between those bytes and makes the [`Encoded`] forms, so what is served is bytes,
//!   never a parsed or re-serialised resource (constitution section 6, principle 1). The
//!   CapabilityStatement cache ([`cache::Cache`], server.metadata.015-.018) stores a
//!   [`Generated`].
//!
//! The document's members are written in the R4 resource's element order (server.metadata.004),
//! which is the order HAPI's JSON encoder writes them in whatever order the provider sets
//! them: `resourceType`, `id`, `text`, `name`, `status`, `date`, `publisher`, `kind`,
//! `software`, `implementation`, `fhirVersion`, `format`, `patchFormat`, `rest`.

use std::fmt::Write as _;

use axum::http::header::CONTENT_LOCATION;
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use frevo_config::binder::BeanValue;
use frevo_config::config::app as keys;
use frevo_model::r4::profiles;
use frevo_model::r4::searchparam::{self, SearchParamRow};
use frevo_model::r4::types::TABLES;

use crate::params::java_map::JavaHashMap;
use crate::pipeline::{self, RequestContext};
use crate::respond::{self, Encoded};

pub mod cache;

pub use cache::{Cache, metadata_handler};

/// `RestfulServerConfiguration.getServerName`, Frevo's (DEV-0040): HAPI's is
/// `HAPI FHIR Server` (server.metadata.006, .009).
pub const SERVER_NAME: &str = "Frevo";

/// `RestfulServerConfiguration.getServerVersion`, Frevo's (DEV-0040): the `frevo` package
/// version, where HAPI's is `8.12.0` (server.metadata.009).
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The implementation description `StarterJpaConfig` sets for R4, Frevo's (DEV-0040): HAPI's
/// is `HAPI FHIR R4 Server` (server.metadata.010).
pub const IMPLEMENTATION_DESCRIPTION: &str = "Frevo R4 Server";

/// The conformance date (server.metadata.007, oracle finding O-1, decision 11): the
/// `Build-Time` of the manifest the pinned image's `RestfulServer` reads, as `InstantDt`
/// writes it (second precision, `Z`). A constant: no clock is read for it.
pub const DATE: &str = "2026-10-02T19:32:18Z";

/// `ServerCapabilityStatementProvider`'s default publisher (server.metadata.008).
pub const PUBLISHER: &str = "Not provided";

/// `FhirVersionEnum.R4.getFhirVersionString()`; only R4 starts (DEV-0041, server.start.015).
pub const FHIR_VERSION: &str = "4.0.1";

/// `format` (server.metadata.012): the encodings Frevo writes, `Constants.CT_FHIR_JSON_NEW`
/// and `Constants.FORMAT_JSON` (DEV-0039). HAPI adds the XML pair before them and the Turtle
/// pair after them.
pub const FORMATS: [&str; 2] = ["application/fhir+json", "json"];

/// `patchFormat` (server.metadata.013): `JpaCapabilityStatementProvider.postProcess` adds
/// them unconditionally, in this order.
pub const PATCH_FORMATS: [&str; 4] = [
    "application/fhir+json",
    "application/fhir+xml",
    "application/json-patch+json",
    "application/xml-patch+xml",
];

/// `getHl7BaseUrl(R4)`: what `transformRelativeUrls` puts before a relative link.
const HL7_BASE_URL: &str = "https://hl7.org/fhir/R4/";

/// The resource type of the conformance provider's read (server.metadata.014).
pub const OPERATION_DEFINITION: &str = "OperationDefinition";

/// `RestfulServer.getServerBaseForRequest` appends this before the id in `Content-Location`
/// (server.header.006).
const CAPABILITY_STATEMENT: &str = "CapabilityStatement";

// ---------------------------------------------------------------------------------------
// the wiring registry
// ---------------------------------------------------------------------------------------

/// A type- or instance-level interaction a binding serves (`RestOperationTypeEnum`), by its
/// `CapabilityStatement.rest.resource.interaction.code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Interaction {
    /// `read`.
    Read,
}

impl Interaction {
    /// The interaction's code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Read => "read",
        }
    }
}

/// One binding of the wiring registry: a resource type and the interaction a method of a
/// provider serves for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Binding {
    /// The resource type (`ResourceBinding.getResourceName`).
    pub resource_type: &'static str,
    /// The interaction.
    pub interaction: Interaction,
}

/// The wiring registry (design.md section 8): every binding the server serves, in
/// registration order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wiring {
    bindings: Vec<Binding>,
}

impl Wiring {
    /// This change's wiring (`harness/server-probe/wiring.yaml`): the conformance provider's
    /// `OperationDefinition` read (`readOperationDefinition`, server.route.010), which every
    /// HAPI server has; no resource provider, system provider, plain provider or global
    /// operation.
    #[must_use]
    pub fn skeleton() -> Self {
        Self {
            bindings: vec![Binding {
                resource_type: OPERATION_DEFINITION,
                interaction: Interaction::Read,
            }],
        }
    }

    /// The bindings, in registration order.
    #[must_use]
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// Whether `resource_type` has a binding serving `interaction`.
    #[must_use]
    pub fn serves(&self, resource_type: &str, interaction: Interaction) -> bool {
        self.bindings
            .iter()
            .any(|b| b.resource_type == resource_type && b.interaction == interaction)
    }

    /// `RestfulServerConfiguration.collectMethodBindings`: the resource types with a binding,
    /// in a `TreeMap`'s order (`String.compareTo`, which for the ASCII names of resource types
    /// is byte order), each with its interactions in registration order, once each (the
    /// provider's `resourceOps` set).
    #[must_use]
    pub fn resources(&self) -> Vec<(&'static str, Vec<Interaction>)> {
        let mut out: Vec<(&'static str, Vec<Interaction>)> = Vec::new();
        for b in &self.bindings {
            match out.iter_mut().find(|(t, _)| *t == b.resource_type) {
                Some((_, ops)) => {
                    if !ops.contains(&b.interaction) {
                        ops.push(b.interaction);
                    }
                }
                None => out.push((b.resource_type, vec![b.interaction])),
            }
        }
        out.sort_by(|a, b| a.0.cmp(b.0));
        out
    }
}

impl Default for Wiring {
    fn default() -> Self {
        Self::skeleton()
    }
}

// ---------------------------------------------------------------------------------------
// the settings the statement reads
// ---------------------------------------------------------------------------------------

/// What the statement reads from `hapi.fhir.*`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Settings {
    /// `hapi.fhir.allow_multiple_delete` (`JpaStorageSettings.isAllowMultipleDelete`):
    /// `conditionalDelete` is `multiple` when set, else `single` (server.metadata.014).
    pub allow_multiple_delete: bool,
}

impl Settings {
    /// The settings of the bound `hapi.fhir` bean; the class defaults without one. A `null`
    /// `allow_multiple_delete` reads as `false` (HAPI's start would fail unboxing it;
    /// implementation-notes.md, task 16).
    #[must_use]
    pub fn from_app(app: Option<&BeanValue>) -> Self {
        Self {
            allow_multiple_delete: app.and_then(|a| a.read(keys::ALLOW_MULTIPLE_DELETE))
                == Some(true),
        }
    }
}

// ---------------------------------------------------------------------------------------
// the generator
// ---------------------------------------------------------------------------------------

/// One generated CapabilityStatement: its `id` and its body in every form an answer sends.
#[derive(Debug)]
pub struct Generated {
    id: String,
    encoded: Encoded,
}

impl Generated {
    /// The statement's `id` (server.metadata.005).
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The statement's body, compact and pretty (and their gzip forms on first use).
    #[must_use]
    pub fn encoded(&self) -> &Encoded {
        &self.encoded
    }

    /// The answer to the request of `context`: `200`, the body as the request negotiated it
    /// (server.negotiate.009, .012-.014; no body for `HEAD`, which the listener drops), and
    /// `Content-Location: <this request's server base>/CapabilityStatement/<id>`
    /// (server.header.006). The pipeline adds `X-Powered-By` and `X-Request-ID`.
    #[must_use]
    pub fn respond(&self, context: &RequestContext) -> Response {
        let mut response = respond::write_encoded(
            StatusCode::OK,
            &self.encoded,
            &context.negotiated,
            context.respond_gzip,
        );
        let location = format!(
            "{}/{CAPABILITY_STATEMENT}/{}",
            context.server_base(),
            self.id
        );
        let value = HeaderValue::from_str(&location)
            .or_else(|_| HeaderValue::from_bytes(&pipeline::latin1(&location)));
        if let Ok(value) = value {
            response.headers_mut().insert(CONTENT_LOCATION, value);
        }
        response
    }
}

/// `getServerConformance` for one wiring and configuration, encoded once: the bytes before
/// the `id`, between the `id` and `implementation.url`, and after it.
#[derive(Debug, Clone)]
pub struct Generator {
    /// `{"resourceType":"CapabilityStatement","id":`
    head: Vec<u8>,
    /// From `,"text":` to `"description":"…"` inside `implementation`.
    middle: Vec<u8>,
    /// From the end of `implementation` to the end of the document.
    tail: Vec<u8>,
}

impl Generator {
    /// The generator for `wiring` with `settings`.
    #[must_use]
    pub fn new(wiring: &Wiring, settings: Settings) -> Self {
        respond::work::encoded();
        let head = br#"{"resourceType":"CapabilityStatement","id":"#.to_vec();

        let mut middle = String::with_capacity(512);
        middle.push_str(r#","text":{"status":"generated","div":"#);
        push_json_string(
            &mut middle,
            &format!("<div xmlns=\"http://www.w3.org/1999/xhtml\">{SERVER_NAME}</div>"),
        );
        middle.push_str(r#"},"name":"RestServer","status":"active","date":"#);
        push_json_string(&mut middle, DATE);
        middle.push_str(r#","publisher":"#);
        push_json_string(&mut middle, PUBLISHER);
        middle.push_str(r#","kind":"instance","software":{"name":"#);
        push_json_string(&mut middle, SERVER_NAME);
        middle.push_str(r#","version":"#);
        push_json_string(&mut middle, SERVER_VERSION);
        middle.push_str(r#"},"implementation":{"description":"#);
        push_json_string(&mut middle, IMPLEMENTATION_DESCRIPTION);

        let mut tail = String::with_capacity(16 * 1024);
        tail.push_str(r#"},"fhirVersion":"#);
        push_json_string(&mut tail, FHIR_VERSION);
        tail.push_str(r#","format":"#);
        push_json_strings(&mut tail, &FORMATS);
        tail.push_str(r#","patchFormat":"#);
        push_json_strings(&mut tail, &PATCH_FORMATS);
        tail.push_str(r#","rest":[{"mode":"server""#);
        let resources = wiring.resources();
        if !resources.is_empty() {
            tail.push_str(r#","resource":["#);
            for (i, (resource_type, interactions)) in resources.iter().enumerate() {
                if i > 0 {
                    tail.push(',');
                }
                push_resource(&mut tail, resource_type, interactions, settings);
            }
            tail.push(']');
        }
        tail.push_str("}]}");

        Self {
            head,
            middle: middle.into_bytes(),
            tail: tail.into_bytes(),
        }
    }

    /// One generation (server.metadata.005, .010): a new random version-4 UUID as the `id`
    /// and `server_address`, what the request's server-address strategy determined
    /// ([`RequestContext::server_address`]), as `implementation.url`. A blank address is
    /// omitted, as HAPI's encoder omits a blank primitive.
    #[must_use]
    pub fn generate(&self, server_address: &str) -> Generated {
        respond::work::encoded();
        let id = new_uuid();
        let mut url = String::new();
        // `PrimitiveType.isEmpty`: a blank value is not written
        if !server_address.chars().all(char::is_whitespace) {
            url.push_str(r#","url":"#);
            push_json_string(&mut url, server_address);
        }
        let mut compact = Vec::with_capacity(
            self.head.len() + id.len() + 2 + self.middle.len() + url.len() + self.tail.len(),
        );
        compact.extend_from_slice(&self.head);
        compact.push(b'"');
        compact.extend_from_slice(id.as_bytes());
        compact.push(b'"');
        compact.extend_from_slice(&self.middle);
        compact.extend_from_slice(url.as_bytes());
        compact.extend_from_slice(&self.tail);
        Generated {
            id,
            encoded: Encoded::new(compact),
        }
    }
}

/// One `rest.resource` entry (server.metadata.014): `type`, `profile`, `supportedProfile`,
/// `interaction`, then `JpaCapabilityStatementProvider.postProcessRestResource`'s `versioning`
/// and `conditionalDelete`, then `searchParam`, in the element order. No resource-count
/// extension: no resource is stored in this change.
fn push_resource(
    out: &mut String,
    resource_type: &str,
    interactions: &[Interaction],
    settings: Settings,
) {
    out.push_str(r#"{"type":"#);
    push_json_string(out, resource_type);
    out.push_str(r#","profile":"#);
    push_json_string(out, &resource_profile(resource_type));
    let profiles = supported_profiles(resource_type);
    if !profiles.is_empty() {
        out.push_str(r#","supportedProfile":"#);
        push_json_strings(out, &profiles);
    }
    if !interactions.is_empty() {
        out.push_str(r#","interaction":["#);
        for (i, interaction) in interactions.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(r#"{"code":"#);
            push_json_string(out, interaction.code());
            out.push('}');
        }
        out.push(']');
    }
    out.push_str(r#","versioning":"versioned-update","conditionalDelete":"#);
    push_json_string(
        out,
        if settings.allow_multiple_delete {
            "multiple"
        } else {
            "single"
        },
    );
    let params = search_params(resource_type);
    if !params.is_empty() {
        out.push_str(r#","searchParam":["#);
        for (i, row) in params.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            push_search_param(out, row);
        }
        out.push(']');
    }
    out.push('}');
}

/// `RuntimeResourceDefinition.getResourceProfile(serverBase)` for a core resource type: its
/// core StructureDefinition's URL, which is absolute, so the server base is not used.
fn resource_profile(resource_type: &str) -> String {
    format!("http://hl7.org/fhir/StructureDefinition/{resource_type}")
}

/// `getSupportedProfileMultimap` for one type, sorted: the URLs of the resource-kind
/// StructureDefinitions on it whose base is not `DomainResource` or `Resource`, among those
/// the validation-support chain holds. With the packaged configuration the chain is the R4
/// core package alone, read from `frevo-model`'s generated core-profile table (design.md
/// section 8), which has none on any type this change wires (server.metadata.014, oracle
/// finding O-2), so the member is omitted. The packages later changes load extend this list.
fn supported_profiles(resource_type: &str) -> Vec<&'static str> {
    profiles::profiles_for(resource_type)
}

/// One `searchParam` entry: `name`, `definition`, `type`, `documentation`, in the element
/// order; `documentation` is the description with relative links made absolute
/// (`transformRelativeUrls`), omitted when the description is blank.
fn push_search_param(out: &mut String, row: &SearchParamRow) {
    out.push_str(r#"{"name":"#);
    push_json_string(out, row.code);
    if !row.url.trim().is_empty() {
        out.push_str(r#","definition":"#);
        push_json_string(out, row.url);
    }
    out.push_str(r#","type":"#);
    push_json_string(out, row.search_type);
    if let Some(description) = description(row).filter(|d| !d.trim().is_empty()) {
        out.push_str(r#","documentation":"#);
        push_json_string(out, &transform_relative_urls(description));
    }
    out.push('}');
}

/// A search parameter's `SearchParameter.description`: the `description` column of
/// `frevo-model`'s generated search-parameter table (design.md sections 8 and 13).
fn description(row: &SearchParamRow) -> Option<&'static str> {
    row.description
}

/// `ServerCapabilityStatementProvider.transformRelativeUrls` for R4: every
/// `](<name>.html[#<fragment>])` link, `<name>` a lower-case letter then lower-case letters,
/// digits and `-`, gets `https://hl7.org/fhir/R4/` before its target
/// (`RELATIVE_LINK_PATTERN`).
#[must_use]
pub fn transform_relative_urls(description: &str) -> String {
    let bytes = description.as_bytes();
    let mut out = String::with_capacity(description.len() + 64);
    let mut copied = 0;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b']'
            && bytes[i + 1] == b'('
            && let Some(len) = relative_link(&bytes[i + 2..])
        {
            out.push_str(&description[copied..i + 2]);
            out.push_str(HL7_BASE_URL);
            out.push_str(&description[i + 2..i + 2 + len]);
            out.push(')');
            i += 2 + len + 1;
            copied = i;
            continue;
        }
        i += 1;
    }
    out.push_str(&description[copied..]);
    out
}

/// The length of `[a-z][a-z0-9-]*\.html(?:#[^)]*)?` at the start of `s` when a `)` follows
/// it (Java's backtracking finds no other match: the name cannot contain `.`, and the
/// fragment runs to the first `)`).
fn relative_link(s: &[u8]) -> Option<usize> {
    if !s.first().is_some_and(u8::is_ascii_lowercase) {
        return None;
    }
    let mut j = 1;
    while j < s.len() && (s[j].is_ascii_lowercase() || s[j].is_ascii_digit() || s[j] == b'-') {
        j += 1;
    }
    if !s[j..].starts_with(b".html") {
        return None;
    }
    j += 5;
    if s.get(j) == Some(&b'#') {
        j += 1;
        while j < s.len() && s[j] != b')' {
            j += 1;
        }
    }
    (s.get(j) == Some(&b')')).then_some(j)
}

/// The JPA search-parameter registry's active parameters for `resource_type`, in the order
/// the statement lists them (server.metadata.014).
///
/// **Which.** The parameters of the R4 package that apply to the type (its own and those
/// declared on `DomainResource` and `Resource`), less those that declare no expression
/// (`_text`, `_content`, `_query`), which HAPI's registry does not hold (record of case
/// `server.metadata.014-a`); one per name, the first met.
///
/// **Order.** `ResourceSearchParams.makeCopy` iterates a `java.util.HashMap` copy of the
/// registry's map, keyed by name: the buckets of a table sized for the number of names, and
/// within one bucket the registry's insertion order, which is the order of the package's
/// search-parameter bundle as `ReadOnlySearchParamCache` reads it: the parameters declared on
/// `Resource` and `DomainResource` first, then by the first base each declares, then by code.
#[must_use]
pub fn search_params(resource_type: &str) -> Vec<&'static SearchParamRow> {
    let mut chain = vec![resource_type];
    let mut next = TABLES.base_type(resource_type);
    while let Some(base) = next {
        chain.push(base);
        next = TABLES.base_type(base);
    }
    let mut rows: Vec<&'static SearchParamRow> = searchparam::applicable_to(&chain)
        .into_iter()
        .filter(|row| row.expression.is_some())
        .collect();
    rows.sort_by(|a, b| bundle_key(a).cmp(&bundle_key(b)));
    let mut unique: Vec<&'static SearchParamRow> = Vec::with_capacity(rows.len());
    for row in rows {
        if !unique.iter().any(|u| u.code == row.code) {
            unique.push(row);
        }
    }
    // the registry's map, filled in insertion order (`putIfAbsent`)
    let mut registry = JavaHashMap::new();
    for (i, row) in unique.iter().enumerate() {
        registry.put(row.code, i);
    }
    // `new HashMap<>(registryMap)`, filled in the registry's iteration order
    let mut copy = JavaHashMap::presized_copy(unique.len());
    for i in registry.iteration_order() {
        copy.put(unique[i].code, i);
    }
    copy.iteration_order()
        .into_iter()
        .map(|i| unique[i])
        .collect()
}

/// A row's place in the package's search-parameter bundle: the `Resource` and
/// `DomainResource` parameters first, then by the first declared base, then by code.
fn bundle_key(row: &SearchParamRow) -> (u8, &'static str, &'static str) {
    let first = row.declared_bases.first().copied().unwrap_or(row.base);
    if first == "Resource" || first == "DomainResource" {
        (0, "", row.code)
    } else {
        (1, first, row.code)
    }
}

// ---------------------------------------------------------------------------------------
// the id and JSON strings
// ---------------------------------------------------------------------------------------

/// `UUID.randomUUID().toString()`: a random version-4 UUID in lower-case hex with hyphens
/// (server.metadata.005), from the operating system's random source (ADR 0008).
#[must_use]
pub fn new_uuid() -> String {
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        pipeline::fallback_bytes(&mut b);
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let mut s = String::with_capacity(36);
    for (i, byte) in b.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            s.push('-');
        }
        let _ = write!(s, "{byte:02x}");
    }
    s
}

/// Appends `s` as a JSON string, escaped as HAPI's Jackson writer escapes it: `"`, `\` and
/// the control characters, the short forms where JSON has one; everything else as it is.
fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Appends a JSON array of strings.
fn push_json_strings(out: &mut String, items: &[&str]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_string(out, item);
    }
    out.push(']');
}

#[cfg(test)]
mod tests;
