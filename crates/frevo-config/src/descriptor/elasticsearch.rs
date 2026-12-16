// Derived from spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/elasticsearch/ElasticsearchProperties.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the class and its nested classes are restated as descriptor
// tables (bean property name, type, access, class default) in the order Spring Boot 3.5.14's
// `JavaBeanBinder` finds the properties; no Java code is translated.

//! The descriptor of Spring Boot 3.5.14's `ElasticsearchProperties`, the tenth descriptor
//! (design.md section 5.1): it is not one of the starter's beans, and is bound at
//! `spring.elasticsearch` only by the starter's `ElasticConfigCondition`, for the
//! `elasticsearch` gate (config.gate.020, config.gate.024). Frevo never connects to
//! Elasticsearch.
//!
//! The condition binds it with `Binder.get(environment).bind("spring.elasticsearch",
//! ElasticsearchProperties.class)` (`EnvironmentHelper.getConfiguration`), a new instance,
//! without `@ConfigurationProperties`' `NO_DIRECT_PROPERTY` restriction, so a scalar at
//! `spring.elasticsearch` itself is converted and fails with `No converter found`
//! (config.gate.024). The durations are `java.time.Duration` ([`JavaType::Duration`], design.md
//! section 5.3). `restclient` and its `sniffer` and `ssl` are `final` fields with a getter and
//! no setter ([`Access::GetterOnly`] with [`ClassDefault::NewBean`]): the binder binds into the
//! instance the getter returns, which is the same object again, so no setter is needed.

use super::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor};
use crate::convert::JavaType;

/// A property with a getter and a setter.
const fn rw(name: &'static str, ty: JavaType, default: ClassDefault) -> PropertyDescriptor {
    PropertyDescriptor::new(name, ty, Access::GetterAndSetter, default)
}

/// A nested object held in a `final` field: a getter, no setter.
const fn nested(name: &'static str, bean: &'static BeanDescriptor) -> PropertyDescriptor {
    PropertyDescriptor::new(
        name,
        JavaType::Bean(bean),
        Access::GetterOnly,
        ClassDefault::NewBean,
    )
}

/// `org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties`, bound at
/// `spring.elasticsearch` for the `elasticsearch` gate.
pub static ELASTICSEARCH_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties",
    cglib: false,
    properties: &[
        rw(
            "socket-keep-alive",
            JavaType::PrimitiveBoolean,
            ClassDefault::Boolean(false),
        ),
        rw(
            "connection-timeout",
            JavaType::Duration,
            ClassDefault::DurationMillis(1_000),
        ),
        rw("password", JavaType::String, ClassDefault::Null),
        rw("path-prefix", JavaType::String, ClassDefault::Null),
        nested("restclient", &RESTCLIENT),
        rw(
            "socket-timeout",
            JavaType::Duration,
            ClassDefault::DurationMillis(30_000),
        ),
        rw(
            "uris",
            JavaType::List(&JavaType::String),
            ClassDefault::Strings(&["http://localhost:9200"]),
        ),
        rw("username", JavaType::String, ClassDefault::Null),
    ],
};

/// `ElasticsearchProperties$Restclient`.
pub static RESTCLIENT: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties$Restclient",
    cglib: false,
    properties: &[nested("sniffer", &SNIFFER), nested("ssl", &SSL)],
};

/// `ElasticsearchProperties$Restclient$Sniffer`.
pub static SNIFFER: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties$Restclient$Sniffer",
    cglib: false,
    properties: &[
        rw(
            "delay-after-failure",
            JavaType::Duration,
            ClassDefault::DurationMillis(60_000),
        ),
        rw(
            "interval",
            JavaType::Duration,
            ClassDefault::DurationMillis(300_000),
        ),
    ],
};

/// `ElasticsearchProperties$Restclient$Ssl`.
pub static SSL: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties$Restclient$Ssl",
    cglib: false,
    properties: &[rw("bundle", JavaType::String, ClassDefault::Null)],
};
