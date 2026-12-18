// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/env/RandomValuePropertySource.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the random bytes come from the operating system's
// generator (`/dev/urandom`) instead of `java.security.SecureRandom`, and a failure is a
// value instead of a thrown exception.

//! `RandomValuePropertySource`: the `random` source, which answers every name beginning
//! `random.` with a new random value (config.placeholder.010).
//!
//! | name | value |
//! |---|---|
//! | `random.int` | an `Integer` |
//! | `random.long` | a `Long` |
//! | `random.int(10)`, `random.int[5,6]` | an `Integer` in `[0, 10)`, in `[5, 6)` |
//! | `random.long(…)`, `random.long[…]` | a `Long` in the range, likewise |
//! | `random.uuid` | a random (version 4) UUID |
//! | any other `random.…` | 32 lower-case hexadecimal digits (16 random bytes) |
//!
//! A range is the text between `random.int` plus one character and the last character,
//! whatever those two characters are (`random.int<10>` is `[0, 10)` too); it is one bound
//! or two, comma-separated, each parsed as Java's `Integer.parseInt` or `Long.parseLong`
//! parses it, with no trimming. A malformed range fails as Spring Boot's does: the
//! `NumberFormatException` of the parse, `IllegalStateException: Bound must be positive.`,
//! `IllegalStateException: Lower bound must be less than upper bound.`, or (for an empty
//! range, `random.int()`) `ArrayIndexOutOfBoundsException: Index 0 out of bounds for
//! length 0`.
//!
//! Spring Boot adds the source after `systemEnvironment`, so it ranks below the arguments,
//! the JSON, the system properties and the environment, and above every configuration
//! file. It cannot list its names: it is never found by a prefix scan and binds nothing.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::config_data::location::delimited_list;
use crate::exception::JavaException;
use crate::sources::mapped::java_digit;
use crate::value::JavaValue;

/// `RandomValuePropertySource.RANDOM_PROPERTY_SOURCE_NAME`.
pub const RANDOM_PROPERTY_SOURCE_NAME: &str = "random";

const PREFIX: &str = "random.";

/// The `random` property source.
#[derive(Clone, Copy, Debug, Default)]
pub struct RandomValuePropertySource;

impl RandomValuePropertySource {
    /// `getProperty(name)`: `None` for a name that does not begin `random.`.
    ///
    /// # Errors
    ///
    /// The exception Spring Boot throws for a malformed range.
    pub fn get_property(&self, name: &str) -> Option<Result<JavaValue, JavaException>> {
        let kind = name.strip_prefix(PREFIX)?;
        Some(random_value(kind))
    }
}

fn random_value(kind: &str) -> Result<JavaValue, JavaException> {
    if kind == "int" {
        return Ok(JavaValue::Integer(i32::from_le_bytes(bytes())));
    }
    if kind == "long" {
        return Ok(JavaValue::Long(i64::from_le_bytes(bytes())));
    }
    if let Some(range) = range(kind, "int") {
        let (min, max) = parse_range(&range, i64::from(i32::MIN), i64::from(i32::MAX))?;
        let value = i32::try_from(in_range(min, max)).expect("within the int range");
        return Ok(JavaValue::Integer(value));
    }
    if let Some(range) = range(kind, "long") {
        let (min, max) = parse_range(&range, i64::MIN, i64::MAX)?;
        return Ok(JavaValue::Long(in_range(min, max)));
    }
    if kind == "uuid" {
        return Ok(JavaValue::String(uuid()));
    }
    let random: [u8; 16] = bytes();
    Ok(JavaValue::String(
        random.iter().map(|b| format!("{b:02x}")).collect(),
    ))
}

/// `getRange(type, prefix)`: the text after the prefix and one more character, without the
/// last character, when there is any.
fn range(kind: &str, prefix: &str) -> Option<String> {
    let rest = kind.strip_prefix(prefix)?;
    // `type.length() > prefix.length() + 1`, in UTF-16 units.
    if kind.encode_utf16().count() <= prefix.len() + 1 {
        return None;
    }
    let mut chars = rest.chars();
    chars.next();
    chars.next_back();
    Some(chars.as_str().to_owned())
}

/// `Range.of(value, parse)`: `[0, bound)` for one bound, `[min, max)` for two.
fn parse_range(value: &str, lowest: i64, highest: i64) -> Result<(i64, i64), JavaException> {
    let tokens = delimited_list(value, ",");
    let Some(first) = tokens.first() else {
        return Err(JavaException::new(
            "java.lang.ArrayIndexOutOfBoundsException",
            "Index 0 out of bounds for length 0",
        ));
    };
    let min = parse_java_integer(first, lowest, highest)?;
    if tokens.len() == 1 {
        if min <= 0 {
            return Err(JavaException::new(
                "java.lang.IllegalStateException",
                "Bound must be positive.",
            ));
        }
        return Ok((0, min));
    }
    let max = parse_java_integer(&tokens[1], lowest, highest)?;
    if min >= max {
        return Err(JavaException::new(
            "java.lang.IllegalStateException",
            "Lower bound must be less than upper bound.",
        ));
    }
    Ok((min, max))
}

/// `Integer.parseInt(s)` or `Long.parseLong(s)` (by the bounds): an optional sign, then
/// decimal digits of any script (`Character.digit(c, 10)`).
pub(crate) fn parse_java_integer(s: &str, lowest: i64, highest: i64) -> Result<i64, JavaException> {
    let failure = || {
        JavaException::new(
            "java.lang.NumberFormatException",
            format!("For input string: \"{s}\""),
        )
    };
    let units: Vec<u16> = s.encode_utf16().collect();
    let (negative, digits) = match units.first() {
        None => return Err(failure()),
        Some(&u) if u == u16::from(b'-') => (true, &units[1..]),
        Some(&u) if u == u16::from(b'+') => (false, &units[1..]),
        Some(_) => (false, &units[..]),
    };
    if digits.is_empty() {
        return Err(failure());
    }
    let mut value: i128 = 0;
    for &unit in digits {
        let digit = java_digit(unit).ok_or_else(failure)?;
        value = value * 10 + i128::from(digit);
        if value > i128::from(highest) + 1 {
            return Err(failure());
        }
    }
    let value = if negative { -value } else { value };
    if value < i128::from(lowest) || value > i128::from(highest) {
        return Err(failure());
    }
    Ok(i64::try_from(value).expect("within the bounds"))
}

/// A uniformly distributed value in `[min, max)`, `min < max`.
fn in_range(min: i64, max: i64) -> i64 {
    let span = u128::try_from(i128::from(max) - i128::from(min)).expect("min < max");
    let zone = (1u128 << 64) / span * span;
    loop {
        let r = u128::from(u64::from_le_bytes(bytes()));
        if r < zone {
            let offset = i128::try_from(r % span).expect("below the span");
            return i64::try_from(i128::from(min) + offset).expect("within the range");
        }
    }
}

/// `UUID.randomUUID().toString()`.
fn uuid() -> String {
    let mut b: [u8; 16] = bytes();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// `N` random bytes from the operating system's generator; where there is none (not
/// Linux, where HAPI and Frevo run), from the standard library's randomly keyed hasher.
fn bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut out))
        .is_ok()
    {
        return out;
    }
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    for chunk in out.chunks_mut(8) {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        let word = hasher.finish().to_le_bytes();
        chunk.copy_from_slice(&word[..chunk.len()]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(name: &str) -> Result<JavaValue, String> {
        RandomValuePropertySource
            .get_property(name)
            .expect("a random name")
            .map_err(|e| e.to_java_string())
    }

    fn int(name: &str) -> i32 {
        match get(name).unwrap() {
            JavaValue::Integer(i) => i,
            other => panic!("{name}: {other:?}"),
        }
    }

    // covers: config.placeholder.010
    #[test]
    fn values_by_kind() {
        assert!(
            RandomValuePropertySource
                .get_property("hapi.fhir.x")
                .is_none()
        );
        assert!(RandomValuePropertySource.get_property("random").is_none());
        assert!(matches!(get("random.int").unwrap(), JavaValue::Integer(_)));
        assert!(matches!(get("random.long").unwrap(), JavaValue::Long(_)));
        for _ in 0..200 {
            assert!((0..10).contains(&int("random.int(10)")));
            assert_eq!(int("random.int[5,6]"), 5);
            assert!((-3..2).contains(&int("random.int<-3,2>")));
            match get("random.long[9223372036854775806,9223372036854775807]").unwrap() {
                JavaValue::Long(l) => assert_eq!(l, i64::MAX - 1),
                other => panic!("{other:?}"),
            }
        }
        let JavaValue::String(uuid) = get("random.uuid").unwrap() else {
            panic!("a string");
        };
        assert_eq!(uuid.len(), 36);
        assert_eq!(&uuid[14..15], "4");
        assert!("89ab".contains(&uuid[19..20]));
        for name in ["random.value", "random.x", "random.", "random.in"] {
            let JavaValue::String(hex) = get(name).unwrap() else {
                panic!("a string");
            };
            assert_eq!(hex.len(), 32);
            assert!(hex.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
        }
        // the full range of long: any value
        assert!(matches!(
            get("random.long[-9223372036854775808,9223372036854775807]").unwrap(),
            JavaValue::Long(_)
        ));
    }

    #[test]
    fn malformed_ranges_fail_as_spring_boot_does() {
        assert_eq!(
            get("random.int(0)").unwrap_err(),
            "java.lang.IllegalStateException: Bound must be positive."
        );
        assert_eq!(
            get("random.int[6,5]").unwrap_err(),
            "java.lang.IllegalStateException: Lower bound must be less than upper bound."
        );
        assert_eq!(
            get("random.int[5, 6]").unwrap_err(),
            "java.lang.NumberFormatException: For input string: \" 6\""
        );
        assert_eq!(
            get("random.int(2147483648)").unwrap_err(),
            "java.lang.NumberFormatException: For input string: \"2147483648\""
        );
        assert_eq!(
            get("random.int()").unwrap_err(),
            "java.lang.ArrayIndexOutOfBoundsException: Index 0 out of bounds for length 0"
        );
        // `random.integer` is the range "ge"
        assert_eq!(
            get("random.integer").unwrap_err(),
            "java.lang.NumberFormatException: For input string: \"ge\""
        );
        // non-Latin digits parse as Java parses them
        assert!((0..3).contains(&int("random.int(\u{0663})")));
    }

    #[test]
    fn java_integer_parsing() {
        let int = |s| parse_java_integer(s, i64::from(i32::MIN), i64::from(i32::MAX));
        assert_eq!(int("+7").unwrap(), 7);
        assert_eq!(int("-2147483648").unwrap(), i64::from(i32::MIN));
        for bad in ["", "-", "+", "1 ", "2147483648", "0x1", "1_0"] {
            assert!(int(bad).is_err(), "{bad}");
        }
    }
}
