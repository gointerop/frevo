// Derived from spring-framework/spring-core/src/main/java/org/springframework/util/NumberUtils.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: only the Byte, Integer and Long targets the starter's
// properties have, with the JDK's parse and decode methods they call written from their
// specifications and checked against JDK 21 (`testdata/spring-conversions-3.5.14.tsv`).

//! Numbers as Spring's `NumberUtils` parses and narrows them.
//!
//! `parseNumber` removes all whitespace (`StringUtils.trimAllWhitespace`), then decodes a
//! hexadecimal value (`0x`, `0X` or `#`, after an optional `-`) with `Integer.decode` and
//! its siblings, and anything else with `Integer.valueOf`. So `"5 0"` is `50`, `"010"` is
//! `10` (not octal: `decode` is only reached for hexadecimal text), and `"+0x10"` fails.
//! `convertNumberToTargetClass` narrows a number with an overflow check on its `long`
//! value, so a `Double` truncates and saturates first (config.coerce.009, .010).

use crate::config_data::location::is_java_whitespace;
use crate::exception::JavaException;
use crate::java_text;

const NUMBER_FORMAT: &str = "java.lang.NumberFormatException";
const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";

/// The integral targets `NumberUtils` converts to, by their boxed class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Integral {
    /// `java.lang.Byte`.
    Byte,
    /// `java.lang.Integer`.
    Integer,
    /// `java.lang.Long`.
    Long,
}

impl Integral {
    fn class(self) -> &'static str {
        match self {
            Self::Byte => "java.lang.Byte",
            Self::Integer => "java.lang.Integer",
            Self::Long => "java.lang.Long",
        }
    }

    fn range(self) -> (i64, i64) {
        match self {
            Self::Byte => (i64::from(i8::MIN), i64::from(i8::MAX)),
            Self::Integer => (i64::from(i32::MIN), i64::from(i32::MAX)),
            Self::Long => (i64::MIN, i64::MAX),
        }
    }
}

/// A `java.lang.Number` held by a property source.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Number<'a> {
    /// `java.lang.Byte` (an element of a `byte[]`).
    Byte(i8),
    /// `java.lang.Integer`.
    Integer(i32),
    /// `java.lang.Long`.
    Long(i64),
    /// `java.math.BigInteger`, as its canonical decimal text.
    BigInteger(&'a str),
    /// `java.lang.Double`.
    Double(f64),
}

impl Number<'_> {
    fn class(self) -> &'static str {
        match self {
            Self::Byte(_) => "java.lang.Byte",
            Self::Integer(_) => "java.lang.Integer",
            Self::Long(_) => "java.lang.Long",
            Self::BigInteger(_) => "java.math.BigInteger",
            Self::Double(_) => "java.lang.Double",
        }
    }

    /// `toString()`.
    pub(crate) fn to_java_string(self) -> String {
        match self {
            Self::Byte(b) => b.to_string(),
            Self::Integer(i) => i.to_string(),
            Self::Long(l) => l.to_string(),
            Self::BigInteger(s) => s.to_owned(),
            Self::Double(d) => java_text::double_to_string(d),
        }
    }

    /// `checkedLongValue`: `longValue()`, with a `BigInteger` outside the `long` range an
    /// overflow.
    fn checked_long_value(self) -> Option<i64> {
        match self {
            Self::Byte(b) => Some(i64::from(b)),
            Self::Integer(i) => Some(i64::from(i)),
            Self::Long(l) => Some(l),
            // Canonical text: at most 20 characters is within `i128`, anything longer is
            // outside the `long` range.
            Self::BigInteger(s) => s.parse::<i128>().ok().and_then(|v| i64::try_from(v).ok()),
            // `(long) d`: truncation, saturating, `NaN` is 0; Rust's `as` is the same.
            Self::Double(d) => Some(d as i64),
        }
    }
}

/// `NumberUtils.convertNumberToTargetClass(number, target)` for an integral target.
pub(crate) fn convert_number(number: Number<'_>, target: Integral) -> Result<i64, JavaException> {
    let overflow = || {
        JavaException::new(
            ILLEGAL_ARGUMENT,
            format!(
                "Could not convert number [{}] of type [{}] to target class [{}]: overflow",
                number.to_java_string(),
                number.class(),
                target.class()
            ),
        )
    };
    let value = number.checked_long_value().ok_or_else(overflow)?;
    let (min, max) = target.range();
    if value < min || value > max {
        return Err(overflow());
    }
    Ok(value)
}

/// `StringUtils.trimAllWhitespace`.
pub(crate) fn trim_all_whitespace(s: &str) -> String {
    s.chars().filter(|&c| !is_java_whitespace(c)).collect()
}

/// `NumberUtils.parseNumber(text, target)` for an integral target.
pub(crate) fn parse_number(text: &str, target: Integral) -> Result<i64, JavaException> {
    let trimmed = trim_all_whitespace(text);
    // `isHexNumber`.
    let unsigned = trimmed.strip_prefix('-').unwrap_or(&trimmed);
    let hex = unsigned.starts_with("0x") || unsigned.starts_with("0X") || unsigned.starts_with('#');
    let result = match (target, hex) {
        (Integral::Byte, true) => byte_decode(&trimmed),
        (Integral::Byte, false) => byte_value_of(&trimmed),
        (_, true) => decode(&trimmed, target),
        (_, false) => parse(&trimmed, 10, target),
    };
    result.map_err(|message| JavaException::new(NUMBER_FORMAT, message))
}

/// `Character.digit(ch, radix)` for one UTF-16 unit: a decimal digit of any script (general
/// category `Nd`), a Latin letter, or a fullwidth Latin letter, if its value is below
/// `radix`. A supplementary character is two surrogate units, neither a digit.
pub(crate) fn java_digit(c: char, radix: u32) -> Option<u32> {
    // The zero of every run of ten `Nd` characters in the Basic Multilingual Plane
    // (Unicode 15.0, JDK 21).
    const ZEROS: [u32; 37] = [
        0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66,
        0x0CE6, 0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946,
        0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0,
        0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    ];
    let cp = u32::from(c);
    let value = if let Some(zero) = ZEROS.iter().find(|&&z| (z..z + 10).contains(&cp)) {
        cp - zero
    } else {
        match c {
            'A'..='Z' => cp - u32::from('A') + 10,
            'a'..='z' => cp - u32::from('a') + 10,
            '\u{FF21}'..='\u{FF3A}' => cp - 0xFF21 + 10,
            '\u{FF41}'..='\u{FF5A}' => cp - 0xFF41 + 10,
            _ => return None,
        }
    };
    (value < radix).then_some(value)
}

/// `NumberFormatException.forInputString(s, radix)`.
fn for_input_string(s: &str, radix: u32) -> String {
    if radix == 10 {
        format!("For input string: \"{s}\"")
    } else {
        format!("For input string: \"{s}\" under radix {radix}")
    }
}

/// The digits of `s` after an optional sign, accumulated with the JDK's overflow checks;
/// `Err(index)` is the character index at which `Integer.parseInt` and `Long.parseLong`
/// give up.
fn accumulate(s: &str, radix: u32, min: i64, max: i64) -> Result<i64, usize> {
    let chars: Vec<char> = s.chars().collect();
    let Some(&first) = chars.first() else {
        return Err(0);
    };
    let negative = first == '-';
    let mut i = 0;
    if first < '0' {
        if first != '-' && first != '+' {
            return Err(0);
        }
        i = 1;
        if chars.len() == 1 {
            return Err(1);
        }
    }
    // Accumulated negatively, as the JDK does, so the minimum is reachable.
    let limit = i128::from(if negative { min } else { -max });
    let radix_wide = i128::from(radix);
    let multmin = limit / radix_wide;
    let mut result: i128 = 0;
    while i < chars.len() {
        let Some(digit) = java_digit(chars[i], radix) else {
            return Err(i);
        };
        if result < multmin {
            return Err(i);
        }
        result *= radix_wide;
        if result < limit + i128::from(digit) {
            return Err(i);
        }
        result -= i128::from(digit);
        i += 1;
    }
    let value = if negative { result } else { -result };
    Ok(i64::try_from(value).expect("within the target range"))
}

/// `Integer.parseInt(s, radix)` or `Long.parseLong(s, radix)`.
fn parse(s: &str, radix: u32, target: Integral) -> Result<i64, String> {
    let (min, max) = target.range();
    accumulate(s, radix, min, max).map_err(|_| for_input_string(s, radix))
}

/// `Long.parseLong(s)`.
pub(crate) fn parse_long(s: &str) -> Result<i64, String> {
    parse(s, 10, Integral::Long)
}

/// `Long.parseLong(text, beginIndex, endIndex, 10)` over `digits`, the sub-sequence: on
/// failure, `NumberFormatException.forCharSequence`'s message.
pub(crate) fn parse_long_sequence(digits: &str) -> Result<i64, String> {
    accumulate(digits, 10, i64::MIN, i64::MAX)
        .map_err(|index| format!("Error at index {index} in: \"{digits}\""))
}

/// `Integer.decode(nm)` or `Long.decode(nm)`.
fn decode(nm: &str, target: Integral) -> Result<i64, String> {
    if nm.is_empty() {
        return Err("Zero length string".to_owned());
    }
    let mut index = 0;
    let negative = nm.starts_with('-');
    if negative || nm.starts_with('+') {
        index = 1;
    }
    let rest = &nm[index..];
    let radix = if rest.starts_with("0x") || rest.starts_with("0X") {
        index += 2;
        16
    } else if rest.starts_with('#') {
        index += 1;
        16
    } else if rest.starts_with('0') && nm.len() > 1 + index {
        index += 1;
        8
    } else {
        10
    };
    let digits = &nm[index..];
    if digits.starts_with('-') || digits.starts_with('+') {
        return Err("Sign character in wrong position".to_owned());
    }
    let (min, max) = target.range();
    // `parseInt(nm, index, nm.length(), radix)` then negation; a failure (the minimum
    // value among them) is retried on the signed constant, whose failure is the message.
    if let Ok(v) = accumulate(digits, radix, min, max) {
        if !negative {
            return Ok(v);
        }
        if let Some(n) = v.checked_neg().filter(|n| *n >= min) {
            return Ok(n);
        }
    }
    let constant = if negative {
        format!("-{digits}")
    } else {
        digits.to_owned()
    };
    parse(&constant, radix, target)
}

/// `Byte.valueOf(s)`: `Byte.parseByte(s, 10)`.
fn byte_value_of(s: &str) -> Result<i64, String> {
    let i = parse(s, 10, Integral::Integer)?;
    if !(i64::from(i8::MIN)..=i64::from(i8::MAX)).contains(&i) {
        return Err(format!("Value out of range. Value:\"{s}\" Radix:10"));
    }
    Ok(i)
}

/// `Byte.decode(nm)`.
fn byte_decode(nm: &str) -> Result<i64, String> {
    let i = decode(nm, Integral::Integer)?;
    if !(i64::from(i8::MIN)..=i64::from(i8::MAX)).contains(&i) {
        return Err(format!("Value {i} out of range from input {nm}"));
    }
    Ok(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(text: &str) -> Result<i64, String> {
        parse_number(text, Integral::Integer).map_err(|e| e.message.expect("a message"))
    }

    // covers: config.coerce.006, config.coerce.007, config.coerce.008
    #[test]
    fn integers_parse_as_number_utils_parses_them() {
        assert_eq!(int("+5"), Ok(5));
        assert_eq!(int(" 5 "), Ok(5));
        assert_eq!(int("5 0"), Ok(50));
        assert_eq!(int("0x10"), Ok(16));
        assert_eq!(int("#10"), Ok(16));
        assert_eq!(int("-0x10"), Ok(-16));
        assert_eq!(int("010"), Ok(10));
        assert_eq!(int("1_000"), Err("For input string: \"1_000\"".into()));
        assert_eq!(int("5.0"), Err("For input string: \"5.0\"".into()));
        assert_eq!(int("-0x80000000"), Ok(i64::from(i32::MIN)));
        assert_eq!(
            int("0x80000000"),
            Err("For input string: \"80000000\" under radix 16".into())
        );
        assert_eq!(int("0x-5"), Err("Sign character in wrong position".into()));
        assert_eq!(int("\u{0665}\u{0660}"), Ok(50));
    }

    #[test]
    fn numbers_narrow_with_an_overflow_check() {
        assert_eq!(
            convert_number(Number::Double(5.7), Integral::Integer),
            Ok(5)
        );
        assert_eq!(
            convert_number(Number::Double(f64::NAN), Integral::Integer),
            Ok(0)
        );
        assert_eq!(
            convert_number(Number::Double(1e30), Integral::Long),
            Ok(i64::MAX)
        );
        let e = convert_number(Number::Long(99_999_999_999), Integral::Integer).unwrap_err();
        assert_eq!(
            e.to_java_string(),
            "java.lang.IllegalArgumentException: Could not convert number [99999999999] of type \
             [java.lang.Long] to target class [java.lang.Integer]: overflow"
        );
        assert!(
            convert_number(Number::BigInteger("-9223372036854775809"), Integral::Long).is_err()
        );
    }

    #[test]
    fn sequences_report_the_failing_index() {
        assert_eq!(
            parse_long_sequence("99999999999999999999"),
            Err("Error at index 18 in: \"99999999999999999999\"".into())
        );
        assert_eq!(parse_long_sequence("-5"), Ok(-5));
    }
}
