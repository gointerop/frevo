// Derived from snakeyaml/src/main/java/org/yaml/snakeyaml/constructor/SafeConstructor.java
// (ConstructYamlInt, createNumber, createLongOrBigInteger, ConstructYamlFloat,
// ConstructYamlBinary, ConstructYamlTimestamp, BOOL_VALUES)
// at 558c81a4893726c3c03f5c433fed69e79001899e.
// Original work Copyright (c) 2008, SnakeYAML, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: the JDK parsers SnakeYAML calls (`Integer.valueOf`,
// `Long.valueOf`, `new BigInteger`, `Double.valueOf`, `Base64.Decoder`, `Calendar`) are
// re-implemented from their specifications.

//! Construction of YAML scalars into Java objects, as SnakeYAML's `SafeConstructor`
//! does it: `int` to the smallest of `Integer`, `Long`, `BigInteger` that holds it,
//! `float` to `Double`, `bool` by its lower-cased text.

use std::sync::Arc;

use crate::java_text::days_from_civil;
use crate::value::JavaValue;

/// Why a scalar could not be constructed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NumberError {
    /// `found empty value`, for `while constructing an int` / `a float`.
    Empty,
    /// A JDK exception: its class and message.
    Java {
        class: &'static str,
        message: String,
    },
}

fn nfe(message: String) -> NumberError {
    NumberError::Java {
        class: "java.lang.NumberFormatException",
        message,
    }
}

fn for_input_string(s: &str, radix: u32) -> NumberError {
    let suffix = if radix == 10 {
        String::new()
    } else {
        format!(" under radix {radix}")
    };
    nfe(format!("For input string: \"{s}\"{suffix}"))
}

/// `ConstructYamlBool`: `BOOL_VALUES.get(value.toLowerCase())`, `None` for Java `null`.
pub(crate) fn construct_bool(value: &str) -> Option<bool> {
    match value.to_lowercase().as_str() {
        "yes" | "true" | "on" => Some(true),
        "no" | "false" | "off" => Some(false),
        _ => None,
    }
}

/// `ConstructYamlInt`.
pub(crate) fn construct_int(text: &str) -> Result<JavaValue, NumberError> {
    let value = text.replace('_', "");
    if value.is_empty() {
        return Err(NumberError::Empty);
    }
    let (sign, value) = split_sign(&value);
    if value == "0" {
        return Ok(JavaValue::Integer(0));
    }
    if let Some(rest) = value.strip_prefix("0b") {
        return create_number(sign, rest, 2);
    }
    if let Some(rest) = value.strip_prefix("0x") {
        return create_number(sign, rest, 16);
    }
    if let Some(rest) = value.strip_prefix('0') {
        return create_number(sign, rest, 8);
    }
    if value.contains(':') {
        // `int bes = 1; int val = 0; val += Long.parseLong(d) * bes; bes *= 60;`, with
        // Java's narrowing of the compound assignment and its int overflow.
        let digits = java_split(value, ':');
        let mut bes: i32 = 1;
        let mut val: i32 = 0;
        for d in digits.iter().rev() {
            let n = parse_java_long(d, 10).ok_or_else(|| for_input_string(d, 10))?;
            val = i64::from(val).wrapping_add(n.wrapping_mul(i64::from(bes))) as i32;
            bes = bes.wrapping_mul(60);
        }
        return create_number(sign, &val.to_string(), 10);
    }
    create_number(sign, value, 10)
}

fn split_sign(value: &str) -> (i32, &str) {
    if let Some(rest) = value.strip_prefix('-') {
        (-1, rest)
    } else if let Some(rest) = value.strip_prefix('+') {
        (1, rest)
    } else {
        (1, value)
    }
}

/// `String.split(String)` for a one-character separator: trailing empty strings removed.
fn java_split(s: &str, sep: char) -> Vec<&str> {
    let mut parts: Vec<&str> = s.split(sep).collect();
    while parts.len() > 1 && parts.last() == Some(&"") {
        parts.pop();
    }
    if parts == [""] && !s.is_empty() {
        parts.clear();
    }
    parts
}

/// `RADIX_MAX`: the lengths of `Integer.MAX_VALUE` and `Long.MAX_VALUE` in a radix.
fn radix_max(radix: u32) -> (usize, usize) {
    match radix {
        2 => (31, 63),
        8 => (11, 21),
        16 => (8, 16),
        _ => (10, 19),
    }
}

/// `createNumber(sign, number, radix)`.
fn create_number(sign: i32, number: &str, radix: u32) -> Result<JavaValue, NumberError> {
    let len = number.encode_utf16().count();
    let number = if sign < 0 {
        format!("-{number}")
    } else {
        number.to_owned()
    };
    let (max_int, max_long) = radix_max(radix);
    if len > max_int {
        if len > max_long {
            return big_integer(&number, radix);
        }
        return long_or_big_integer(&number, radix);
    }
    match parse_java_long(&number, radix) {
        Some(n) if i32::try_from(n).is_ok() => Ok(JavaValue::Integer(n as i32)),
        _ => long_or_big_integer(&number, radix),
    }
}

/// `createLongOrBigInteger`.
fn long_or_big_integer(number: &str, radix: u32) -> Result<JavaValue, NumberError> {
    match parse_java_long(number, radix) {
        Some(n) => Ok(JavaValue::Long(n)),
        None => big_integer(number, radix),
    }
}

/// `Long.parseLong(s, radix)`: an optional sign, then one or more ASCII digits of the
/// radix, within `long`'s range.
fn parse_java_long(s: &str, radix: u32) -> Option<i64> {
    let (neg, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() {
        return None;
    }
    let mut acc: i128 = 0;
    for c in digits.chars() {
        let d = c.to_digit(radix)?;
        acc = acc * i128::from(radix) + i128::from(d);
        if acc > i128::from(i64::MAX) + 1 {
            return None;
        }
    }
    let v = if neg { -acc } else { acc };
    i64::try_from(v).ok()
}

/// `new BigInteger(number, radix)`, as canonical decimal text.
fn big_integer(number: &str, radix: u32) -> Result<JavaValue, NumberError> {
    let minus = number.rfind('-');
    let plus = number.rfind('+');
    let (neg, digits) = match (minus, plus) {
        (Some(0), None) => (true, &number[1..]),
        (None, Some(0)) => (false, &number[1..]),
        (None, None) => (false, number),
        _ => return Err(nfe("Illegal embedded sign character".to_owned())),
    };
    if digits.is_empty() {
        return Err(nfe("Zero length BigInteger".to_owned()));
    }
    // Little-endian base 10^9 limbs.
    let mut limbs: Vec<u64> = vec![0];
    for c in digits.chars() {
        let d = c
            .to_digit(radix)
            .ok_or_else(|| for_input_string(digits, radix))?;
        let mut carry = u64::from(d);
        for limb in &mut limbs {
            let v = *limb * u64::from(radix) + carry;
            *limb = v % 1_000_000_000;
            carry = v / 1_000_000_000;
        }
        while carry > 0 {
            limbs.push(carry % 1_000_000_000);
            carry /= 1_000_000_000;
        }
    }
    while limbs.len() > 1 && limbs.last() == Some(&0) {
        limbs.pop();
    }
    let mut text = String::new();
    if neg && limbs != [0] {
        text.push('-');
    }
    let mut iter = limbs.iter().rev();
    if let Some(first) = iter.next() {
        text.push_str(&first.to_string());
    }
    for limb in iter {
        text.push_str(&format!("{limb:09}"));
    }
    Ok(JavaValue::BigInteger(text))
}

/// `ConstructYamlFloat`.
pub(crate) fn construct_float(text: &str) -> Result<JavaValue, NumberError> {
    let value = text.replace('_', "");
    if value.is_empty() {
        return Err(NumberError::Empty);
    }
    let (sign, value) = split_sign(&value);
    let sign = f64::from(sign);
    let lower = value.to_lowercase();
    if lower == ".inf" {
        return Ok(JavaValue::Double(if sign < 0.0 {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }));
    }
    if lower == ".nan" {
        return Ok(JavaValue::Double(f64::NAN));
    }
    if value.contains(':') {
        let mut bes: i32 = 1;
        let mut val = 0.0f64;
        for d in java_split(value, ':').iter().rev() {
            val += parse_java_double(d)? * f64::from(bes);
            bes = bes.wrapping_mul(60);
        }
        return Ok(JavaValue::Double(sign * val));
    }
    Ok(JavaValue::Double(parse_java_double(value)? * sign))
}

/// `Double.parseDouble(s)` for decimal text: Java trims characters up to `' '`, takes
/// an optional sign, `NaN`, `Infinity`, or decimal digits with an optional exponent and
/// an optional `f`/`F`/`d`/`D` suffix. Hexadecimal floating literals are not accepted
/// here (a YAML float never resolves to one).
fn parse_java_double(s: &str) -> Result<f64, NumberError> {
    let trimmed = s.trim_matches(|c: char| c <= ' ');
    if trimmed.is_empty() {
        return Err(nfe("empty String".to_owned()));
    }
    let (neg, body) = match trimmed.as_bytes()[0] {
        b'-' => (true, &trimmed[1..]),
        b'+' => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let magnitude = match body {
        "NaN" => Some(f64::NAN),
        "Infinity" => Some(f64::INFINITY),
        _ => {
            let digits = body.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(body);
            is_java_decimal(digits)
                .then(|| digits.parse::<f64>().ok())
                .flatten()
        }
    };
    match magnitude {
        Some(m) => Ok(if neg { -m } else { m }),
        None => Err(for_input_string(s, 10)),
    }
}

/// `(digits [. digits?] | . digits) [(e|E) [sign] digits]`.
fn is_java_decimal(s: &str) -> bool {
    let (mantissa, exponent) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = all_digits(int) && all_digits(frac) && !(int.is_empty() && frac.is_empty());
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && all_digits(e)
    });
    mantissa_ok && exponent_ok
}

/// `ConstructYamlBinary`: `Base64.getDecoder().decode(value.replaceAll("\\s", ""))`.
pub(crate) fn construct_binary(text: &str) -> Result<JavaValue, NumberError> {
    let compact: Vec<u8> = text
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}' | '\r'))
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(0xFF))
        .collect();
    let iae = |message: String| NumberError::Java {
        class: "java.lang.IllegalArgumentException",
        message,
    };
    let mut out = Vec::with_capacity(compact.len() * 3 / 4);
    let mut bits: u32 = 0;
    let mut nbits = 0;
    let mut i = 0;
    while i < compact.len() {
        let b = compact[i];
        if b == b'=' {
            // Padding ends the data; it must complete the last unit.
            let needed = match nbits {
                12 => 2,
                18 => 1,
                _ => {
                    return Err(iae(
                        "Input byte array has wrong 4-byte ending unit".to_owned()
                    ));
                }
            };
            let pads = compact[i..].iter().take_while(|&&c| c == b'=').count();
            if pads < needed || i + needed < compact.len() {
                return Err(iae(format!(
                    "Input byte array has incorrect ending byte at {}",
                    i + needed.min(pads)
                )));
            }
            break;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(iae(format!("Illegal base64 character {b:x}"))),
        };
        bits = (bits << 6) | u32::from(v);
        nbits += 6;
        if nbits == 24 {
            out.extend_from_slice(&[(bits >> 16) as u8, (bits >> 8) as u8, bits as u8]);
            bits = 0;
            nbits = 0;
        }
        i += 1;
    }
    match nbits {
        0 => {}
        6 => {
            return Err(iae("Last unit does not have enough valid bits".to_owned()));
        }
        12 => out.push((bits >> 4) as u8),
        _ => out.extend_from_slice(&[(bits >> 10) as u8, (bits >> 2) as u8]),
    }
    Ok(JavaValue::Bytes(Arc::from(out)))
}

/// `ConstructYamlTimestamp`, for an explicitly tagged `!!timestamp` (Spring never
/// resolves one implicitly). The proleptic Gregorian calendar is used throughout
/// (`java.util.GregorianCalendar` switches to Julian before 1582-10-15).
pub(crate) fn construct_timestamp(text: &str) -> Result<JavaValue, NumberError> {
    let unexpected = || NumberError::Java {
        class: "org.yaml.snakeyaml.error.YAMLException",
        message: format!("Unexpected timestamp: {text}"),
    };
    let n = |s: &str| s.parse::<i64>().map_err(|_| unexpected());
    let bytes = text.as_bytes();
    // YMD_REGEXP: ^([0-9]{4})-([0-9][0-9]?)-([0-9][0-9]?)$
    let ymd = |s: &str| -> Option<(i64, i64, i64, usize)> {
        let b = s.as_bytes();
        if b.len() < 8 || !b[..4].iter().all(u8::is_ascii_digit) || b[4] != b'-' {
            return None;
        }
        let rest = &s[5..];
        let m_len = rest.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=2).contains(&m_len) || rest.as_bytes().get(m_len) != Some(&b'-') {
            return None;
        }
        let rest2 = &rest[m_len + 1..];
        let d_len = rest2.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=2).contains(&d_len) {
            return None;
        }
        Some((
            s[..4].parse().ok()?,
            rest[..m_len].parse().ok()?,
            rest2[..d_len].parse().ok()?,
            5 + m_len + 1 + d_len,
        ))
    };
    let (year, month, day, used) = ymd(text).ok_or_else(unexpected)?;
    if used == bytes.len() {
        let days = days_from_civil(year, month, day);
        return Ok(JavaValue::Date(days * 86_400_000));
    }
    // TIMESTAMP_REGEXP's time part: (?:[Tt]|[ \t]+)H?H:MM:SS(?:\.f*)?(?:[ \t]*(?:Z|[-+]H?H(?::(MM)?)?))?
    let mut rest = &text[used..];
    if rest.starts_with(['T', 't']) {
        rest = &rest[1..];
    } else {
        let ws = rest
            .bytes()
            .take_while(|b| matches!(b, b' ' | b'\t'))
            .count();
        if ws == 0 {
            return Err(unexpected());
        }
        rest = &rest[ws..];
    }
    let take_digits = |s: &str, min: usize, max: usize| -> Option<usize> {
        let k = s.bytes().take_while(u8::is_ascii_digit).count();
        (min..=max).contains(&k).then_some(k)
    };
    let h = take_digits(rest, 1, 2).ok_or_else(unexpected)?;
    let hour = n(&rest[..h])?;
    rest = rest[h..].strip_prefix(':').ok_or_else(unexpected)?;
    if take_digits(rest, 2, 2).is_none() {
        return Err(unexpected());
    }
    let minute = n(&rest[..2])?;
    rest = rest[2..].strip_prefix(':').ok_or_else(unexpected)?;
    if take_digits(rest, 2, 2).is_none() {
        return Err(unexpected());
    }
    let mut seconds = rest[..2].to_owned();
    rest = &rest[2..];
    if let Some(after_dot) = rest.strip_prefix('.') {
        let k = after_dot.bytes().take_while(u8::is_ascii_digit).count();
        seconds = format!("{seconds}.{}", &after_dot[..k]);
        rest = &after_dot[k..];
    }
    let ws = rest
        .bytes()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    let tz = &rest[ws..];
    let offset_minutes = if tz.is_empty() {
        if ws > 0 {
            return Err(unexpected());
        }
        0
    } else if tz == "Z" {
        0
    } else {
        let sign = match tz.as_bytes()[0] {
            b'-' => -1,
            b'+' => 1,
            _ => return Err(unexpected()),
        };
        let t = &tz[1..];
        let hl = take_digits(t, 1, 2).ok_or_else(unexpected)?;
        let tz_hour = n(&t[..hl])?;
        let after = &t[hl..];
        let tz_minute = if after.is_empty() {
            0
        } else {
            let m = after.strip_prefix(':').ok_or_else(unexpected)?;
            if m.is_empty() {
                0
            } else if m.len() == 2 && m.bytes().all(|b| b.is_ascii_digit()) {
                n(m)?
            } else {
                return Err(unexpected());
            }
        };
        // TimeZone.getTimeZone("GMT±h:mm") falls back to GMT for an invalid offset.
        if tz_hour > 23 || tz_minute > 59 {
            0
        } else {
            sign * (tz_hour * 60 + tz_minute)
        }
    };
    let fractions: f64 = seconds.parse().map_err(|_| unexpected())?;
    let sec = fractions.floor();
    let millis = ((fractions - sec) * 1000.0).round() as i64;
    let days = days_from_civil(year, month, day);
    let local = ((days * 24 + hour) * 60 + minute) * 60 + sec as i64;
    let epoch_millis = (local - offset_minutes * 60) * 1000 + millis;
    Ok(JavaValue::Date(epoch_millis))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(s: &str) -> JavaValue {
        construct_int(s).unwrap()
    }

    // covers: config.yaml.005
    #[test]
    fn integers_construct_as_snakeyaml() {
        assert_eq!(int("0x1F"), JavaValue::Integer(31));
        assert_eq!(int("010"), JavaValue::Integer(8));
        assert_eq!(int("0777"), JavaValue::Integer(511));
        assert_eq!(int("0b101"), JavaValue::Integer(5));
        assert_eq!(int("1_000"), JavaValue::Integer(1000));
        assert_eq!(int("190:20:30"), JavaValue::Integer(685_230));
        assert_eq!(int("-0x10"), JavaValue::Integer(-16));
        assert_eq!(int("+0"), JavaValue::Integer(0));
        assert_eq!(int("2147483647"), JavaValue::Integer(i32::MAX));
        assert_eq!(int("2147483648"), JavaValue::Long(2_147_483_648));
        assert_eq!(int("-2147483648"), JavaValue::Integer(i32::MIN));
        assert_eq!(
            int("9223372036854775808"),
            JavaValue::BigInteger("9223372036854775808".into())
        );
        assert_eq!(int("-0x8000000000000000"), JavaValue::Long(i64::MIN));
        assert_eq!(
            int("0x1_0000_0000_0000_0000"),
            JavaValue::BigInteger("18446744073709551616".into())
        );
        // Leading zeros push an octal past the int length: SnakeYAML takes Long.
        assert_eq!(int("0000000000001"), JavaValue::Long(1));
        assert_eq!(construct_int(""), Err(NumberError::Empty));
    }

    #[test]
    fn sexagesimal_integers_overflow_as_java_ints() {
        // 1:0:0:0:0:0 = 60^5 = 777600000; 60^6 overflows int.
        assert_eq!(int("1:0:0:0:0:0"), JavaValue::Integer(777_600_000));
        let wrapped = (60_i64.pow(6) as i32).to_string();
        assert_eq!(
            int("1:0:0:0:0:0:0"),
            JavaValue::Integer(wrapped.parse().unwrap())
        );
    }

    // covers: config.yaml.006
    #[test]
    fn floats_construct_as_doubles() {
        let f = |s: &str| match construct_float(s).unwrap() {
            JavaValue::Double(d) => d,
            other => panic!("{other:?}"),
        };
        assert_eq!(f("1.10"), 1.1);
        assert_eq!(f(".5"), 0.5);
        assert_eq!(f("+.5"), 0.5);
        assert_eq!(f("1_0.5"), 10.5);
        assert_eq!(f("1e3"), 1000.0);
        assert_eq!(f("1.0e+3"), 1000.0);
        assert_eq!(f("-.inf"), f64::NEG_INFINITY);
        assert!(f(".NaN").is_nan());
        assert_eq!(f("190:20:30.15"), 685_230.15);
        assert_eq!(f("-0.0").to_bits(), (-0.0f64).to_bits());
        assert_eq!(f("1."), 1.0);
        assert!(construct_float("abc").is_err());
    }

    #[test]
    fn booleans_by_lower_case_text() {
        assert_eq!(construct_bool("OFF"), Some(false));
        assert_eq!(construct_bool("Yes"), Some(true));
        assert_eq!(construct_bool("maybe"), None);
    }

    #[test]
    fn binary_decodes_base64() {
        assert_eq!(
            construct_binary("aGVs\n bG8=").unwrap(),
            JavaValue::Bytes(Arc::from(&b"hello"[..]))
        );
        assert_eq!(
            construct_binary("aGVsbG8").unwrap(),
            JavaValue::Bytes(Arc::from(&b"hello"[..]))
        );
        assert!(construct_binary("a").is_err());
        assert!(construct_binary("a*").is_err());
    }

    #[test]
    fn timestamps_construct_dates() {
        let d = |s: &str| match construct_timestamp(s).unwrap() {
            JavaValue::Date(ms) => ms,
            other => panic!("{other:?}"),
        };
        assert_eq!(d("1970-01-01"), 0);
        assert_eq!(d("1970-01-01T00:00:01.5Z"), 1500);
        assert_eq!(d("1970-01-01 01:00:00 +01:00"), 0);
        assert_eq!(d("1970-01-01t00:00:00-1"), 3_600_000);
        assert!(construct_timestamp("x").is_err());
    }
}
