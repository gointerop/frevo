// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/convert/{DurationStyle,StringToDurationConverter,NumberToDurationConverter}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: no `@DurationFormat` or `@DurationUnit` (no property the
// starter binds has one), and `java.time.Duration`'s `parse`, `of` and `toString` written
// from their specifications and checked against JDK 21
// (`testdata/spring-conversions-3.5.14.tsv`).

//! `java.time.Duration` values as Spring Boot converts text to them: the only `Duration`
//! properties bound are Spring Boot 3.5.14's `ElasticsearchProperties`
//! (design.md section 5.3; config.gate.024).
//!
//! The style is detected from the text: the simple style, a signed integer with an
//! optional unit `ns`, `us`, `ms`, `s`, `m`, `h` or `d` in any case (milliseconds by
//! default), and then ISO-8601 (`PT5S`, in any case). Text in neither style fails with
//! `'<text>' is not a valid duration`. A failure keeps its causes, because the failure
//! analysis prints the root one (`Unknown unit 'x'`).

use std::sync::OnceLock;

use regex::Regex;

use super::number::parse_long_sequence;
use crate::config_data::location::is_line_terminator;
use crate::exception::JavaException;

const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";
const ARITHMETIC: &str = "java.lang.ArithmeticException";
const NUMBER_FORMAT: &str = "java.lang.NumberFormatException";
const DATE_TIME_PARSE: &str = "java.time.format.DateTimeParseException";
const NANOS_PER_SECOND: i64 = 1_000_000_000;

/// A `java.time.Duration`: seconds and a nanosecond adjustment in `0..1_000_000_000`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Duration {
    seconds: i64,
    nanos: i32,
}

fn long_overflow() -> JavaException {
    JavaException::new(ARITHMETIC, "long overflow")
}

impl Duration {
    /// `Duration.ZERO`.
    pub const ZERO: Self = Self {
        seconds: 0,
        nanos: 0,
    };

    /// `Duration.ofSeconds(seconds, nanoAdjustment)`.
    fn of_seconds(seconds: i64, nano_adjustment: i64) -> Result<Self, JavaException> {
        let seconds = seconds
            .checked_add(nano_adjustment.div_euclid(NANOS_PER_SECOND))
            .ok_or_else(long_overflow)?;
        let nanos =
            i32::try_from(nano_adjustment.rem_euclid(NANOS_PER_SECOND)).expect("below a billion");
        Ok(Self { seconds, nanos })
    }

    /// `Duration.ofMillis(millis)`.
    #[must_use]
    pub fn of_millis(millis: i64) -> Self {
        Self::of_seconds(millis.div_euclid(1000), millis.rem_euclid(1000) * 1_000_000)
            .expect("in range")
    }

    /// `getSeconds()`.
    #[must_use]
    pub fn seconds(self) -> i64 {
        self.seconds
    }

    /// `getNano()`.
    #[must_use]
    pub fn nanos(self) -> i32 {
        self.nanos
    }

    /// `Duration.of(amount, unit)`.
    fn of(amount: i64, unit: Unit) -> Result<Self, JavaException> {
        let (secs, nanos) = match unit {
            Unit::Nanos => (0, amount),
            Unit::Micros => (
                (amount / NANOS_PER_SECOND) * 1000,
                (amount % NANOS_PER_SECOND) * 1000,
            ),
            Unit::Millis => (amount / 1000, (amount % 1000) * 1_000_000),
            Unit::Seconds => (amount, 0),
            Unit::Minutes => (amount.checked_mul(60).ok_or_else(long_overflow)?, 0),
            Unit::Hours => (amount.checked_mul(3600).ok_or_else(long_overflow)?, 0),
            Unit::Days => (amount.checked_mul(86_400).ok_or_else(long_overflow)?, 0),
        };
        Self::of_seconds(secs, nanos)
    }

    /// `negated()`: `multipliedBy(-1)`, which fails for the one value with no negation.
    fn negated(self) -> Result<Self, JavaException> {
        if self.seconds == i64::MIN && self.nanos == 0 {
            return Err(JavaException::new(
                ARITHMETIC,
                "Exceeds capacity of Duration: 9223372036854775808000000000",
            ));
        }
        Self::of_seconds(-self.seconds, -i64::from(self.nanos))
    }
}

/// `Duration.toString()`: ISO-8601 in hours, minutes and seconds (`PT120H`, `PT-0.005S`).
impl std::fmt::Display for Duration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if *self == Self::ZERO {
            return f.write_str("PT0S");
        }
        let mut total = self.seconds;
        if self.seconds < 0 && self.nanos > 0 {
            total += 1;
        }
        let hours = total / 3600;
        let minutes = (total % 3600) / 60;
        let secs = total % 60;
        let mut buf = String::from("PT");
        if hours != 0 {
            buf.push_str(&format!("{hours}H"));
        }
        if minutes != 0 {
            buf.push_str(&format!("{minutes}M"));
        }
        if secs == 0 && self.nanos == 0 && buf.len() > 2 {
            return f.write_str(&buf);
        }
        if self.seconds < 0 && self.nanos > 0 && secs == 0 {
            buf.push_str("-0");
        } else {
            buf.push_str(&secs.to_string());
        }
        if self.nanos > 0 {
            let fraction = if self.seconds < 0 {
                2 * NANOS_PER_SECOND - i64::from(self.nanos)
            } else {
                i64::from(self.nanos) + NANOS_PER_SECOND
            };
            let digits = fraction.to_string();
            buf.push('.');
            buf.push_str(digits[1..].trim_end_matches('0'));
        }
        buf.push('S');
        f.write_str(&buf)
    }
}

/// `DurationStyle.Unit`, in declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Nanos,
    Micros,
    Millis,
    Seconds,
    Minutes,
    Hours,
    Days,
}

impl Unit {
    const ALL: [(Self, &'static str); 7] = [
        (Self::Nanos, "ns"),
        (Self::Micros, "us"),
        (Self::Millis, "ms"),
        (Self::Seconds, "s"),
        (Self::Minutes, "m"),
        (Self::Hours, "h"),
        (Self::Days, "d"),
    ];

    /// `Unit.fromSuffix(suffix)`.
    fn from_suffix(suffix: &str) -> Result<Self, JavaException> {
        Self::ALL
            .iter()
            .find(|(_, s)| s.eq_ignore_ascii_case(suffix))
            .map(|(u, _)| *u)
            .ok_or_else(|| JavaException::new(ILLEGAL_ARGUMENT, format!("Unknown unit '{suffix}'")))
    }
}

/// The simple style's `^([+-]?\d+)([a-zA-Z]{0,2})$`, matched whole: the number and the
/// suffix.
fn simple(value: &str) -> Option<(&str, &str)> {
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    let digits = unsigned.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let split = value.len() - unsigned.len() + digits;
    let suffix = &value[split..];
    (suffix.len() <= 2 && suffix.bytes().all(|b| b.is_ascii_alphabetic()))
        .then(|| (&value[..split], suffix))
}

/// The ISO-8601 style's `^[+-]?[pP].*$`, matched whole (`.` matches no line terminator).
fn is_iso8601(value: &str) -> bool {
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    unsigned.starts_with(['p', 'P']) && !unsigned.chars().any(is_line_terminator)
}

fn chain(message: String, cause: JavaException) -> JavaException {
    JavaException::new(ILLEGAL_ARGUMENT, message).caused_by(cause)
}

/// `StringToDurationConverter.convert` with no annotations: `None` for the empty string.
///
/// # Errors
///
/// The exception `DurationStyle` throws, with its causes.
pub fn parse(value: &str) -> Result<Option<Duration>, JavaException> {
    if value.is_empty() {
        return Ok(None);
    }
    if let Some((number, suffix)) = simple(value) {
        let parsed = (|| {
            let unit = if suffix.is_empty() {
                Unit::Millis
            } else {
                Unit::from_suffix(suffix)?
            };
            let amount = super::number::parse_long(number)
                .map_err(|m| JavaException::new(NUMBER_FORMAT, m))?;
            Duration::of(amount, unit)
        })();
        return parsed
            .map(Some)
            .map_err(|e| chain(format!("'{value}' is not a valid simple duration"), e));
    }
    if is_iso8601(value) {
        return iso8601(value)
            .map(Some)
            .map_err(|e| chain(format!("'{value}' is not a valid ISO-8601 duration"), e));
    }
    Err(JavaException::new(
        ILLEGAL_ARGUMENT,
        format!("'{value}' is not a valid duration"),
    ))
}

fn unparseable(detail: &str) -> JavaException {
    JavaException::new(
        DATE_TIME_PARSE,
        format!("Text cannot be parsed to a Duration{detail}"),
    )
}

/// `Duration.parse(text)`.
fn iso8601(text: &str) -> Result<Duration, JavaException> {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    // `Duration`'s pattern with `CASE_INSENSITIVE`, which folds ASCII letters only.
    let pattern = PATTERN.get_or_init(|| {
        Regex::new(
            r"^([-+]?)[pP](?:([-+]?[0-9]+)[dD])?([tT](?:([-+]?[0-9]+)[hH])?(?:([-+]?[0-9]+)[mM])?(?:([-+]?[0-9]+)(?:[.,]([0-9]{0,9}))?[sS])?)?$",
        )
        .expect("a valid pattern")
    });
    let Some(m) = pattern.captures(text) else {
        return Err(unparseable(""));
    };
    let group = |i: usize| m.get(i).map(|g| g.as_str());
    if group(3).is_some_and(|t| t.len() == 1) {
        return Err(unparseable(""));
    }
    let (days, hours, minutes, seconds) = (group(2), group(4), group(5), group(6));
    if days.is_none() && hours.is_none() && minutes.is_none() && seconds.is_none() {
        return Err(unparseable(""));
    }
    let number =
        |digits: Option<&str>, multiplier: i64, what: &str| -> Result<i64, JavaException> {
            let Some(digits) = digits else {
                return Ok(0);
            };
            let wrap = |cause: JavaException| unparseable(&format!(": {what}")).caused_by(cause);
            let value = parse_long_sequence(digits)
                .map_err(|m| wrap(JavaException::new(NUMBER_FORMAT, m)))?;
            value
                .checked_mul(multiplier)
                .ok_or_else(|| wrap(long_overflow()))
        };
    let days = number(days, 86_400, "days")?;
    let hours = number(hours, 3600, "hours")?;
    let minutes = number(minutes, 60, "minutes")?;
    let secs = number(seconds, 1, "seconds")?;
    let negative_secs = seconds.is_some_and(|s| s.starts_with('-'));
    let nanos = group(7).filter(|f| !f.is_empty()).map_or(0, |f| {
        let fraction: i64 = f.parse().expect("at most nine digits");
        let scaled = fraction * 10_i64.pow(9 - u32::try_from(f.len()).expect("at most nine"));
        if negative_secs { -scaled } else { scaled }
    });
    let create = || -> Result<Duration, JavaException> {
        let total = minutes
            .checked_add(secs)
            .and_then(|s| hours.checked_add(s))
            .and_then(|s| days.checked_add(s))
            .ok_or_else(long_overflow)?;
        let duration = Duration::of_seconds(total, nanos)?;
        if group(1) == Some("-") {
            duration.negated()
        } else {
            Ok(duration)
        }
    };
    create().map_err(|e| unparseable(": overflow").caused_by(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> String {
        match parse(value) {
            Ok(Some(d)) => d.to_string(),
            Ok(None) => "null".into(),
            Err(e) => {
                let mut root = &e;
                while let Some(c) = root.cause.as_deref() {
                    root = c;
                }
                root.to_java_string()
            }
        }
    }

    // covers: config.gate.024
    #[test]
    fn durations_parse_in_both_styles() {
        assert_eq!(text("5"), "PT0.005S");
        assert_eq!(text("5d"), "PT120H");
        assert_eq!(text("-5s"), "PT-5S");
        assert_eq!(text("P1DT2H3M4.5S"), "PT26H3M4.5S");
        assert_eq!(text("PT-1.5S"), "PT-1.5S");
        assert_eq!(
            text("1.5s"),
            "java.lang.IllegalArgumentException: '1.5s' is not a valid duration"
        );
        assert_eq!(
            text("5x"),
            "java.lang.IllegalArgumentException: Unknown unit 'x'"
        );
        assert_eq!(
            text("PT"),
            "java.time.format.DateTimeParseException: Text cannot be parsed to a Duration"
        );
        assert_eq!(text(""), "null");
    }
}
