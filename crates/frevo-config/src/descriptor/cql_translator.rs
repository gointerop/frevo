// Derived from clinical_quality_language at c41c21f5616a0da82d49e32a9cc3a5b3ca299bc2:
// cql-to-elm/src/commonMain/kotlin/org/cqframework/cql/cql2elm/{CqlCompilerException,LibraryBuilder,CqlTranslator}.kt.
// Original work Copyright 2014+ The University of Utah and contributors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: three enum classes are restated as constant lists; no Kotlin
// code is translated.

//! The CQL translator 5.4.0 enums that `CqlCompilerProperties` binds (design.md section 5.1;
//! config.key.003, config.relaxed.004). The constants are in declaration order, which is
//! their ordinals (config.coerce.026), and keep their mixed case: the lenient enum converter
//! matches `error` to `Error` (config.relaxed.004).

use crate::convert::EnumType;

/// `org.cqframework.cql.cql2elm.CqlCompilerException$ErrorSeverity`.
pub static ERROR_SEVERITY: EnumType = EnumType {
    class: "org.cqframework.cql.cql2elm.CqlCompilerException$ErrorSeverity",
    constants: &["Info", "Warning", "Error"],
};

/// `org.cqframework.cql.cql2elm.LibraryBuilder$SignatureLevel`.
pub static SIGNATURE_LEVEL: EnumType = EnumType {
    class: "org.cqframework.cql.cql2elm.LibraryBuilder$SignatureLevel",
    constants: &["None", "Differing", "Overloads", "All"],
};

/// `org.cqframework.cql.cql2elm.CqlTranslator$Format`.
pub static TRANSLATOR_FORMAT: EnumType = EnumType {
    class: "org.cqframework.cql.cql2elm.CqlTranslator$Format",
    constants: &["XML", "JSON", "COFFEE"],
};
