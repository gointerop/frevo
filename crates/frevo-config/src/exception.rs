//! A Java exception chain, as HAPI's run-failed output prints it (config.error.007).
//!
//! Spring Boot logs `Application run failed` and then the exception's `toString()`,
//! followed by `Caused by: ` and the `toString()` of each cause; stack frames are not
//! reproduced (`DEV-0033`). A `toString()` is the class name, then `: ` and the message
//! when there is one. A message may hold line breaks (Jackson's location line,
//! config.args.007), which the output keeps.

use std::fmt;

/// One exception and its causes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaException {
    /// The fully qualified class name.
    pub class: String,
    /// `getMessage()`, if not `null`.
    pub message: Option<String>,
    /// `getCause()`.
    pub cause: Option<Box<JavaException>>,
}

impl JavaException {
    /// An exception with a message and no cause.
    #[must_use]
    pub fn new(class: &str, message: impl Into<String>) -> Self {
        Self {
            class: class.to_owned(),
            message: Some(message.into()),
            cause: None,
        }
    }

    /// The same exception with `cause` as its cause.
    #[must_use]
    pub fn caused_by(mut self, cause: Self) -> Self {
        self.cause = Some(Box::new(cause));
        self
    }

    /// `Throwable.toString()`.
    #[must_use]
    pub fn to_java_string(&self) -> String {
        match &self.message {
            Some(message) => format!("{}: {message}", self.class),
            None => self.class.clone(),
        }
    }

    /// The chain as the run-failed output prints it: this exception's `toString()`, then
    /// `Caused by: ` and each cause's, one entry per exception (an entry may span lines).
    #[must_use]
    pub fn chain(&self) -> Vec<String> {
        let mut lines = vec![self.to_java_string()];
        let mut cause = self.cause.as_deref();
        while let Some(c) = cause {
            lines.push(format!("Caused by: {}", c.to_java_string()));
            cause = c.cause.as_deref();
        }
        lines
    }
}

impl fmt::Display for JavaException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.chain().join("\n"))
    }
}

impl std::error::Error for JavaException {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chains_print_as_spring_logs_them() {
        let e = JavaException::new("a.B", "outer").caused_by(JavaException::new("c.D", "x\n at y"));
        assert_eq!(e.chain(), ["a.B: outer", "Caused by: c.D: x\n at y"]);
        let bare = JavaException {
            class: "java.lang.NullPointerException".into(),
            message: None,
            cause: None,
        };
        assert_eq!(bare.to_java_string(), "java.lang.NullPointerException");
    }
}
