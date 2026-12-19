// Frevo's own work: Java's regular-expression semantics restated from the behaviour HAPI FHIR
// JPA Server Starter 8.12.0's Java 21 shows (record `server.address.008-j`) and the
// `java.util.regex.Pattern` API documentation; no JDK code is used or translated.

//! A backtracking matcher for the Java regular expressions the `regex` crate cannot compile
//! (lookaround, backreferences), used for Tomcat's `internal-proxies` and `trusted-proxies`
//! (server.address.008).
//!
//! It covers literals, `.`, character classes with ranges and the escapes `\d \D \w \W \s
//! \S` and `\p{…}` POSIX classes, `\Q…\E`, the anchors `^ $ \A \z \Z \b \B`, capturing,
//! non-capturing and named groups, alternation, the quantifiers `* + ? {n} {n,} {n,m}` in
//! their greedy, lazy and possessive forms, lookahead and lookbehind, and backreferences.
//! Any other construct (flags, class intersections, `\G`, `\R`, `\h`, `\k<…>`) is refused,
//! and a refused pattern then matches nothing, as before. Matching is over the short addresses
//! the valve sees.

/// A compiled pattern, matched against a whole input as `Matcher.matches()` does.
#[derive(Debug, Clone)]
pub struct JavaPattern {
    root: Node,
    groups: usize,
}

#[derive(Debug, Clone)]
enum Node {
    Char(char),
    Class(Class),
    Start,
    End,
    InputStart,
    InputEnd,
    WordBoundary(bool),
    Group(Box<Node>, Option<usize>),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
        kind: Kind,
    },
    Look {
        node: Box<Node>,
        ahead: bool,
        negate: bool,
    },
    Backref(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Greedy,
    Lazy,
    Possessive,
}

#[derive(Debug, Clone)]
struct Class {
    negate: bool,
    ranges: Vec<(char, char)>,
    nested: Vec<Class>,
}

impl Class {
    fn contains(&self, c: char) -> bool {
        let inside = self.ranges.iter().any(|&(a, b)| a <= c && c <= b)
            || self.nested.iter().any(|n| n.contains(c));
        inside != self.negate
    }

    fn of(ranges: &[(char, char)], negate: bool) -> Self {
        Self {
            negate,
            ranges: ranges.to_vec(),
            nested: Vec::new(),
        }
    }
}

const DIGIT: &[(char, char)] = &[('0', '9')];
const WORD: &[(char, char)] = &[('a', 'z'), ('A', 'Z'), ('_', '_'), ('0', '9')];
const SPACE: &[(char, char)] = &[(' ', ' '), ('\t', '\r')];

fn posix(name: &str) -> Option<&'static [(char, char)]> {
    Some(match name {
        "XDigit" => &[('0', '9'), ('a', 'f'), ('A', 'F')],
        "Digit" => DIGIT,
        "Alpha" => &[('a', 'z'), ('A', 'Z')],
        "Alnum" => &[('a', 'z'), ('A', 'Z'), ('0', '9')],
        "Upper" => &[('A', 'Z')],
        "Lower" => &[('a', 'z')],
        "Punct" => &[('!', '/'), (':', '@'), ('[', '`'), ('{', '~')],
        "Space" => SPACE,
        "Blank" => &[(' ', ' '), ('\t', '\t')],
        "Cntrl" => &[('\0', '\x1F'), ('\x7F', '\x7F')],
        "ASCII" => &[('\0', '\x7F')],
        _ => return None,
    })
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    groups: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn alternation(&mut self) -> Option<Node> {
        let mut alternatives = vec![self.concatenation()?];
        while self.eat('|') {
            alternatives.push(self.concatenation()?);
        }
        Some(if alternatives.len() == 1 {
            alternatives.pop()?
        } else {
            Node::Alt(alternatives)
        })
    }

    fn concatenation(&mut self) -> Option<Node> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            if c == '\\' && self.chars.get(self.at + 1) == Some(&'Q') {
                self.at += 2;
                while let Some(c) = self.peek() {
                    if c == '\\' && self.chars.get(self.at + 1) == Some(&'E') {
                        self.at += 2;
                        break;
                    }
                    items.push(Node::Char(c));
                    self.at += 1;
                }
                continue;
            }
            let atom = self.atom()?;
            items.push(self.quantified(atom)?);
        }
        Some(Node::Concat(items))
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        let text: String = self.chars[start..self.at].iter().collect();
        text.parse().ok()
    }

    fn quantified(&mut self, atom: Node) -> Option<Node> {
        let (min, max) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                self.at += 1;
                let min = self.number()?;
                let max = if self.eat(',') {
                    if self.peek() == Some('}') {
                        None
                    } else {
                        Some(self.number()?)
                    }
                } else {
                    Some(min)
                };
                if self.peek() != Some('}') || max.is_some_and(|m| m < min) {
                    return None;
                }
                (min, max)
            }
            _ => return Some(atom),
        };
        self.at += 1;
        let kind = if self.eat('?') {
            Kind::Lazy
        } else if self.eat('+') {
            Kind::Possessive
        } else {
            Kind::Greedy
        };
        if matches!(atom, Node::Start | Node::End | Node::Look { .. }) {
            return None;
        }
        Some(Node::Repeat {
            node: Box::new(atom),
            min,
            max,
            kind,
        })
    }

    fn atom(&mut self) -> Option<Node> {
        let c = self.peek()?;
        self.at += 1;
        Some(match c {
            '(' => {
                let node = if self.eat('?') {
                    if self.eat(':') {
                        Node::Group(Box::new(self.alternation()?), None)
                    } else if self.eat('=') || self.eat('!') {
                        let negate = self.chars[self.at - 1] == '!';
                        Node::Look {
                            node: Box::new(self.alternation()?),
                            ahead: true,
                            negate,
                        }
                    } else if self.eat('<') {
                        if self.eat('=') || self.eat('!') {
                            let negate = self.chars[self.at - 1] == '!';
                            Node::Look {
                                node: Box::new(self.alternation()?),
                                ahead: false,
                                negate,
                            }
                        } else {
                            // a named group
                            let start = self.at;
                            while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                                self.at += 1;
                            }
                            if self.at == start || !self.eat('>') {
                                return None;
                            }
                            self.capture()?
                        }
                    } else {
                        return None;
                    }
                } else {
                    self.capture()?
                };
                if !self.eat(')') {
                    return None;
                }
                node
            }
            '[' => Node::Class(self.class()?),
            '.' => Node::Class(Class::of(
                &[
                    ('\n', '\n'),
                    ('\r', '\r'),
                    ('\u{85}', '\u{85}'),
                    ('\u{2028}', '\u{2029}'),
                ],
                true,
            )),
            '^' => Node::Start,
            '$' => Node::End,
            '\\' => self.escape(false)?.into_node(),
            ')' | '*' | '+' | '?' | '{' => return None,
            c => Node::Char(c),
        })
    }

    fn capture(&mut self) -> Option<Node> {
        self.groups += 1;
        let index = self.groups;
        Some(Node::Group(Box::new(self.alternation()?), Some(index)))
    }

    fn class(&mut self) -> Option<Class> {
        let negate = self.eat('^');
        let mut class = Class {
            negate,
            ranges: Vec::new(),
            nested: Vec::new(),
        };
        let mut first = true;
        loop {
            let c = self.peek()?;
            if c == ']' && !first {
                self.at += 1;
                return Some(class);
            }
            first = false;
            if c == '[' || (c == '&' && self.chars.get(self.at + 1) == Some(&'&')) {
                return None;
            }
            self.at += 1;
            let low = if c == '\\' {
                match self.escape(true)? {
                    Escape::Char(c) => c,
                    Escape::Class(nested) => {
                        class.nested.push(nested);
                        continue;
                    }
                    Escape::Node(_) => return None,
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|&c| c != ']') {
                self.at += 1;
                let c = self.peek()?;
                self.at += 1;
                let high = if c == '\\' {
                    match self.escape(true)? {
                        Escape::Char(c) => c,
                        _ => return None,
                    }
                } else {
                    c
                };
                if high < low {
                    return None;
                }
                class.ranges.push((low, high));
            } else {
                class.ranges.push((low, low));
            }
        }
    }

    fn hex(&mut self, digits: usize) -> Option<char> {
        let text: String = self.chars.get(self.at..self.at + digits)?.iter().collect();
        self.at += digits;
        char::from_u32(u32::from_str_radix(&text, 16).ok()?)
    }

    /// The escape after a `\`.
    fn escape(&mut self, in_class: bool) -> Option<Escape> {
        let c = self.peek()?;
        self.at += 1;
        Some(match c {
            'd' => Escape::Class(Class::of(DIGIT, false)),
            'D' => Escape::Class(Class::of(DIGIT, true)),
            'w' => Escape::Class(Class::of(WORD, false)),
            'W' => Escape::Class(Class::of(WORD, true)),
            's' => Escape::Class(Class::of(SPACE, false)),
            'S' => Escape::Class(Class::of(SPACE, true)),
            'p' | 'P' => {
                if !self.eat('{') {
                    return None;
                }
                let start = self.at;
                while self.peek().is_some_and(|c| c != '}') {
                    self.at += 1;
                }
                let name: String = self.chars[start..self.at].iter().collect();
                if !self.eat('}') {
                    return None;
                }
                Escape::Class(Class::of(posix(&name)?, c == 'P'))
            }
            't' => Escape::Char('\t'),
            'n' => Escape::Char('\n'),
            'r' => Escape::Char('\r'),
            'f' => Escape::Char('\x0C'),
            'a' => Escape::Char('\x07'),
            'e' => Escape::Char('\x1B'),
            'x' => Escape::Char(self.hex(2)?),
            'u' => Escape::Char(self.hex(4)?),
            'b' if !in_class => Escape::Node(Node::WordBoundary(true)),
            'B' if !in_class => Escape::Node(Node::WordBoundary(false)),
            'A' if !in_class => Escape::Node(Node::InputStart),
            'z' if !in_class => Escape::Node(Node::InputEnd),
            'Z' if !in_class => Escape::Node(Node::End),
            '1'..='9' if !in_class => {
                let index = c.to_digit(10)? as usize;
                if index > self.groups {
                    return None;
                }
                Escape::Node(Node::Backref(index))
            }
            c if c.is_ascii_alphanumeric() => return None,
            c => Escape::Char(c),
        })
    }
}

enum Escape {
    Char(char),
    Class(Class),
    Node(Node),
}

impl Escape {
    fn into_node(self) -> Node {
        match self {
            Self::Char(c) => Node::Char(c),
            Self::Class(c) => Node::Class(c),
            Self::Node(n) => n,
        }
    }
}

type Captures = Vec<Option<(usize, usize)>>;

struct Matcher<'a> {
    input: &'a [char],
}

impl JavaPattern {
    /// `Pattern.compile(pattern)`, `None` for a construct this matcher does not cover or a
    /// malformed pattern.
    #[must_use]
    pub fn new(pattern: &str) -> Option<Self> {
        let mut parser = Parser {
            chars: pattern.chars().collect(),
            at: 0,
            groups: 0,
        };
        let root = parser.alternation()?;
        if parser.at != parser.chars.len() {
            return None;
        }
        Some(Self {
            root,
            groups: parser.groups,
        })
    }

    /// `matcher(input).matches()`: whether the whole input matches.
    #[must_use]
    pub fn is_match(&self, input: &str) -> bool {
        let chars: Vec<char> = input.chars().collect();
        let matcher = Matcher { input: &chars };
        let mut captures = vec![None; self.groups + 1];
        let end = chars.len();
        matcher.node(&self.root, 0, &mut captures, &mut |p, _| p == end)
    }
}

impl Matcher<'_> {
    fn is_word(&self, at: usize) -> bool {
        self.input
            .get(at)
            .is_some_and(|&c| c.is_ascii_alphanumeric() || c == '_')
    }

    fn node(
        &self,
        node: &Node,
        pos: usize,
        caps: &mut Captures,
        k: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        let len = self.input.len();
        match node {
            Node::Char(c) => self.input.get(pos) == Some(c) && k(pos + 1, caps),
            Node::Class(class) => {
                self.input.get(pos).is_some_and(|&c| class.contains(c)) && k(pos + 1, caps)
            }
            Node::Start | Node::InputStart => pos == 0 && k(pos, caps),
            Node::InputEnd => pos == len && k(pos, caps),
            Node::End => {
                let at_end = pos == len
                    || (pos + 1 == len && matches!(self.input[pos], '\n' | '\r'))
                    || (pos + 2 == len && self.input[pos] == '\r' && self.input[pos + 1] == '\n');
                at_end && k(pos, caps)
            }
            Node::WordBoundary(want) => {
                let before = pos > 0 && self.is_word(pos - 1);
                (before != self.is_word(pos)) == *want && k(pos, caps)
            }
            Node::Group(inner, index) => match index {
                None => self.node(inner, pos, caps, k),
                Some(i) => {
                    let i = *i;
                    self.node(inner, pos, caps, &mut |p, c| {
                        let old = c[i];
                        c[i] = Some((pos, p));
                        if k(p, c) {
                            true
                        } else {
                            c[i] = old;
                            false
                        }
                    })
                }
            },
            Node::Concat(items) => self.sequence(items, pos, caps, k),
            Node::Alt(alternatives) => alternatives.iter().any(|a| {
                let saved = caps.clone();
                if self.node(a, pos, caps, k) {
                    true
                } else {
                    *caps = saved;
                    false
                }
            }),
            Node::Repeat {
                node,
                min,
                max,
                kind,
            } => match kind {
                Kind::Possessive => {
                    let mut at = pos;
                    let mut count = 0;
                    while max.is_none_or(|m| count < m) {
                        let mut next = None;
                        if !self.node(node, at, caps, &mut |p, _| {
                            next = Some(p);
                            true
                        }) {
                            break;
                        }
                        let Some(p) = next else { break };
                        count += 1;
                        if p == at {
                            break;
                        }
                        at = p;
                    }
                    count >= *min && k(at, caps)
                }
                _ => self.repeat(node, *min, *max, *kind, 0, pos, caps, k),
            },
            Node::Look {
                node,
                ahead,
                negate,
            } => {
                let mut inner = caps.clone();
                let found = if *ahead {
                    self.node(node, pos, &mut inner, &mut |_, _| true)
                } else {
                    (0..=pos)
                        .rev()
                        .any(|start| self.node(node, start, &mut inner, &mut |p, _| p == pos))
                };
                if found == *negate {
                    return false;
                }
                if *negate {
                    k(pos, caps)
                } else {
                    let saved = std::mem::replace(caps, inner);
                    if k(pos, caps) {
                        true
                    } else {
                        *caps = saved;
                        false
                    }
                }
            }
            Node::Backref(i) => {
                let Some((s, e)) = caps.get(*i).copied().flatten() else {
                    return false;
                };
                let group = &self.input[s..e];
                self.input.get(pos..pos + group.len()) == Some(group) && k(pos + group.len(), caps)
            }
        }
    }

    fn sequence(
        &self,
        items: &[Node],
        pos: usize,
        caps: &mut Captures,
        k: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        match items.split_first() {
            None => k(pos, caps),
            Some((first, rest)) => {
                self.node(first, pos, caps, &mut |p, c| self.sequence(rest, p, c, k))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn repeat(
        &self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        kind: Kind,
        count: u32,
        pos: usize,
        caps: &mut Captures,
        k: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        let more = max.is_none_or(|m| count < m);
        let again = |caps: &mut Captures, k: &mut dyn FnMut(usize, &mut Captures) -> bool| {
            more && self.node(node, pos, caps, &mut |p, c| {
                // an empty iteration past the minimum ends the loop
                if p == pos && count >= min {
                    return false;
                }
                self.repeat(node, min, max, kind, count + 1, p, c, k)
            })
        };
        if kind == Kind::Lazy {
            // the shortest first
            if count >= min && k(pos, caps) {
                return true;
            }
            return again(caps, k);
        }
        again(caps, k) || (count >= min && k(pos, caps))
    }
}

#[cfg(test)]
mod tests {
    use super::JavaPattern;

    fn m(pattern: &str, input: &str) -> bool {
        JavaPattern::new(pattern).expect("compiles").is_match(input)
    }

    // covers: server.address.008
    #[test]
    fn lookaround_and_backreferences_match_as_java_does() {
        assert!(m(r"(?=127\.)127\.0\.0\.1", "127.0.0.1"));
        assert!(!m(r"(?=128\.)127\.0\.0\.1", "127.0.0.1"));
        assert!(m(r"(?!10\.)\d+\.\d+\.\d+\.\d+", "127.0.0.1"));
        assert!(!m(r"(?!127\.)\d+\.\d+\.\d+\.\d+", "127.0.0.1"));
        assert!(m(r"\d+\.(?<=127\.)0\.0\.1", "127.0.0.1"));
        assert!(m(r"(\d+)\.\1\.0\.1", "12.12.0.1"));
        assert!(!m(r"(\d+)\.\1\.0\.1", "12.13.0.1"));
        assert!(m(
            r"10\.\d{1,3}\.\d{1,3}\.\d{1,3}|127\.0\.0\.1",
            "127.0.0.1"
        ));
        assert!(m(
            r"\p{XDigit}{1,4}(:\p{XDigit}{1,4}){7}",
            "0:0:0:0:0:0:0:1"
        ));
        assert!(!m(r"\d*+1", "111"));
        assert!(m(r"\d*?1", "111"));
        assert!(m(r"[^a-c]x", "dx"));
        assert!(!m(r"127", "127.0.0.1"));
    }
}
