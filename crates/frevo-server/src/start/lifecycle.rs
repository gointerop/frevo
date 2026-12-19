// Derived from spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/context/LifecycleProperties.java
// and .../autoconfigure/context/LifecycleAutoConfiguration.java at
// 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the class is restated as a descriptor table (bean property
// name, type, access, class default); no Java code is translated.

//! `spring.lifecycle.*`: Spring Boot's `LifecycleProperties`, bound at `spring.lifecycle` when
//! the `lifecycleProcessor` bean is created (server.listen.009).

use frevo_config::convert::JavaType;
use frevo_config::descriptor::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor};

/// The `WARN` line's exception when `spring.lifecycle` does not bind (case
/// `server.listen.009-b`).
pub const LIFECYCLE_PROCESSOR_FAILURE: &str = "org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'lifecycleProcessor' defined in class path resource [org/springframework/boot/autoconfigure/context/LifecycleAutoConfiguration.class]: Unsatisfied dependency expressed through method 'defaultLifecycleProcessor' parameter 0: Error creating bean with name 'spring.lifecycle-org.springframework.boot.autoconfigure.context.LifecycleProperties': Could not bind properties to 'LifecycleProperties' : prefix=spring.lifecycle, ignoreInvalidFields=false, ignoreUnknownFields=true";

/// `org.springframework.boot.autoconfigure.context.LifecycleProperties`, bound at
/// `spring.lifecycle`.
pub static LIFECYCLE_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.context.LifecycleProperties",
    cglib: false,
    properties: &[PropertyDescriptor::new(
        "timeout-per-shutdown-phase",
        JavaType::Duration,
        Access::GetterAndSetter,
        ClassDefault::DurationMillis(30_000),
    )],
};
