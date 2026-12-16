// Derived from hapi-fhir/hapi-fhir-storage/src/main/java/ca/uhn/fhir/jpa/packages/PackageInstallationSpec.java
// at 7ab4c7c7c49281496faa1b3c2498a652457669ae.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: the class is restated as a descriptor table (bean property
// name, type, access, class default) in the order Spring Boot 3.5.14's `JavaBeanBinder` finds
// the properties; no Java code is translated.

//! The descriptor of hapi-fhir's `ca.uhn.fhir.jpa.packages.PackageInstallationSpec`, the
//! value type of `hapi.fhir.implementation-guides` (design.md section 5.1; config.key.009,
//! config.key.012).
//!
//! The order is `JavaBeanBinder`'s (see [`super::app_properties`]): the four `is` getters,
//! then the nine `get` getters, each sorted by method name. Every property has a setter.
//! Most setters are fluent and return `this` (`setFetchDependencies`, `setPackageUrl`, ...);
//! `setDependencyExcludes` and `setReloadExisting` return `void`. `JavaBeanBinder` takes a
//! one-argument `set` method whatever it returns, so the difference is not observable.
//!
//! Class defaults are what the getters return on a new instance:
//!
//! - `getDependencyExcludes`, `getInstallResourceTypes` and `getAdditionalResourceFolders`
//!   replace a `null` field with a new empty `ArrayList` or `HashSet` and return it, so
//!   they report `[]` ([`ClassDefault::Strings`] with no elements);
//! - `reload-existing` is `true` and `version-policy` is `MULTI_VERSION`; the other
//!   booleans are `false` and the other references `null`.
//!
//! `package-contents` is `byte[]` (`setPackageContents`, `PackageInstallationSpec.java:210`),
//! bound from a comma list of byte values (config.key.012). It carries `@JsonIgnore`, which
//! the binder does not read. `ValidationModeEnum` is declared in the class but no property
//! has it; `copyOf` is static, and `addDependencyExclude` and `addInstallResourceTypes` are
//! not bean methods.

use super::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor};
use crate::convert::{EnumType, JavaType};

/// `ca.uhn.fhir.jpa.packages.PackageInstallationSpec$InstallModeEnum`.
pub static INSTALL_MODE: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.packages.PackageInstallationSpec$InstallModeEnum",
    constants: &["STORE_ONLY", "STORE_AND_INSTALL", "INSTALL_ONLY"],
};

/// `ca.uhn.fhir.jpa.packages.PackageInstallationSpec$VersionPolicyEnum`.
pub static VERSION_POLICY: EnumType = EnumType {
    class: "ca.uhn.fhir.jpa.packages.PackageInstallationSpec$VersionPolicyEnum",
    constants: &["MULTI_VERSION", "SINGLE_VERSION"],
};

/// A property with a getter and a setter.
const fn rw(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::GetterAndSetter, default)
}

/// `ca.uhn.fhir.jpa.packages.PackageInstallationSpec`.
pub static PACKAGE_INSTALLATION_SPEC: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.packages.PackageInstallationSpec",
    cglib: false,
    properties: &[
        rw(
            "dry-run",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "fetch-dependencies",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "overwrite-content-not-present-code-systems",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "reload-existing",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "additional-resource-folders",
            JavaType::Set(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw(
            "dependency-excludes",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw(
            "install-mode",
            JavaType::Enum(&INSTALL_MODE),
            ClassDefault::Null,
        ),
        rw(
            "install-resource-types",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw("name", JavaType::String, ClassDefault::Null),
        rw("package-contents", JavaType::ByteArray, ClassDefault::Null),
        rw("package-url", JavaType::String, ClassDefault::Null),
        rw("version", JavaType::String, ClassDefault::Null),
        rw(
            "version-policy",
            JavaType::Enum(&VERSION_POLICY),
            ClassDefault::Enum("MULTI_VERSION"),
        ),
    ],
};
