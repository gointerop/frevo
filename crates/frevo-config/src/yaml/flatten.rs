// Derived from spring-framework/spring-beans/src/main/java/org/springframework/beans/factory/config/YamlProcessor.java
// (process, asMap, getFlattenedMap, buildFlattenedMap) at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522,
// and from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/env/OriginTrackedYamlLoader.java
// (load, OriginTrackingConstructor.getData) at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the Java object graph is a closed enum and the result an
// insertion-ordered map of tracked values.

//! Spring's flattening of a constructed YAML document into property names.
//!
//! - A document that is empty, `null`, an empty string or an empty sequence is skipped
//!   (`getData` returns `null`); one that is not a mapping is the single property
//!   `document`.
//! - `asMap` turns every key of a mapping (and of every mapping directly beneath one)
//!   into a `String`: a `CharSequence` by its text, anything else as `[<text>]`
//!   (config.yaml.012).
//! - `buildFlattenedMap` joins nested keys with `.` (config.yaml.001), appends a key
//!   that begins `[` without one (config.yaml.013), indexes sequences `[i]`
//!   (config.yaml.011), turns an empty collection into `""` (config.yaml.010), drops
//!   an empty mapping, and keeps `null` as `""` (config.yaml.008). A path with no text
//!   (a key of only whitespace, or empty) prefixes nothing.
//!
//! A mapping inside a sequence keeps its constructed keys, and the flattening lambda's
//! `String` parameter casts each: a key that is not a `java.lang.String` (an integer, a
//! boolean, or a merged-in key still an `OriginTrackedValue`) fails with
//! `ClassCastException`, and a `null` key with `NullPointerException`, as in HAPI.

use std::sync::Arc;

use super::construct::CValue;
use super::error::YamlError;
use super::source::Source;
use crate::origin::{Location, TextResourceOrigin};
use crate::value::{JavaValue, OriginTrackedMap, OriginTrackedValue};

/// Flattens one constructed document; `None` when Spring skips it.
pub(crate) fn flatten_document(
    data: CValue,
    source: &Source,
    resource: &Arc<str>,
) -> Result<Option<OriginTrackedMap>, YamlError> {
    // `OriginTrackingConstructor.getData`: an empty CharSequence is null.
    if let CValue::Tracked(JavaValue::String(s), _) | CValue::Raw(JavaValue::String(s)) = &data {
        if s.is_empty() {
            return Ok(None);
        }
    }
    if matches!(data, CValue::Null) {
        return Ok(None);
    }
    let root = match data {
        CValue::Map(entries) => as_map(entries),
        other => vec![("document".to_owned(), other)],
    };
    let flattener = Flattener { source, resource };
    let mut result = OriginTrackedMap::new();
    for (key, value) in root {
        flattener.flatten_entry(&mut result, None, Key::Text(key), value)?;
    }
    Ok(Some(result))
}

/// `YamlProcessor.asMap`: string keys, recursively for mapping values.
fn as_map(entries: Vec<(CValue, CValue)>) -> Vec<(String, CValue)> {
    let mut result: Vec<(String, CValue)> = Vec::new();
    for (key, value) in entries {
        let value = match value {
            CValue::Map(inner) => CValue::Map(
                as_map(inner)
                    .into_iter()
                    .map(|(k, v)| (CValue::Raw(JavaValue::String(k)), v))
                    .collect(),
            ),
            other => other,
        };
        let key = if key.is_char_sequence() {
            key.java_string()
        } else {
            format!("[{}]", key.java_string())
        };
        // `LinkedHashMap.put`.
        if let Some(slot) = result.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            result.push((key, value));
        }
    }
    result
}

/// A key as `buildFlattenedMap`'s lambda receives it.
enum Key {
    /// A `java.lang.String`.
    Text(String),
    /// Any other object, which the lambda's `String` parameter refuses.
    Object(CValue),
}

struct Flattener<'a> {
    source: &'a Source,
    resource: &'a Arc<str>,
}

/// `StringUtils.hasText`: a character that is not `Character.isWhitespace`.
fn has_text(s: &str) -> bool {
    s.chars().any(|c| !is_java_whitespace(c))
}

fn is_java_whitespace(c: char) -> bool {
    match c {
        '\u{A0}' | '\u{2007}' | '\u{202F}' => false,
        '\t' | '\n' | '\u{B}' | '\u{C}' | '\r' | '\u{1C}'..='\u{1F}' => true,
        _ => c.is_whitespace() && !matches!(c, '\u{85}'),
    }
}

/// The class loader of the starter's own and its libraries' classes in the image: Spring
/// Boot's launcher, with the identity hash the JVM prints for it. HotSpot's identity hashes
/// come from a fixed-seed per-thread generator, so the image's start is deterministic and the
/// record holds one value across runs (config.yaml.022-c).
const LAUNCHED_LOADER: &str = "org.springframework.boot.loader.LaunchedURLClassLoader @2ef1e4fa";

/// Where the JVM says a class is: `module java.base of loader 'bootstrap'` for the JDK's
/// classes and arrays, otherwise the unnamed module of the launcher's loader.
fn class_location(class: &str) -> (&'static str, &'static str) {
    if class.starts_with("java.") || class.starts_with('[') {
        ("module java.base", "'bootstrap'")
    } else {
        ("unnamed module", LAUNCHED_LOADER)
    }
}

/// HotSpot's `ClassCastException` message (`SharedRuntime::generate_class_cast_message`):
/// `class <from> cannot be cast to class <to>` and the module clause, joined when both
/// classes share a module and loader (config.yaml.022).
fn class_cast_message(from: &str, to: &str) -> String {
    let (from_module, from_loader) = class_location(from);
    let (to_module, to_loader) = class_location(to);
    if (from_module, from_loader) == (to_module, to_loader) {
        format!(
            "class {from} cannot be cast to class {to} ({from} and {to} are in {from_module} of loader {from_loader})"
        )
    } else {
        format!(
            "class {from} cannot be cast to class {to} ({from} is in {from_module} of loader {from_loader}; {to} is in {to_module} of loader {to_loader})"
        )
    }
}

impl Flattener<'_> {
    fn origin(&self, start: usize) -> TextResourceOrigin {
        let (line, column) = self.source.position(start);
        let column = i32::try_from(column).unwrap_or(i32::MAX);
        TextResourceOrigin::new(Arc::clone(self.resource), Some(Location { line, column }))
    }

    /// One entry of `buildFlattenedMap(result, source, path)`.
    fn flatten_entry(
        &self,
        result: &mut OriginTrackedMap,
        path: Option<&str>,
        key: Key,
        value: CValue,
    ) -> Result<(), YamlError> {
        // The lambda's `String` parameter casts the key on entry; `null` passes the
        // cast and fails on `key.startsWith` when there is a path.
        let key = match key {
            Key::Text(k) => Some(k),
            Key::Object(CValue::Null) => None,
            Key::Object(other) => {
                return Err(YamlError::Other {
                    class: "java.lang.ClassCastException",
                    message: class_cast_message(other.java_class(), "java.lang.String"),
                });
            }
        };
        let key = match (path, key) {
            (Some(path), Some(key)) if has_text(path) => {
                if key.starts_with('[') {
                    format!("{path}{key}")
                } else {
                    format!("{path}.{key}")
                }
            }
            (Some(path), None) if has_text(path) => {
                return Err(YamlError::Other {
                    class: "java.lang.NullPointerException",
                    message: r#"Cannot invoke "String.startsWith(String)" because "key" is null"#
                        .to_owned(),
                });
            }
            (_, Some(key)) => key,
            (_, None) => "null".to_owned(),
        };
        match value {
            CValue::Raw(JavaValue::String(s)) => result.put(
                key,
                OriginTrackedValue {
                    value: JavaValue::String(s),
                    origin: None,
                },
            ),
            CValue::Map(entries) => {
                for (k, v) in entries {
                    let k = if k.is_plain_string() {
                        Key::Text(k.java_string())
                    } else {
                        Key::Object(k)
                    };
                    self.flatten_entry(result, Some(&key), k, v)?;
                }
            }
            CValue::List(items) | CValue::Set(items) => {
                if items.is_empty() {
                    result.put(key, plain(String::new()));
                } else {
                    for (i, item) in items.into_iter().enumerate() {
                        self.flatten_entry(result, Some(&key), Key::Text(format!("[{i}]")), item)?;
                    }
                }
            }
            CValue::Pairs(pairs) => {
                if pairs.is_empty() {
                    result.put(key, plain(String::new()));
                } else {
                    for (i, (k, v)) in pairs.into_iter().enumerate() {
                        let array = JavaValue::ObjectArray(vec![to_java(k), to_java(v)]);
                        self.flatten_entry(
                            result,
                            Some(&key),
                            Key::Text(format!("[{i}]")),
                            CValue::Raw(array),
                        )?;
                    }
                }
            }
            CValue::Tracked(v, start) => result.put(
                key,
                OriginTrackedValue {
                    value: v,
                    origin: Some(self.origin(start)),
                },
            ),
            CValue::Raw(v) => result.put(
                key,
                OriginTrackedValue {
                    value: v,
                    origin: None,
                },
            ),
            CValue::Null => result.put(key, plain(String::new())),
        }
        Ok(())
    }
}

fn plain(s: String) -> OriginTrackedValue {
    OriginTrackedValue {
        value: JavaValue::String(s),
        origin: None,
    }
}

/// An element of an `Object[]`, by its Java text where it is not a scalar.
fn to_java(v: CValue) -> JavaValue {
    match v {
        CValue::Raw(v) | CValue::Tracked(v, _) => v,
        other => JavaValue::String(other.java_string()),
    }
}
