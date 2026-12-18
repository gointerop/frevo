// Derived from snakeyaml/src/main/java/org/yaml/snakeyaml/resolver/Resolver.java
// at 558c81a4893726c3c03f5c433fed69e79001899e, with the timestamp resolver removed as
// spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/env/OriginTrackedYamlLoader.java
// (NoTimestampResolver) at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4 removes it.
// Original work Copyright (c) 2008, SnakeYAML, and Copyright 2012-present the original
// author or authors (Spring Boot), licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the resolver table is a fixed function over the
// first character instead of a mutable map.

//! YAML 1.1 implicit resolution, as Spring Boot 3.5.14 configures SnakeYAML 2.4.
//!
//! An untagged plain scalar (or one tagged `!`) is resolved by the patterns below,
//! tried in SnakeYAML's order for the scalar's first character, each only up to its
//! length limit; the patterns for the empty first character (`NULL` and `EMPTY`) are
//! tried last for every scalar. `timestamp` is not resolved (config.yaml.007).

use std::sync::LazyLock;

use regex::Regex;

/// `tag:yaml.org,2002:`, `Tag.PREFIX`.
pub(crate) const PREFIX: &str = "tag:yaml.org,2002:";
pub(crate) const STR: &str = "tag:yaml.org,2002:str";
pub(crate) const SEQ: &str = "tag:yaml.org,2002:seq";
pub(crate) const MAP: &str = "tag:yaml.org,2002:map";
pub(crate) const BOOL: &str = "tag:yaml.org,2002:bool";
pub(crate) const INT: &str = "tag:yaml.org,2002:int";
pub(crate) const FLOAT: &str = "tag:yaml.org,2002:float";
pub(crate) const NULL: &str = "tag:yaml.org,2002:null";
pub(crate) const MERGE: &str = "tag:yaml.org,2002:merge";
pub(crate) const BINARY: &str = "tag:yaml.org,2002:binary";
pub(crate) const TIMESTAMP: &str = "tag:yaml.org,2002:timestamp";
pub(crate) const SET: &str = "tag:yaml.org,2002:set";
pub(crate) const OMAP: &str = "tag:yaml.org,2002:omap";
pub(crate) const PAIRS: &str = "tag:yaml.org,2002:pairs";
pub(crate) const YAML: &str = "tag:yaml.org,2002:yaml";

/// `Tag.standardTags`.
pub(crate) fn is_standard(tag: &str) -> bool {
    matches!(
        tag,
        YAML | MERGE
            | SET
            | PAIRS
            | OMAP
            | BINARY
            | INT
            | FLOAT
            | TIMESTAMP
            | BOOL
            | NULL
            | STR
            | SEQ
            | MAP
    )
}

fn pattern(body: &str) -> Regex {
    Regex::new(&format!(r"\A(?:{body})\z")).expect("a SnakeYAML resolver pattern")
}

static BOOL_RE: LazyLock<Regex> = LazyLock::new(|| {
    pattern("yes|Yes|YES|no|No|NO|true|True|TRUE|false|False|FALSE|on|On|ON|off|Off|OFF")
});
static INT_RE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"[-+]?0b_*[0-1][0-1_]*",
        r"|[-+]?0_*[0-7][0-7_]*",
        r"|[-+]?(?:0|[1-9][0-9_]*)",
        r"|[-+]?0x_*[0-9a-fA-F][0-9a-fA-F_]*",
        r"|[-+]?[1-9][0-9_]*(?::[0-5]?[0-9])+",
    ))
});
static FLOAT_RE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"[-+]?(?:[0-9][0-9_]*)\.[0-9_]*(?:[eE][-+]?[0-9]+)?",
        r"|[-+]?(?:[0-9][0-9_]*)(?:[eE][-+]?[0-9]+)",
        r"|[-+]?\.[0-9_]+(?:[eE][-+]?[0-9]+)?",
        r"|[-+]?[0-9][0-9_]*(?::[0-5]?[0-9])+\.[0-9_]*",
        r"|[-+]?\.(?:inf|Inf|INF)",
        r"|\.(?:nan|NaN|NAN)",
    ))
});
static MERGE_RE: LazyLock<Regex> = LazyLock::new(|| pattern("<<"));
static NULL_RE: LazyLock<Regex> = LazyLock::new(|| pattern("~|null|Null|NULL| "));

#[derive(Clone, Copy)]
enum Rule {
    Bool,
    Int,
    Float,
    Merge,
    Null,
    /// `EMPTY`: `^$`.
    Empty,
}

impl Rule {
    /// The tag and `ResolverTuple` limit.
    fn tag_and_limit(self) -> (&'static str, usize) {
        match self {
            Self::Bool => (BOOL, 10),
            Self::Int => (INT, 1024),
            Self::Float => (FLOAT, 1024),
            Self::Merge => (MERGE, 10),
            Self::Null | Self::Empty => (NULL, 10),
        }
    }

    fn matches(self, value: &str) -> bool {
        match self {
            Self::Bool => BOOL_RE.is_match(value),
            Self::Int => INT_RE.is_match(value),
            Self::Float => FLOAT_RE.is_match(value),
            Self::Merge => MERGE_RE.is_match(value),
            Self::Null => NULL_RE.is_match(value),
            Self::Empty => value.is_empty(),
        }
    }
}

/// The resolvers registered for a first character, in registration order
/// (`addImplicitResolvers`: bool, int, float, merge, null, timestamp (removed), yaml).
fn rules_for(first: char) -> &'static [Rule] {
    match first {
        'y' | 'Y' | 't' | 'T' | 'f' | 'F' | 'o' | 'O' => &[Rule::Bool],
        'n' | 'N' => &[Rule::Bool, Rule::Null],
        '-' | '+' | '0'..='9' => &[Rule::Int, Rule::Float],
        '.' => &[Rule::Float],
        '<' => &[Rule::Merge],
        '~' => &[Rule::Null],
        _ => &[],
    }
}

/// `Resolver.resolve(NodeId.scalar, value, implicit)`.
pub(crate) fn resolve_scalar(value: &str, implicit: bool) -> &'static str {
    if implicit {
        // An empty value looks up the '\0' entry, which SnakeYAML stored under `null`:
        // it finds nothing, and falls through to the `null` entries below.
        let first = value.chars().next();
        let rules = first.map_or(&[][..], rules_for);
        // The `null`-keyed entries: NULL (from the '\0' in "~nN\0") and EMPTY.
        for rule in rules.iter().chain(&[Rule::Null, Rule::Empty]) {
            let (tag, limit) = rule.tag_and_limit();
            if value.encode_utf16().count() <= limit && rule.matches(value) {
                return tag;
            }
        }
    }
    STR
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: config.yaml.004
    #[test]
    fn yaml_1_1_booleans() {
        for b in
            "true True TRUE false False FALSE yes Yes YES no No NO on On ON off Off OFF".split(' ')
        {
            assert_eq!(resolve_scalar(b, true), BOOL, "{b}");
        }
        for s in ["y", "Y", "n", "tRUE", "n0"] {
            assert_eq!(resolve_scalar(s, true), STR, "{s}");
        }
    }

    // covers: config.yaml.005
    #[test]
    fn yaml_1_1_integers() {
        for i in [
            "0x1F",
            "010",
            "0777",
            "0b101",
            "1_000",
            "190:20:30",
            "-0",
            "+7",
            "0",
        ] {
            assert_eq!(resolve_scalar(i, true), INT, "{i}");
        }
        for s in ["09", "0o17", "1:60"] {
            assert_eq!(resolve_scalar(s, true), STR, "{s}");
        }
    }

    // covers: config.yaml.006
    #[test]
    fn yaml_1_1_floats() {
        for f in [
            "1.10",
            "1.0",
            ".5",
            "+.5",
            "1_0.5",
            "1e3",
            "1.0e+3",
            "-.inf",
            ".NaN",
            "1e7",
            "190:20:30.15",
        ] {
            assert_eq!(resolve_scalar(f, true), FLOAT, "{f}");
        }
        assert_eq!(resolve_scalar("+.nan", true), STR);
    }

    // covers: config.yaml.007, config.yaml.008
    #[test]
    fn timestamps_are_text_and_nulls_are_null() {
        assert_eq!(resolve_scalar("2026-01-02", true), STR);
        assert_eq!(resolve_scalar("2026-01-02T10:00:00Z", true), STR);
        for n in ["", "~", "null", "Null", "NULL"] {
            assert_eq!(resolve_scalar(n, true), NULL, "{n:?}");
        }
        assert_eq!(resolve_scalar("nULL", true), STR);
        // Not implicit: quoted or tagged.
        assert_eq!(resolve_scalar("010", false), STR);
        assert_eq!(resolve_scalar("", false), STR);
    }

    #[test]
    fn merge_keys_and_limits() {
        assert_eq!(resolve_scalar("<<", true), MERGE);
        assert_eq!(resolve_scalar("<<<", true), STR);
        // A 1025-character integer is past the INT and FLOAT limits.
        let long = "1".repeat(1025);
        assert_eq!(resolve_scalar(&long, true), STR);
        assert_eq!(resolve_scalar(&"1".repeat(1024), true), INT);
        assert!(is_standard(STR) && !is_standard("tag:yaml.org,2002:foo"));
    }
}
