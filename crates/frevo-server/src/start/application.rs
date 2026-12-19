// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/ApplicationProperties.java,
// .../boot/Banner.java (`Mode`) and .../boot/WebApplicationType.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the class is restated as a descriptor table (bean property
// name, type, access, class default) in the order Spring Boot 3.5.14's `JavaBeanBinder` finds
// the properties; no Java code is translated.

//! `spring.main.*`: Spring Boot's `ApplicationProperties`, which
//! `SpringApplication.bindToSpringApplication` binds while the environment is prepared
//! (`Binder.get(environment).bind("spring.main", Bindable.ofInstance(this.properties))`,
//! server.start.007).
//!
//! The order is `JavaBeanBinder`'s: the declared methods sorted by name, a property first seen
//! at its first getter or setter. `getBannerMode(Environment)` takes a parameter, so it is not
//! a getter: `banner-mode` is reached through its setter only, and comes last.

use frevo_config::convert::{EnumType, JavaType};
use frevo_config::descriptor::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor};

/// `org.springframework.boot.Banner$Mode`.
pub static BANNER_MODE: EnumType = EnumType {
    class: "org.springframework.boot.Banner$Mode",
    constants: &["OFF", "CONSOLE", "LOG"],
};

/// `org.springframework.boot.WebApplicationType`.
pub static WEB_APPLICATION_TYPE: EnumType = EnumType {
    class: "org.springframework.boot.WebApplicationType",
    constants: &["NONE", "SERVLET", "REACTIVE"],
};

const fn rw(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::GetterAndSetter, default)
}

/// `org.springframework.boot.ApplicationProperties`, bound at `spring.main`.
pub static APPLICATION_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.ApplicationProperties",
    cglib: false,
    properties: &[
        rw(
            "sources",
            JavaType::Set(&JavaType::String),
            ClassDefault::Strings(&[]),
        ),
        rw(
            "web-application-type",
            JavaType::Enum(&WEB_APPLICATION_TYPE),
            ClassDefault::Null,
        ),
        rw(
            "allow-bean-definition-overriding",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "allow-circular-references",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "keep-alive",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "lazy-initialization",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "log-startup-info",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(true),
        ),
        rw(
            "register-shutdown-hook",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(true),
        ),
        PropertyDescriptor::new(
            "banner-mode",
            JavaType::Enum(&BANNER_MODE),
            Access::SetterOnly,
            ClassDefault::Null,
        ),
    ],
};
