//! Java's text forms of numbers and dates, as the JDK 21 runtime of the pinned image
//! prints them.
//!
//! Written from the `java.lang.Double.toString(double)` and `java.util.Date.toString()`
//! specifications (their Javadoc), not from JDK source.

/// `Double.toString(d)` as specified since JDK 19.
///
/// The digits are the shortest decimal that rounds to `d` (when the shortest has one
/// digit, the closest decimal of one or two digits), which is what Rust's shortest
/// formatting computes apart from that one-digit case. The layout is Java's: plain
/// notation with at least one fraction digit for `1e-3 <= |d| < 1e7`, otherwise
/// `d.dddE<n>` with at least one fraction digit (config.yaml.006).
#[must_use]
pub fn double_to_string(d: f64) -> String {
    if d.is_nan() {
        return "NaN".to_owned();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0" } else { "0.0" }.to_owned();
    }
    let (digits, exp) = shortest_digits(d.abs());
    let mut out = String::new();
    if d < 0.0 {
        out.push('-');
    }
    if (-3..7).contains(&exp) {
        if exp >= 0 {
            let int_len = usize::try_from(exp).unwrap_or(0) + 1;
            if digits.len() <= int_len {
                out.push_str(&digits);
                out.extend(std::iter::repeat_n('0', int_len - digits.len()));
                out.push_str(".0");
            } else {
                out.push_str(&digits[..int_len]);
                out.push('.');
                out.push_str(&digits[int_len..]);
            }
        } else {
            out.push_str("0.");
            out.extend(std::iter::repeat_n(
                '0',
                usize::try_from(-exp - 1).unwrap_or(0),
            ));
            out.push_str(&digits);
        }
    } else {
        out.push_str(&digits[..1]);
        out.push('.');
        if digits.len() > 1 {
            out.push_str(&digits[1..]);
        } else {
            out.push('0');
        }
        out.push('E');
        out.push_str(&exp.to_string());
    }
    out
}

/// The significant digits (no leading or trailing zeros) and the decimal exponent of
/// the first digit, for a finite positive `x`.
fn shortest_digits(x: f64) -> (String, i32) {
    let (digits, exp) = split_scientific(&format!("{x:e}"));
    if digits.len() == 1 {
        // Java picks the closest decimal of length 1 or 2 when the shortest has
        // length 1 (for example 4.9E-324, not 5.0E-324).
        let two = format!("{x:.1e}");
        if two.parse::<f64>().ok() == Some(x) {
            return split_scientific(&two);
        }
    }
    (digits, exp)
}

/// Splits Rust's `{:e}` form (`d.ddde<n>`) into trimmed digits and exponent.
fn split_scientific(s: &str) -> (String, i32) {
    let (mantissa, exp) = s.split_once('e').unwrap_or((s, "0"));
    let mut digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    (digits, exp.parse().unwrap_or(0))
}

/// `java.util.Date.toString()` for epoch milliseconds, in the image's time zone, UTC:
/// `EEE MMM dd HH:mm:ss zzz yyyy`.
#[must_use]
pub fn date_to_string(millis: i64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = millis.div_euclid(86_400_000);
    let ms_of_day = millis.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let secs = ms_of_day / 1000;
    let weekday = DAYS[usize::try_from(days.rem_euclid(7)).unwrap_or(0)];
    let month = MONTHS[usize::try_from(m - 1).unwrap_or(0)];
    format!(
        "{weekday} {month} {d:02} {:02}:{:02}:{:02} UTC {y}",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}

/// Days since 1970-01-01 for a proleptic Gregorian date; month and day may be out of
/// range (lenient, as `java.util.Calendar` is).
#[must_use]
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year + (month - 1).div_euclid(12);
    let m = (month - 1).rem_euclid(12) + 1;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + (day - 1)
}

/// The proleptic Gregorian date of a day count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: config.yaml.006
    #[test]
    fn doubles_print_as_java_does() {
        for (d, s) in [
            (1.1, "1.1"),
            (1.0, "1.0"),
            (0.5, "0.5"),
            (10.5, "10.5"),
            (1000.0, "1000.0"),
            (f64::NEG_INFINITY, "-Infinity"),
            (f64::INFINITY, "Infinity"),
            (f64::NAN, "NaN"),
            (1.0e7, "1.0E7"),
            (1.0e-4, "1.0E-4"),
            (0.001, "0.001"),
            (9_999_999.0, "9999999.0"),
            (1.234_5e10, "1.2345E10"),
            (-0.0, "-0.0"),
            (0.0, "0.0"),
            (100.0, "100.0"),
            (123.456, "123.456"),
            (-2.5e-5, "-2.5E-5"),
            (f64::MAX, "1.7976931348623157E308"),
            (f64::MIN_POSITIVE, "2.2250738585072014E-308"),
            (4.9e-324, "4.9E-324"),
            (2.0e22, "2.0E22"),
        ] {
            assert_eq!(double_to_string(d), s, "{d:e}");
        }
    }

    #[test]
    fn dates_print_in_utc() {
        assert_eq!(date_to_string(0), "Thu Jan 01 00:00:00 UTC 1970");
        let millis = days_from_civil(2026, 1, 2) * 86_400_000 + 36_000_000;
        assert_eq!(date_to_string(millis), "Fri Jan 02 10:00:00 UTC 2026");
        assert_eq!(days_from_civil(2026, 13, 1), days_from_civil(2027, 1, 1));
    }
}
