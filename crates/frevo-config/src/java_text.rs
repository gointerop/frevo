//! Java's text forms of numbers and dates, as the JDK 21 runtime of the pinned image
//! prints them.
//!
//! Written from the `java.lang.Double.toString(double)` and `java.util.Date.toString()`
//! specifications (their Javadoc), not from JDK source.

/// `Double.toString(d)` as specified since JDK 19.
///
/// The digits are the shortest decimal that rounds to `d`, the closest such on a choice
/// and the even one on a tie (when the shortest has one digit, the closest decimal of
/// one or two digits); see `shortest_digits`. The layout is Java's: plain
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
/// the first digit, for a finite positive `x`, chosen as `Double.toString` specifies.
///
/// Let `m` be the length of the shortest decimal that rounds to `x` (Rust's shortest
/// formatting finds it). Java takes, among the decimals of length `m` (of length 1 or 2
/// when `m` is 1) that round to `x`, the one closest to `x`, and on a tie the one whose
/// last digit is even. Rust's shortest output can resolve that tie the other way (for
/// example `2.1198642986157812E11`, where Rust prints `...813`), so the closest
/// candidate is computed from `x`'s exact decimal expansion, rounding half to even,
/// and kept when it rounds back to `x`.
fn shortest_digits(x: f64) -> (String, i32) {
    let (digits, exp) = split_scientific(&format!("{x:e}"));
    let n = digits.len().max(2);
    // An f64's exact decimal expansion has at most 767 significant digits.
    let (exact, exact_exp) = split_scientific(&format!("{x:.780e}"));
    let (closest, closest_exp) = round_half_even(&exact, exact_exp, n);
    if parse_digits(&closest, closest_exp) == Some(x) {
        return (closest, closest_exp);
    }
    (digits, exp)
}

/// `digits` (significant, first digit non-zero) with first-digit exponent `exp`,
/// rounded half to even to at most `n` significant digits, trailing zeros removed.
fn round_half_even(digits: &str, exp: i32, n: usize) -> (String, i32) {
    if digits.len() <= n {
        return (digits.to_owned(), exp);
    }
    let (kept, rest) = digits.split_at(n);
    let mut kept: Vec<u8> = kept.bytes().collect();
    let first = rest.as_bytes()[0];
    let beyond_half = rest.bytes().skip(1).any(|b| b != b'0');
    let last_odd = kept.last().is_some_and(|b| (b - b'0') % 2 == 1);
    let round_up = first > b'5' || (first == b'5' && (beyond_half || last_odd));
    let mut exp = exp;
    if round_up {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, b'1');
                kept.pop();
                exp += 1;
                break;
            }
            i -= 1;
            if kept[i] == b'9' {
                kept[i] = b'0';
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    while kept.len() > 1 && kept.last() == Some(&b'0') {
        kept.pop();
    }
    (String::from_utf8(kept).unwrap_or_default(), exp)
}

/// The value of `d.ddd` times ten to `exp`, as the nearest `f64`.
fn parse_digits(digits: &str, exp: i32) -> Option<f64> {
    let (head, tail) = digits.split_at(1);
    format!("{head}.{tail}e{exp}").parse().ok()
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
        "{weekday} {month} {d:02} {:02}:{:02}:{:02} GMT {y}",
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
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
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
            // Ties between two shortest candidates go to the even digit, as JDK 21
            // prints them (Rust's shortest formatting prints ...813 and ...563).
            (
                f64::from_bits(0xc248_adb0_1bd2_ca00),
                "-2.1198642986157812E11",
            ),
            (
                f64::from_bits(0xc2a4_d156_87f1_cf20),
                "-1.1444666235111562E13",
            ),
        ] {
            assert_eq!(double_to_string(d), s, "{d:e}");
        }
    }

    // covers: config.yaml.024
    #[test]
    fn dates_print_in_the_images_default_zone_gmt() {
        // hapiproject/hapi:v8.12.0-2's JVM has no TZ and no /etc/localtime, so its default
        // zone is `GMT` (`TimeZone.getDefault().getID()` run in the image prints `GMT`;
        // the record's config.yaml.024-e prints `Sat Dec 15 02:59:43 GMT 2001`).
        assert_eq!(date_to_string(0), "Thu Jan 01 00:00:00 GMT 1970");
        let millis = days_from_civil(2026, 1, 2) * 86_400_000 + 36_000_000;
        assert_eq!(date_to_string(millis), "Fri Jan 02 10:00:00 GMT 2026");
        assert_eq!(days_from_civil(2026, 13, 1), days_from_civil(2027, 1, 1));
    }
}
