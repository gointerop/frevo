//! The wire-level client and normalisation of the server oracles (add-server-skeleton,
//! design.md section 9), the Rust side of `harness/wire.py` and `harness/normalize.py`
//! (`WireNormalizer`). A change to either Python file is a change here.

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::OnceLock;
use std::time::Duration;

/// The `Host` both sides receive unless a request sets its own, so both derive the base
/// `http://localhost:8080/fhir` whatever port the server under test listens on.
pub const DEFAULT_HOST: &str = "localhost:8080";
pub const BASE: &str = "http://localhost:8080/fhir";

// ---------------------------------------------------------------------------------------
// base64 (no dependency for 40 lines)
// ---------------------------------------------------------------------------------------

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64decode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        if c == b'=' || c == b'\n' || c == b'\r' {
            continue;
        }
        let v = B64.iter().position(|&b| b == c).expect("base64 digit") as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------
// the client
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct WireResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// The body as framed on the wire (after de-chunking).
    pub body: Vec<u8>,
    pub error: Option<String>,
}

impl WireResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The body as compared: decompressed when `Content-Encoding: gzip` (server.negotiate.014).
    pub fn compared_body(&self) -> Vec<u8> {
        if self
            .header("content-encoding")
            .map(|v| v.trim().eq_ignore_ascii_case("gzip"))
            .unwrap_or(false)
            && !self.body.is_empty()
        {
            let mut out = Vec::new();
            match GzDecoder::new(&self.body[..]).read_to_end(&mut out) {
                Ok(_) => return out,
                Err(e) => return format!("<not gzip: {e}>").into_bytes(),
            }
        }
        self.body.clone()
    }
}

/// The request bytes `harness/wire.py` `build` sends for a recorded request.
pub fn build(req: &Value) -> Vec<u8> {
    if let Some(raw) = req.get("raw").and_then(Value::as_str) {
        return b64decode(raw);
    }
    let method = req.get("method").and_then(Value::as_str).unwrap_or("GET");
    let target = req.get("target").and_then(Value::as_str).unwrap_or("/");
    let version = req
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("HTTP/1.1");
    let mut headers: Vec<(String, String)> = req
        .get("headers")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|h| {
                    (
                        h[0].as_str().unwrap().to_string(),
                        h[1].as_str().unwrap().to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let has_body = req.get("body").is_some() || req.get("body_b64").is_some();
    let mut body: Vec<u8> = if let Some(b) = req.get("body_b64").and_then(Value::as_str) {
        b64decode(b)
    } else if let Some(b) = req.get("body").and_then(Value::as_str) {
        b.as_bytes().to_vec()
    } else {
        Vec::new()
    };
    if req.get("gzip_body").and_then(Value::as_bool) == Some(true) {
        let mut e = GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&body).unwrap();
        body = e.finish().unwrap();
    }
    let names: Vec<String> = headers
        .iter()
        .map(|(n, _)| n.to_ascii_lowercase())
        .collect();
    if !names.iter().any(|n| n == "host")
        && req.get("no_host").and_then(Value::as_bool) != Some(true)
    {
        headers.insert(0, ("Host".into(), DEFAULT_HOST.into()));
    }
    if (has_body || !body.is_empty())
        && !names
            .iter()
            .any(|n| n == "content-length" || n == "transfer-encoding")
    {
        headers.push(("Content-Length".into(), body.len().to_string()));
    }
    let mut out = format!("{method} {target} {version}\r\n").into_bytes();
    for (n, v) in headers {
        out.extend(n.bytes());
        out.extend(b": ");
        // header values are sent as ISO-8859-1, as wire.py sends them
        out.extend(v.chars().map(|c| c as u32 as u8));
        out.extend(b"\r\n");
    }
    out.extend(b"\r\n");
    out.extend(body);
    out
}

struct Reader {
    s: TcpStream,
    buf: Vec<u8>,
    eof: bool,
}

impl Reader {
    fn fill(&mut self) -> std::io::Result<bool> {
        if self.eof {
            return Ok(false);
        }
        let mut chunk = [0u8; 65536];
        let n = self.s.read(&mut chunk)?;
        if n == 0 {
            self.eof = true;
            return Ok(false);
        }
        self.buf.extend_from_slice(&chunk[..n]);
        Ok(true)
    }
    fn line(&mut self) -> std::io::Result<Vec<u8>> {
        loop {
            if let Some(i) = self.buf.windows(2).position(|w| w == b"\r\n") {
                let l = self.buf[..i].to_vec();
                self.buf.drain(..i + 2);
                return Ok(l);
            }
            if !self.fill()? {
                return Err(std::io::Error::other("connection closed inside a line"));
            }
        }
    }
    fn exactly(&mut self, n: usize) -> std::io::Result<Vec<u8>> {
        while self.buf.len() < n {
            if !self.fill()? {
                return Err(std::io::Error::other(format!(
                    "connection closed after {} of {n} body bytes",
                    self.buf.len()
                )));
            }
        }
        Ok(self.buf.drain(..n).collect())
    }
    fn rest(&mut self) -> std::io::Result<Vec<u8>> {
        while self.fill()? {}
        Ok(std::mem::take(&mut self.buf))
    }
}

pub fn read_response(s: TcpStream, method: &str) -> std::io::Result<WireResponse> {
    let mut r = Reader {
        s,
        buf: Vec::new(),
        eof: false,
    };
    let (status, headers) = loop {
        let sl = String::from_utf8_lossy(&r.line()?).into_owned();
        let mut parts = sl.splitn(3, ' ');
        let _version = parts.next();
        let status: u16 = parts
            .next()
            .and_then(|c| c.parse().ok())
            .ok_or_else(|| std::io::Error::other(format!("bad status line {sl:?}")))?;
        let mut headers = Vec::new();
        loop {
            let l = r.line()?;
            if l.is_empty() {
                break;
            }
            let text: String = l.iter().map(|&b| b as char).collect();
            let (n, v) = text.split_once(':').unwrap_or((&text, ""));
            headers.push((n.to_string(), v.trim_matches([' ', '\t']).to_string()));
        }
        if (100..200).contains(&status) && status != 101 {
            continue;
        }
        break (status, headers);
    };
    let get = |name: &str| {
        headers
            .iter()
            .find(|(n, _): &&(String, String)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    };
    let body = if method.eq_ignore_ascii_case("HEAD")
        || status == 204
        || status == 304
        || (100..200).contains(&status)
    {
        Vec::new()
    } else if get("transfer-encoding")
        .map(|v| v.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false)
    {
        let mut body = Vec::new();
        loop {
            let l = r.line()?;
            let size_text = String::from_utf8_lossy(&l);
            let size = usize::from_str_radix(size_text.split(';').next().unwrap().trim(), 16)
                .map_err(|e| std::io::Error::other(format!("chunk size {size_text:?}: {e}")))?;
            if size == 0 {
                while !r.line()?.is_empty() {}
                break;
            }
            body.extend(r.exactly(size)?);
            r.line()?;
        }
        body
    } else if let Some(cl) = get("content-length") {
        r.exactly(cl.trim().parse().unwrap_or(0))?
    } else {
        r.rest()?
    };
    Ok(WireResponse {
        status,
        headers,
        body,
        error: None,
    })
}

/// Sends a recorded request to `127.0.0.1:port` and reads the answer, never following a
/// redirect (server.oracle.005).
pub fn send(port: u16, req: &Value) -> WireResponse {
    let data = build(req);
    let method = if req.get("raw").is_some() {
        String::from_utf8_lossy(data.split(|&b| b == b' ').next().unwrap_or(b"GET")).into_owned()
    } else {
        req.get("method")
            .and_then(Value::as_str)
            .unwrap_or("GET")
            .to_string()
    };
    let attempt = || -> std::io::Result<WireResponse> {
        let s = TcpStream::connect(("127.0.0.1", port))?;
        s.set_read_timeout(Some(Duration::from_secs(30)))?;
        (&s).write_all(&data)?;
        read_response(s, &method)
    };
    attempt().unwrap_or_else(|e| WireResponse {
        status: 0,
        headers: Vec::new(),
        body: Vec::new(),
        error: Some(format!("{e}")),
    })
}

/// A recorded answer (`harness/server-probe/run.py` and `config-roundtrip/run.py` form).
/// Unpacks, in place, the long bodies a record stores gzip-compressed and base64-encoded
/// (`<field>_gz_b64` for `body` and `body_gunzipped`; `harness/recordio.py`).
pub fn unpack(v: &mut Value) {
    match v {
        Value::Object(m) => {
            for k in ["body", "body_gunzipped"] {
                let packed = format!("{k}_gz_b64");
                if let Some(Value::String(b)) = m.remove(&packed) {
                    let mut text = String::new();
                    GzDecoder::new(&b64decode(&b)[..])
                        .read_to_string(&mut text)
                        .unwrap_or_else(|e| panic!("{packed}: {e}"));
                    m.insert(k.to_string(), Value::String(text));
                }
            }
            for x in m.values_mut() {
                unpack(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(unpack),
        _ => {}
    }
}

pub fn recorded(resp: &Value) -> WireResponse {
    let headers = resp["headers"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|h| {
                    (
                        h[0].as_str().unwrap().to_string(),
                        h[1].as_str().unwrap().to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let body = if let Some(t) = resp.get("body").and_then(Value::as_str) {
        t.as_bytes().to_vec()
    } else if let Some(b) = resp.get("body_b64").and_then(Value::as_str) {
        b64decode(b)
    } else {
        Vec::new()
    };
    WireResponse {
        status: resp["status"].as_u64().unwrap_or(0) as u16,
        headers,
        body,
        error: resp
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

// ---------------------------------------------------------------------------------------
// normalisation (harness/normalize.py, WireNormalizer)
// ---------------------------------------------------------------------------------------

pub const WIRE_RULES: [&str; 15] = [
    "request_id_generated",
    "date_header",
    "framing_headers",
    "powered_by_dev0040",
    "spring_error_timestamp",
    "header_name_case",
    "content_location_capability",
    "headers_only",
    "base_url",
    "capability_id",
    "capability_date",
    "identity_dev0040",
    "format_dev0039",
    "highlighter_page",
    "java_identity_hash",
];

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

macro_rules! rx {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        re(&R, $p)
    }};
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Hapi,
    Frevo,
}

pub struct Normalizer {
    rules: Vec<String>,
    base: Option<String>,
    side: Side,
    uuids: BTreeMap<String, String>,
}

impl Normalizer {
    pub fn new(rules: &[String], base: Option<&str>, side: Side) -> Self {
        for r in rules {
            assert!(
                WIRE_RULES.contains(&r.as_str()),
                "unknown wire normalisation rule {r}"
            );
        }
        Normalizer {
            rules: rules.to_vec(),
            base: base.map(|b| b.trim_end_matches('/').to_string()),
            side,
            uuids: BTreeMap::new(),
        }
    }

    fn has(&self, r: &str) -> bool {
        self.rules.iter().any(|x| x == r)
    }

    fn uuid(&mut self, u: &str) -> String {
        if !rx!(r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
            .is_match(u)
        {
            return format!("<invalid-uuid:{u}>");
        }
        let n = self.uuids.len();
        self.uuids
            .entry(u.to_string())
            .or_insert_with(|| format!("<uuid:{n}>"))
            .clone()
    }

    fn uuids_in(&mut self, s: &str) -> String {
        let pat =
            rx!(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}");
        let mut out = String::new();
        let mut last = 0;
        for m in pat.find_iter(s) {
            out.push_str(&s[last..m.start()]);
            out.push_str(&self.uuid(m.as_str()));
            last = m.end();
        }
        out.push_str(&s[last..]);
        out
    }

    /// One answer in compared form: `{status, headers, body, access_log?}`.
    pub fn exchange(
        &mut self,
        resp: &WireResponse,
        access: &[String],
        masks: &[String],
        compare_access_log: bool,
    ) -> Value {
        if resp.error.is_some() {
            // nothing answered (no listener, connection refused or reset): compared as such
            return json!({ "transport_error": true });
        }
        let body = resp.compared_body();
        let mut text = Some(String::from_utf8_lossy(&body).into_owned());
        let body_id = text
            .as_deref()
            .and_then(|t| serde_json::from_str::<Value>(t).ok())
            .filter(|d| d["resourceType"] == "CapabilityStatement")
            .and_then(|d| d["id"].as_str().map(str::to_string));
        let mut headers: Vec<(String, String)> = Vec::new();
        for (name, value) in &resp.headers {
            let lname = name.to_ascii_lowercase();
            let mut value = value.clone();
            if self.has("framing_headers")
                && matches!(
                    lname.as_str(),
                    "content-length" | "transfer-encoding" | "connection" | "keep-alive"
                )
            {
                continue;
            }
            if lname == "x-request-id" && self.has("request_id_generated") {
                value = if rx!(r"^[A-Za-z0-9]{16}$").is_match(&value) {
                    "<generated>".into()
                } else {
                    format!("<invalid-request-id:{value}>")
                };
            } else if lname == "date" && self.has("date_header") {
                value = if rx!(r"^(Mon|Tue|Wed|Thu|Fri|Sat|Sun), \d\d (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) \d{4} \d\d:\d\d:\d\d GMT$").is_match(&value) {
                    "<date>".into()
                } else {
                    format!("<invalid-date:{value}>")
                };
            } else if lname == "x-powered-by" && self.has("powered_by_dev0040") {
                if let Some(c) =
                    rx!(r"^(HAPI FHIR 8\.12\.0|Frevo \S+)( REST Server .*)$").captures(&value)
                {
                    value = format!("<server>{}", &c[2]);
                }
            } else if lname == "content-location" || lname == "location" {
                if let Some(b) = &self.base {
                    if let Some(rest) = value.strip_prefix(b.as_str()) {
                        value = format!("<base>{rest}");
                    }
                }
                if lname == "content-location" && self.has("content_location_capability") {
                    let suffix = body_id
                        .as_ref()
                        .map(|id| format!("/CapabilityStatement/{id}"));
                    if let (Some(id), Some(suffix)) = (&body_id, &suffix)
                        && value.ends_with(suffix.as_str())
                    {
                        value = format!("{}<id>", &value[..value.len() - id.len()]);
                    } else if body.is_empty() {
                        // no body (HEAD): no id to agree with; the UUID's form is checked
                        value = rx!(r"/CapabilityStatement/[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
                            .replace(&value, "/CapabilityStatement/<id>")
                            .into_owned();
                    }
                }
                if self.has("capability_id") {
                    value = self.uuids_in(&value);
                }
            }
            let shown = if self.has("header_name_case") {
                lname
            } else {
                name.clone()
            };
            headers.push((shown, value));
        }
        headers.sort_by_key(|(n, _)| n.to_ascii_lowercase());
        if self.has("headers_only") {
            text = None;
        }
        if let Some(t) = text.as_mut() {
            if self.has("spring_error_timestamp") {
                *t = rx!(r#"("timestamp":)(\d{10,})"#)
                    .replace_all(t, "${1}<timestamp>")
                    .into_owned();
                // gate tester off: Jackson's ISO-8601 form of the same java.util.Date
                // (server.params.005-l, -m); the quotes stay, so the member's type is compared
                *t = rx!(r#"("timestamp":")\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}\+00:00(")"#)
                    .replace_all(t, "${1}<timestamp>${2}")
                    .into_owned();
                *t = rx!(r"(Mon|Tue|Wed|Thu|Fri|Sat|Sun) (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) \d\d \d\d:\d\d:\d\d [A-Z]{2,5} \d{4}")
                    .replace_all(t, "<timestamp>")
                    .into_owned();
            }
            if self.has("base_url") {
                if let Some(b) = &self.base {
                    *t = t.replace(b.as_str(), "<base>");
                }
            }
            if self.has("capability_id") {
                *t = self.uuids_in(t);
            }
            if self.has("capability_date") {
                *t = rx!(r#"("date"\s*:\s*")(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{3})?(?:Z|[+-]\d\d:\d\d))(")"#)
                    .replace(t, "${1}<date>${3}")
                    .into_owned();
            }
            if self.has("identity_dev0040") {
                *t = identity_dev0040(t);
            }
            if self.has("java_identity_hash") {
                *t = rx!(r"(\[Ljava\.lang\.String;@)[0-9a-f]{1,8}\b")
                    .replace_all(t, "${1}<hash>")
                    .into_owned();
            }
            if self.has("format_dev0039") && self.side == Side::Hapi {
                *t = format_dev0039(t);
            }
            if self.has("highlighter_page") {
                *t = rx!(r"((?:Response generated in|in approximately) )\d+(ms[.<])")
                    .replace_all(t, "${1}<n>${2}")
                    .into_owned();
                *t = rx!(
                    r#"(X-Request-ID: </span><span class="headerValue">)[A-Za-z0-9]{16}(</span>)"#
                )
                .replace_all(t, "${1}<generated>${2}")
                .into_owned();
            }
        }
        let mut out = json!({
            "status": resp.status,
            "headers": headers.iter().map(|(n, v)| json!([n, v])).collect::<Vec<_>>(),
            "body": text,
        });
        if compare_access_log {
            out["access_log"] = Value::Array(
                access
                    .iter()
                    .map(|l| Value::String(mask_access_line(l, masks)))
                    .collect(),
            );
        }
        out
    }
}

fn identity_dev0040(t: &str) -> String {
    let mut t = t
        .replace("\"HAPI FHIR R4 Server\"", "\"<name> R4 Server\"")
        .replace(">HAPI FHIR Server<", "><name><")
        .replace("\"HAPI FHIR Server\"", "\"<name>\"")
        .replace("\"version\":\"8.12.0\"", "\"version\":\"<version>\"")
        .replace("\"version\": \"8.12.0\"", "\"version\": \"<version>\"");
    t = t
        .replace("\"Frevo R4 Server\"", "\"<name> R4 Server\"")
        .replace(">Frevo<", "><name><")
        .replace("\"Frevo\"", "\"<name>\"");
    rx!(r#"("software"\s*:\s*\{\s*"name"\s*:\s*"<name>",\s*"version"\s*:\s*")[^"]*(")"#)
        .replace_all(&t, "${1}<version>${2}")
        .into_owned()
}

fn format_dev0039(t: &str) -> String {
    rx!(r#"("format"\s*:\s*)\[([^\]]*)\]"#)
        .replacen(t, 1, |c: &regex::Captures<'_>| {
            let inner = &c[2];
            let keep: Vec<String> = rx!(r#""([^"]*)""#)
                .captures_iter(inner)
                .map(|m| m[1].to_string())
                .filter(|i| i == "application/fhir+json" || i == "json")
                .map(|i| format!("\"{i}\""))
                .collect();
            if inner.starts_with(' ') {
                format!("{}[ {} ]", &c[1], keep.join(", "))
            } else {
                format!("{}[{}]", &c[1], keep.join(","))
            }
        })
        .into_owned()
}

/// The console line layout of config.error.011 (`run.py` `LOG_LINE`).
pub fn access_line_re() -> &'static Regex {
    rx!(
        r"^(?P<ts>\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}(?:Z|[+-]\d\d:\d\d))\s+(?P<level>[A-Z]+) (?P<pid>\d*) --- (?P<app>(?:\[[^\]]*\] )*)\[(?P<thread>[^\]]*)\] (?P<logger>.{40}) : (?P<msg>.*)$"
    )
}

/// The access logger's lines among standard output lines (server.oracle.004).
pub fn access_lines(lines: &[String], logger: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|l| {
            access_line_re()
                .captures(l)
                .map(|c| c["logger"].trim() == logger)
                .unwrap_or(false)
        })
        .cloned()
        .collect()
}

pub fn mask_access_line(line: &str, masks: &[String]) -> String {
    let Some(c) = access_line_re().captures(line) else {
        return line.to_string();
    };
    let mut msg = c["msg"].to_string();
    for m in masks {
        // the Python masks use look-around, which the regex crate lacks: `(?<=T\[)\d+(?=\])`
        // is rewritten as a capture of the surrounding text.
        if let Some(rest) = m.strip_prefix("(?<=") {
            let (before, after) = rest.split_once(')').unwrap();
            let (mid, tail) = after.split_once("(?=").unwrap();
            let tail = tail.trim_end_matches(')');
            let r = Regex::new(&format!("({before}){mid}({tail})")).unwrap();
            msg = r.replace_all(&msg, "${1}<masked>${2}").into_owned();
        } else {
            msg = Regex::new(m)
                .unwrap()
                .replace_all(&msg, "<masked>")
                .into_owned();
        }
    }
    let pid = if c["pid"].is_empty() { "" } else { "<pid>" };
    format!(
        "<ts> {:>5} {pid} --- {}[<thread>] {} : {msg}",
        &c["level"], &c["app"], &c["logger"]
    )
}
