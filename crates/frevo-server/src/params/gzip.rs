// The outcomes of `java.util.zip.GZIPInputStream`, which
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/servlet/ServletRequestDetails.java
// (`getByteStreamRequestContents`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae reads a
// `Content-Encoding: gzip` body through, reproduced from RFC 1952 and the stream's documented
// and recorded behaviour. No JDK code is translated.

//! Gunzipping a request body as HAPI's `GZIPInputStream` does (server.params.006).
//!
//! `Err` carries the message of the `IOException` the JVM's stream throws, `"null"` for one
//! without a message: HAPI-0308 quotes it.

use flate2::{Crc, Decompress, FlushDecompress, Status};

/// The message of an `EOFException` thrown without one.
const NO_MESSAGE: &str = "null";

/// A position in the input, reading the header and trailer fields as the JVM's stream does.
struct Input<'a> {
    data: &'a [u8],
    at: usize,
}

impl Input<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.data.get(self.at).ok_or(NO_MESSAGE)?;
        self.at += 1;
        Ok(b)
    }

    fn u16_le(&mut self) -> Result<u16, String> {
        let lo = self.byte()?;
        let hi = self.byte()?;
        Ok(u16::from_le_bytes([lo, hi]))
    }

    fn u32_le(&mut self) -> Result<u32, String> {
        let lo = self.u16_le()?;
        let hi = self.u16_le()?;
        Ok(u32::from(lo) | (u32::from(hi) << 16))
    }
}

const FHCRC: u8 = 2;
const FEXTRA: u8 = 4;
const FNAME: u8 = 8;
const FCOMMENT: u8 = 16;

/// One member header (RFC 1952 section 2.3), checked in the JVM's order: magic, method, the
/// optional fields, the header CRC.
fn header(input: &mut Input<'_>) -> Result<(), String> {
    let start = input.at;
    if input.u16_le()? != 0x8b1f {
        return Err("Not in GZIP format".to_owned());
    }
    if input.byte()? != 8 {
        return Err("Unsupported compression method".to_owned());
    }
    let flags = input.byte()?;
    for _ in 0..6 {
        input.byte()?;
    }
    if flags & FEXTRA != 0 {
        let len = input.u16_le()?;
        for _ in 0..len {
            input.byte()?;
        }
    }
    for flag in [FNAME, FCOMMENT] {
        if flags & flag != 0 {
            while input.byte()? != 0 {}
        }
    }
    if flags & FHCRC != 0 {
        let mut crc = Crc::new();
        crc.update(&input.data[start..input.at]);
        let want = u16::try_from(crc.sum() & 0xffff).unwrap_or_default();
        if input.u16_le()? != want {
            return Err("Corrupt GZIP header".to_owned());
        }
    }
    Ok(())
}

/// The decompressed bytes of a gzip stream of one or more members. After a member, bytes
/// that do not begin a valid member are ignored, as the JVM's stream ignores them.
pub fn gunzip(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut input = Input { data, at: 0 };
    let mut out = Vec::new();
    header(&mut input)?;
    loop {
        let member_start = out.len();
        let mut inflate = Decompress::new(false);
        loop {
            if out.capacity() - out.len() < 4096 {
                out.reserve(data.len().max(4096) * 2);
            }
            let before_in = inflate.total_in();
            let before_out = inflate.total_out();
            let status = inflate
                .decompress_vec(&data[input.at..], &mut out, FlushDecompress::None)
                .map_err(|e| e.to_string())?;
            let used = usize::try_from(inflate.total_in() - before_in).unwrap_or(usize::MAX);
            input.at += used;
            if status == Status::StreamEnd {
                break;
            }
            let progressed = used > 0 || inflate.total_out() > before_out;
            if input.at >= data.len() && !progressed {
                return Err("Unexpected end of ZLIB input stream".to_owned());
            }
            if !progressed && out.capacity() > out.len() {
                return Err("Unexpected end of ZLIB input stream".to_owned());
            }
        }
        let mut crc = Crc::new();
        crc.update(&out[member_start..]);
        let size = (out.len() - member_start) as u64 & 0xffff_ffff;
        if input.u32_le()? != crc.sum() || u64::from(input.u32_le()?) != size {
            return Err("Corrupt GZIP trailer".to_owned());
        }
        if input.at >= data.len() {
            return Ok(out);
        }
        let mut next = Input { data, at: input.at };
        if header(&mut next).is_err() {
            return Ok(out);
        }
        input = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write as _;

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    // covers: server.params.006
    #[test]
    fn gzip_bodies_decompress_and_other_bytes_fail_as_the_jvm_does() {
        assert_eq!(gunzip(&gz(b"b=2&a=3")).unwrap(), b"b=2&a=3");
        assert_eq!(gunzip(b"b=2&a=3").unwrap_err(), "Not in GZIP format");
        assert_eq!(gunzip(b"x").unwrap_err(), "null");
        assert_eq!(
            gunzip(&[0x1f, 0x8b, 7, 0, 0, 0, 0, 0, 0, 0]).unwrap_err(),
            "Unsupported compression method"
        );
        let whole = gz(b"hello world");
        assert_eq!(
            gunzip(&whole[..12]).unwrap_err(),
            "Unexpected end of ZLIB input stream"
        );
        assert_eq!(gunzip(&whole[..whole.len() - 2]).unwrap_err(), "null");
        let mut bad = whole.clone();
        let at = bad.len() - 8;
        bad[at] ^= 1;
        assert_eq!(gunzip(&bad).unwrap_err(), "Corrupt GZIP trailer");
        // concatenated members, then ignored trailing bytes
        let mut two = gz(b"ab");
        two.extend(gz(b"cd"));
        two.extend(b"garbage");
        assert_eq!(gunzip(&two).unwrap(), b"abcd");
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        assert_eq!(gunzip(&gz(&big)).unwrap(), big);
    }
}
