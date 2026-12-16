// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/config/{ConfigDataLocation,FileExtensionHint}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4, and from
// spring-framework/spring-core/src/main/java/org/springframework/util/StringUtils.java
// (cleanPath, delimitedListToStringArray, hasText) at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: only the members config data loading uses are kept, and the
// `FileExtensionHint` pattern is matched by hand instead of with a regular expression.

//! A configuration data location (`spring.config.location`, `.additional-location`,
//! `.import`) and the string helpers of Spring that resolving one depends on.

use std::fmt;

use crate::origin::Origin;

/// `ConfigDataLocation.OPTIONAL_PREFIX`.
pub const OPTIONAL_PREFIX: &str = "optional:";

/// `ConfigDataLocation`: a location value, whether it is `optional:`, and the origin of
/// the property that named it (only for imports named in a document).
#[derive(Clone, Debug)]
pub struct ConfigDataLocation {
    optional: bool,
    value: String,
    origin: Option<Origin>,
}

impl ConfigDataLocation {
    /// `ConfigDataLocation.of(location)`: `None` when the value after `optional:` has no
    /// text.
    #[must_use]
    pub fn of(location: &str) -> Option<Self> {
        let optional = location.starts_with(OPTIONAL_PREFIX);
        let value = if optional {
            &location[OPTIONAL_PREFIX.len()..]
        } else {
            location
        };
        has_text(value).then(|| Self {
            optional,
            value: value.to_owned(),
            origin: None,
        })
    }

    /// `isOptional()`.
    #[must_use]
    pub fn is_optional(&self) -> bool {
        self.optional
    }

    /// `getValue()`: the location without `optional:`.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// `hasPrefix(prefix)`.
    #[must_use]
    pub fn has_prefix(&self, prefix: &str) -> bool {
        self.value.starts_with(prefix)
    }

    /// `getNonPrefixedValue(prefix)`.
    #[must_use]
    pub fn non_prefixed_value(&self, prefix: &str) -> &str {
        self.value.strip_prefix(prefix).unwrap_or(&self.value)
    }

    /// `getOrigin()`.
    #[must_use]
    pub fn origin(&self) -> Option<&Origin> {
        self.origin.as_ref()
    }

    /// `withOrigin(origin)`.
    #[must_use]
    pub fn with_origin(mut self, origin: Option<Origin>) -> Self {
        self.origin = origin;
        self
    }

    /// `split()`: the `;`-separated parts, each with this location's origin. A part with
    /// no text is dropped (Spring keeps a `null` there, which every caller skips).
    #[must_use]
    pub fn split(&self) -> Vec<Self> {
        delimited_list(&self.to_string(), ";")
            .iter()
            .filter_map(|part| Self::of(part))
            .map(|part| part.with_origin(self.origin.clone()))
            .collect()
    }
}

impl PartialEq for ConfigDataLocation {
    /// `equals`: by value alone, so `optional:x` equals `x`.
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for ConfigDataLocation {}

impl std::hash::Hash for ConfigDataLocation {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl fmt::Display for ConfigDataLocation {
    /// `toString()`: the value, with `optional:` when it is optional.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.optional {
            f.write_str(OPTIONAL_PREFIX)?;
        }
        f.write_str(&self.value)
    }
}

/// `FileExtensionHint`: a location ending `[.ext]` (`^(.*)\[(\.\w+)](?!\[)$`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileExtensionHint<'a> {
    /// The location without the hint (group 1).
    pub rest: &'a str,
    /// The extension, with its dot (group 2).
    pub extension: &'a str,
}

impl<'a> FileExtensionHint<'a> {
    /// `FileExtensionHint.from(value)`, `None` when there is no hint.
    #[must_use]
    pub fn from(value: &'a str) -> Option<Self> {
        let inner = value.strip_suffix(']')?;
        // `(.*)` is greedy and `\w` excludes `[`, so the hint starts at the last `[`.
        let open = inner.rfind('[')?;
        let extension = &inner[open + 1..];
        let word = extension.strip_prefix('.')?;
        // Java's `\w` without UNICODE_CHARACTER_CLASS: `[a-zA-Z_0-9]`.
        let is_word =
            !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        // `.` does not match a line terminator, so group 1 has none.
        (is_word && !inner[..open].chars().any(is_line_terminator)).then_some(Self {
            rest: &inner[..open],
            extension,
        })
    }

    /// `FileExtensionHint.removeFrom(value)`.
    #[must_use]
    pub fn remove_from(value: &'a str) -> &'a str {
        Self::from(value).map_or(value, |hint| hint.rest)
    }
}

/// The line terminators Java's `.` does not match.
pub(crate) fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `Character.isWhitespace(char)` for a Basic Multilingual Plane character, as
/// `StringUtils.hasText` tests it.
pub(crate) fn is_java_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{B}' | '\u{C}' | '\r' | '\u{1C}'..='\u{1F}' | ' ' | '\u{1680}'
            | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200A}' | '\u{2028}' | '\u{2029}'
            | '\u{205F}' | '\u{3000}'
    )
}

/// `StringUtils.hasText`: some character that is not whitespace.
#[must_use]
pub fn has_text(s: &str) -> bool {
    s.chars().any(|c| !is_java_whitespace(c))
}

/// `String.trim()`: strips characters up to U+0020 from both ends.
#[must_use]
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `StringUtils.delimitedListToStringArray(str, delimiter)`: the empty string has no
/// elements; otherwise empty elements, a trailing one included, are kept.
#[must_use]
pub fn delimited_list(s: &str, delimiter: &str) -> Vec<String> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(delimiter).map(str::to_owned).collect()
}

/// `StringUtils.cleanPath(path)`: backslashes become slashes, and `.` and `..` elements
/// are resolved after any `scheme:` prefix.
#[must_use]
pub fn clean_path(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let normalized = if path.contains('\\') {
        path.replace("\\\\", "/").replace('\\', "/")
    } else {
        path.to_owned()
    };
    if !normalized.contains('.') {
        return normalized;
    }
    let mut path_to_use = normalized.as_str();
    let mut prefix = String::new();
    if let Some(index) = path_to_use.find(':') {
        let candidate = &path_to_use[..=index];
        if !candidate.contains('/') {
            prefix.push_str(candidate);
            path_to_use = &path_to_use[index + 1..];
        }
    }
    if let Some(rest) = path_to_use.strip_prefix('/') {
        prefix.push('/');
        path_to_use = rest;
    }
    let path_array = delimited_list(path_to_use, "/");
    let mut elements: std::collections::VecDeque<&str> = std::collections::VecDeque::new();
    let mut tops = 0usize;
    for element in path_array.iter().rev() {
        match element.as_str() {
            "." => {}
            ".." => tops += 1,
            _ if tops > 0 => tops -= 1,
            other => elements.push_front(other),
        }
    }
    if path_array.len() == elements.len() {
        return normalized;
    }
    for _ in 0..tops {
        elements.push_front("..");
    }
    if elements.len() == 1
        && elements.back().is_some_and(|e| e.is_empty())
        && !prefix.ends_with('/')
    {
        elements.push_front(".");
    }
    let joined = elements.into_iter().collect::<Vec<_>>().join("/");
    prefix + &joined
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_locations() {
        let l = ConfigDataLocation::of("optional:file:./x.yaml").unwrap();
        assert!(l.is_optional());
        assert_eq!(l.value(), "file:./x.yaml");
        assert_eq!(l.to_string(), "optional:file:./x.yaml");
        assert_eq!(l, ConfigDataLocation::of("file:./x.yaml").unwrap());
        assert!(ConfigDataLocation::of("optional: ").is_none());
        assert!(ConfigDataLocation::of("").is_none());
    }

    #[test]
    fn split_keeps_the_origin_and_drops_empty_parts() {
        let l = ConfigDataLocation::of("optional:classpath:/;optional:classpath:/config/;")
            .unwrap()
            .with_origin(Some(Origin::SystemEnvironment("X".into())));
        let parts = l.split();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].to_string(), "optional:classpath:/config/");
        assert!(parts[1].origin().is_some());
    }

    #[test]
    fn extension_hints() {
        // covers: config.source.027
        let hint = FileExtensionHint::from("conf/noext[.yaml]").unwrap();
        assert_eq!((hint.rest, hint.extension), ("conf/noext", ".yaml"));
        assert_eq!(FileExtensionHint::remove_from("a[b][.yml]"), "a[b]");
        assert!(FileExtensionHint::from("conf/noext").is_none());
        assert!(FileExtensionHint::from("x[.]").is_none());
        assert!(FileExtensionHint::from("x[yaml]").is_none());
        assert!(FileExtensionHint::from("x[.ya-ml]").is_none());
    }

    #[test]
    fn clean_paths_as_spring_cleans_them() {
        assert_eq!(clean_path("file:./nope.yaml"), "file:nope.yaml");
        assert_eq!(
            clean_path("file:./config/missing.yaml"),
            "file:config/missing.yaml"
        );
        assert_eq!(clean_path("file:./"), "file:./");
        assert_eq!(clean_path("./"), "./");
        assert_eq!(
            clean_path("file:///configs/a.yaml"),
            "file:///configs/a.yaml"
        );
        assert_eq!(clean_path("a/../../b.yaml"), "../b.yaml");
        assert_eq!(clean_path("/a/./b/../c"), "/a/c");
        assert_eq!(clean_path("x\\y.yaml"), "x/y.yaml");
        assert_eq!(clean_path("classpath:/config/"), "classpath:/config/");
        assert_eq!(clean_path("."), "");
        assert_eq!(clean_path("a/."), "a");
    }

    #[test]
    fn delimited_lists_keep_empty_elements() {
        assert!(delimited_list("", ",").is_empty());
        assert_eq!(delimited_list("a,", ","), ["a", ""]);
        assert_eq!(delimited_list(",", ","), ["", ""]);
        assert_eq!(java_trim(" \ta b\n"), "a b");
        assert!(!has_text(" \u{3000}"));
    }
}
