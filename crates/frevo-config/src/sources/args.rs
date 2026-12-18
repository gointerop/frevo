// Derived from spring-framework/spring-core/src/main/java/org/springframework/core/env/SimpleCommandLineArgsParser.java,
// .../core/env/CommandLineArgs.java, .../core/env/CommandLinePropertySource.java and
// .../core/env/SimpleCommandLinePropertySource.java at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the option values are joined once, when the arguments are
// parsed, and the parser's exception is a returned error.

//! Command-line arguments (config.args.001-.005, .010-.012).
//!
//! Spring Framework's `SimpleCommandLineArgsParser`, which Spring Boot's
//! `DefaultApplicationArguments` runs over the arguments before anything else:
//!
//! - `--name=value` is an option; the first `=` splits name from value, so
//!   `--a=b=c` sets `a` to `b=c` (config.args.012);
//! - `--name` is an option with no value, which reads as the empty string
//!   (config.args.004);
//! - an option given more than once reads as its values joined with `,`, in order, values
//!   of a bare `--name` contributing nothing (config.args.005);
//! - `--` ends the options: every later argument is a non-option argument
//!   (config.args.011);
//! - `--=x` (an empty name with a value) fails with
//!   `IllegalArgumentException: Invalid argument syntax: --=x` (config.args.010);
//! - anything else (`notanoption`, `-x`) is a non-option argument (config.args.003).
//!
//! Non-option arguments are not configuration, with one exception the source keeps from
//! Spring: the name `nonOptionArgs` reads as them, joined with `,`, and an option of that
//! name is hidden behind it.

use std::collections::HashMap;

use crate::exception::JavaException;

/// `CommandLinePropertySource.DEFAULT_NON_OPTION_ARGS_PROPERTY_NAME`.
pub const NON_OPTION_ARGS_PROPERTY_NAME: &str = "nonOptionArgs";

/// Parsed command-line arguments: `CommandLineArgs`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandLineArgs {
    /// Option names in the order of Spring's `HashMap` of them, which is the order the
    /// binder meets them.
    names: Vec<String>,
    /// Each option's values joined with `,`, as `getProperty` returns them.
    joined: HashMap<String, String>,
    non_option_args: Vec<String>,
}

impl CommandLineArgs {
    /// `SimpleCommandLineArgsParser.parse(args)`.
    ///
    /// # Errors
    ///
    /// `java.lang.IllegalArgumentException: Invalid argument syntax: <arg>` for an
    /// argument `--=<value>`.
    pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Self, JavaException> {
        let mut values: HashMap<String, Vec<String>> = HashMap::new();
        let mut names = Vec::new();
        let mut non_option_args = Vec::new();
        let mut end_of_options = false;
        for arg in args {
            let arg = arg.as_ref();
            match arg.strip_prefix("--") {
                Some(option_text) if !end_of_options => {
                    let (name, value) = match option_text.split_once('=') {
                        Some((name, value)) => {
                            if name.is_empty() {
                                return Err(JavaException::new(
                                    "java.lang.IllegalArgumentException",
                                    format!("Invalid argument syntax: {arg}"),
                                ));
                            }
                            (name, Some(value))
                        }
                        None if !option_text.is_empty() => (option_text, None),
                        None => {
                            end_of_options = true;
                            continue;
                        }
                    };
                    let slot = values.entry(name.to_owned()).or_insert_with(|| {
                        names.push(name.to_owned());
                        Vec::new()
                    });
                    if let Some(value) = value {
                        slot.push(value.to_owned());
                    }
                }
                _ => non_option_args.push(arg.to_owned()),
            }
        }
        // `optionArgs` is a `new HashMap<>()`: its names list in that map's order.
        let names = super::java_hash::iteration_order(
            names.iter().map(String::as_str),
            16,
            super::java_hash::string_hash,
        )
        .into_iter()
        .map(str::to_owned)
        .collect();
        let joined = values.into_iter().map(|(k, v)| (k, v.join(","))).collect();
        Ok(Self {
            names,
            joined,
            non_option_args,
        })
    }

    /// `getPropertyNames()`: the option names.
    #[must_use]
    pub fn option_names(&self) -> &[String] {
        &self.names
    }

    /// The non-option arguments, in order.
    #[must_use]
    pub fn non_option_args(&self) -> &[String] {
        &self.non_option_args
    }

    /// `CommandLinePropertySource.getProperty(name)`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<String> {
        if name == NON_OPTION_ARGS_PROPERTY_NAME {
            if self.non_option_args.is_empty() {
                return None;
            }
            return Some(self.non_option_args.join(","));
        }
        self.joined.get(name).cloned()
    }

    /// `containsProperty(name)`.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        if name == NON_OPTION_ARGS_PROPERTY_NAME {
            return !self.non_option_args.is_empty();
        }
        self.joined.contains_key(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> CommandLineArgs {
        CommandLineArgs::parse(args).unwrap_or_else(|e| panic!("{e}"))
    }

    // covers: config.args.001, config.args.002
    #[test]
    fn options_are_name_value_pairs() {
        let a = parse(&[
            "--hapi.fhir.default_page_size=4",
            "--hapi.fhir.reindex-thread-count=4",
        ]);
        assert_eq!(a.get("hapi.fhir.default_page_size").as_deref(), Some("4"));
        assert_eq!(
            a.get("hapi.fhir.reindex-thread-count").as_deref(),
            Some("4")
        );
        // Spring's `HashMap` order, as Spring Framework 6.2.19 lists them on JDK 21.
        assert_eq!(
            a.option_names(),
            [
                "hapi.fhir.reindex-thread-count",
                "hapi.fhir.default_page_size"
            ]
        );
        let many: Vec<String> = "--a --b --c --hapi.fhir.server_address=x --spring.application.json=1 --x=1 --y --z --Aa --BB --q1 --q2 --q3 --q4 --q5 --q6 --q7 --q8 --q9 --q10"
            .split(' ')
            .map(str::to_owned)
            .collect();
        assert_eq!(
            parse(&many.iter().map(String::as_str).collect::<Vec<_>>()).option_names(),
            "Aa BB q1 a q2 b q3 c q4 q5 q6 q7 q8 q9 spring.application.json q10 hapi.fhir.server_address x y z"
                .split(' ')
                .collect::<Vec<_>>()
        );
    }

    // covers: config.args.003
    #[test]
    fn other_arguments_are_not_options() {
        let a = parse(&["notanoption", "-x"]);
        assert!(a.option_names().is_empty());
        assert_eq!(a.non_option_args(), ["notanoption", "-x"]);
        assert_eq!(a.get("nonOptionArgs").as_deref(), Some("notanoption,-x"));
        assert!(a.contains("nonOptionArgs"));
        assert!(!parse(&[]).contains("nonOptionArgs"));
    }

    // covers: config.args.004
    #[test]
    fn a_bare_option_is_the_empty_string() {
        let a = parse(&["--hapi.fhir.server_address"]);
        assert_eq!(a.get("hapi.fhir.server_address").as_deref(), Some(""));
        let a = parse(&["--x", "--x=1", "--x"]);
        assert_eq!(a.get("x").as_deref(), Some("1"));
    }

    // covers: config.args.005
    #[test]
    fn repeated_options_join_with_commas() {
        let a = parse(&[
            "--hapi.fhir.supported_resource_types=A",
            "--hapi.fhir.supported_resource_types=B",
        ]);
        assert_eq!(
            a.get("hapi.fhir.supported_resource_types").as_deref(),
            Some("A,B")
        );
        assert_eq!(parse(&["--x=", "--x="]).get("x").as_deref(), Some(","));
    }

    // covers: config.args.010
    #[test]
    fn an_empty_name_with_a_value_is_invalid() {
        let e = CommandLineArgs::parse(&["--a=1", "--=x"]).unwrap_err();
        assert_eq!(
            e.chain(),
            ["java.lang.IllegalArgumentException: Invalid argument syntax: --=x"]
        );
        // An empty value is fine; so is `--=` after `--`.
        assert!(CommandLineArgs::parse(&["--", "--=x"]).is_ok());
        assert!(CommandLineArgs::parse(&["--a="]).is_ok());
    }

    // covers: config.args.011
    #[test]
    fn a_double_dash_ends_the_options() {
        let a = parse(&["--", "--hapi.fhir.default_page_size=3"]);
        assert!(a.get("hapi.fhir.default_page_size").is_none());
        let a = parse(&[
            "--hapi.fhir.default_page_size=3",
            "--",
            "--hapi.fhir.max_page_size=4",
        ]);
        assert_eq!(a.get("hapi.fhir.default_page_size").as_deref(), Some("3"));
        assert!(a.get("hapi.fhir.max_page_size").is_none());
        assert_eq!(a.non_option_args(), ["--hapi.fhir.max_page_size=4"]);
    }

    // covers: config.args.012
    #[test]
    fn the_first_equals_sign_splits() {
        let a = parse(&["--hapi.fhir.server_address=a=b"]);
        assert_eq!(a.get("hapi.fhir.server_address").as_deref(), Some("a=b"));
    }

    #[test]
    fn an_option_named_non_option_args_is_hidden() {
        let a = parse(&["--nonOptionArgs=x"]);
        assert_eq!(a.get("nonOptionArgs"), None);
        assert!(!a.contains("nonOptionArgs"));
        assert_eq!(a.option_names(), ["nonOptionArgs"]);
    }
}
