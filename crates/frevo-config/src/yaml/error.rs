// Derived from snakeyaml/src/main/java/org/yaml/snakeyaml/error/{Mark,MarkedYAMLException}.java
// and snakeyaml/src/main/java/org/yaml/snakeyaml/reader/ReaderException.java
// at 558c81a4893726c3c03f5c433fed69e79001899e.
// Original work Copyright (c) 2008, SnakeYAML, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: a mark carries its rendered snippet instead of the reader's
// buffer, and the exception hierarchy is one enum.

//! The failures SnakeYAML reports while loading a YAML resource, with its message text.
//!
//! The message is what HAPI prints after `Application run failed` (config.yaml.003,
//! .016, config.error.007); the surrounding log lines are the failure output's
//! (task 19).

use std::fmt;

/// A position in a YAML resource, as SnakeYAML's `Mark` prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// 0-based line.
    pub line: u32,
    /// 0-based column, in code points.
    pub column: u32,
    /// `Mark.get_snippet()`: the line, indented four spaces, and a caret line.
    pub snippet: String,
}

impl fmt::Display for Mark {
    /// `Mark.toString()`: ` in 'reader', line L, column C:` and the snippet.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            " in 'reader', line {}, column {}:\n{}",
            self.line + 1,
            self.column + 1,
            self.snippet
        )
    }
}

/// The SnakeYAML exception class of a [`MarkedYamlError`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkedKind {
    /// `org.yaml.snakeyaml.scanner.ScannerException`.
    Scanner,
    /// `org.yaml.snakeyaml.parser.ParserException`.
    Parser,
    /// `org.yaml.snakeyaml.composer.ComposerException`.
    Composer,
    /// `org.yaml.snakeyaml.constructor.ConstructorException`.
    Constructor,
    /// `org.yaml.snakeyaml.constructor.DuplicateKeyException`.
    DuplicateKey,
}

impl MarkedKind {
    fn java_class(self) -> &'static str {
        match self {
            Self::Scanner => "org.yaml.snakeyaml.scanner.ScannerException",
            Self::Parser => "org.yaml.snakeyaml.parser.ParserException",
            Self::Composer => "org.yaml.snakeyaml.composer.ComposerException",
            Self::Constructor => "org.yaml.snakeyaml.constructor.ConstructorException",
            Self::DuplicateKey => "org.yaml.snakeyaml.constructor.DuplicateKeyException",
        }
    }
}

/// A `MarkedYAMLException`: context, context mark, problem, problem mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkedYamlError {
    /// The exception class.
    pub kind: MarkedKind,
    /// For example `while constructing a mapping`.
    pub context: Option<String>,
    /// Where the context starts.
    pub context_mark: Option<Mark>,
    /// For example `found duplicate key default_page_size`.
    pub problem: Option<String>,
    /// Where the problem is.
    pub problem_mark: Option<Mark>,
}

impl fmt::Display for MarkedYamlError {
    /// `MarkedYAMLException.toString()`. Every part ends with a line break, so the
    /// message ends with one, which HAPI's log shows as a final blank line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(context) = &self.context {
            writeln!(f, "{context}")?;
        }
        // The context mark is printed unless it equals the problem mark; both marks are
        // always in the same resource, and SnakeYAML's test compares the resource names
        // first, so it is always printed.
        if let Some(mark) = &self.context_mark {
            writeln!(f, "{mark}")?;
        }
        if let Some(problem) = &self.problem {
            writeln!(f, "{problem}")?;
        }
        if let Some(mark) = &self.problem_mark {
            writeln!(f, "{mark}")?;
        }
        Ok(())
    }
}

/// A YAML resource that cannot be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum YamlError {
    /// A scanner, parser, composer or constructor error with marks.
    Marked(MarkedYamlError),
    /// `ReaderException`: a code point SnakeYAML's reader does not accept.
    Reader {
        /// The code point.
        code_point: char,
        /// Its index in code points.
        position: usize,
    },
    /// Any other exception, by class and message: SnakeYAML's own `YAMLException`
    /// (nesting depth), a JDK exception raised while constructing a value
    /// (`NumberFormatException`, `IllegalArgumentException`), or one raised while
    /// Spring flattens the document (`ClassCastException`, `NullPointerException`,
    /// `StackOverflowError`).
    Other {
        /// The Java class name.
        class: &'static str,
        /// The exception message.
        message: String,
    },
}

impl YamlError {
    /// The Java class of the exception HAPI reports.
    #[must_use]
    pub fn java_class(&self) -> &'static str {
        match self {
            Self::Marked(e) => e.kind.java_class(),
            Self::Reader { .. } => "org.yaml.snakeyaml.reader.ReaderException",
            Self::Other { class, .. } => class,
        }
    }

    /// `getMessage()`, exactly as SnakeYAML builds it.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Marked(e) => e.to_string(),
            Self::Reader { .. } => "special characters are not allowed".to_owned(),
            Self::Other { message, .. } => message.clone(),
        }
    }

    /// `toString()`, which is what a Java stack trace prints as the exception's line.
    /// A `MarkedYAMLException` and a `ReaderException` override it and print no class
    /// name (finding O-5, config.yaml.003); any other exception prints
    /// `<class>: <message>`.
    #[must_use]
    pub fn to_java_string(&self) -> String {
        match self {
            Self::Marked(e) => e.to_string(),
            Self::Reader {
                code_point,
                position,
            } => format!(
                "unacceptable code point '{code_point}' (0x{:X}) special characters are not allowed\nin \"'reader'\", position {position}",
                u32::from(*code_point)
            ),
            Self::Other { class, message } if message.is_empty() => (*class).to_owned(),
            Self::Other { class, message } => format!("{class}: {message}"),
        }
    }
}

impl fmt::Display for YamlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_java_string())
    }
}

impl std::error::Error for YamlError {}
