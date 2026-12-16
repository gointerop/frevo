//! What the binder produces: a properties object as a value tree, with its class defaults
//! (config.key.001-.003, config.object.005), and its effective-configuration form
//! (config.dump.002, .004, .005).
//!
//! A [`BeanValue`] holds one [`Bound`] per bean property, in the descriptor's order. A
//! property whose getter returns the field of another property ([`Quirk::ReportedAs`])
//! shares that property's slot, as the two accessors share one Java field.

use std::fmt::Write as _;

use crate::convert::{Converted, Duration, JavaType};
use crate::descriptor::{Access, BeanDescriptor, ClassDefault, PropertyDescriptor, Quirk};

/// A bound value: what a getter returns.
#[derive(Clone, Debug)]
pub enum Bound {
    /// Java's `null`.
    Null,
    /// A scalar, a `List`, a `Set` or a `byte[]`.
    Value(Converted),
    /// A `Map<String, V>`, in insertion order with unique keys.
    Map(Vec<(String, Bound)>),
    /// A properties object.
    Bean(BeanValue),
}

impl PartialEq for Bound {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Value(a), Self::Value(b)) => a == b,
            (Self::Map(a), Self::Map(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2))
            }
            (Self::Bean(a), Self::Bean(b)) => a == b,
            _ => false,
        }
    }
}

impl Bound {
    /// A property's class default.
    #[must_use]
    pub fn class_default(property: &PropertyDescriptor) -> Self {
        match property.default {
            ClassDefault::Null => Self::Null,
            ClassDefault::Boolean(b) => Self::Value(Converted::Boolean(b)),
            ClassDefault::Integer(i) => Self::Value(Converted::Integer(i)),
            ClassDefault::Long(l) => Self::Value(Converted::Long(l)),
            ClassDefault::String(s) => Self::Value(Converted::String(s.to_owned())),
            ClassDefault::Enum(e) => Self::Value(Converted::Enum(e)),
            ClassDefault::DurationMillis(ms) => {
                Self::Value(Converted::Duration(Duration::of_millis(ms)))
            }
            ClassDefault::Strings(elements) => {
                let elements = elements
                    .iter()
                    .map(|s| Some(Converted::String((*s).to_owned())))
                    .collect();
                Self::Value(match property.ty {
                    JavaType::Set(_) => Converted::Set(elements),
                    _ => Converted::List(elements),
                })
            }
            ClassDefault::EmptyMap => Self::Map(Vec::new()),
            ClassDefault::NewBean => match property.ty {
                JavaType::Bean(bean) => Self::Bean(BeanValue::new(bean)),
                other => panic!("{}: a new instance of {other}", property.name),
            },
        }
    }

    /// The bean, when this is one.
    #[must_use]
    pub fn as_bean(&self) -> Option<&BeanValue> {
        match self {
            Self::Bean(b) => Some(b),
            _ => None,
        }
    }

    /// The converted value, when this is a scalar or a collection.
    #[must_use]
    pub fn as_value(&self) -> Option<&Converted> {
        match self {
            Self::Value(v) => Some(v),
            _ => None,
        }
    }
}

/// One instance of a properties class.
#[derive(Clone, Debug)]
pub struct BeanValue {
    descriptor: &'static BeanDescriptor,
    values: Vec<Bound>,
}

impl PartialEq for BeanValue {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.descriptor, other.descriptor) && self.values == other.values
    }
}

impl BeanValue {
    /// A new instance: every property at its class default.
    #[must_use]
    pub fn new(descriptor: &'static BeanDescriptor) -> Self {
        Self {
            descriptor,
            values: descriptor
                .properties
                .iter()
                .map(Bound::class_default)
                .collect(),
        }
    }

    /// The class.
    #[must_use]
    pub fn descriptor(&self) -> &'static BeanDescriptor {
        self.descriptor
    }

    /// The slot that property `i`'s accessor reads and writes: its own, or for
    /// [`Quirk::ReportedAs`] the named property's.
    pub(crate) fn slot(&self, i: usize) -> usize {
        match self.descriptor.properties[i].quirk {
            Some(Quirk::ReportedAs(name)) => self
                .descriptor
                .properties
                .iter()
                .position(|p| p.name == name)
                .unwrap_or_else(|| panic!("{name}: no such property")),
            _ => i,
        }
    }

    /// The value of property `i`, as its getter returns it.
    pub(crate) fn current(&self, i: usize) -> &Bound {
        &self.values[self.slot(i)]
    }

    /// The value in `slot` ([`Self::slot`]).
    #[inline]
    pub(crate) fn slot_value(&self, slot: usize) -> &Bound {
        &self.values[slot]
    }

    /// Stores `value` in property `i`'s slot.
    pub(crate) fn store(&mut self, i: usize, value: Bound) {
        let slot = self.slot(i);
        self.values[slot] = value;
    }

    /// The value of the property with canonical name `name`, as its getter (or, for a
    /// setter-only property, its field) holds it.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Bound> {
        let i = self
            .descriptor
            .properties
            .iter()
            .position(|p| p.name == name)?;
        Some(self.current(i))
    }

    pub(crate) fn get_mut(&mut self, name: &str) -> Option<&mut Bound> {
        let i = self
            .descriptor
            .properties
            .iter()
            .position(|p| p.name == name)?;
        let slot = self.slot(i);
        Some(&mut self.values[slot])
    }

    /// The JSON object the effective-configuration document reports for this instance: the
    /// properties [`BeanDescriptor::reported`] lists, each under its reported name
    /// (config.dump.002, .004).
    pub fn write_json(&self, out: &mut String) {
        out.push('{');
        let mut first = true;
        for (name, property) in self.descriptor.reported() {
            if !first {
                out.push(',');
            }
            first = false;
            write_string(out, name);
            out.push(':');
            let i = self
                .descriptor
                .properties
                .iter()
                .position(|p| std::ptr::eq(p, property))
                .expect("a reported property is the bean's own");
            // A derived getter that flattens reports its source's value; every other
            // reported property its getter's.
            debug_assert!(property.access != Access::DerivedGetter);
            write_bound(out, self.current(i));
        }
        out.push('}');
    }

    /// [`Self::write_json`] as a `String`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write_json(&mut out);
        out
    }
}

fn write_bound(out: &mut String, value: &Bound) {
    match value {
        Bound::Null => out.push_str("null"),
        Bound::Value(v) => write_converted(out, v),
        Bound::Map(entries) => {
            out.push('{');
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(out, k);
                out.push(':');
                write_bound(out, v);
            }
            out.push('}');
        }
        Bound::Bean(b) => b.write_json(out),
    }
}

fn write_converted(out: &mut String, value: &Converted) {
    match value {
        Converted::String(s) => write_string(out, s),
        Converted::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
        Converted::Integer(i) => {
            let _ = write!(out, "{i}");
        }
        Converted::Long(l) => {
            let _ = write!(out, "{l}");
        }
        Converted::Byte(b) => {
            let _ = write!(out, "{b}");
        }
        Converted::Bytes(bytes) => {
            out.push('[');
            for (i, b) in bytes.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let _ = write!(out, "{b}");
            }
            out.push(']');
        }
        Converted::Duration(d) => write_string(out, &d.to_string()),
        Converted::Enum(e) => write_string(out, e),
        Converted::List(elements) => write_elements(out, elements.iter()),
        // A `Set` is reported sorted by code point (config.dump.004).
        Converted::Set(elements) => {
            let mut sorted: Vec<&Option<Converted>> = elements.iter().collect();
            sorted.sort_by_key(|e| e.as_ref().map(sort_key));
            write_elements(out, sorted.into_iter());
        }
        Converted::Map(entries) => {
            out.push('{');
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(out, k);
                out.push(':');
                write_converted(out, v);
            }
            out.push('}');
        }
    }
}

/// The text a set element sorts by: its JSON scalar's text.
fn sort_key(value: &Converted) -> String {
    match value {
        Converted::String(s) => s.clone(),
        Converted::Enum(e) => (*e).to_owned(),
        other => {
            let mut s = String::new();
            write_converted(&mut s, other);
            s
        }
    }
}

fn write_elements<'a>(out: &mut String, elements: impl Iterator<Item = &'a Option<Converted>>) {
    out.push('[');
    for (i, e) in elements.enumerate() {
        if i > 0 {
            out.push(',');
        }
        match e {
            Some(v) => write_converted(out, v),
            None => out.push_str("null"),
        }
    }
    out.push(']');
}

/// A JSON string literal.
pub(crate) fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
