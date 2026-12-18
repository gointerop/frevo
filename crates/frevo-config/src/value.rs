//! The values a property source holds.
//!
//! Spring's property sources map a name to a Java object, and what the binder can do
//! with it depends on the object's class: a YAML `1` is an `Integer` and cannot bind to
//! a `boolean`, a YAML `off` is a `Boolean` and binds to a `String` as `"false"`
//! (config.coerce.013). So a value keeps its Java type until conversion (task 14), and
//! its origin for failure reports (config.error.005).

use std::sync::Arc;

use crate::java_text;
use crate::origin::TextResourceOrigin;

/// A Java object held by a property source, by its runtime class.
#[derive(Clone, Debug, PartialEq)]
pub enum JavaValue {
    /// `java.lang.String`.
    String(String),
    /// `java.lang.Boolean`.
    Boolean(bool),
    /// `java.lang.Integer`.
    Integer(i32),
    /// `java.lang.Long`.
    Long(i64),
    /// `java.math.BigInteger`, as its canonical decimal text (`-` sign, no leading zeros).
    BigInteger(String),
    /// `java.lang.Double`.
    Double(f64),
    /// `byte[]` (a YAML `!!binary` scalar).
    Bytes(Arc<[u8]>),
    /// `java.util.Date` (an explicitly tagged YAML `!!timestamp`), as epoch milliseconds.
    Date(i64),
    /// `Object[]` (an element of a YAML `!!pairs` sequence: the key, then the value).
    ObjectArray(Vec<JavaValue>),
    /// An empty `java.util.LinkedHashMap` (a `{}` in `SPRING_APPLICATION_JSON`, which
    /// Spring's JSON flattening keeps as a value).
    EmptyMap,
    /// An empty `java.util.ArrayList` (a `[]` in `SPRING_APPLICATION_JSON`).
    EmptyList,
}

impl JavaValue {
    /// The Java class name of the value, as Spring's messages print it.
    #[must_use]
    pub fn java_class(&self) -> &'static str {
        match self {
            Self::String(_) => "java.lang.String",
            Self::Boolean(_) => "java.lang.Boolean",
            Self::Integer(_) => "java.lang.Integer",
            Self::Long(_) => "java.lang.Long",
            Self::BigInteger(_) => "java.math.BigInteger",
            Self::Double(_) => "java.lang.Double",
            Self::Bytes(_) => "[B",
            Self::Date(_) => "java.util.Date",
            Self::ObjectArray(_) => "[Ljava.lang.Object;",
            Self::EmptyMap => "java.util.LinkedHashMap",
            Self::EmptyList => "java.util.ArrayList",
        }
    }

    /// `String.valueOf(value)`: the object's `toString()`.
    ///
    /// `Double` uses JDK 21's `Double.toString` (config.yaml.006). `byte[]` and
    /// `Object[]` print an identity hash in Java, which is not reproducible; they render
    /// with the hash `0`.
    #[must_use]
    pub fn to_java_string(&self) -> String {
        match self {
            Self::String(s) => s.clone(),
            Self::Boolean(b) => b.to_string(),
            Self::Integer(i) => i.to_string(),
            Self::Long(l) => l.to_string(),
            Self::BigInteger(s) => s.clone(),
            Self::Double(d) => java_text::double_to_string(*d),
            Self::Bytes(_) => "[B@0".to_owned(),
            Self::Date(millis) => java_text::date_to_string(*millis),
            Self::ObjectArray(_) => "[Ljava.lang.Object;@0".to_owned(),
            Self::EmptyMap => "{}".to_owned(),
            Self::EmptyList => "[]".to_owned(),
        }
    }

    /// The text, when the value is a `String` (Spring's `CharSequence` checks).
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }
}

/// A value and the place it was read from (Spring's `OriginTrackedValue`, or a bare
/// value when `origin` is `None`).
#[derive(Clone, Debug, PartialEq)]
pub struct OriginTrackedValue {
    /// The value.
    pub value: JavaValue,
    /// Where it was read, if the loader tracked it.
    pub origin: Option<TextResourceOrigin>,
}

/// One loaded document: flattened property names to values, in insertion order, with
/// `LinkedHashMap.put` semantics (a repeated name keeps its first position and takes
/// the last value).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OriginTrackedMap {
    entries: Vec<(String, OriginTrackedValue)>,
    index: std::collections::HashMap<String, usize>,
}

impl OriginTrackedMap {
    /// An empty map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `put`: replaces the value of an existing name in place, else appends.
    pub fn put(&mut self, name: String, value: OriginTrackedValue) {
        if let Some(&i) = self.index.get(&name) {
            self.entries[i].1 = value;
        } else {
            self.index.insert(name.clone(), self.entries.len());
            self.entries.push((name, value));
        }
    }

    /// The value of `name`, if present.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&OriginTrackedValue> {
        self.index.get(name).map(|&i| &self.entries[i].1)
    }

    /// The entries in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &OriginTrackedValue)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The names in insertion order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> OriginTrackedValue {
        OriginTrackedValue {
            value: JavaValue::String(s.to_owned()),
            origin: None,
        }
    }

    #[test]
    fn put_keeps_the_first_position_and_the_last_value() {
        let mut m = OriginTrackedMap::new();
        m.put("a".into(), v("1"));
        m.put("b".into(), v("2"));
        m.put("a".into(), v("3"));
        let got: Vec<_> = m
            .iter()
            .map(|(k, v)| (k.to_owned(), v.value.to_java_string()))
            .collect();
        assert_eq!(got, [("a".into(), "3".into()), ("b".into(), "2".into())]);
        assert_eq!(m.len(), 2);
        assert!(m.get("c").is_none());
    }

    #[test]
    fn java_strings_of_scalars() {
        assert_eq!(JavaValue::Boolean(false).to_java_string(), "false");
        assert_eq!(JavaValue::Integer(-8).to_java_string(), "-8");
        assert_eq!(JavaValue::Double(1.0e7).to_java_string(), "1.0E7");
        assert_eq!(
            JavaValue::BigInteger("123".into()).java_class(),
            "java.math.BigInteger"
        );
    }
}
