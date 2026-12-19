// Derived from spring-boot/spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/{ServerProperties,ErrorProperties}.java
// and spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/web/server/{Ssl,Compression,Http2,Cookie,Shutdown}.java,
// .../boot/web/servlet/server/{Encoding,Jsp,Session,SessionStoreDirectory}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the classes are restated as descriptor tables (bean property
// name, type, access, class default) in the order Spring Boot 3.5.14's `JavaBeanBinder` finds
// the properties; no Java code is translated.

//! `server.*`: Spring Boot's `ServerProperties` and its nested classes, bound at `server` by
//! `ConfigurationPropertiesBinder` (server.start.006).
//!
//! Each class's properties are in `JavaBeanBinder`'s order: the declared methods sorted by name,
//! a property first seen at its first getter or setter (so `get…` properties come before
//! `is…` ones), then the superclass's. A property's type is its setter's parameter type, or the
//! getter's return type when there is no setter.
//!
//! The types `frevo-config`'s converter has no counterpart for are stated as
//! `java.lang.String` here, which converts every scalar, and are converted afterwards by
//! [`super::convert`] in the binder's order ([`SPECIAL`]): `java.net.InetAddress`,
//! `org.springframework.util.unit.DataSize`, `java.nio.charset.Charset`, the
//! `List<Character>` of the relaxed characters and the `Map<Locale, Charset>` of
//! `servlet.encoding.mapping`. A `java.io.File` (`tomcat.basedir`, `servlet.session.store-dir`)
//! converts from any text, and a `String[]` binds as a `List<String>` does, so both are stated
//! as text and lists of text. Their class defaults, where the record or a later change reads
//! them, are applied by the typed accessors of [`super::ServerSettings`].

use frevo_config::convert::{EnumType, JavaType};
use frevo_config::descriptor::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor};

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

/// A `Map<String, String>` held in a `final` field: a getter, no setter.
const fn map_getter(name: &'static str) -> PropertyDescriptor {
    PropertyDescriptor::new(
        name,
        JavaType::Map(&JavaType::String),
        Access::GetterOnly,
        ClassDefault::EmptyMap,
    )
}

const fn text(name: &'static str, default: ClassDefault) -> PropertyDescriptor {
    rw(name, JavaType::String, default)
}

const fn int(name: &'static str, default: i32) -> PropertyDescriptor {
    rw(name, JavaType::PrimitiveInt, ClassDefault::Integer(default))
}

const fn boolean(name: &'static str, default: bool) -> PropertyDescriptor {
    rw(
        name,
        JavaType::PrimitiveBoolean,
        ClassDefault::Boolean(default),
    )
}

const fn duration(name: &'static str, default: ClassDefault) -> PropertyDescriptor {
    rw(name, JavaType::Duration, default)
}

const fn integer(name: &'static str, default: ClassDefault) -> PropertyDescriptor {
    rw(name, JavaType::Integer, default)
}

const fn boxed_boolean(name: &'static str, default: ClassDefault) -> PropertyDescriptor {
    rw(name, JavaType::Boolean, default)
}

const fn strings(name: &'static str, default: ClassDefault) -> PropertyDescriptor {
    rw(name, JavaType::List(&JavaType::String), default)
}

/// What a property stated as text or a list of text converts to after binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    /// `java.net.InetAddress`.
    InetAddress,
    /// `org.springframework.util.unit.DataSize`.
    DataSize,
    /// `java.nio.charset.Charset`.
    Charset,
    /// `java.util.List<java.lang.Character>`.
    CharacterList,
    /// `java.util.Map<java.util.Locale, java.nio.charset.Charset>`.
    CharsetMap,
}

/// The properties [`Special`] converts, by canonical name.
pub static SPECIAL: &[(&str, Special)] = &[
    ("server.address", Special::InetAddress),
    ("server.max-http-request-header-size", Special::DataSize),
    ("server.compression.min-response-size", Special::DataSize),
    ("server.jetty.max-http-form-post-size", Special::DataSize),
    (
        "server.jetty.max-http-response-header-size",
        Special::DataSize,
    ),
    ("server.netty.h2c-max-content-length", Special::DataSize),
    ("server.netty.initial-buffer-size", Special::DataSize),
    ("server.netty.max-initial-line-length", Special::DataSize),
    ("server.servlet.encoding.charset", Special::Charset),
    ("server.servlet.encoding.mapping", Special::CharsetMap),
    ("server.tomcat.max-http-form-post-size", Special::DataSize),
    (
        "server.tomcat.max-http-response-header-size",
        Special::DataSize,
    ),
    ("server.tomcat.max-part-header-size", Special::DataSize),
    ("server.tomcat.max-swallow-size", Special::DataSize),
    ("server.tomcat.relaxed-path-chars", Special::CharacterList),
    ("server.tomcat.relaxed-query-chars", Special::CharacterList),
    ("server.tomcat.uri-encoding", Special::Charset),
    ("server.undertow.buffer-size", Special::DataSize),
    ("server.undertow.max-http-post-size", Special::DataSize),
    ("server.undertow.url-charset", Special::Charset),
];

/// `org.springframework.boot.web.server.Shutdown`.
pub static SHUTDOWN: EnumType = EnumType {
    class: "org.springframework.boot.web.server.Shutdown",
    constants: &["GRACEFUL", "IMMEDIATE"],
};

/// `ServerProperties$ForwardHeadersStrategy`.
pub static FORWARD_HEADERS_STRATEGY: EnumType = EnumType {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$ForwardHeadersStrategy",
    constants: &["NATIVE", "FRAMEWORK", "NONE"],
};

/// `ServerProperties$Tomcat$UseApr`.
pub static USE_APR: EnumType = EnumType {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Tomcat$UseApr",
    constants: &["ALWAYS", "WHEN_AVAILABLE", "NEVER"],
};

/// `ServerProperties$Jetty$Accesslog$Format`.
pub static JETTY_ACCESSLOG_FORMAT: EnumType = EnumType {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Jetty$Accesslog$Format",
    constants: &["NCSA", "EXTENDED_NCSA"],
};

/// `ErrorProperties$IncludeAttribute`.
pub static INCLUDE_ATTRIBUTE: EnumType = EnumType {
    class: "org.springframework.boot.autoconfigure.web.ErrorProperties$IncludeAttribute",
    constants: &["NEVER", "ALWAYS", "ON_PARAM"],
};

/// `Ssl$ClientAuth`.
pub static CLIENT_AUTH: EnumType = EnumType {
    class: "org.springframework.boot.web.server.Ssl$ClientAuth",
    constants: &["NONE", "WANT", "NEED"],
};

/// `Cookie$SameSite`.
pub static SAME_SITE: EnumType = EnumType {
    class: "org.springframework.boot.web.server.Cookie$SameSite",
    constants: &["OMITTED", "NONE", "LAX", "STRICT"],
};

/// `Session$SessionTrackingMode`.
pub static SESSION_TRACKING_MODE: EnumType = EnumType {
    class: "org.springframework.boot.web.servlet.server.Session$SessionTrackingMode",
    constants: &["COOKIE", "URL", "SSL"],
};

static SESSION_TRACKING_MODE_TYPE: JavaType = JavaType::Enum(&SESSION_TRACKING_MODE);

/// `org.springframework.boot.autoconfigure.web.ServerProperties`, bound at `server`.
pub static SERVER_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties",
    cglib: false,
    properties: &[
        // InetAddress (Special::InetAddress)
        text("address", ClassDefault::Null),
        nested("compression", &COMPRESSION),
        nested("error", &ERROR_PROPERTIES),
        rw(
            "forward-headers-strategy",
            JavaType::Enum(&FORWARD_HEADERS_STRATEGY),
            ClassDefault::Null,
        ),
        nested("http2", &HTTP2),
        nested("jetty", &JETTY),
        // DataSize, 8KB
        text("max-http-request-header-size", ClassDefault::Null),
        // the getter returns `MimeMappings`, the setter takes `Map<String, String>`
        rw(
            "mime-mappings",
            JavaType::Map(&JavaType::String),
            ClassDefault::EmptyMap,
        ),
        nested("netty", &NETTY),
        integer("port", ClassDefault::Null),
        nested("reactive", &REACTIVE),
        text("server-header", ClassDefault::Null),
        nested("servlet", &SERVLET),
        rw(
            "shutdown",
            JavaType::Enum(&SHUTDOWN),
            ClassDefault::Enum("GRACEFUL"),
        ),
        rw("ssl", JavaType::Bean(&SSL), ClassDefault::Null),
        nested("tomcat", &TOMCAT),
        nested("undertow", &UNDERTOW),
    ],
};

/// `ServerProperties$Servlet`.
pub static SERVLET: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Servlet",
    cglib: false,
    properties: &[
        text(
            "application-display-name",
            ClassDefault::String("application"),
        ),
        map_getter("context-parameters"),
        // cleaned by `setContextPath` (`ServerSettings::context_path`)
        text("context-path", ClassDefault::Null),
        nested("encoding", &ENCODING),
        nested("jsp", &JSP),
        nested("session", &SESSION),
        boolean("register-default-servlet", false),
    ],
};

/// `ServerProperties$Reactive`.
pub static REACTIVE: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Reactive",
    cglib: false,
    properties: &[nested("session", &REACTIVE_SESSION)],
};

/// `ServerProperties$Reactive$Session`.
pub static REACTIVE_SESSION: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Reactive$Session",
    cglib: false,
    properties: &[
        nested("cookie", &COOKIE),
        int("max-sessions", 10_000),
        duration("timeout", ClassDefault::DurationMillis(1_800_000)),
    ],
};

/// `ServerProperties$Tomcat`.
pub static TOMCAT: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Tomcat",
    cglib: false,
    properties: &[
        int("accept-count", 100),
        nested("accesslog", &TOMCAT_ACCESSLOG),
        strings("additional-tld-skip-patterns", ClassDefault::Strings(&[])),
        duration(
            "background-processor-delay",
            ClassDefault::DurationMillis(10_000),
        ),
        // File
        text("basedir", ClassDefault::Null),
        duration("connection-timeout", ClassDefault::Null),
        duration("keep-alive-timeout", ClassDefault::Null),
        int("max-connections", 8192),
        // DataSize, 2MB
        text("max-http-form-post-size", ClassDefault::Null),
        // DataSize, 8KB
        text("max-http-response-header-size", ClassDefault::Null),
        int("max-keep-alive-requests", 100),
        int("max-parameter-count", 10_000),
        int("max-part-count", 50),
        // DataSize, 512B
        text("max-part-header-size", ClassDefault::Null),
        // DataSize, 2MB
        text("max-swallow-size", ClassDefault::Null),
        nested("mbeanregistry", &TOMCAT_MBEANREGISTRY),
        int("processor-cache", 200),
        boxed_boolean("redirect-context-root", ClassDefault::Boolean(true)),
        // List<Character>
        strings("relaxed-path-chars", ClassDefault::Strings(&[])),
        // List<Character>
        strings("relaxed-query-chars", ClassDefault::Strings(&[])),
        nested("remoteip", &TOMCAT_REMOTEIP),
        nested("resource", &TOMCAT_RESOURCE),
        nested("threads", &TOMCAT_THREADS),
        // Charset
        text("uri-encoding", ClassDefault::String("UTF-8")),
        rw(
            "use-apr",
            JavaType::Enum(&USE_APR),
            ClassDefault::Enum("NEVER"),
        ),
        boolean("use-relative-redirects", false),
    ],
};

/// `ServerProperties$Tomcat$Accesslog`.
pub static TOMCAT_ACCESSLOG: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Tomcat$Accesslog",
    cglib: false,
    properties: &[
        text("condition-if", ClassDefault::Null),
        text("condition-unless", ClassDefault::Null),
        text("directory", ClassDefault::String("logs")),
        text("encoding", ClassDefault::Null),
        text("file-date-format", ClassDefault::String(".yyyy-MM-dd")),
        text("locale", ClassDefault::Null),
        int("max-days", -1),
        text("pattern", ClassDefault::String("common")),
        text("prefix", ClassDefault::String("access_log")),
        text("suffix", ClassDefault::String(".log")),
        boolean("buffered", true),
        boolean("check-exists", false),
        boolean("enabled", false),
        boolean("ipv6-canonical", false),
        boolean("rename-on-rotate", false),
        boolean("request-attributes-enabled", false),
        boolean("rotate", true),
    ],
};

/// `ServerProperties$Tomcat$Threads`.
pub static TOMCAT_THREADS: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Tomcat$Threads",
    cglib: false,
    properties: &[
        int("max", 200),
        int("max-queue-capacity", i32::MAX),
        int("min-spare", 10),
    ],
};

/// `ServerProperties$Tomcat$Resource`.
pub static TOMCAT_RESOURCE: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Tomcat$Resource",
    cglib: false,
    properties: &[
        duration("cache-ttl", ClassDefault::DurationMillis(5_000)),
        boolean("allow-caching", true),
    ],
};

/// `ServerProperties$Tomcat$Mbeanregistry`.
pub static TOMCAT_MBEANREGISTRY: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Tomcat$Mbeanregistry",
    cglib: false,
    properties: &[boolean("enabled", false)],
};

/// The default of `server.tomcat.remoteip.internal-proxies`.
pub const DEFAULT_INTERNAL_PROXIES: &str = "10\\.\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}|\
192\\.168\\.\\d{1,3}\\.\\d{1,3}|\
169\\.254\\.\\d{1,3}\\.\\d{1,3}|\
127\\.\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}|\
100\\.6[4-9]{1}\\.\\d{1,3}\\.\\d{1,3}|\
100\\.[7-9]{1}\\d{1}\\.\\d{1,3}\\.\\d{1,3}|\
100\\.1[0-1]{1}\\d{1}\\.\\d{1,3}\\.\\d{1,3}|\
100\\.12[0-7]{1}\\.\\d{1,3}\\.\\d{1,3}|\
172\\.1[6-9]{1}\\.\\d{1,3}\\.\\d{1,3}|\
172\\.2[0-9]{1}\\.\\d{1,3}\\.\\d{1,3}|\
172\\.3[0-1]{1}\\.\\d{1,3}\\.\\d{1,3}|\
0:0:0:0:0:0:0:1|\
::1|\
fe[89ab]\\p{XDigit}:.*|\
f[cd]\\p{XDigit}{2}+:.*";

/// `ServerProperties$Tomcat$Remoteip`.
pub static TOMCAT_REMOTEIP: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Tomcat$Remoteip",
    cglib: false,
    properties: &[
        text("host-header", ClassDefault::String("X-Forwarded-Host")),
        text(
            "internal-proxies",
            ClassDefault::String(DEFAULT_INTERNAL_PROXIES),
        ),
        text("port-header", ClassDefault::String("X-Forwarded-Port")),
        text("protocol-header", ClassDefault::Null),
        text("protocol-header-https-value", ClassDefault::String("https")),
        text("remote-ip-header", ClassDefault::Null),
        text("trusted-proxies", ClassDefault::Null),
    ],
};

/// `ServerProperties$Jetty`.
pub static JETTY: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Jetty",
    cglib: false,
    properties: &[
        nested("accesslog", &JETTY_ACCESSLOG),
        duration("connection-idle-timeout", ClassDefault::Null),
        int("max-connections", -1),
        int("max-form-keys", 1000),
        // DataSize, 200000B
        text("max-http-form-post-size", ClassDefault::Null),
        // DataSize, 8KB
        text("max-http-response-header-size", ClassDefault::Null),
        nested("threads", &JETTY_THREADS),
    ],
};

/// `ServerProperties$Jetty$Accesslog`.
pub static JETTY_ACCESSLOG: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Jetty$Accesslog",
    cglib: false,
    properties: &[
        text("custom-format", ClassDefault::Null),
        text("file-date-format", ClassDefault::Null),
        text("filename", ClassDefault::Null),
        rw(
            "format",
            JavaType::Enum(&JETTY_ACCESSLOG_FORMAT),
            ClassDefault::Enum("NCSA"),
        ),
        strings("ignore-paths", ClassDefault::Null),
        int("retention-period", 31),
        boolean("append", false),
        boolean("enabled", false),
    ],
};

/// `ServerProperties$Jetty$Threads`.
pub static JETTY_THREADS: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Jetty$Threads",
    cglib: false,
    properties: &[
        integer("acceptors", ClassDefault::Integer(-1)),
        duration("idle-timeout", ClassDefault::DurationMillis(60_000)),
        integer("max", ClassDefault::Integer(200)),
        integer("max-queue-capacity", ClassDefault::Null),
        integer("min", ClassDefault::Integer(8)),
        integer("selectors", ClassDefault::Integer(-1)),
    ],
};

/// `ServerProperties$Netty`.
pub static NETTY: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Netty",
    cglib: false,
    properties: &[
        duration("connection-timeout", ClassDefault::Null),
        // DataSize, 0B
        text("h2c-max-content-length", ClassDefault::Null),
        duration("idle-timeout", ClassDefault::Null),
        // DataSize, 128B
        text("initial-buffer-size", ClassDefault::Null),
        // DataSize, 4KB
        text("max-initial-line-length", ClassDefault::Null),
        integer("max-keep-alive-requests", ClassDefault::Null),
        boolean("validate-headers", true),
    ],
};

/// `ServerProperties$Undertow`.
pub static UNDERTOW: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Undertow",
    cglib: false,
    properties: &[
        nested("accesslog", &UNDERTOW_ACCESSLOG),
        // DataSize
        text("buffer-size", ClassDefault::Null),
        boxed_boolean("decode-slash", ClassDefault::Null),
        boxed_boolean("direct-buffers", ClassDefault::Null),
        integer("max-cookies", ClassDefault::Integer(200)),
        // `UndertowOptions.DEFAULT_MAX_HEADERS`
        int("max-headers", 200),
        // DataSize, 2MB
        text("max-http-post-size", ClassDefault::Null),
        // the setter takes an `Integer`; `UndertowOptions.DEFAULT_MAX_PARAMETERS`
        integer("max-parameters", ClassDefault::Integer(1000)),
        duration("no-request-timeout", ClassDefault::Null),
        nested("options", &UNDERTOW_OPTIONS),
        nested("threads", &UNDERTOW_THREADS),
        // Charset
        text("url-charset", ClassDefault::String("UTF-8")),
        boolean("allow-encoded-slash", false),
        boolean("always-set-keep-alive", true),
        // the setter takes a `Boolean`
        boxed_boolean("decode-url", ClassDefault::Boolean(true)),
        boolean("eager-filter-init", true),
        boolean("preserve-path-on-forward", false),
    ],
};

/// `ServerProperties$Undertow$Accesslog`.
pub static UNDERTOW_ACCESSLOG: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Undertow$Accesslog",
    cglib: false,
    properties: &[
        // File, `new File("logs")`
        text("dir", ClassDefault::String("logs")),
        text("pattern", ClassDefault::String("common")),
        text("prefix", ClassDefault::String("access_log.")),
        text("suffix", ClassDefault::String("log")),
        boolean("enabled", false),
        boolean("rotate", true),
    ],
};

/// `ServerProperties$Undertow$Threads`.
pub static UNDERTOW_THREADS: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Undertow$Threads",
    cglib: false,
    properties: &[
        integer("io", ClassDefault::Null),
        integer("worker", ClassDefault::Null),
    ],
};

/// `ServerProperties$Undertow$Options`.
pub static UNDERTOW_OPTIONS: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ServerProperties$Undertow$Options",
    cglib: false,
    properties: &[map_getter("server"), map_getter("socket")],
};

/// `org.springframework.boot.autoconfigure.web.ErrorProperties`.
pub static ERROR_PROPERTIES: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ErrorProperties",
    cglib: false,
    properties: &[
        rw(
            "include-binding-errors",
            JavaType::Enum(&INCLUDE_ATTRIBUTE),
            ClassDefault::Enum("NEVER"),
        ),
        rw(
            "include-message",
            JavaType::Enum(&INCLUDE_ATTRIBUTE),
            ClassDefault::Enum("NEVER"),
        ),
        rw(
            "include-path",
            JavaType::Enum(&INCLUDE_ATTRIBUTE),
            ClassDefault::Enum("ALWAYS"),
        ),
        rw(
            "include-stacktrace",
            JavaType::Enum(&INCLUDE_ATTRIBUTE),
            ClassDefault::Enum("NEVER"),
        ),
        text("path", ClassDefault::String("/error")),
        nested("whitelabel", &WHITELABEL),
        boolean("include-exception", false),
    ],
};

/// `ErrorProperties$Whitelabel`.
pub static WHITELABEL: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.autoconfigure.web.ErrorProperties$Whitelabel",
    cglib: false,
    properties: &[boolean("enabled", true)],
};

/// `org.springframework.boot.web.server.Ssl`.
pub static SSL: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.server.Ssl",
    cglib: false,
    properties: &[
        text("bundle", ClassDefault::Null),
        text("certificate", ClassDefault::Null),
        text("certificate-private-key", ClassDefault::Null),
        // String[]
        strings("ciphers", ClassDefault::Null),
        rw(
            "client-auth",
            JavaType::Enum(&CLIENT_AUTH),
            ClassDefault::Null,
        ),
        // String[]
        strings("enabled-protocols", ClassDefault::Null),
        text("key-alias", ClassDefault::Null),
        text("key-password", ClassDefault::Null),
        text("key-store", ClassDefault::Null),
        text("key-store-password", ClassDefault::Null),
        text("key-store-provider", ClassDefault::Null),
        text("key-store-type", ClassDefault::Null),
        text("protocol", ClassDefault::String("TLS")),
        // List<ServerNameSslBundle>, a record Frevo's binder does not construct; bound as
        // text, never read
        strings("server-name-bundles", ClassDefault::Strings(&[])),
        text("trust-certificate", ClassDefault::Null),
        text("trust-certificate-private-key", ClassDefault::Null),
        text("trust-store", ClassDefault::Null),
        text("trust-store-password", ClassDefault::Null),
        text("trust-store-provider", ClassDefault::Null),
        text("trust-store-type", ClassDefault::Null),
        boolean("enabled", true),
    ],
};

/// `org.springframework.boot.web.server.Compression`.
pub static COMPRESSION: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.server.Compression",
    cglib: false,
    properties: &[
        boolean("enabled", false),
        // String[]
        strings("excluded-user-agents", ClassDefault::Null),
        // String[]
        strings(
            "mime-types",
            ClassDefault::Strings(&[
                "text/html",
                "text/xml",
                "text/plain",
                "text/css",
                "text/javascript",
                "application/javascript",
                "application/json",
                "application/xml",
            ]),
        ),
        // DataSize, 2KB
        text("min-response-size", ClassDefault::Null),
    ],
};

/// `org.springframework.boot.web.server.Http2`.
pub static HTTP2: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.server.Http2",
    cglib: false,
    properties: &[boolean("enabled", false)],
};

/// `org.springframework.boot.web.servlet.server.Encoding`.
pub static ENCODING: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.servlet.server.Encoding",
    cglib: false,
    properties: &[
        // Charset
        text("charset", ClassDefault::String("UTF-8")),
        // Map<Locale, Charset>
        rw(
            "mapping",
            JavaType::Map(&JavaType::String),
            ClassDefault::Null,
        ),
        // `isForce()` reads a `Boolean` field; the setters take a `boolean`
        boolean("force", false),
        boolean("force-request", false),
        boolean("force-response", false),
    ],
};

/// `org.springframework.boot.web.servlet.server.Jsp`.
pub static JSP: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.servlet.server.Jsp",
    cglib: false,
    properties: &[
        text(
            "class-name",
            ClassDefault::String("org.apache.jasper.servlet.JspServlet"),
        ),
        rw(
            "init-parameters",
            JavaType::Map(&JavaType::String),
            ClassDefault::EmptyMap,
        ),
        boolean("registered", true),
    ],
};

/// `org.springframework.boot.web.servlet.server.Session`.
pub static SESSION: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.servlet.server.Session",
    cglib: false,
    properties: &[
        nested("cookie", &SESSION_COOKIE),
        nested("session-store-directory", &SESSION_STORE_DIRECTORY),
        // File
        text("store-dir", ClassDefault::Null),
        duration("timeout", ClassDefault::DurationMillis(1_800_000)),
        rw(
            "tracking-modes",
            JavaType::Set(&SESSION_TRACKING_MODE_TYPE),
            ClassDefault::Null,
        ),
        boolean("persistent", false),
    ],
};

/// `org.springframework.boot.web.servlet.server.SessionStoreDirectory`.
pub static SESSION_STORE_DIRECTORY: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.servlet.server.SessionStoreDirectory",
    cglib: false,
    // File
    properties: &[text("directory", ClassDefault::Null)],
};

/// The properties of `org.springframework.boot.web.server.Cookie`, which
/// `Session$Cookie` inherits and does not extend.
const COOKIE_PROPERTIES: &[PropertyDescriptor] = &[
    text("domain", ClassDefault::Null),
    boxed_boolean("http-only", ClassDefault::Null),
    duration("max-age", ClassDefault::Null),
    text("name", ClassDefault::Null),
    boxed_boolean("partitioned", ClassDefault::Null),
    text("path", ClassDefault::Null),
    rw("same-site", JavaType::Enum(&SAME_SITE), ClassDefault::Null),
    boxed_boolean("secure", ClassDefault::Null),
];

/// `org.springframework.boot.web.server.Cookie`.
pub static COOKIE: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.server.Cookie",
    cglib: false,
    properties: COOKIE_PROPERTIES,
};

/// `org.springframework.boot.web.servlet.server.Session$Cookie`.
pub static SESSION_COOKIE: BeanDescriptor = BeanDescriptor {
    class: "org.springframework.boot.web.servlet.server.Session$Cookie",
    cglib: false,
    properties: COOKIE_PROPERTIES,
};
