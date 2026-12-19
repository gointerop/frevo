// Derived from spring-framework/spring-web/src/main/java/org/springframework/web/util/RfcUriParser.java
// and .../web/util/HierarchicalUriComponents.java (`Type.isUnreservedOrSubDelimiter`,
// `getPort`) at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522 (tag v6.2.19).
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the parser's states are restated as one match over a state
// enum and the parse returns its record or the failure's message; logging is dropped.

//! Spring's RFC 3986 URI parser (`RfcUriParser`), which `UriComponentsBuilder.fromUriString`
//! uses and `CorsUtils.isCorsRequest` reads an `Origin` with (server.cors.002, .013).
//!
//! The input is the header's text, one `char` per byte (ISO-8859-1, as Tomcat decodes a
//! header), so a `char` index is Java's `String` index.

/// `RfcUriParser.UriRecord`: the parsed components.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UriRecord {
    /// The scheme, lower-cased unless it holds a `{`.
    pub scheme: Option<String>,
    /// Whether the path holds the rest of an opaque URI.
    pub opaque: bool,
    /// The user information.
    pub user: Option<String>,
    /// The host (an IPv6 literal with its brackets).
    pub host: Option<String>,
    /// The port, as written.
    pub port: Option<String>,
    /// The path.
    pub path: Option<String>,
    /// The query.
    pub query: Option<String>,
    /// The fragment.
    pub fragment: Option<String>,
}

/// `RfcUriParser.parse`: the record of `uri`, or the message of the `InvalidUrlException` (or
/// of the `StringIndexOutOfBoundsException` of a component the parser's indices cannot cut).
///
/// # Errors
///
/// `Bad authority`, `Bad encoding`, `Bad path`, `Bad character '*'`.
pub fn parse(uri: &str) -> Result<UriRecord, String> {
    let mut p = Parser {
        uri: uri.chars().collect(),
        record: UriRecord::default(),
        state: State::Start,
        index: 0,
        component: 0,
        remaining_percent: 0,
        in_utf16: false,
        in_password: false,
        open_curly: 0,
    };
    while p.index < p.uri.len() {
        let c = p.uri[p.index];
        let i = p.index;
        p.next(c, i)?;
        p.index += 1;
    }
    p.end()?;
    Ok(p.record)
}

/// The parser's states (`RfcUriParser.State`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Start,
    HostOrPath,
    SchemeOrPath,
    Host,
    Ipv6,
    Port,
    Path,
    Query,
    Fragment,
    Wildcard,
}

const BAD_AUTHORITY: &str = "Bad authority";

/// The schemes whose scheme-specific part is never opaque.
const HIERARCHICAL_SCHEMES: [&str; 6] = ["ftp", "file", "http", "https", "ws", "wss"];

struct Parser {
    uri: Vec<char>,
    record: UriRecord,
    state: State,
    index: usize,
    component: usize,
    remaining_percent: u8,
    in_utf16: bool,
    in_password: bool,
    open_curly: u32,
}

impl Parser {
    #[allow(clippy::too_many_lines)]
    fn next(&mut self, c: char, i: usize) -> Result<(), String> {
        match self.state {
            State::Start => match c {
                '/' => self.advance_at(State::HostOrPath, i),
                ';' | '.' => self.advance_at(State::Path, i),
                '%' => {
                    self.mark_percent_encoding()?;
                    self.advance_at(State::Path, i);
                }
                '?' => self.advance_at(State::Query, i + 1),
                '#' => self.advance_at(State::Fragment, i + 1),
                '*' => self.advance(State::Wildcard),
                _ => {
                    if self.record.scheme.is_some() {
                        self.resolve_if_opaque();
                        self.advance_at(State::Path, i);
                    } else {
                        self.advance_at(State::SchemeOrPath, i);
                    }
                }
            },
            State::HostOrPath => match c {
                '/' => {
                    self.component = i;
                    self.capture_host()?;
                    self.advance_at(State::Host, i + 1);
                }
                '%' | '@' | ';' | '?' | '#' | '.' => {
                    // `parser.index(--i)`: the character is read again in the path
                    self.index = i - 1;
                    self.advance(State::Path);
                }
                _ => self.advance(State::Path),
            },
            State::SchemeOrPath => match c {
                ':' => {
                    let scheme = self.capture()?;
                    self.record.scheme = Some(if scheme.contains('{') {
                        scheme
                    } else {
                        scheme.to_lowercase()
                    });
                    self.advance(State::Start);
                }
                '/' | ';' => self.advance(State::Path),
                '%' => {
                    self.mark_percent_encoding()?;
                    self.advance(State::Path);
                }
                '?' => {
                    self.capture_path()?;
                    self.advance_at(State::Query, i + 1);
                }
                '#' => {
                    self.capture_path()?;
                    self.advance(State::Fragment);
                }
                _ => {}
            },
            State::Host => match c {
                '/' => {
                    self.capture_host()?;
                    self.advance_at(State::Path, i);
                }
                ':' => {
                    self.capture_host_if_not_empty()?;
                    self.advance_at(State::Port, i + 1);
                }
                '?' => {
                    self.capture_host_if_not_empty()?;
                    self.advance_at(State::Query, i + 1);
                }
                '#' => {
                    self.capture_host_if_not_empty()?;
                    self.advance_at(State::Fragment, i + 1);
                }
                '@' => {
                    self.in_password = false;
                    self.record.user = Some(self.capture()?);
                    self.component = i + 1;
                }
                '[' => {
                    verify(self.index == self.component, BAD_AUTHORITY)?;
                    self.advance(State::Ipv6);
                }
                '%' => self.mark_percent_encoding()?,
                _ => {
                    let allowed = self.process_curly_brackets(c)
                        || self.count_down_percent_encoding_in_host(c)?
                        || is_unreserved_or_sub_delimiter(c);
                    verify(allowed, BAD_AUTHORITY)?;
                }
            },
            State::Ipv6 => match c {
                ']' => {
                    let i = i + 1;
                    self.index = i;
                    self.capture_host()?;
                    if self.index < self.uri.len() {
                        match self.uri[self.index] {
                            ':' => self.advance_at(State::Port, i + 1),
                            '/' => self.advance_at(State::Path, i),
                            _ => return Err(BAD_AUTHORITY.into()),
                        }
                    }
                }
                ':' => {}
                _ => verify(c.is_ascii_hexdigit(), BAD_AUTHORITY)?,
            },
            State::Port => {
                if c == '@' {
                    verify(self.record.user.is_none(), BAD_AUTHORITY)?;
                    // `switchPortForFullPassword`
                    let password = self.capture()?;
                    let host = self.record.host.as_deref().unwrap_or("null");
                    self.record.user = Some(format!("{host}:{password}"));
                    self.advance_at(State::Host, i + 1);
                } else if c == '/' {
                    self.capture_port()?;
                    self.advance_at(State::Path, i);
                } else if c == '?' || c == '#' {
                    self.capture_port()?;
                    let state = if c == '?' {
                        State::Query
                    } else {
                        State::Fragment
                    };
                    self.advance_at(state, i + 1);
                } else if !c.is_ascii_digit() {
                    // `Character.isDigit`: within ISO-8859-1 only `0`-`9`
                    if self.process_curly_brackets(c) {
                        return Ok(());
                    }
                    if is_unreserved_or_sub_delimiter(c) || c == '%' {
                        self.switch_port_for_password()?;
                        self.advance(State::Host);
                        return Ok(());
                    }
                    return Err(BAD_AUTHORITY.into());
                }
            }
            State::Path => {
                if !self.count_down_percent_encoding_in_path(c)? {
                    match c {
                        '?' => {
                            if !self.record.opaque {
                                self.capture_path()?;
                                self.advance_at(State::Query, i + 1);
                            }
                        }
                        '#' => {
                            self.capture_path()?;
                            self.advance_at(State::Fragment, i + 1);
                        }
                        '%' => self.mark_percent_encoding()?,
                        _ => {}
                    }
                }
            }
            State::Query => {
                if c == '#' {
                    self.record.query = Some(self.capture()?);
                    self.advance_at(State::Fragment, i + 1);
                }
            }
            State::Fragment => {}
            State::Wildcard => return Err("Bad character '*'".into()),
        }
        Ok(())
    }

    fn end(&mut self) -> Result<(), String> {
        match self.state {
            State::Start
            | State::HostOrPath
            | State::SchemeOrPath
            | State::Path
            | State::Wildcard => self.capture_path(),
            State::Host => self.capture_host_if_not_empty(),
            State::Ipv6 => verify(self.record.host.is_some(), BAD_AUTHORITY),
            State::Port => self.capture_port(),
            State::Query => {
                self.record.query = Some(self.capture()?);
                Ok(())
            }
            State::Fragment => {
                if self.index > self.component {
                    self.record.fragment = Some(self.capture()?);
                }
                Ok(())
            }
        }
    }

    fn advance(&mut self, state: State) {
        self.state = state;
        self.open_curly = 0;
    }

    fn advance_at(&mut self, state: State, component: usize) {
        self.component = component;
        self.advance(state);
    }

    fn resolve_if_opaque(&mut self) {
        let scheme = self.record.scheme.as_deref().unwrap_or("");
        self.record.opaque = self.uri[self.index] != '/' && !HIERARCHICAL_SCHEMES.contains(&scheme);
    }

    /// `uri.substring(componentIndex, index)`; Java's bounds failure when the indices cross.
    fn capture(&self) -> Result<String, String> {
        let (begin, end, len) = (self.component, self.index, self.uri.len());
        if begin > end || end > len {
            return Err(format!("begin {begin}, end {end}, length {len}"));
        }
        Ok(self.uri[begin..end].iter().collect())
    }

    fn capture_host(&mut self) -> Result<(), String> {
        verify(
            self.remaining_percent == 0 && !self.in_password,
            BAD_AUTHORITY,
        )?;
        self.record.host = Some(self.capture()?);
        Ok(())
    }

    fn capture_host_if_not_empty(&mut self) -> Result<(), String> {
        if self.index > self.component {
            self.capture_host()?;
        }
        Ok(())
    }

    fn capture_port(&mut self) -> Result<(), String> {
        verify(self.open_curly == 0, BAD_AUTHORITY)?;
        self.record.port = Some(self.capture()?);
        Ok(())
    }

    fn capture_path(&mut self) -> Result<(), String> {
        self.record.path = Some(self.capture()?);
        Ok(())
    }

    /// `switchPortForPassword`: what looked like a port is a password.
    fn switch_port_for_password(&mut self) -> Result<(), String> {
        self.in_password = true;
        if let Some(host) = self.record.host.take() {
            let back = host.chars().count() + 1;
            self.component = self.component.checked_sub(back).ok_or_else(|| {
                format!(
                    "begin -{}, end {}, length {}",
                    back - self.component,
                    self.index,
                    self.uri.len()
                )
            })?;
        }
        Ok(())
    }

    fn mark_percent_encoding(&mut self) -> Result<(), String> {
        verify(self.remaining_percent == 0, "Bad encoding")?;
        self.remaining_percent = 2;
        self.in_utf16 = false;
        Ok(())
    }

    fn count_down_percent_encoding_in_host(&mut self, c: char) -> Result<bool, String> {
        if self.remaining_percent == 0 {
            return Ok(false);
        }
        self.remaining_percent -= 1;
        verify(c.is_ascii_hexdigit(), BAD_AUTHORITY)?;
        Ok(true)
    }

    fn count_down_percent_encoding_in_path(&mut self, c: char) -> Result<bool, String> {
        if self.remaining_percent == 0 {
            return Ok(false);
        }
        if self.remaining_percent == 2 && c == 'u' && !self.in_utf16 {
            self.in_utf16 = true;
            self.remaining_percent = 4;
            return Ok(true);
        }
        self.remaining_percent -= 1;
        verify(c.is_ascii_hexdigit(), "Bad path")?;
        self.in_utf16 &= self.remaining_percent > 0;
        Ok(true)
    }

    fn process_curly_brackets(&mut self, c: char) -> bool {
        match c {
            '{' => {
                self.open_curly += 1;
                true
            }
            '}' if self.open_curly > 0 => {
                self.open_curly -= 1;
                true
            }
            '}' => false,
            _ => self.open_curly > 0,
        }
    }
}

fn verify(expression: bool, message: &str) -> Result<(), String> {
    if expression {
        Ok(())
    } else {
        Err(message.to_owned())
    }
}

/// `HierarchicalUriComponents.Type.isUnreservedOrSubDelimiter`: ASCII letters and digits,
/// `-._~`, and `!$&'()*+,;=`.
fn is_unreserved_or_sub_delimiter(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '-' | '.'
                | '_'
                | '~'
                | '!'
                | '$'
                | '&'
                | '\''
                | '('
                | ')'
                | '*'
                | '+'
                | ','
                | ';'
                | '='
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hsp(uri: &str) -> (Option<String>, Option<String>, Option<String>) {
        let r = parse(uri).unwrap();
        (r.scheme, r.host, r.port)
    }

    fn some(s: &str) -> Option<String> {
        Some(s.to_owned())
    }

    // covers: server.cors.002
    #[test]
    fn an_origin_is_scheme_host_and_port() {
        assert_eq!(
            hsp("http://localhost:8080"),
            (some("http"), some("localhost"), some("8080"))
        );
        assert_eq!(
            hsp("HTTPS://X.example"),
            (some("https"), some("X.example"), None)
        );
        assert_eq!(
            hsp("http://x.example/"),
            (some("http"), some("x.example"), None)
        );
        assert_eq!(
            hsp("http://[::1]:8080"),
            (some("http"), some("[::1]"), some("8080"))
        );
        assert_eq!(hsp("http://u:p@h:1"), (some("http"), some("h"), some("1")));
        assert_eq!(hsp("http://h:"), (some("http"), some("h"), some("")));
        // `null`: a path, no scheme, no host
        assert_eq!(hsp("null"), (None, None, None));
        let r = parse("mailto:a@b").unwrap();
        assert!(r.opaque);
        assert_eq!(r.path.as_deref(), Some("a@b"));
    }

    // covers: server.cors.013
    #[test]
    fn what_spring_refuses() {
        assert_eq!(parse("http://a b").unwrap_err(), "Bad authority");
        assert_eq!(parse("http://a]").unwrap_err(), "Bad authority");
        assert_eq!(parse("http://h:8x\"").unwrap_err(), "Bad authority");
        assert_eq!(parse("http://[::1]x").unwrap_err(), "Bad authority");
        assert_eq!(parse("http://h/%zz").unwrap_err(), "Bad path");
        assert_eq!(parse("http://h%%").unwrap_err(), "Bad encoding");
        assert_eq!(parse("*x").unwrap_err(), "Bad character '*'");
    }
}
