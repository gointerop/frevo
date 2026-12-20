//! Which of HAPI's two FHIRPath workers an engine stands for
//! (`path.quantity.028`).
//!
//! Derived from hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/HapiWorkerContext.java
//! (`getUcumService` at `:371-374`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae,
//! and from the nine `worker.getUcumService()` call sites of
//! org.hl7.fhir.core/org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/fhirpath/FHIRPathEngine.java
//! at 73c432b5f43ddbce979978a760ec4aa81e929094.
//! Original work Copyright University Health Network (`HapiWorkerContext`) and
//! HL7, Inc. and contributors (`FHIRPathEngine`), licensed under the Apache
//! License, Version 2.0.
//! Modified by the Frevo authors: the worker is a value fixed when an
//! evaluator is built rather than an object the engine calls, and its throw is
//! an execution error that names the Java class it stands for.

use super::EvalError;

/// The worker an [`Evaluator`](super::Evaluator) asks for UCUM.
///
/// HAPI FHIR 8.12.0 runs FHIRPath over two workers that answer
/// `getUcumService()` differently, and the difference is observable at every
/// quantity operation that needs unit conversion:
///
/// - [`Worker::ServerFacing`] is `HapiWorkerContext`, the worker `FhirPathR4`
///   and `SearchParamExtractorR4` build their engine over. Its
///   `getUcumService()` throws `UnsupportedOperationException("HAPI-0274: ")`,
///   so equality and equivalence of two valued quantities, an ordered
///   comparison of quantities whose units differ, `*` and `/` of two
///   quantities, and `comparable()` of two different UCUM codes fail. It never
///   reads `ucum-essence.xml`. This is the **default**: an evaluator built with
///   no worker chosen is server-facing.
/// - [`Worker::Suite`] is the pinned FHIRPath suite's worker
///   (`TestingUtilities.context()`), which holds a `UcumEssenceService` over the
///   essence data ([`install_ucum_essence`](super::install_ucum_essence),
///   [`UCUM_ESSENCE_ENV`](super::UCUM_ESSENCE_ENV)). It is an explicit choice.
///
/// The worker is independent of [`EngineSettings`](super::EngineSettings), the
/// host service, the application context and the time zone, and no
/// configuration key selects it. It splits only the UCUM call sites; every
/// other behaviour is the same under both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Worker {
    /// `HapiWorkerContext`: no UCUM service (`HAPI-0274: `).
    #[default]
    ServerFacing,
    /// `TestingUtilities.context()`: a UCUM service over the essence data.
    Suite,
}

impl Worker {
    /// `worker.getUcumService()` where the engine asks it: nothing under the
    /// suite worker, whose service the caller then uses (and loads lazily, as
    /// before), and the `HAPI-0274: ` throw under the server-facing worker.
    #[inline]
    pub(super) fn ask_ucum(self) -> Result<(), EvalError> {
        match self {
            Worker::Suite => Ok(()),
            Worker::ServerFacing => Err(EvalError::no_ucum_service()),
        }
    }
}
