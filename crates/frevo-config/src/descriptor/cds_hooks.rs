// Derived from hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/cdshooks/CdsHooksProperties.java
// at 377e6eba316920082e6a90551b488e4599a71eb8.
// Original work Copyright 2015, University Health Network, licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: the class is restated as a descriptor table (bean property
// name, type, access, class default) in the order Spring Boot 3.5.14's `JavaBeanBinder` finds
// the properties; no Java code is translated.

//! The descriptor of the starter's `CdsHooksProperties`, bound at `hapi.fhir.cdshooks`
//! (design.md section 5.1; config.key.003).
//!
//! `isEnabled` is found in the `is` pass, before `getClientIdHeaderName` in the `get` pass.
//! `enabled` is a primitive `boolean`, so an empty value fails to bind (task 14 findings),
//! and `client-id-header-name` has no initialiser.

use super::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor};
use crate::convert::JavaType;

/// `ca.uhn.fhir.jpa.starter.cdshooks.CdsHooksProperties`, bound at `hapi.fhir.cdshooks`.
pub static CDS_HOOKS_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "ca.uhn.fhir.jpa.starter.cdshooks.CdsHooksProperties",
    cglib: false,
    properties: &[
        PropertyDescriptor::new(
            "enabled",
            JavaType::PrimitiveBoolean,
            Access::GetterAndSetter,
            ClassDefault::Boolean(false),
        ),
        PropertyDescriptor::new(
            "client-id-header-name",
            JavaType::String,
            Access::GetterAndSetter,
            ClassDefault::Null,
        ),
    ],
};
