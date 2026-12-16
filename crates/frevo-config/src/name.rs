// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/source/ConfigurationPropertyName.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: elements are owned UTF-16 strings instead of offsets into
// a shared source, the per-format string caches and the equality and `toString` shortcuts
// (which give the same results as the element-wise paths) are dropped, and a name built
// with an element processor that fails is reported as `None` instead of an exception.

//! Spring Boot's `ConfigurationPropertyName`: a configuration name as a list of elements,
//! with the relaxed equality every lookup uses (design.md section 3.4).
//!
//! A name is split into elements at its separator (`.` for documents, arguments, JSON and
//! system properties; `_` for the environment mapper) and at `[...]` indexes. Each element
//! has a type that the parser derives from its characters:
//!
//! - `Uniform`: lower-case letters and digits only (`default`);
//! - `Dashed`: uniform with `-` after the first character (`default-page-size`);
//! - `NonUniform`: anything else (`defaultPageSize`, `default_page_size`, `--spring`);
//! - `Indexed` / `NumericallyIndexed`: a `[...]` element, numeric when all digits.
//!
//! Two non-indexed elements are equal when their lower-cased letters and digits (ASCII
//! `a-z`, `0-9`) are equal, the "uniform" form; indexed elements compare exactly. So
//! `hapi.fhir.defaultPageSize`, `hapi.fhir.default_page_size` and `HAPI.FHIR.DEFAULT-PAGE-SIZE`
//! are one name (config.relaxed.001), while `hapi.fhir.default.page.size` is another
//! (config.relaxed.002). An element made only of characters that are neither letters nor
//! digits (`--`, `__`) is dropped by the parser, which is why the variable
//! `HAPI_FHIR__DEFAULT_PAGE_SIZE` names `hapi.fhir.default.page.size` (config.env.004) and
//! the element `--spring` is `spring` (config.env.014).
//!
//! Characters are Java `char`s (UTF-16 code units), lower-cased with Java's
//! `Character.toLowerCase(char)`, so `U+212A KELVIN SIGN` counts as `k` and `U+0130` as
//! `i`, as in HAPI.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

/// The type of one element, as Spring's `ElementsParser` assigns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ElementType {
    /// No valid character yet; such an element is dropped.
    Empty,
    /// Lower-case letters and digits.
    Uniform,
    /// Uniform with dashes after the first character.
    Dashed,
    /// Anything else.
    NonUniform,
    /// `[...]` with a non-digit inside.
    Indexed,
    /// `[...]` with digits only.
    NumericallyIndexed,
}

impl ElementType {
    fn is_indexed(self) -> bool {
        matches!(self, Self::Indexed | Self::NumericallyIndexed)
    }

    fn allows_fast_equality_check(self) -> bool {
        matches!(self, Self::Uniform | Self::NumericallyIndexed)
    }

    fn allows_dash_ignoring_equality_check(self) -> bool {
        self.allows_fast_equality_check() || self == Self::Dashed
    }
}

/// The text form of an element (`ConfigurationPropertyName.Form`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The element as written, without characters that are invalid even lower-cased,
    /// except `_` (`defaultPageSize`, `default_page_size`).
    Original,
    /// Lower case, valid characters only, dashes kept (`default-page-size`).
    Dashed,
    /// Lower case, letters and digits only (`defaultpagesize`).
    Uniform,
}

/// `ConfigurationPropertyName.ToStringFormat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToStringFormat {
    /// The canonical form: dashed elements joined with `.`, indexes in brackets.
    Default,
    /// Uniform elements joined with `_` (`hapi_fhir_defaultpagesize`).
    SystemEnvironment,
    /// Original elements, dashes as `_`, joined with `_` (`hapi_fhir_default_page_size`).
    LegacySystemEnvironment,
}

#[derive(Clone, Debug)]
struct Element {
    chars: Box<[u16]>,
    kind: ElementType,
}

/// A configuration property name.
#[derive(Clone, Debug)]
pub struct ConfigurationPropertyName {
    elements: Vec<Element>,
}

/// A name that `ConfigurationPropertyName.of` refuses
/// (`InvalidConfigurationPropertyNameException`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidNameError {
    /// The name as given.
    pub name: String,
    /// The characters that made it invalid, in order.
    pub invalid_chars: Vec<char>,
}

impl fmt::Display for InvalidNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Configuration property name '{}' is not valid",
            self.name
        )
    }
}

impl std::error::Error for InvalidNameError {}

/// `Character.toLowerCase(char)`.
pub(crate) fn java_lower(c: u16) -> u16 {
    match c {
        0x41..=0x5A => c + 0x20,
        0..=0x7F => c,
        // The one character whose full lower case is two characters but whose simple
        // lower case (Java's `char` form) is ASCII.
        0x130 => u16::from(b'i'),
        _ => match char::from_u32(u32::from(c)) {
            Some(ch) => {
                let mut lower = ch.to_lowercase();
                match (lower.next(), lower.next()) {
                    (Some(l), None) if (l as u32) <= 0xFFFF => l as u16,
                    _ => c,
                }
            }
            None => c,
        },
    }
}

fn is_alpha(c: u16) -> bool {
    (u16::from(b'a')..=u16::from(b'z')).contains(&c)
}

fn is_numeric(c: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&c)
}

/// `ElementsParser.isAlphaNumeric`.
fn is_alpha_numeric(c: u16) -> bool {
    is_alpha(c) || is_numeric(c)
}

/// `ElementsParser.isValidChar`.
fn is_valid_char(c: u16, index: usize) -> bool {
    is_alpha(c) || is_numeric(c) || (index != 0 && c == u16::from(b'-'))
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// `ElementsParser`: splits `source` at `separator` and at brackets.
struct ElementsParser<'a> {
    source: &'a [u16],
    separator: u16,
    elements: Vec<Element>,
}

/// An element processor (the environment mapper's lower-casing and index wrapping).
type Processor<'p> = &'p dyn Fn(&str) -> String;

impl<'a> ElementsParser<'a> {
    fn new(source: &'a [u16], separator: u16) -> Self {
        Self {
            source,
            separator,
            elements: Vec::new(),
        }
    }

    /// `parse(valueProcessor)`; `None` where Spring's `Assert.state` in `add` throws.
    fn parse(mut self, processor: Option<Processor<'_>>) -> Option<Vec<Element>> {
        let length = self.source.len();
        let mut open_bracket_count = 0i32;
        let mut start = 0usize;
        let mut kind = ElementType::Empty;
        for i in 0..length {
            let ch = self.source[i];
            if ch == u16::from(b'[') {
                if open_bracket_count == 0 {
                    self.add(start, i, kind, processor)?;
                    start = i + 1;
                    kind = ElementType::NumericallyIndexed;
                }
                open_bracket_count += 1;
            } else if ch == u16::from(b']') {
                open_bracket_count -= 1;
                if open_bracket_count == 0 {
                    self.add(start, i, kind, processor)?;
                    start = i + 1;
                    kind = ElementType::Empty;
                }
            } else if !kind.is_indexed() && ch == self.separator {
                self.add(start, i, kind, processor)?;
                start = i + 1;
                kind = ElementType::Empty;
            } else {
                kind = update_type(kind, ch, i - start);
            }
        }
        if open_bracket_count != 0 {
            kind = ElementType::NonUniform;
        }
        self.add(start, length, kind, processor)?;
        Some(self.elements)
    }

    fn add(
        &mut self,
        start: usize,
        end: usize,
        kind: ElementType,
        processor: Option<Processor<'_>>,
    ) -> Option<()> {
        if end < start + 1 || kind == ElementType::Empty {
            return Some(());
        }
        let raw = &self.source[start..end];
        let element = match processor {
            Some(processor) => {
                let resolved = utf16(&processor(&text(raw)));
                let mut parsed = ElementsParser::new(&resolved, u16::from(b'.')).parse(None)?;
                if parsed.len() != 1 {
                    // "Resolved element must not contain multiple elements"
                    return None;
                }
                parsed.remove(0)
            }
            None => Element {
                chars: raw.into(),
                kind,
            },
        };
        self.elements.push(element);
        Some(())
    }
}

/// `ElementsParser.updateType`.
fn update_type(existing: ElementType, ch: u16, index: usize) -> ElementType {
    if existing.is_indexed() {
        if existing == ElementType::NumericallyIndexed && !is_numeric(ch) {
            return ElementType::Indexed;
        }
        return existing;
    }
    if existing == ElementType::Empty && is_valid_char(ch, index) {
        return if index == 0 {
            ElementType::Uniform
        } else {
            ElementType::NonUniform
        };
    }
    if existing == ElementType::Uniform && ch == u16::from(b'-') {
        return ElementType::Dashed;
    }
    if !is_valid_char(ch, index) {
        if existing == ElementType::Empty && !is_valid_char(java_lower(ch), index) {
            return ElementType::Empty;
        }
        return ElementType::NonUniform;
    }
    existing
}

impl ConfigurationPropertyName {
    /// `ConfigurationPropertyName.EMPTY`.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            elements: Vec::new(),
        }
    }

    /// `of(name)`: a valid canonical name, or the invalid characters.
    ///
    /// # Errors
    ///
    /// When the name begins or ends with `.` or has a non-uniform element.
    pub fn of(name: &str) -> Result<Self, InvalidNameError> {
        let invalid = |invalid_chars: Vec<char>| InvalidNameError {
            name: name.to_owned(),
            invalid_chars,
        };
        if name.is_empty() {
            return Ok(Self::empty());
        }
        if name.starts_with('.') || name.ends_with('.') {
            return Err(invalid(vec!['.']));
        }
        let source = utf16(name);
        let elements = ElementsParser::new(&source, u16::from(b'.'))
            .parse(None)
            .unwrap_or_default();
        for element in &elements {
            if element.kind == ElementType::NonUniform {
                let chars = element
                    .chars
                    .iter()
                    .enumerate()
                    .filter(|&(i, &c)| !is_valid_char(c, i))
                    .map(|(_, &c)| char::from_u32(u32::from(c)).unwrap_or('\u{FFFD}'))
                    .collect();
                return Err(invalid(chars));
            }
        }
        Ok(Self { elements })
    }

    /// `ofIfValid(name)`.
    #[must_use]
    pub fn of_if_valid(name: &str) -> Option<Self> {
        Self::of(name).ok()
    }

    /// `isValid(name)`.
    #[must_use]
    pub fn is_valid(name: &str) -> bool {
        Self::of(name).is_ok()
    }

    /// `adapt(name, separator)`: any name, split at `separator`; never fails.
    #[must_use]
    pub fn adapt(name: &str, separator: char) -> Self {
        Self::adapt_with(name, separator, None).unwrap_or_else(Self::empty)
    }

    /// `adapt(name, separator, elementValueProcessor)`; `None` where Spring throws.
    pub(crate) fn adapt_with(
        name: &str,
        separator: char,
        processor: Option<Processor<'_>>,
    ) -> Option<Self> {
        if name.is_empty() {
            return Some(Self::empty());
        }
        let source = utf16(name);
        let mut sep = [0u16; 2];
        let sep = separator.encode_utf16(&mut sep)[0];
        let elements = ElementsParser::new(&source, sep).parse(processor)?;
        Some(Self { elements })
    }

    /// `isEmpty()`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// `getNumberOfElements()`.
    #[must_use]
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    /// Whether element `i` is a `[...]` index.
    #[must_use]
    pub fn is_indexed(&self, i: usize) -> bool {
        self.elements[i].kind.is_indexed()
    }

    /// `isNumericIndex(i)`.
    #[must_use]
    pub fn is_numeric_index(&self, i: usize) -> bool {
        self.elements[i].kind == ElementType::NumericallyIndexed
    }

    /// `isLastElementIndexed()`.
    #[must_use]
    pub fn is_last_element_indexed(&self) -> bool {
        !self.elements.is_empty() && self.is_indexed(self.elements.len() - 1)
    }

    /// `hasIndexedElement()`.
    #[must_use]
    pub fn has_indexed_element(&self) -> bool {
        self.elements.iter().any(|e| e.kind.is_indexed())
    }

    /// `getElement(i, form)`.
    #[must_use]
    pub fn element(&self, i: usize, form: Form) -> String {
        text(&self.element_units(i, form))
    }

    /// `getLastElement(form)`.
    #[must_use]
    pub fn last_element(&self, form: Form) -> String {
        match self.elements.len() {
            0 => String::new(),
            n => self.element(n - 1, form),
        }
    }

    fn element_units(&self, i: usize, form: Form) -> Vec<u16> {
        let element = &self.elements[i];
        let kind = element.kind;
        if kind.is_indexed() {
            return element.chars.to_vec();
        }
        match form {
            Form::Original => {
                if kind != ElementType::NonUniform {
                    return element.chars.to_vec();
                }
                convert(&element.chars, false, |c, i| {
                    c == u16::from(b'_') || is_valid_char(java_lower(c), i)
                })
            }
            Form::Dashed => {
                if matches!(kind, ElementType::Uniform | ElementType::Dashed) {
                    return element.chars.to_vec();
                }
                convert(&element.chars, true, is_valid_char)
            }
            Form::Uniform => {
                if kind == ElementType::Uniform {
                    return element.chars.to_vec();
                }
                convert(&element.chars, true, |c, _| is_alpha_numeric(c))
            }
        }
    }

    /// `append(suffix)`: this name followed by the elements of `suffix`.
    #[must_use]
    pub fn append(&self, suffix: &Self) -> Self {
        let mut elements = self.elements.clone();
        elements.extend(suffix.elements.iter().cloned());
        Self { elements }
    }

    /// `append(String)`: this name followed by the elements of a valid `suffix`.
    ///
    /// # Errors
    ///
    /// When `suffix` is not a valid name.
    pub fn append_str(&self, suffix: &str) -> Result<Self, InvalidNameError> {
        if suffix.is_empty() {
            return Ok(self.clone());
        }
        Ok(self.append(&Self::of(suffix)?))
    }

    /// `getParent()`.
    #[must_use]
    pub fn parent(&self) -> Self {
        let n = self.elements.len();
        if n <= 1 {
            Self::empty()
        } else {
            self.chop(n - 1)
        }
    }

    /// `chop(size)`: the first `size` elements.
    #[must_use]
    pub fn chop(&self, size: usize) -> Self {
        Self {
            elements: self.elements[..size.min(self.elements.len())].to_vec(),
        }
    }

    /// `subName(offset)`: the elements from `offset` on.
    ///
    /// # Panics
    ///
    /// When `offset` exceeds the number of elements, as Spring throws
    /// `IndexOutOfBoundsException`.
    #[must_use]
    pub fn sub_name(&self, offset: usize) -> Self {
        assert!(
            offset <= self.elements.len(),
            "Offset: {offset}, NumberOfElements: {}",
            self.elements.len()
        );
        Self {
            elements: self.elements[offset..].to_vec(),
        }
    }

    /// `isParentOf(name)`.
    #[must_use]
    pub fn is_parent_of(&self, name: &Self) -> bool {
        self.len() + 1 == name.len() && self.is_ancestor_of(name)
    }

    /// `isAncestorOf(name)`: `name` has more elements and begins with this name's.
    #[must_use]
    pub fn is_ancestor_of(&self, name: &Self) -> bool {
        self.len() < name.len() && self.ends_with_elements_equal_to(name)
    }

    fn ends_with_elements_equal_to(&self, name: &Self) -> bool {
        (0..self.elements.len())
            .rev()
            .all(|i| !element_differs(&self.elements[i], &name.elements[i]))
    }

    /// `hasDashedElement()`.
    pub(crate) fn has_dashed_element(&self) -> bool {
        (0..self.len()).any(|i| {
            self.element_units(i, Form::Dashed)
                .contains(&u16::from(b'-'))
        })
    }

    /// `asSystemEnvironmentLegacyName()`: each element's dashes as dots, or `None`.
    pub(crate) fn as_system_environment_legacy_name(&self) -> Option<Self> {
        let joined = (0..self.len())
            .map(|i| self.element(i, Form::Dashed).replace('-', "."))
            .collect::<Vec<_>>()
            .join(".");
        Self::of_if_valid(&joined).filter(|n| !n.is_empty())
    }

    /// `toString(format, upperCase)`.
    #[must_use]
    pub fn to_string_format(&self, format: ToStringFormat, upper_case: bool) -> String {
        let s = match format {
            ToStringFormat::Default => self.to_string(),
            ToStringFormat::SystemEnvironment => {
                self.simple_to_string('_', |i| text(&self.element_units(i, Form::Uniform)))
            }
            ToStringFormat::LegacySystemEnvironment => self.simple_to_string('_', |i| {
                text(&self.element_units(i, Form::Original)).replace('-', "_")
            }),
        };
        if upper_case { s.to_uppercase() } else { s }
    }

    fn simple_to_string(&self, join: char, element: impl Fn(usize) -> String) -> String {
        let mut result = String::new();
        for i in 0..self.len() {
            if !result.is_empty() {
                result.push(join);
            }
            result.push_str(&element(i));
        }
        result
    }

    /// Java's `hashCode()`, which relaxed-equal names share.
    fn java_hash(&self) -> i32 {
        let mut hash = 0i32;
        for element in &self.elements {
            let indexed = element.kind.is_indexed();
            let mut element_hash = 0i32;
            for &c in element.chars.iter() {
                let c = if indexed { c } else { java_lower(c) };
                if is_alpha_numeric(c) {
                    element_hash = element_hash.wrapping_mul(31).wrapping_add(i32::from(c));
                }
            }
            hash = hash.wrapping_mul(31).wrapping_add(element_hash);
        }
        hash
    }
}

fn convert(element: &[u16], lowercase: bool, filter: impl Fn(u16, usize) -> bool) -> Vec<u16> {
    let mut result = Vec::with_capacity(element.len());
    for (i, &c) in element.iter().enumerate() {
        let c = if lowercase { java_lower(c) } else { c };
        if filter(c, i) {
            result.push(c);
        }
    }
    result
}

/// `elementDiffers`.
fn element_differs(e1: &Element, e2: &Element) -> bool {
    if e1.kind.allows_fast_equality_check() && e2.kind.allows_fast_equality_check() {
        return e1.chars != e2.chars;
    }
    if e1.kind.allows_dash_ignoring_equality_check()
        && e2.kind.allows_dash_ignoring_equality_check()
    {
        return !dash_ignoring_element_equals(e1, e2);
    }
    !default_element_equals(e1, e2)
}

const DASH: u16 = b'-' as u16;

fn dash_ignoring_element_equals(e1: &Element, e2: &Element) -> bool {
    let (c1, c2) = (&e1.chars, &e2.chars);
    let (l1, l2) = (c1.len(), c2.len());
    let (mut i1, mut i2) = (0, 0);
    while i1 < l1 {
        if i2 >= l2 {
            return remainder_is_dashes(e1, i1);
        }
        let (ch1, ch2) = (c1[i1], c2[i2]);
        if ch1 == DASH {
            i1 += 1;
        } else if ch2 == DASH {
            i2 += 1;
        } else if ch1 != ch2 {
            return false;
        } else {
            i1 += 1;
            i2 += 1;
        }
    }
    if i2 < l2 {
        if e2.kind.is_indexed() {
            return false;
        }
        return c2[i2..].iter().all(|&c| c == DASH);
    }
    true
}

fn default_element_equals(e1: &Element, e2: &Element) -> bool {
    let (c1, c2) = (&e1.chars, &e2.chars);
    let (l1, l2) = (c1.len(), c2.len());
    let indexed1 = e1.kind.is_indexed();
    let indexed2 = e2.kind.is_indexed();
    let (mut i1, mut i2) = (0, 0);
    while i1 < l1 {
        if i2 >= l2 {
            return remainder_is_not_alpha_numeric(e1, i1);
        }
        let ch1 = if indexed1 { c1[i1] } else { java_lower(c1[i1]) };
        let ch2 = if indexed2 { c2[i2] } else { java_lower(c2[i2]) };
        if !indexed1 && !is_alpha_numeric(ch1) {
            i1 += 1;
        } else if !indexed2 && !is_alpha_numeric(ch2) {
            i2 += 1;
        } else if ch1 != ch2 {
            return false;
        } else {
            i1 += 1;
            i2 += 1;
        }
    }
    if i2 < l2 {
        return remainder_is_not_alpha_numeric(e2, i2);
    }
    true
}

fn remainder_is_not_alpha_numeric(e: &Element, index: usize) -> bool {
    if e.kind.is_indexed() {
        return false;
    }
    e.chars[index..]
        .iter()
        .all(|&c| !is_alpha_numeric(java_lower(c)))
}

fn remainder_is_dashes(e: &Element, index: usize) -> bool {
    if e.kind.is_indexed() {
        return false;
    }
    e.chars[index..].iter().all(|&c| c == DASH)
}

impl PartialEq for ConfigurationPropertyName {
    /// `equals`: the same number of elements, each equal under relaxed rules.
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        if self.java_hash() != other.java_hash() {
            return false;
        }
        // Spring asks `toString().equals(...)` first as a shortcut; both operands are pure,
        // so the element-wise test goes first and the canonical forms are built only when
        // it fails.
        self.ends_with_elements_equal_to(other) || self.canonical() == other.canonical()
    }
}

impl Eq for ConfigurationPropertyName {}

impl Hash for ConfigurationPropertyName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i32(self.java_hash());
    }
}

impl PartialOrd for ConfigurationPropertyName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ConfigurationPropertyName {
    /// `compareTo`: element by element, uniform forms, indexes first, numeric indexes by
    /// value, a shorter name first.
    fn cmp(&self, other: &Self) -> Ordering {
        let (l1, l2) = (self.len(), other.len());
        let mut i = 0;
        while i < l1 || i < l2 {
            if i >= l1 {
                return Ordering::Less;
            }
            if i >= l2 {
                return Ordering::Greater;
            }
            let (t1, t2) = (self.elements[i].kind, other.elements[i].kind);
            let e1 = self.element(i, Form::Uniform);
            let e2 = other.element(i, Form::Uniform);
            // `Boolean.compare(type2.isIndexed(), type1.isIndexed())`.
            let result = t2.is_indexed().cmp(&t1.is_indexed());
            if result != Ordering::Equal {
                return result;
            }
            let result =
                if t1 == ElementType::NumericallyIndexed && t2 == ElementType::NumericallyIndexed {
                    numeric_compare(&e1, &e2)
                } else {
                    java_string_compare(&e1, &e2)
                };
            if result != Ordering::Equal {
                return result;
            }
            i += 1;
        }
        Ordering::Equal
    }
}

/// `Long.compare(Long.parseLong(e1), Long.parseLong(e2))`, digits only; a value beyond
/// `long` (where Java throws) compares by length, then text.
fn numeric_compare(e1: &str, e2: &str) -> Ordering {
    match (e1.parse::<i64>(), e2.parse::<i64>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => {
            let (a, b) = (e1.trim_start_matches('0'), e2.trim_start_matches('0'));
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        }
    }
}

/// `String.compareTo`: by UTF-16 code units.
fn java_string_compare(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

impl fmt::Display for ConfigurationPropertyName {
    /// `toString()`: the canonical form, `hapi.fhir.cors.allowed-origin[0]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical())
    }
}

/// Appends `units` to `out` as `String::from_utf16_lossy` decodes them.
fn push_utf16(out: &mut String, units: impl Iterator<Item = u16>) {
    out.extend(char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
}

impl ConfigurationPropertyName {
    /// `toString()`, built in one buffer: what [`fmt::Display`] writes.
    #[must_use]
    pub fn canonical(&self) -> String {
        let mut result =
            String::with_capacity(self.elements.iter().map(|e| e.chars.len() + 2).sum());
        for i in 0..self.len() {
            let indexed = self.is_indexed(i);
            if !result.is_empty() && !indexed {
                result.push('.');
            }
            if indexed {
                result.push('[');
                self.push_element(&mut result, i, Form::Original);
                result.push(']');
            } else {
                self.push_element(&mut result, i, Form::Dashed);
            }
        }
        result
    }

    /// Appends [`Self::element`]`(i, form)` to `out` without building it first.
    fn push_element(&self, out: &mut String, i: usize, form: Form) {
        let element = &self.elements[i];
        let kind = element.kind;
        let raw = || element.chars.iter().copied();
        let filtered = |lowercase: bool, filter: fn(u16, usize) -> bool| {
            element.chars.iter().enumerate().filter_map(move |(i, &c)| {
                let c = if lowercase { java_lower(c) } else { c };
                filter(c, i).then_some(c)
            })
        };
        if kind.is_indexed() {
            return push_utf16(out, raw());
        }
        match form {
            Form::Original if kind != ElementType::NonUniform => push_utf16(out, raw()),
            Form::Original => push_utf16(
                out,
                filtered(false, |c, i| {
                    c == u16::from(b'_') || is_valid_char(java_lower(c), i)
                }),
            ),
            Form::Dashed if matches!(kind, ElementType::Uniform | ElementType::Dashed) => {
                push_utf16(out, raw());
            }
            Form::Dashed => push_utf16(out, filtered(true, is_valid_char)),
            Form::Uniform if kind == ElementType::Uniform => push_utf16(out, raw()),
            Form::Uniform => push_utf16(out, filtered(true, |c, _| is_alpha_numeric(c))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapt(s: &str) -> ConfigurationPropertyName {
        ConfigurationPropertyName::adapt(s, '.')
    }

    fn of(s: &str) -> ConfigurationPropertyName {
        ConfigurationPropertyName::of(s).unwrap_or_else(|e| panic!("{e}"))
    }

    // covers: config.relaxed.001
    #[test]
    fn relaxed_spellings_are_one_name() {
        let canonical = of("hapi.fhir.default-page-size");
        for spelling in [
            "hapi.fhir.defaultPageSize",
            "hapi.fhir.default_page_size",
            "HAPI.FHIR.DEFAULT_PAGE_SIZE",
            "hapi.fhir.Default__Page--Size",
            "hapi.fhir.defaultpagesize",
        ] {
            let name = adapt(spelling);
            assert_eq!(name, canonical, "{spelling}");
        }
        assert_eq!(
            adapt("hapi.fhir.defaultPageSize").to_string(),
            "hapi.fhir.defaultpagesize"
        );
        assert_eq!(
            adapt("hapi.fhir.default_page_size").to_string(),
            "hapi.fhir.defaultpagesize"
        );
        assert_eq!(canonical.to_string(), "hapi.fhir.default-page-size");
    }

    // covers: config.relaxed.002
    #[test]
    fn a_dot_separates_elements() {
        assert_ne!(
            adapt("hapi.fhir.default.page.size"),
            of("hapi.fhir.default-page-size")
        );
        assert_eq!(adapt("hapi.fhir.default.page.size").len(), 5);
    }

    #[test]
    fn elements_without_letters_or_digits_are_dropped() {
        // config.env.014: `--spring` loses the dash it starts with, which is not a valid
        // first character; its uniform form `spring` makes the name equal to
        // `spring.config.location` (Spring Boot 3.5.14, as recorded on JDK 21).
        let name = adapt("--spring.config.location");
        assert_eq!(name, of("spring.config.location"));
        assert_eq!(name.to_string(), "-spring.config.location");
        assert_eq!(name.element(0, Form::Original), "-spring");
        assert_eq!(name.element(0, Form::Dashed), "-spring");
        assert_eq!(name.element(0, Form::Uniform), "spring");
        assert_eq!(adapt("a..b").len(), 2);
        let dashes = adapt("a.--.b");
        assert_eq!(dashes.to_string(), "a.-.b");
        assert_eq!(dashes.element(1, Form::Uniform), "");
        assert!(adapt("-").is_empty());
        let name = adapt("A_B[x");
        assert_eq!(name.to_string(), "ab.x");
        assert_eq!(name.element(0, Form::Original), "A_B");
        let name = adapt("hapi.fhir.Default__Page--Size");
        assert_eq!(name.to_string(), "hapi.fhir.defaultpage--size");
        assert_eq!(name.element(2, Form::Original), "Default__Page--Size");
        assert_eq!(name.element(2, Form::Uniform), "defaultpagesize");
    }

    #[test]
    fn indexes_are_elements() {
        let name = of("hapi.fhir.supported-resource-types[0]");
        assert_eq!(name.len(), 4);
        assert!(name.is_numeric_index(3));
        assert!(name.is_last_element_indexed());
        assert_eq!(name.to_string(), "hapi.fhir.supported-resource-types[0]");
        // Index elements compare exactly; their case is kept.
        assert_ne!(adapt("a[B]"), adapt("a[b]"));
        assert_eq!(adapt("a[B]").to_string(), "a[B]");
        // A key that begins `[` keeps its dots (config.yaml.013).
        assert_eq!(adapt("a[x.y].z").len(), 3);
    }

    #[test]
    fn validity() {
        assert!(ConfigurationPropertyName::is_valid(
            "hapi.fhir.default-page-size"
        ));
        assert!(ConfigurationPropertyName::is_valid("a[0].b"));
        assert!(ConfigurationPropertyName::is_valid(""));
        assert!(!ConfigurationPropertyName::is_valid(
            "hapi.fhir.default_page_size"
        ));
        assert!(!ConfigurationPropertyName::is_valid(
            "hapi.fhir.ips_enabled"
        ));
        assert!(!ConfigurationPropertyName::is_valid(".a"));
        assert!(!ConfigurationPropertyName::is_valid("a."));
        assert!(!ConfigurationPropertyName::is_valid("-a"));
        let err = ConfigurationPropertyName::of("a.b_c.D").unwrap_err();
        assert_eq!(err.invalid_chars, ['_']);
    }

    #[test]
    fn environment_forms() {
        let name = of("hapi.fhir.default-page-size");
        assert_eq!(
            name.to_string_format(ToStringFormat::SystemEnvironment, true),
            "HAPI_FHIR_DEFAULTPAGESIZE"
        );
        assert_eq!(
            name.to_string_format(ToStringFormat::LegacySystemEnvironment, true),
            "HAPI_FHIR_DEFAULT_PAGE_SIZE"
        );
        assert_eq!(
            name.to_string_format(ToStringFormat::LegacySystemEnvironment, false),
            "hapi_fhir_default_page_size"
        );
        let indexed = of("hapi.fhir.supported-resource-types[0]");
        assert_eq!(
            indexed.to_string_format(ToStringFormat::SystemEnvironment, true),
            "HAPI_FHIR_SUPPORTEDRESOURCETYPES_0"
        );
        assert_eq!(
            indexed.to_string_format(ToStringFormat::LegacySystemEnvironment, true),
            "HAPI_FHIR_SUPPORTED_RESOURCE_TYPES_0"
        );
        assert_eq!(
            name.as_system_environment_legacy_name()
                .unwrap()
                .to_string(),
            "hapi.fhir.default.page.size"
        );
        assert!(name.has_dashed_element());
    }

    #[test]
    fn ancestry() {
        let parent = of("hapi.fhir");
        assert!(parent.is_ancestor_of(&adapt("HAPI.FHIR.cors.allowCredentials")));
        assert!(parent.is_parent_of(&adapt("hapi.fhir.cors")));
        assert!(!parent.is_parent_of(&adapt("hapi.fhir.cors.x")));
        assert!(!parent.is_ancestor_of(&parent));
        assert_eq!(of("a.b.c").parent(), of("a.b"));
        assert_eq!(of("a.b.c").sub_name(1), of("b.c"));
        assert_eq!(of("a").append_str("b[0]").unwrap(), of("a.b[0]"));
    }

    #[test]
    fn java_lower_case_of_two_non_ascii_letters() {
        // KELVIN SIGN and LATIN CAPITAL LETTER I WITH DOT ABOVE lower-case to ASCII.
        assert_eq!(adapt("\u{212A}ey"), of("key"));
        assert_eq!(adapt("\u{130}d"), of("id"));
    }

    #[test]
    fn ordering() {
        let mut names = [of("a.b[10]"), of("a.b[2]"), of("a.c"), of("a.b"), of("a")];
        names.sort();
        let got: Vec<String> = names.iter().map(ToString::to_string).collect();
        assert_eq!(got, ["a", "a.b", "a.b[2]", "a.b[10]", "a.c"]);
    }
}
