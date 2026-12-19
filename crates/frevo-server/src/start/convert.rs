// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/convert/{InetAddressFormatter,StringToDataSizeConverter,NumberToDataSizeConverter}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4, and from
// spring-framework/spring-core/src/main/java/org/springframework/util/unit/{DataSize,DataUnit}.java,
// .../core/convert/support/{StringToCharsetConverter,NumberToCharacterConverter}.java,
// .../core/convert/TypeDescriptor.java (`forObject`, `toString`) and
// spring-framework/spring-beans/src/main/java/org/springframework/beans/propertyeditors/CharacterEditor.java
// at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522. The JDK's `Charset.checkName` and
// `Integer.parseInt` are restated from their specifications; no JDK code is translated.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the conversions are restated as functions returning the
// exception each converter throws as a value; host names are resolved by the operating
// system's resolver as the JDK's `InetAddress.getByName` resolves them.

//! The conversions of the `ServerProperties` types `frevo-config`'s converter does not have
//! ([`super::server_properties::Special`]), with the exceptions Spring's converters throw, so
//! the binder's failure analysis names the same root cause (server.start.004, .006).

use std::net::{IpAddr, ToSocketAddrs};

use frevo_config::convert::ConversionError;
use frevo_config::exception::JavaException;
use frevo_config::value::JavaValue;

/// `java.net.InetAddress`.
pub const INET_ADDRESS: &str = "java.net.InetAddress";
/// `org.springframework.util.unit.DataSize`.
pub const DATA_SIZE: &str = "org.springframework.util.unit.DataSize";
/// `java.nio.charset.Charset`.
pub const CHARSET: &str = "java.nio.charset.Charset";
/// `java.lang.Character`.
pub const CHARACTER: &str = "java.lang.Character";
/// `java.util.List<java.lang.Character>`.
pub const CHARACTER_LIST: &str = "java.util.List<java.lang.Character>";

const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";

/// `TypeDescriptor.forObject(value).toString()` of a property source's value.
fn source_type(value: &JavaValue) -> &'static str {
    match value {
        JavaValue::String(_) => "java.lang.String",
        JavaValue::Boolean(_) => "java.lang.Boolean",
        JavaValue::Integer(_) => "java.lang.Integer",
        JavaValue::Long(_) => "java.lang.Long",
        JavaValue::BigInteger(_) => "java.math.BigInteger",
        JavaValue::Double(_) => "java.lang.Double",
        JavaValue::Bytes(_) => "byte[]",
        JavaValue::Date(_) => "java.util.Date",
        JavaValue::ObjectArray(_) => "java.lang.Object[]",
        JavaValue::EmptyMap => "java.util.LinkedHashMap<?, ?>",
        JavaValue::EmptyList => "java.util.ArrayList<?>",
    }
}

fn failed(value: &JavaValue, target: &str, cause: JavaException) -> ConversionError {
    ConversionError::Failed {
        source: source_type(value).to_owned(),
        target: target.to_owned(),
        cause,
        target_enum: None,
    }
}

fn not_found(value: &JavaValue, target: &str) -> ConversionError {
    ConversionError::NotFound {
        source: source_type(value).to_owned(),
        target: target.to_owned(),
    }
}

/// `StringUtils.hasText`.
fn has_text(text: &str) -> bool {
    text.chars().any(|c| !c.is_whitespace())
}

/// `InetAddressFormatter.parse` (`InetAddress.getByName`), through the formatting conversion
/// service: text with no non-whitespace character is `null` (not bound).
///
/// # Errors
///
/// `UnknownHostException` as the JDK on Linux words it (`<host>: Name or service not known`),
/// the root cause the failure analysis prints; a value that is not text has no converter.
pub fn inet_address(value: &JavaValue) -> Result<Option<IpAddr>, ConversionError> {
    let JavaValue::String(text) = value else {
        return Err(not_found(value, INET_ADDRESS));
    };
    if !has_text(text) {
        return Ok(None);
    }
    let host = text
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .unwrap_or(text);
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(Some(ip));
    }
    let unknown = || {
        failed(
            value,
            INET_ADDRESS,
            JavaException::new(
                "java.lang.IllegalStateException",
                format!("Unknown host {text}"),
            )
            .caused_by(JavaException::new(
                "java.net.UnknownHostException",
                format!("{text}: Name or service not known"),
            )),
        )
    };
    if text.chars().any(char::is_whitespace) || text.is_empty() {
        return Err(unknown());
    }
    // `java.net.preferIPv6Addresses` is false: an IPv4 address first.
    let addresses: Vec<IpAddr> = (text.as_str(), 0)
        .to_socket_addrs()
        .map_err(|_| unknown())?
        .map(|a| a.ip())
        .collect();
    addresses
        .iter()
        .find(|a| a.is_ipv4())
        .or_else(|| addresses.first())
        .copied()
        .map(Some)
        .ok_or_else(unknown)
}

/// `DataUnit`: the suffixes `DataUnit.fromSuffix` knows, with their byte multiples.
const DATA_UNITS: [(&str, i64); 5] = [
    ("B", 1),
    ("KB", 1024),
    ("MB", 1024 * 1024),
    ("GB", 1024 * 1024 * 1024),
    ("TB", 1024 * 1024 * 1024 * 1024),
];

/// `StringToDataSizeConverter` and `NumberToDataSizeConverter` (`DataSize.parse` with no
/// default unit, so bytes): the size in bytes; an empty text is `null` (not bound).
///
/// # Errors
///
/// `DataSize.parse`'s `IllegalArgumentException` (`'<text>' is not a valid data size`), whose
/// cause is the root the failure analysis prints; a value that is neither text nor a number
/// has no converter.
pub fn data_size(value: &JavaValue) -> Result<Option<i64>, ConversionError> {
    let text = match value {
        JavaValue::String(t) => t.clone(),
        JavaValue::Integer(_) | JavaValue::Long(_) | JavaValue::BigInteger(_) => {
            value.to_java_string()
        }
        JavaValue::Double(_) => value.to_java_string(),
        _ => return Err(not_found(value, DATA_SIZE)),
    };
    if text.is_empty() {
        return Ok(None);
    }
    parse_data_size(&text).map(Some).map_err(|root| {
        failed(
            value,
            DATA_SIZE,
            JavaException::new(
                ILLEGAL_ARGUMENT,
                format!("'{text}' is not a valid data size"),
            )
            .caused_by(root),
        )
    })
}

/// `DataSize.parse(text, null)` inside its `try`: the exception it catches.
fn parse_data_size(text: &str) -> Result<i64, JavaException> {
    // `StringUtils.trimAllWhitespace`.
    let trimmed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    // `DataSizeUtils.PATTERN`: `^([+\-]?\d+)([a-zA-Z]{0,2})$`.
    let sign = usize::from(trimmed.starts_with(['+', '-']));
    let digits = trimmed[sign..]
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    let suffix = &trimmed[sign + digits..];
    if digits == 0 || suffix.len() > 2 || !suffix.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err(JavaException::new(
            "java.lang.IllegalStateException",
            format!("'{text}' does not match data size pattern"),
        ));
    }
    let multiple = if suffix.is_empty() {
        1
    } else {
        DATA_UNITS
            .iter()
            .find(|(s, _)| *s == suffix)
            .map(|(_, m)| *m)
            .ok_or_else(|| {
                JavaException::new(
                    ILLEGAL_ARGUMENT,
                    format!("Unknown data unit suffix '{suffix}'"),
                )
            })?
    };
    let amount_text = &trimmed[..sign + digits];
    let amount: i64 = amount_text.parse().map_err(|_| {
        JavaException::new(
            "java.lang.NumberFormatException",
            format!("For input string: \"{amount_text}\""),
        )
    })?;
    amount
        .checked_mul(multiple)
        .ok_or_else(|| JavaException::new("java.lang.ArithmeticException", "long overflow"))
}

/// `StringToCharsetConverter` (`Charset.forName`): the charset's name as given; an empty text
/// is `null` (not bound).
///
/// # Errors
///
/// `IllegalCharsetNameException` for a name the JDK's syntax rejects,
/// `UnsupportedCharsetException` for a legal name no charset of the JDK has; a value that is
/// not text has no converter.
pub fn charset(value: &JavaValue) -> Result<Option<String>, ConversionError> {
    let JavaValue::String(name) = value else {
        return Err(not_found(value, CHARSET));
    };
    if name.is_empty() {
        return Ok(None);
    }
    if !legal_charset_name(name) {
        return Err(failed(
            value,
            CHARSET,
            JavaException::new("java.nio.charset.IllegalCharsetNameException", name.clone()),
        ));
    }
    if !JDK_CHARSETS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name))
    {
        return Err(failed(
            value,
            CHARSET,
            JavaException::new("java.nio.charset.UnsupportedCharsetException", name.clone()),
        ));
    }
    Ok(Some(name.clone()))
}

/// `Charset.checkName`: a letter or digit, then letters, digits, `-`, `+`, `:`, `_` and `.`.
fn legal_charset_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | ':' | '_' | '.'))
}

/// An element of a `List<Character>` as the binder converts it: through the property
/// editors of its `TypeConverterConversionService`, which hold Spring's
/// `CharacterEditor(allowEmpty = true)` for `java.lang.Character` (case
/// `server.listen.006-d`): empty text is `null`, a `\uXXXX` escape is its code unit, and
/// any other text must be one UTF-16 unit.
///
/// # Errors
///
/// Text of another length, or a `\u` escape whose digits are not hexadecimal.
pub fn character(value: &JavaValue, target: &str) -> Result<Option<char>, ConversionError> {
    let text = match value {
        JavaValue::String(t) => t.clone(),
        // `NumberToCharacterConverter`: the number's `char` value; never fails
        JavaValue::Integer(_) | JavaValue::Long(_) => return Ok(Some('\0')),
        _ => return Err(not_found(value, target)),
    };
    let units = text.encode_utf16().count();
    if units == 0 {
        return Ok(None);
    }
    if units == 6 && text.starts_with("\\u") {
        // `CharacterEditor.setAsUnicode`: `Integer.parseInt(hex, 16)`
        let hex = &text[2..];
        let digits = hex.strip_prefix(['+', '-']).unwrap_or(hex);
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_hexdigit()) {
            let code = i32::from_str_radix(hex, 16).unwrap_or(0);
            // `(char) code`: the low 16 bits; a surrogate has no `char` of its own
            #[allow(clippy::cast_sign_loss)]
            let unit = (code as u32) & 0xFFFF;
            return Ok(Some(char::from_u32(unit).unwrap_or('\u{FFFD}')));
        }
        return Err(failed(
            value,
            target,
            JavaException::new(
                "java.lang.NumberFormatException",
                format!("For input string: \"{hex}\" under radix 16"),
            ),
        ));
    }
    if units > 1 {
        return Err(failed(
            value,
            target,
            JavaException::new(
                ILLEGAL_ARGUMENT,
                format!(
                    "String [{text}] with length {units} cannot be converted to char type: neither Unicode nor single character"
                ),
            ),
        ));
    }
    Ok(text.chars().next())
}

/// The names and aliases of the charsets of the JDK 21 runtime HAPI's image runs
/// (`java.base`'s standard and extended charsets), compared ignoring case as
/// `Charset.forName` compares them.
static JDK_CHARSETS: &[&str] = &[
    "US-ASCII",
    "iso-ir-6",
    "ANSI_X3.4-1986",
    "ISO_646.irv:1991",
    "ASCII",
    "ISO646-US",
    "us",
    "IBM367",
    "cp367",
    "csASCII",
    "default",
    "646",
    "iso_646.irv:1983",
    "ANSI_X3.4-1968",
    "ascii7",
    "UTF-8",
    "UTF8",
    "unicode-1-1-utf-8",
    "UTF-16",
    "UTF_16",
    "utf16",
    "unicode",
    "UnicodeBig",
    "UTF-16BE",
    "UTF_16BE",
    "ISO-10646-UCS-2",
    "X-UTF-16BE",
    "UnicodeBigUnmarked",
    "UTF-16LE",
    "UTF_16LE",
    "X-UTF-16LE",
    "UnicodeLittleUnmarked",
    "x-UTF-16LE-BOM",
    "UnicodeLittle",
    "UTF-32",
    "UTF_32",
    "UTF32",
    "UTF-32BE",
    "UTF_32BE",
    "X-UTF-32BE",
    "UTF-32LE",
    "UTF_32LE",
    "X-UTF-32LE",
    "X-UTF-32BE-BOM",
    "UTF_32BE_BOM",
    "UTF-32BE-BOM",
    "X-UTF-32LE-BOM",
    "UTF_32LE_BOM",
    "UTF-32LE-BOM",
    "ISO-8859-1",
    "iso-ir-100",
    "ISO_8859-1",
    "latin1",
    "l1",
    "IBM819",
    "cp819",
    "csISOLatin1",
    "819",
    "IBM-819",
    "ISO8859_1",
    "ISO_8859-1:1987",
    "ISO_8859_1",
    "8859_1",
    "ISO8859-1",
    "ISO-8859-2",
    "ISO8859_2",
    "8859_2",
    "iso-ir-101",
    "ISO_8859-2",
    "ISO_8859-2:1987",
    "ISO8859-2",
    "latin2",
    "l2",
    "ibm912",
    "ibm-912",
    "cp912",
    "912",
    "csISOLatin2",
    "ISO-8859-3",
    "ISO8859_3",
    "8859_3",
    "ISO_8859-3:1988",
    "iso-ir-109",
    "ISO_8859-3",
    "ISO8859-3",
    "latin3",
    "l3",
    "ibm913",
    "ibm-913",
    "cp913",
    "913",
    "csISOLatin3",
    "ISO-8859-4",
    "ISO8859_4",
    "8859_4",
    "iso-ir-110",
    "ISO_8859-4",
    "ISO_8859-4:1988",
    "ISO8859-4",
    "latin4",
    "l4",
    "ibm914",
    "ibm-914",
    "cp914",
    "914",
    "csISOLatin4",
    "ISO-8859-5",
    "ISO8859_5",
    "8859_5",
    "iso-ir-144",
    "ISO_8859-5",
    "ISO_8859-5:1988",
    "ISO8859-5",
    "cyrillic",
    "ibm915",
    "ibm-915",
    "cp915",
    "915",
    "csISOLatinCyrillic",
    "ISO-8859-6",
    "ISO8859_6",
    "8859_6",
    "iso-ir-127",
    "ISO_8859-6",
    "ISO_8859-6:1987",
    "ISO8859-6",
    "ECMA-114",
    "ASMO-708",
    "arabic",
    "ibm1089",
    "ibm-1089",
    "cp1089",
    "1089",
    "csISOLatinArabic",
    "ISO-8859-7",
    "ISO8859_7",
    "8859_7",
    "iso-ir-126",
    "ISO_8859-7",
    "ISO_8859-7:1987",
    "ELOT_928",
    "ECMA-118",
    "greek",
    "greek8",
    "csISOLatinGreek",
    "sun_eu_greek",
    "ibm813",
    "ibm-813",
    "813",
    "cp813",
    "iso8859-7",
    "ISO-8859-8",
    "ISO8859_8",
    "8859_8",
    "iso-ir-138",
    "ISO_8859-8",
    "ISO_8859-8:1988",
    "ISO8859-8",
    "cp916",
    "916",
    "ibm916",
    "ibm-916",
    "hebrew",
    "csISOLatinHebrew",
    "ISO-8859-9",
    "ISO8859_9",
    "8859_9",
    "iso-ir-148",
    "ISO_8859-9",
    "ISO_8859-9:1989",
    "ISO8859-9",
    "latin5",
    "l5",
    "ibm920",
    "ibm-920",
    "920",
    "cp920",
    "csISOLatin5",
    "ISO-8859-11",
    "iso-8859-11",
    "iso8859_11",
    "ISO-8859-13",
    "iso8859_13",
    "8859_13",
    "iso_8859-13",
    "ISO8859-13",
    "ISO-8859-15",
    "ISO_8859-15",
    "Latin-9",
    "csISO885915",
    "8859_15",
    "ISO-8859-15",
    "IBM923",
    "IBM-923",
    "cp923",
    "923",
    "LATIN0",
    "csISOlatin0",
    "csISOlatin9",
    "ISO8859_15_FDIS",
    "ISO8859-15",
    "ISO8859_15",
    "ISO-8859-16",
    "iso-ir-226",
    "ISO_8859-16:2001",
    "ISO_8859-16",
    "ISO8859_16",
    "latin10",
    "l10",
    "csISO885916",
    "KOI8-R",
    "koi8_r",
    "koi8",
    "cskoi8r",
    "KOI8-U",
    "koi8_u",
    "windows-1250",
    "cp1250",
    "cp5346",
    "windows-1251",
    "cp1251",
    "cp5347",
    "ansi-1251",
    "windows-1252",
    "cp1252",
    "cp5348",
    "ibm-1252",
    "ibm1252",
    "windows-1253",
    "cp1253",
    "cp5349",
    "windows-1254",
    "cp1254",
    "cp5350",
    "windows-1255",
    "cp1255",
    "windows-1256",
    "cp1256",
    "windows-1257",
    "cp1257",
    "cp5353",
    "windows-1258",
    "cp1258",
    "IBM437",
    "cp437",
    "ibm437",
    "ibm-437",
    "437",
    "cspc8codepage437",
    "windows-437",
    "x-IBM737",
    "cp737",
    "ibm737",
    "ibm-737",
    "737",
    "IBM775",
    "cp775",
    "ibm775",
    "ibm-775",
    "775",
    "IBM850",
    "cp850",
    "ibm-850",
    "ibm850",
    "850",
    "cspc850multilingual",
    "IBM852",
    "cp852",
    "ibm852",
    "ibm-852",
    "852",
    "csPCp852",
    "IBM855",
    "cp855",
    "ibm-855",
    "ibm855",
    "855",
    "cspcp855",
    "IBM857",
    "cp857",
    "ibm857",
    "ibm-857",
    "857",
    "csIBM857",
    "IBM00858",
    "cp858",
    "ccsid00858",
    "cp00858",
    "858",
    "PC-Multilingual-850+euro",
    "ibm858",
    "ibm-858",
    "IBM862",
    "cp862",
    "ibm862",
    "ibm-862",
    "862",
    "csIBM862",
    "cspc862latinhebrew",
    "IBM866",
    "cp866",
    "ibm-866",
    "ibm866",
    "866",
    "csIBM866",
    "x-IBM874",
    "cp874",
    "ibm874",
    "ibm-874",
    "874",
    "Big5",
    "csBig5",
    "Big5-HKSCS",
    "Big5_HKSCS",
    "big5hk",
    "big5-hkscs",
    "big5hkscs",
    "GBK",
    "CP936",
    "windows-936",
    "GB2312",
    "gb2312",
    "euc-cn",
    "x-EUC-CN",
    "euccn",
    "EUC_CN",
    "gb2312-80",
    "gb2312-1980",
    "GB18030",
    "gb18030-2022",
    "EUC-JP",
    "csEUCPkdFmtjapanese",
    "x-euc-jp",
    "eucjis",
    "Extended_UNIX_Code_Packed_Format_for_Japanese",
    "euc_jp",
    "eucjp",
    "x-eucjp",
    "EUC-KR",
    "ksc5601-1987",
    "csEUCKR",
    "ksc5601_1987",
    "ksc5601",
    "5601",
    "euc_kr",
    "ksc_5601",
    "ks_c_5601-1987",
    "euckr",
    "Shift_JIS",
    "shift_jis",
    "x-sjis",
    "sjis",
    "shift-jis",
    "ms_kanji",
    "csShiftJIS",
    "windows-31j",
    "MS932",
    "windows-932",
    "csWindows31J",
    "ISO-2022-JP",
    "csjisencoding",
    "iso2022jp",
    "jis",
    "jis_encoding",
    "csISO2022JP",
    "ISO-2022-JP-2",
    "csISO2022JP2",
    "iso2022jp2",
    "ISO-2022-KR",
    "ISO2022KR",
    "csISO2022KR",
    "x-windows-949",
    "MS949",
    "windows949",
    "windows-949",
    "x-windows-950",
    "MS950",
    "windows-950",
    "TIS-620",
    "tis620",
    "tis620.2533",
    "x-JIS0208",
    "x-MS932_0213",
    "x-SJIS_0213",
    "x-euc-jp-linux",
    "x-eucJP-Open",
    "x-iso-8859-11",
    "x-Johab",
    "x-mswin-936",
    "x-windows-874",
    "x-UTF-32BE-BOM",
    "x-UTF-32LE-BOM",
    "x-COMPOUND_TEXT",
    "x-IBM1006",
    "x-IBM1025",
    "x-IBM1046",
    "x-IBM1097",
    "x-IBM1098",
    "x-IBM1112",
    "x-IBM1122",
    "x-IBM1123",
    "x-IBM1124",
    "x-IBM1129",
    "x-IBM1166",
    "x-IBM1364",
    "x-IBM1381",
    "x-IBM1383",
    "x-IBM29626C",
    "x-IBM300",
    "x-IBM33722",
    "x-IBM834",
    "x-IBM856",
    "x-IBM875",
    "x-IBM921",
    "x-IBM922",
    "x-IBM930",
    "x-IBM933",
    "x-IBM935",
    "x-IBM937",
    "x-IBM939",
    "x-IBM942",
    "x-IBM942C",
    "x-IBM943",
    "x-IBM943C",
    "x-IBM948",
    "x-IBM949",
    "x-IBM949C",
    "x-IBM950",
    "x-IBM964",
    "x-IBM970",
    "x-ISCII91",
    "x-ISO-2022-CN-CNS",
    "x-ISO-2022-CN-GB",
    "x-MacArabic",
    "x-MacCentralEurope",
    "x-MacCroatian",
    "x-MacCyrillic",
    "x-MacDingbat",
    "x-MacGreek",
    "x-MacHebrew",
    "x-MacIceland",
    "x-MacRoman",
    "x-MacRomania",
    "x-MacSymbol",
    "x-MacThai",
    "x-MacTurkish",
    "x-MacUkraine",
    "x-PCK",
    "x-euc-jp-linux",
    "x-EUC-TW",
    "x-Big5-HKSCS-2001",
    "x-Big5-Solaris",
    "IBM037",
    "IBM1026",
    "IBM1047",
    "IBM273",
    "IBM277",
    "IBM278",
    "IBM280",
    "IBM284",
    "IBM285",
    "IBM290",
    "IBM297",
    "IBM420",
    "IBM424",
    "IBM500",
    "IBM860",
    "IBM861",
    "IBM863",
    "IBM864",
    "IBM865",
    "IBM868",
    "IBM869",
    "IBM870",
    "IBM871",
    "IBM918",
    "IBM01140",
    "IBM01141",
    "IBM01142",
    "IBM01143",
    "IBM01144",
    "IBM01145",
    "IBM01146",
    "IBM01147",
    "IBM01148",
    "IBM01149",
    "JIS_X0201",
    "JIS_X0212-1990",
    "CESU-8",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> JavaValue {
        JavaValue::String(t.to_owned())
    }

    // covers: server.start.006
    #[test]
    fn data_sizes_convert_as_data_size_parse() {
        assert_eq!(data_size(&s("8KB")).unwrap(), Some(8192));
        assert_eq!(data_size(&s(" 8 KB ")).unwrap(), Some(8192));
        assert_eq!(data_size(&s("512")).unwrap(), Some(512));
        assert_eq!(data_size(&JavaValue::Integer(2)).unwrap(), Some(2));
        assert_eq!(data_size(&s("")).unwrap(), None);
        let e = data_size(&s("8XB")).unwrap_err();
        assert_eq!(
            e.reason(),
            "failed to convert java.lang.String to org.springframework.util.unit.DataSize (caused by java.lang.IllegalArgumentException: Unknown data unit suffix 'XB')"
        );
        let e = data_size(&s("abc")).unwrap_err();
        assert_eq!(
            e.reason(),
            "failed to convert java.lang.String to org.springframework.util.unit.DataSize (caused by java.lang.IllegalStateException: 'abc' does not match data size pattern)"
        );
    }

    // covers: server.start.004
    #[test]
    fn addresses_convert_as_inet_address_get_by_name() {
        assert_eq!(
            inet_address(&s("127.0.0.1")).unwrap(),
            Some("127.0.0.1".parse().unwrap())
        );
        assert_eq!(
            inet_address(&s("::1")).unwrap(),
            Some("::1".parse().unwrap())
        );
        assert_eq!(inet_address(&s("  ")).unwrap(), None);
        let e = inet_address(&s("not a host")).unwrap_err();
        assert_eq!(
            e.reason(),
            "failed to convert java.lang.String to java.net.InetAddress (caused by java.net.UnknownHostException: not a host: Name or service not known)"
        );
    }

    // covers: server.start.006
    #[test]
    fn charsets_and_characters_convert_as_the_jdk() {
        assert_eq!(
            charset(&s("iso-8859-1")).unwrap().as_deref(),
            Some("iso-8859-1")
        );
        assert!(charset(&s("no-such-charset")).is_err());
        assert!(charset(&s("bad name")).is_err());
        assert_eq!(character(&s("|"), CHARACTER).unwrap(), Some('|'));
        assert!(character(&s("ab"), CHARACTER).is_err());
    }
}
