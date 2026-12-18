// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/bind/BindConverter.java,
// .../boot/convert/{ApplicationConversionService,LenientObjectToEnumConverterFactory,DelimitedStringToCollectionConverter,DelimitedStringToArrayConverter}.java
// and .../boot/diagnostics/analyzer/BindFailureAnalyzer.java at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4,
// and spring-framework/spring-core/src/main/java/org/springframework/core/convert/support/{GenericConversionService,DefaultConversionService,StringToBooleanConverter,StringToNumberConverterFactory,NumberToNumberConverterFactory,IntegerToEnumConverterFactory,ObjectToObjectConverter,FallbackObjectToStringConverter,ArrayToObjectConverter,CollectionToObjectConverter,ObjectToCollectionConverter}.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present and 2012-present the original author or authors,
// licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the converter registry is not modelled; each (source class,
// target type) pair the starter's properties can meet is dispatched to the converter Spring
// resolves for it, as recorded from Spring Boot 3.5.14's `Binder` on JDK 21
// (`testdata/spring-conversions-3.5.14.tsv`).

//! Value conversion: a property source's value to a property's Java type, as Spring Boot
//! 3.5.14's binder converts it (design.md section 5.3; config.coerce.001-.027).
//!
//! [`convert`] takes the value with its Java class ([`JavaValue`]) and the target
//! [`JavaType`], and gives the converted value, `None` for Java's `null`, or the
//! [`ConversionError`] Spring throws:
//!
//! - **Text** takes any scalar's `toString()` (config.coerce.013, .023) and is never
//!   trimmed or emptied (config.coerce.014, .015).
//! - **Booleans** take `true`, `on`, `yes`, `1` and `false`, `off`, `no`, `0`, trimmed, in
//!   any case; other text fails (`Invalid boolean value 'Y'`, the untrimmed value), and a
//!   number has no converter (config.coerce.001-.004).
//! - **Integers** parse text with all whitespace removed, an optional sign and `0x`, `0X`
//!   or `#` hexadecimal; numbers narrow with an overflow check (config.coerce.006-.010).
//! - **Enums** match text by exact name, then by letters and digits in lower case, with
//!   `true` also matching `ON` and `false` `OFF`; a YAML boolean converts as its text and a
//!   YAML integer is an ordinal (config.coerce.016-.019, .026, .027).
//! - **Collections** split text at commas, trim each element and convert it; empty
//!   elements are kept, and a set drops repeats (config.coerce.021, .022, .024).
//! - **Empty values**: the empty text converts to `None` for every type but text and the
//!   collections, so the binder keeps the property's value (config.coerce.005, .011,
//!   .020). For a primitive (`boolean`, `int`, `long`, `byte`) `None` is itself a
//!   failure, `A null value cannot be assigned to a primitive type`.
//!
//! What the binder does around conversion (placeholders first, empty text skipped for a
//! collection, collections taken whole from one source, indexed elements, objects) is
//! the binder's, task 17; the types it needs are in [`crate::descriptor`].

pub mod duration;
mod number;

use std::fmt;

use crate::config_data::location::{delimited_list, java_trim};
use crate::config_data::profiles::is_letter_or_digit;
use crate::descriptor::BeanDescriptor;
use crate::exception::JavaException;
use crate::value::JavaValue;

pub use duration::Duration;
use number::{Integral, Number};

const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";
const CONVERTER_NOT_FOUND: &str = "org.springframework.core.convert.ConverterNotFoundException";

/// An enum class: its name and its constants in declaration order.
#[derive(Debug, PartialEq, Eq)]
pub struct EnumType {
    /// The binary class name (`ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode`).
    pub class: &'static str,
    /// `values()`: the constants' names, in declaration order (the ordinals).
    pub constants: &'static [&'static str],
}

impl EnumType {
    /// `getCanonicalName()`: the binary name with `.` for `$`, as `No enum constant`
    /// messages print it.
    #[must_use]
    pub fn canonical_name(&self) -> String {
        self.class.replace('$', ".")
    }

    /// The constants' `toString()`s sorted as a `TreeSet<String>` sorts them: the valid
    /// values a failure analysis lists (config.coerce.018).
    #[must_use]
    pub fn valid_values(&self) -> Vec<&'static str> {
        let mut values = self.constants.to_vec();
        values.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        values.dedup();
        values
    }

    /// `LenientObjectToEnumConverterFactory`: the trimmed text's constant by exact name,
    /// else by canonical form (letters and digits, lower case), `true` and `false` also
    /// matching `on` and `off`; `None` for blank text.
    fn lenient(&'static self, text: &str) -> Result<Option<&'static str>, JavaException> {
        let value = java_trim(text);
        if value.is_empty() {
            return Ok(None);
        }
        if let Some(c) = self.constants.iter().find(|c| **c == value) {
            return Ok(Some(c));
        }
        let name = enum_canonical(value);
        let alias = match name.as_str() {
            "true" => Some("on"),
            "false" => Some("off"),
            _ => None,
        };
        self.constants
            .iter()
            .find(|c| {
                let candidate = enum_canonical(c);
                candidate == name || alias == Some(candidate.as_str())
            })
            .map(|c| Some(*c))
            .ok_or_else(|| {
                JavaException::new(
                    ILLEGAL_ARGUMENT,
                    format!("No enum constant {}.{value}", self.canonical_name()),
                )
            })
    }

    /// `IntegerToEnumConverterFactory`: `getEnumConstants()[ordinal]`.
    fn by_ordinal(&'static self, ordinal: i32) -> Result<&'static str, JavaException> {
        usize::try_from(ordinal)
            .ok()
            .and_then(|i| self.constants.get(i).copied())
            .ok_or_else(|| {
                JavaException::new(
                    "java.lang.ArrayIndexOutOfBoundsException",
                    format!(
                        "Index {ordinal} out of bounds for length {}",
                        self.constants.len()
                    ),
                )
            })
    }
}

/// `getCanonicalName(name)`: the UTF-16 units that are letters or digits, lower-cased.
fn enum_canonical(name: &str) -> String {
    name.chars()
        .filter(|&c| u32::from(c) <= 0xFFFF && is_letter_or_digit(u32::from(c)))
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// A property's Java type, as a descriptor declares it (design.md section 5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaType {
    /// `java.lang.String`.
    String,
    /// `java.lang.Boolean`.
    Boolean,
    /// `boolean`.
    PrimitiveBoolean,
    /// `java.lang.Integer`.
    Integer,
    /// `int`.
    PrimitiveInt,
    /// `java.lang.Long`.
    Long,
    /// `long`.
    PrimitiveLong,
    /// `byte`, the element of `byte[]`.
    PrimitiveByte,
    /// `byte[]` (`PackageInstallationSpec.packageContents`, config.key.012).
    ByteArray,
    /// `java.time.Duration`.
    Duration,
    /// An enum.
    Enum(&'static EnumType),
    /// `java.util.List<E>`.
    List(&'static JavaType),
    /// `java.util.Set<E>`, a `LinkedHashSet`.
    Set(&'static JavaType),
    /// `java.util.Map<java.lang.String, V>`.
    Map(&'static JavaType),
    /// A properties class.
    Bean(&'static BeanDescriptor),
}

impl JavaType {
    /// Whether the type is primitive, so `null` cannot be assigned to it.
    #[must_use]
    pub fn is_primitive(self) -> bool {
        matches!(
            self,
            Self::PrimitiveBoolean | Self::PrimitiveInt | Self::PrimitiveLong | Self::PrimitiveByte
        )
    }

    /// The element type of a `List` or `Set`.
    #[must_use]
    pub fn element(self) -> Option<&'static Self> {
        match self {
            Self::List(e) | Self::Set(e) => Some(e),
            _ => None,
        }
    }
}

/// `ResolvableType.toString()` (and `TypeDescriptor.toString()`, which is the same for a
/// type without annotations): `java.util.List<java.lang.String>`, `int`, `byte[]`.
impl fmt::Display for JavaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String => f.write_str("java.lang.String"),
            Self::Boolean => f.write_str("java.lang.Boolean"),
            Self::PrimitiveBoolean => f.write_str("boolean"),
            Self::Integer => f.write_str("java.lang.Integer"),
            Self::PrimitiveInt => f.write_str("int"),
            Self::Long => f.write_str("java.lang.Long"),
            Self::PrimitiveLong => f.write_str("long"),
            Self::PrimitiveByte => f.write_str("byte"),
            Self::ByteArray => f.write_str("byte[]"),
            Self::Duration => f.write_str("java.time.Duration"),
            Self::Enum(e) => f.write_str(e.class),
            Self::List(e) => write!(f, "java.util.List<{e}>"),
            Self::Set(e) => write!(f, "java.util.Set<{e}>"),
            Self::Map(v) => write!(f, "java.util.Map<java.lang.String, {v}>"),
            Self::Bean(b) => f.write_str(b.class),
        }
    }
}

/// A converted value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Converted {
    /// A `String`.
    String(String),
    /// A `boolean` or `Boolean`.
    Boolean(bool),
    /// An `int` or `Integer`.
    Integer(i32),
    /// A `long` or `Long`.
    Long(i64),
    /// A `byte`.
    Byte(i8),
    /// A `byte[]`.
    Bytes(Vec<i8>),
    /// A `java.time.Duration`.
    Duration(Duration),
    /// An enum constant, by name.
    Enum(&'static str),
    /// A `List`; an element may be `null` (`"1,,2"` as `List<Integer>` is `[1, null, 2]`).
    List(Vec<Option<Converted>>),
    /// A `LinkedHashSet`: each element once, at its first position.
    Set(Vec<Option<Converted>>),
    /// A `Map`; only the empty one comes out of conversion (a `{}` in
    /// `SPRING_APPLICATION_JSON`), the binder fills maps entry by entry.
    Map(Vec<(String, Converted)>),
}

/// Why a value does not convert.
#[derive(Clone, Debug, PartialEq)]
pub enum ConversionError {
    /// `ConversionFailedException`: a converter was found and failed.
    Failed {
        /// The source's `TypeDescriptor`, as printed (`java.lang.String`).
        source: String,
        /// The target's (`java.lang.Integer`, `byte` for an element of `byte[]`).
        target: String,
        /// The exception the converter threw, with its causes.
        cause: JavaException,
        /// The target, when it is an enum: its constants are the valid values.
        target_enum: Option<&'static EnumType>,
    },
    /// `ConverterNotFoundException`: no converter for the two types.
    NotFound {
        /// The source's `TypeDescriptor`, as printed.
        source: String,
        /// The target's.
        target: String,
    },
}

impl ConversionError {
    /// Whether this is a `ConverterNotFoundException`, after which the binder tries to
    /// bind a bean's own properties (design.md section 5.2, rule 4).
    #[must_use]
    pub fn is_converter_not_found(&self) -> bool {
        matches!(self, Self::NotFound { .. })
    }

    /// The `Reason:` of the failure analysis, as `BindFailureAnalyzer.getMessage` writes
    /// it: `failed to convert <source> to <target> (caused by <root cause>)`, or the
    /// `ConverterNotFoundException` itself.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::Failed {
                source,
                target,
                cause,
                ..
            } => {
                let mut root = cause;
                while let Some(next) = root.cause.as_deref() {
                    root = next;
                }
                format!(
                    "failed to convert {source} to {target} (caused by {})",
                    type_and_message(root)
                )
            }
            Self::NotFound { .. } => type_and_message(&self.to_exception()),
        }
    }

    /// The valid values the failure analysis's action lists: an enum target's constants,
    /// sorted; none otherwise (config.coerce.018, .027).
    #[must_use]
    pub fn valid_values(&self) -> Vec<&'static str> {
        match self {
            Self::Failed {
                target_enum: Some(e),
                ..
            } => e.valid_values(),
            _ => Vec::new(),
        }
    }

    /// The exception, as the binder's `BindException` carries it as its cause.
    #[must_use]
    pub fn to_exception(&self) -> JavaException {
        match self {
            Self::Failed {
                source,
                target,
                cause,
                ..
            } => JavaException::new(
                "org.springframework.core.convert.ConversionFailedException",
                format!("Failed to convert from type [{source}] to type [{target}]"),
            )
            .caused_by(cause.clone()),
            Self::NotFound { source, target } => JavaException::new(
                CONVERTER_NOT_FOUND,
                format!(
                    "No converter found capable of converting from type [{source}] to type [{target}]"
                ),
            ),
        }
    }
}

/// `getExceptionTypeAndMessage`: the class, and `: <message>` when the message has text.
fn type_and_message(e: &JavaException) -> String {
    match e.message.as_deref() {
        Some(m) if crate::config_data::location::has_text(m) => format!("{}: {m}", e.class),
        _ => e.class.clone(),
    }
}

/// `TypeDescriptor.forObject(value).toString()`.
fn source_type(value: &JavaValue) -> &'static str {
    match value {
        JavaValue::String(_) => "java.lang.String",
        JavaValue::Boolean(_) => "java.lang.Boolean",
        JavaValue::Integer(_) => "java.lang.Integer",
        JavaValue::Long(_) => "java.lang.Long",
        JavaValue::BigInteger(_) => "java.math.BigInteger",
        JavaValue::Double(_) => "java.lang.Double",
        JavaValue::Bytes(_) => "byte[]",
        JavaValue::Date(_) => "java.util.Date",
        JavaValue::ObjectArray(_) => "java.lang.Object[]",
        JavaValue::EmptyMap => "java.util.LinkedHashMap<?, ?>",
        JavaValue::EmptyList => "java.util.ArrayList<?>",
    }
}

/// A source value: a property source's, or a `Byte` element of a `byte[]` one.
#[derive(Clone, Copy)]
enum Source<'a> {
    Value(&'a JavaValue),
    Byte(i8),
}

impl Source<'_> {
    fn type_name(self) -> &'static str {
        match self {
            Self::Value(v) => source_type(v),
            Self::Byte(_) => "java.lang.Byte",
        }
    }
}

/// Converts `value` to `target` as Spring Boot 3.5.14's `BindConverter` does.
///
/// `Ok(None)` is Java's `null`: an empty value of a type other than text or a collection,
/// which the binder treats as unbound (config.coerce.005, .011, .020).
///
/// # Errors
///
/// The `ConversionFailedException` or `ConverterNotFoundException` Spring throws, as a
/// [`ConversionError`] whose [`reason`](ConversionError::reason) the failure analysis
/// prints.
pub fn convert(value: &JavaValue, target: &JavaType) -> Result<Option<Converted>, ConversionError> {
    convert_source(Source::Value(value), *target)
}

/// `BindConverter.canConvert(value, type)`: whether a converter exists from the value's class
/// to `target` (`MapBinder`'s scalar-value test, config.collection.005).
#[must_use]
pub fn can_convert_value(value: &JavaValue, target: &JavaType) -> bool {
    can_convert(Source::Value(value), *target)
}

fn convert_source(
    source: Source<'_>,
    target: JavaType,
) -> Result<Option<Converted>, ConversionError> {
    let result = dispatch(source, target)?;
    if result.is_none() && target.is_primitive() {
        // `GenericConversionService.handleResult`.
        return Err(failed(
            source,
            target,
            JavaException::new(
                ILLEGAL_ARGUMENT,
                "A null value cannot be assigned to a primitive type",
            ),
        ));
    }
    Ok(result)
}

fn failed(source: Source<'_>, target: JavaType, cause: JavaException) -> ConversionError {
    ConversionError::Failed {
        source: source.type_name().to_owned(),
        target: target.to_string(),
        cause,
        target_enum: match target {
            JavaType::Enum(e) => Some(e),
            _ => None,
        },
    }
}

fn not_found(source: Source<'_>, target: JavaType) -> ConversionError {
    ConversionError::NotFound {
        source: source.type_name().to_owned(),
        target: target.to_string(),
    }
}

/// `GenericConversionService.canConvert(sourceType, targetType)` for a source of this
/// value's class.
fn can_convert(source: Source<'_>, target: JavaType) -> bool {
    !matches!(
        dispatch(source, target),
        Err(ConversionError::NotFound { .. })
    )
}

/// The converter Spring resolves for the source's class and the target, applied.
fn dispatch(source: Source<'_>, target: JavaType) -> Result<Option<Converted>, ConversionError> {
    let value = match source {
        Source::Byte(b) => return convert_number(source, Number::Byte(b), target),
        Source::Value(v) => v,
    };
    match value {
        JavaValue::String(s) => convert_string(source, s, target),
        JavaValue::Bytes(bytes) => {
            if target == JavaType::ByteArray {
                return Ok(Some(Converted::Bytes(
                    bytes.iter().map(|&b| i8::from_ne_bytes([b])).collect(),
                )));
            }
            let elements: Vec<Source<'_>> = bytes
                .iter()
                .map(|&b| Source::Byte(i8::from_ne_bytes([b])))
                .collect();
            convert_array(source, &elements, true, target)
        }
        JavaValue::ObjectArray(items) => {
            let elements: Vec<Source<'_>> = items.iter().map(Source::Value).collect();
            convert_array(source, &elements, false, target)
        }
        // `CollectionToObjectConverter` (`null` for an empty collection),
        // `CollectionToCollectionConverter`, `CollectionToDelimitedStringConverter`,
        // `CollectionToArrayConverter`.
        JavaValue::EmptyList => Ok(match target {
            JavaType::String => Some(Converted::String(String::new())),
            JavaType::List(_) => Some(Converted::List(Vec::new())),
            JavaType::Set(_) => Some(Converted::Set(Vec::new())),
            JavaType::ByteArray => Some(Converted::Bytes(Vec::new())),
            JavaType::Map(_) | JavaType::Bean(_) => return Err(not_found(source, target)),
            _ => None,
        }),
        // `MapToMapConverter`; no other converter takes a `Map`.
        JavaValue::EmptyMap => match target {
            JavaType::Map(_) => Ok(Some(Converted::Map(Vec::new()))),
            _ => Err(not_found(source, target)),
        },
        JavaValue::BigInteger(text) => convert_number(source, Number::BigInteger(text), target),
        JavaValue::Integer(i) => convert_number(source, Number::Integer(*i), target),
        JavaValue::Long(l) => convert_number(source, Number::Long(*l), target),
        JavaValue::Double(d) => convert_number(source, Number::Double(*d), target),
        JavaValue::Boolean(b) => convert_boolean(source, *b, target),
        JavaValue::Date(millis) => convert_date(source, *millis, value, target),
    }
}

/// A `byte[]` or `Object[]` value: its elements joined with commas for text
/// (`ArrayToDelimitedStringConverter`), each converted for a collection or `byte[]`
/// (`ArrayToCollectionConverter`, `ArrayToArrayConverter`), the first converted for a
/// scalar (`ArrayToObjectConverter`, `null` when there is none). The element type of a
/// `byte[]` is `byte`, which must convert to the target's element type; an `Object[]`'s
/// elements are converted by their own classes.
fn convert_array(
    source: Source<'_>,
    elements: &[Source<'_>],
    bytes: bool,
    target: JavaType,
) -> Result<Option<Converted>, ConversionError> {
    let element_converts = |t: JavaType| !bytes || can_convert(Source::Byte(0), t);
    match target {
        JavaType::String => {
            let mut parts = Vec::with_capacity(elements.len());
            for e in elements {
                parts.push(match convert_source(*e, JavaType::String)? {
                    Some(Converted::String(s)) => s,
                    _ => "null".to_owned(),
                });
            }
            Ok(Some(Converted::String(parts.join(","))))
        }
        JavaType::List(_) | JavaType::Set(_) | JavaType::ByteArray => {
            let element = element_type(target);
            if !element_converts(element) {
                return Err(not_found(source, target));
            }
            let mut out = Vec::with_capacity(elements.len());
            for e in elements {
                out.push(convert_source(*e, element)?);
            }
            Ok(Some(collect(target, out)))
        }
        JavaType::Map(_) | JavaType::Bean(_) => Err(not_found(source, target)),
        _ => {
            if !element_converts(target) {
                return Err(not_found(source, target));
            }
            match elements.first() {
                Some(first) => convert_source(*first, target),
                None => Ok(None),
            }
        }
    }
}

/// The element type of a `List`, a `Set` or a `byte[]`.
fn element_type(target: JavaType) -> JavaType {
    target.element().copied().unwrap_or(JavaType::PrimitiveByte)
}

/// `ObjectToCollectionConverter`, `ObjectToArrayConverter`: a scalar as a one-element
/// collection, when it converts to the element type.
fn one_element(source: Source<'_>, target: JavaType) -> Result<Option<Converted>, ConversionError> {
    let element = element_type(target);
    if !can_convert(source, element) {
        return Err(not_found(source, target));
    }
    let one = vec![convert_source(source, element)?];
    Ok(Some(collect(target, one)))
}

/// Builds a `List`, a `LinkedHashSet` or a `byte[]` from converted elements.
fn collect(target: JavaType, elements: Vec<Option<Converted>>) -> Converted {
    match target {
        JavaType::Set(_) => {
            let mut unique: Vec<Option<Converted>> = Vec::with_capacity(elements.len());
            for e in elements {
                if !unique.contains(&e) {
                    unique.push(e);
                }
            }
            Converted::Set(unique)
        }
        JavaType::ByteArray => Converted::Bytes(
            elements
                .into_iter()
                .map(|e| match e {
                    Some(Converted::Byte(b)) => b,
                    _ => 0,
                })
                .collect(),
        ),
        _ => Converted::List(elements),
    }
}

/// A `String` value.
fn convert_string(
    source: Source<'_>,
    s: &str,
    target: JavaType,
) -> Result<Option<Converted>, ConversionError> {
    let fail = |cause| Err(failed(source, target, cause));
    match target {
        JavaType::String => Ok(Some(Converted::String(s.to_owned()))),
        // `StringToBooleanConverter`: the message quotes the untrimmed value.
        JavaType::Boolean | JavaType::PrimitiveBoolean => {
            match java_trim(s).to_lowercase().as_str() {
                "" => Ok(None),
                "true" | "on" | "yes" | "1" => Ok(Some(Converted::Boolean(true))),
                "false" | "off" | "no" | "0" => Ok(Some(Converted::Boolean(false))),
                _ => fail(JavaException::new(
                    ILLEGAL_ARGUMENT,
                    format!("Invalid boolean value '{s}'"),
                )),
            }
        }
        // `StringToNumberConverterFactory`: only the empty string is `null`.
        JavaType::Integer
        | JavaType::PrimitiveInt
        | JavaType::Long
        | JavaType::PrimitiveLong
        | JavaType::PrimitiveByte => {
            if s.is_empty() {
                return Ok(None);
            }
            let integral = integral(target);
            match number::parse_number(s, integral) {
                Ok(v) => Ok(Some(integral_value(integral, v))),
                Err(e) => fail(e),
            }
        }
        // `LenientStringToEnumConverterFactory`.
        JavaType::Enum(e) => match e.lenient(s) {
            Ok(c) => Ok(c.map(Converted::Enum)),
            Err(cause) => fail(cause),
        },
        // `StringToDurationConverter`.
        JavaType::Duration => match duration::parse(s) {
            Ok(d) => Ok(d.map(Converted::Duration)),
            Err(cause) => fail(cause),
        },
        // `DelimitedStringToArrayConverter` and `DelimitedStringToCollectionConverter`:
        // split at commas (the empty string has no element), trim, convert each.
        JavaType::ByteArray | JavaType::List(_) | JavaType::Set(_) => {
            let element = element_type(target);
            if !can_convert(source, element) {
                return Err(not_found(source, target));
            }
            let mut out = Vec::new();
            for part in delimited_list(s, ",") {
                let part = JavaValue::String(java_trim(&part).to_owned());
                out.push(convert_source(Source::Value(&part), element)?);
            }
            Ok(Some(collect(target, out)))
        }
        JavaType::Map(_) | JavaType::Bean(_) => Err(not_found(source, target)),
    }
}

fn integral(target: JavaType) -> Integral {
    match target {
        JavaType::PrimitiveByte => Integral::Byte,
        JavaType::Long | JavaType::PrimitiveLong => Integral::Long,
        _ => Integral::Integer,
    }
}

fn integral_value(integral: Integral, v: i64) -> Converted {
    match integral {
        Integral::Byte => Converted::Byte(i8::try_from(v).expect("checked range")),
        Integral::Integer => Converted::Integer(i32::try_from(v).expect("checked range")),
        Integral::Long => Converted::Long(v),
    }
}

/// A `Boolean` value.
fn convert_boolean(
    source: Source<'_>,
    b: bool,
    target: JavaType,
) -> Result<Option<Converted>, ConversionError> {
    match target {
        // `ObjectToStringConverter`.
        JavaType::String => Ok(Some(Converted::String(b.to_string()))),
        JavaType::Boolean | JavaType::PrimitiveBoolean => Ok(Some(Converted::Boolean(b))),
        // `LenientBooleanToEnumConverterFactory`: `false` is `OFF` (config.coerce.019).
        JavaType::Enum(e) => match e.lenient(&b.to_string()) {
            Ok(c) => Ok(c.map(Converted::Enum)),
            Err(cause) => Err(failed(source, target, cause)),
        },
        JavaType::List(_) | JavaType::Set(_) | JavaType::ByteArray => one_element(source, target),
        _ => Err(not_found(source, target)),
    }
}

/// A `java.util.Date` value (an explicit YAML `!!timestamp`).
fn convert_date(
    source: Source<'_>,
    millis: i64,
    value: &JavaValue,
    target: JavaType,
) -> Result<Option<Converted>, ConversionError> {
    match target {
        // `FallbackObjectToStringConverter`: `toString()`.
        JavaType::String => Ok(Some(Converted::String(value.to_java_string()))),
        // `DateToLongConverter`; nothing else takes a `Date`.
        JavaType::Long | JavaType::PrimitiveLong => Ok(Some(Converted::Long(millis))),
        JavaType::List(_) | JavaType::Set(_) | JavaType::ByteArray => one_element(source, target),
        _ => Err(not_found(source, target)),
    }
}

/// A `java.lang.Number` value.
fn convert_number(
    source: Source<'_>,
    n: Number<'_>,
    target: JavaType,
) -> Result<Option<Converted>, ConversionError> {
    match target {
        // `ObjectToStringConverter`.
        JavaType::String => Ok(Some(Converted::String(n.to_java_string()))),
        // `NumberToNumberConverterFactory`.
        JavaType::Integer
        | JavaType::PrimitiveInt
        | JavaType::Long
        | JavaType::PrimitiveLong
        | JavaType::PrimitiveByte => {
            let integral = integral(target);
            match number::convert_number(n, integral) {
                Ok(v) => Ok(Some(integral_value(integral, v))),
                Err(cause) => Err(failed(source, target, cause)),
            }
        }
        // `IntegerToEnumConverterFactory`: an `Integer` only, as an ordinal.
        JavaType::Enum(e) => match n {
            Number::Integer(i) => match e.by_ordinal(i) {
                Ok(c) => Ok(Some(Converted::Enum(c))),
                Err(cause) => Err(failed(source, target, cause)),
            },
            _ => Err(not_found(source, target)),
        },
        // `NumberToDurationConverter`: the number's text, as a duration.
        JavaType::Duration => match duration::parse(&n.to_java_string()) {
            Ok(d) => Ok(d.map(Converted::Duration)),
            Err(cause) => Err(failed(source, target, cause)),
        },
        JavaType::List(_) | JavaType::Set(_) | JavaType::ByteArray => one_element(source, target),
        JavaType::Boolean | JavaType::PrimitiveBoolean | JavaType::Map(_) | JavaType::Bean(_) => {
            Err(not_found(source, target))
        }
    }
}

#[cfg(test)]
mod tests;
