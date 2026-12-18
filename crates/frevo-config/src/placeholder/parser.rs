// Derived from spring-framework/spring-core/src/main/java/org/springframework/util/{PlaceholderParser,PlaceholderResolutionException,PropertyPlaceholderHelper,SystemPropertyUtils}.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the parts are an enum, the resolver may fail with its own
// error, and the prefix, suffix and separator are fixed to `${`, `}` and `:` (the only ones
// Spring Boot's environment and binder use).

//! `${...}` placeholders as Spring Framework 6.2.19's `PlaceholderParser` parses and
//! resolves them (design.md section 3.5).
//!
//! A value is parsed into parts: text, a simple placeholder `${key}` or `${key:fallback}`,
//! and a nested placeholder whose key or fallback holds placeholders itself
//! (`${a:${b}}`, `${${name}}`). A placeholder is found by its prefix `${` and the suffix
//! `}` that closes it, counting every `{` in between as one more level (so `${a{b}c}` is
//! the key `a{b}c`). A prefix preceded by the escape character (`\`) is literal text, and
//! the escape character is dropped (config.placeholder.006); so is a separator preceded by
//! it (`${a\:b}` is the key `a:b`).
//!
//! Resolution asks the resolver for the key; a value that holds placeholders itself is
//! resolved in turn, and a key met again while its own value is being resolved is circular
//! (config.placeholder.007). With no value, the fallback applies; with none, a lenient
//! parser keeps `${key}` as written (config.placeholder.004, .009) and a strict one fails
//! (config.placeholder.011). Every value the failure passed through is named in its
//! message, innermost first.

use std::collections::HashSet;
use std::fmt;

use crate::exception::JavaException;

/// `SystemPropertyUtils.PLACEHOLDER_PREFIX`.
pub const PREFIX: &str = "${";
/// `SystemPropertyUtils.PLACEHOLDER_SUFFIX`.
pub const SUFFIX: &str = "}";
/// `SystemPropertyUtils.VALUE_SEPARATOR`.
pub const SEPARATOR: &str = ":";
/// `SystemPropertyUtils.ESCAPE_CHARACTER`.
pub const ESCAPE_CHARACTER: char = '\\';
/// The simple prefix of `${` with the suffix `}`: the `{` that opens a nested level.
const SIMPLE_PREFIX: &str = "{";

/// `org.springframework.util.PlaceholderResolutionException`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceholderResolutionException {
    /// The reason, without the values.
    pub reason: String,
    /// The placeholder that could not be resolved.
    pub placeholder: String,
    /// The values the failure passed through, innermost first.
    pub values: Vec<String>,
}

impl PlaceholderResolutionException {
    /// The exception's class.
    pub const CLASS: &'static str = "org.springframework.util.PlaceholderResolutionException";

    fn new(reason: String, placeholder: &str, value: Option<String>) -> Self {
        Self {
            reason,
            placeholder: placeholder.to_owned(),
            values: value.into_iter().collect(),
        }
    }

    /// `withValue(value)`.
    fn with_value(mut self, value: &str) -> Self {
        self.values.push(value.to_owned());
        self
    }

    /// `getMessage()`: the reason, then ` in value ` and the values, each quoted, joined
    /// by ` <-- `.
    #[must_use]
    pub fn message(&self) -> String {
        let mut message = self.reason.clone();
        if !self.values.is_empty() {
            let chain: Vec<String> = self.values.iter().map(|v| format!("\"{v}\"")).collect();
            message.push_str(" in value ");
            message.push_str(&chain.join(" <-- "));
        }
        message
    }

    /// The exception as a [`JavaException`].
    #[must_use]
    pub fn to_exception(&self) -> JavaException {
        JavaException::new(Self::CLASS, self.message())
    }
}

impl fmt::Display for PlaceholderResolutionException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", Self::CLASS, self.message())
    }
}

impl std::error::Error for PlaceholderResolutionException {}

/// Why a value's placeholders cannot be replaced.
#[derive(Clone, Debug, PartialEq)]
pub enum ParseError<E> {
    /// A placeholder is circular, or cannot be resolved by a strict parser.
    Resolution(PlaceholderResolutionException),
    /// The resolver failed (it is thrown through the parser unchanged).
    Resolver(E),
}

/// A `PropertyPlaceholderHelper` with the `${`, `}` and `:` of `SystemPropertyUtils`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceholderParser {
    escape: Option<char>,
    ignore_unresolvable: bool,
}

#[derive(Clone, Debug)]
enum Part {
    Text(String),
    Simple {
        text: String,
        key: String,
        fallback: Option<String>,
    },
    Nested {
        text: String,
        key_parts: Vec<Part>,
        default_parts: Option<Vec<Part>>,
    },
}

impl PlaceholderParser {
    /// A parser with this escape character (`None` for none) that keeps (`true`) or fails
    /// on (`false`) an unresolvable placeholder.
    #[must_use]
    pub const fn new(escape: Option<char>, ignore_unresolvable: bool) -> Self {
        Self {
            escape,
            ignore_unresolvable,
        }
    }

    /// `SystemPropertyUtils`' escape character `\`, lenient: the binder's parser
    /// (`PropertySourcesPlaceholdersResolver`).
    #[must_use]
    pub const fn lenient() -> Self {
        Self::new(Some(ESCAPE_CHARACTER), true)
    }

    /// `replacePlaceholders(value, resolver)`. The resolver gives a placeholder's value,
    /// or `None` when no source has it.
    ///
    /// # Errors
    ///
    /// [`ParseError::Resolution`] for a circular placeholder or, when strict, an
    /// unresolvable one; [`ParseError::Resolver`] when the resolver fails.
    pub fn replace_placeholders<E>(
        &self,
        value: &str,
        resolver: &mut dyn FnMut(&str) -> Result<Option<String>, E>,
    ) -> Result<String, ParseError<E>> {
        let Some(parts) = self.parse(value, false) else {
            return Ok(value.to_owned());
        };
        let mut context = Context {
            parser: *self,
            resolver,
            visited: HashSet::new(),
        };
        context.resolve_value(value, &parts)
    }

    fn parse(&self, value: &str, in_placeholder: bool) -> Option<Vec<Part>> {
        let mut start = value.find(PREFIX)?;
        let mut parts: Vec<Part> = Vec::with_capacity(4);
        let mut position = 0;
        loop {
            match self.next_valid_end_prefix(value, start) {
                None => {
                    // Not a valid placeholder: consume the prefix and continue.
                    add_text(value, position, start + PREFIX.len(), &mut parts);
                    position = start + PREFIX.len();
                }
                Some(_) if self.is_escaped(value, start) => {
                    // Literal: drop the escape character.
                    let escape = self.escape.map_or(0, char::len_utf8);
                    add_text(value, position, start - escape, &mut parts);
                    add_text(value, start, start + PREFIX.len(), &mut parts);
                    position = start + PREFIX.len();
                }
                Some(end) => {
                    add_text(value, position, start, &mut parts);
                    let placeholder = &value[start + PREFIX.len()..end];
                    match self.parse(placeholder, true) {
                        None => parts.push(self.simple_part(placeholder)),
                        Some(nested) => parts.extend(nested),
                    }
                    position = end + SUFFIX.len();
                }
            }
            match value[position..].find(PREFIX) {
                Some(next) => start = position + next,
                None => break,
            }
        }
        add_text(value, position, value.len(), &mut parts);
        Some(if in_placeholder {
            vec![self.nested_part(value, parts)]
        } else {
            parts
        })
    }

    fn simple_part(&self, text: &str) -> Part {
        let (key, fallback) = self.parse_section(text);
        Part::Simple {
            text: text.to_owned(),
            key,
            fallback,
        }
    }

    fn nested_part(&self, text: &str, parts: Vec<Part>) -> Part {
        let mut key_parts = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            match part {
                Part::Text(candidate) => {
                    let (key, fallback) = self.parse_section(candidate);
                    key_parts.push(Part::Text(key));
                    if let Some(fallback) = fallback {
                        let mut default_parts = vec![Part::Text(fallback)];
                        default_parts.extend(parts[i + 1..].iter().cloned());
                        return Part::Nested {
                            text: text.to_owned(),
                            key_parts,
                            default_parts: Some(default_parts),
                        };
                    }
                }
                other => key_parts.push(other.clone()),
            }
        }
        Part::Nested {
            text: text.to_owned(),
            key_parts,
            default_parts: None,
        }
    }

    /// `parseSection(value)`: the key, and the fallback after the first separator that is
    /// not escaped.
    fn parse_section(&self, value: &str) -> (String, Option<String>) {
        if !value.contains(SEPARATOR) {
            return (value.to_owned(), None);
        }
        let mut position = 0;
        let mut buffer = String::new();
        while let Some(found) = value[position..].find(SEPARATOR) {
            let index = position + found;
            if self.is_escaped(value, index) {
                let escape = self.escape.map_or(0, char::len_utf8);
                buffer.push_str(&value[position..index - escape]);
                buffer.push_str(&value[index..index + SEPARATOR.len()]);
                position = index + SEPARATOR.len();
            } else {
                buffer.push_str(&value[position..index]);
                return (buffer, Some(value[index + SEPARATOR.len()..].to_owned()));
            }
        }
        buffer.push_str(&value[position..]);
        (buffer, None)
    }

    /// `nextValidEndPrefix`: the suffix that closes the placeholder at `start`.
    fn next_valid_end_prefix(&self, value: &str, start: usize) -> Option<usize> {
        let bytes = value.as_bytes();
        let mut index = start + PREFIX.len();
        let mut nested = 0usize;
        while index < bytes.len() {
            if bytes[index..].starts_with(SUFFIX.as_bytes()) {
                if nested > 0 {
                    nested -= 1;
                    index += SUFFIX.len();
                } else {
                    return Some(index);
                }
            } else if bytes[index..].starts_with(SIMPLE_PREFIX.as_bytes()) {
                nested += 1;
                index += SIMPLE_PREFIX.len();
            } else {
                index += 1;
            }
        }
        None
    }

    /// `isEscaped(value, index)`: the character before `index` is the escape character.
    fn is_escaped(&self, value: &str, index: usize) -> bool {
        self.escape
            .is_some_and(|escape| index > 0 && value[..index].ends_with(escape))
    }
}

/// `addText`: appends text, merged into a preceding text part.
fn add_text(value: &str, start: usize, end: usize, parts: &mut Vec<Part>) {
    if start >= end {
        return;
    }
    let text = &value[start..end];
    if let Some(Part::Text(last)) = parts.last_mut() {
        last.push_str(text);
    } else {
        parts.push(Part::Text(text.to_owned()));
    }
}

/// `PartResolutionContext`.
struct Context<'r, E> {
    parser: PlaceholderParser,
    resolver: &'r mut dyn FnMut(&str) -> Result<Option<String>, E>,
    visited: HashSet<String>,
}

impl<E> Context<'_, E> {
    /// `ParsedValue.resolve`: a failure names the value it passed through.
    fn resolve_value(&mut self, text: &str, parts: &[Part]) -> Result<String, ParseError<E>> {
        self.resolve_all(parts).map_err(|e| match e {
            ParseError::Resolution(e) => ParseError::Resolution(e.with_value(text)),
            other @ ParseError::Resolver(_) => other,
        })
    }

    fn resolve_all(&mut self, parts: &[Part]) -> Result<String, ParseError<E>> {
        let mut out = String::new();
        for part in parts {
            out.push_str(&self.resolve_part(part)?);
        }
        Ok(out)
    }

    fn resolve_part(&mut self, part: &Part) -> Result<String, ParseError<E>> {
        match part {
            Part::Text(text) => Ok(text.clone()),
            Part::Simple {
                text,
                key,
                fallback,
            } => {
                let mut value = None;
                if text != key {
                    value = self.resolve_recursively(text)?;
                }
                if value.is_none() {
                    value = self.resolve_recursively(key)?;
                }
                match (value, fallback) {
                    (Some(value), _) => Ok(value),
                    (None, Some(fallback)) => Ok(fallback.clone()),
                    (None, None) => self.unresolvable(key, text),
                }
            }
            Part::Nested {
                text,
                key_parts,
                default_parts,
            } => {
                let key = self.resolve_all(key_parts)?;
                match self.resolve_recursively(&key)? {
                    Some(value) => Ok(value),
                    None => match default_parts {
                        Some(default_parts) => self.resolve_all(default_parts),
                        None => self.unresolvable(&key, text),
                    },
                }
            }
        }
    }

    /// `resolveRecursively(context, key)`.
    fn resolve_recursively(&mut self, key: &str) -> Result<Option<String>, ParseError<E>> {
        let Some(value) = (self.resolver)(key).map_err(ParseError::Resolver)? else {
            return Ok(None);
        };
        let Some(nested) = self.parser.parse(&value, false) else {
            return Ok(Some(value));
        };
        // `flagPlaceholderAsVisited`.
        if !self.visited.insert(key.to_owned()) {
            return Err(ParseError::Resolution(PlaceholderResolutionException::new(
                format!("Circular placeholder reference '{key}'"),
                key,
                None,
            )));
        }
        let resolved = self.resolve_value(&value, &nested)?;
        self.visited.remove(key);
        Ok(Some(resolved))
    }

    /// `handleUnresolvablePlaceholder(key, text)`.
    fn unresolvable(&self, key: &str, text: &str) -> Result<String, ParseError<E>> {
        if self.parser.ignore_unresolvable {
            return Ok(format!("{PREFIX}{key}{SUFFIX}"));
        }
        let original = (key != text).then(|| format!("{PREFIX}{text}{SUFFIX}"));
        Err(ParseError::Resolution(PlaceholderResolutionException::new(
            format!("Could not resolve placeholder '{key}'"),
            key,
            original,
        )))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn resolve(
        parser: PlaceholderParser,
        value: &str,
        props: &[(&str, &str)],
    ) -> Result<String, String> {
        let map: HashMap<&str, &str> = props.iter().copied().collect();
        let mut resolver =
            |key: &str| -> Result<Option<String>, ()> { Ok(map.get(key).map(|v| (*v).to_owned())) };
        parser
            .replace_placeholders(value, &mut resolver)
            .map_err(|e| match e {
                ParseError::Resolution(e) => e.message(),
                ParseError::Resolver(()) => "resolver".to_owned(),
            })
    }

    fn lenient(value: &str, props: &[(&str, &str)]) -> String {
        resolve(PlaceholderParser::lenient(), value, props).unwrap()
    }

    fn strict(value: &str, props: &[(&str, &str)]) -> Result<String, String> {
        resolve(PlaceholderParser::new(Some('\\'), false), value, props)
    }

    // covers: config.placeholder.001
    #[test]
    fn defaults_apply_when_the_key_is_unset() {
        assert_eq!(
            lenient("${MY_BASE:http://fallback}/fhir", &[]),
            "http://fallback/fhir"
        );
        assert_eq!(
            lenient(
                "${MY_BASE:http://fallback}/fhir",
                &[("MY_BASE", "http://env")]
            ),
            "http://env/fhir"
        );
        assert_eq!(lenient("${a:}", &[]), "");
        assert_eq!(lenient("${a::b}", &[]), ":b");
    }

    // covers: config.placeholder.002
    #[test]
    fn nested_defaults_and_keys() {
        assert_eq!(lenient("${MDMX:${MDMY:nested}}", &[]), "nested");
        assert_eq!(lenient("${MDMX:${MDMY:nested}}", &[("MDMY", "y")]), "y");
        assert_eq!(lenient("${MDMX:${MDMY:nested}}", &[("MDMX", "x")]), "x");
        assert_eq!(lenient("${${k}}", &[("k", "a"), ("a", "v")]), "v");
        assert_eq!(lenient("${p${k}}", &[("k", "a"), ("pa", "v")]), "v");
        // the fallback of a nested placeholder holds the parts after it too
        assert_eq!(lenient("${${k}:d${e}f}", &[("e", "E")]), "dEf");
        // a value holding placeholders is resolved in turn
        assert_eq!(lenient("${a}", &[("a", "<${b}>"), ("b", "B")]), "<B>");
    }

    // covers: config.placeholder.004, config.placeholder.009
    // DEBT-0024
    #[test]
    fn lenient_parsing_keeps_unresolvable_placeholders() {
        assert_eq!(lenient("${nope3}", &[]), "${nope3}");
        assert_eq!(
            lenient(
                "ERROR - ${requestVerb} ${requestUrl}",
                &[("requestVerb", "GET")]
            ),
            "ERROR - GET ${requestUrl}"
        );
        assert_eq!(
            lenient("ERROR - ${requestVerb} ${requestUrl}", &[]),
            "ERROR - ${requestVerb} ${requestUrl}"
        );
        // an unresolved nested key is kept as its resolved key
        assert_eq!(lenient("${${k}}", &[("k", "a")]), "${a}");
        // an escaped separator is unescaped in the kept text
        assert_eq!(lenient("${a\\:b}", &[]), "${a:b}");
        assert_eq!(lenient("${a\\:b}", &[("a:b", "v")]), "v");
    }

    // covers: config.placeholder.006
    #[test]
    fn an_escaped_prefix_is_literal() {
        assert_eq!(lenient("\\${escaped}", &[("escaped", "x")]), "${escaped}");
        assert_eq!(lenient("a\\${b}${b}", &[("b", "B")]), "a${b}B");
        // no escape character: the backslash stays
        assert_eq!(
            resolve(PlaceholderParser::new(None, true), "\\${b}", &[("b", "B")]).unwrap(),
            "\\B"
        );
    }

    #[test]
    fn unclosed_and_braced_placeholders() {
        assert_eq!(lenient("${a", &[("a", "A")]), "${a");
        assert_eq!(lenient("x${a${b}", &[("b", "B")]), "x${aB");
        assert_eq!(lenient("${a{b}c}", &[("a{b}c", "v")]), "v");
        assert_eq!(lenient("no placeholder", &[]), "no placeholder");
        assert_eq!(lenient("${}", &[("", "E")]), "E");
        assert_eq!(lenient("é${a}ü", &[("a", "ß")]), "éßü");
    }

    // covers: config.placeholder.007
    #[test]
    fn circular_references_fail_naming_each_value() {
        let e = resolve(
            PlaceholderParser::lenient(),
            "${hapi.fhir.server_address}",
            &[("hapi.fhir.server_address", "${hapi.fhir.server_address}")],
        )
        .unwrap_err();
        assert_eq!(
            e,
            "Circular placeholder reference 'hapi.fhir.server_address' in value \
             \"${hapi.fhir.server_address}\" <-- \"${hapi.fhir.server_address}\""
        );
        let e = strict("x${a}", &[("a", "${b}"), ("b", "<${a}>")]).unwrap_err();
        assert_eq!(
            e,
            "Circular placeholder reference 'a' in value \"<${a}>\" <-- \"${b}\" <-- \"x${a}\""
        );
        // the same key twice side by side is not circular
        assert_eq!(lenient("${a}${a}", &[("a", "${b}"), ("b", "B")]), "BB");
    }

    // covers: config.placeholder.011
    #[test]
    fn strict_parsing_fails_on_unresolvable_placeholders() {
        assert_eq!(
            strict("${nope}", &[]).unwrap_err(),
            "Could not resolve placeholder 'nope' in value \"${nope}\""
        );
        assert_eq!(
            strict("${a}", &[("a", "x${nope}")]).unwrap_err(),
            "Could not resolve placeholder 'nope' in value \"x${nope}\" <-- \"${a}\""
        );
        // a nested placeholder names its own text
        assert_eq!(
            strict("${${k}}", &[("k", "a")]).unwrap_err(),
            "Could not resolve placeholder 'a' in value \"${${k}}\" <-- \"${${k}}\""
        );
        assert_eq!(strict("${nope:ok}", &[]).unwrap(), "ok");
    }

    #[test]
    fn resolver_failures_pass_through() {
        let mut failing = |_: &str| -> Result<Option<String>, &'static str> { Err("boom") };
        assert_eq!(
            PlaceholderParser::lenient().replace_placeholders("${a}", &mut failing),
            Err(ParseError::Resolver("boom"))
        );
    }
}
