//! The HTTP server workloads of `design.md` section 10 in `openspec/changes/add-server-skeleton/`:
//! `metadata` and `unknown-type` of `bench/workloads.yaml` (server.perf.001, .002), measured
//! against the `frevo` binary in its own process.
//!
//! ```text
//! cargo bench -p frevo-server --bench server_http                  # -> bench/results-frevo.json
//! cargo bench -p frevo-server --bench server_http -- --out bench/baseline-frevo.json
//! cargo bench -p frevo-server --bench server_http -- --no-write    # print only
//! ```
//!
//! `bench/run.py` opens one connection per request from Python threads and tops out near
//! 2,000 requests per second whatever the server, so it cannot measure a budget of 10,000. This
//! is the same measurement with a client that is not the bottleneck: `concurrency` threads,
//! each holding one keep-alive HTTP/1.1 connection (`TCP_NODELAY`), each sending a request,
//! reading the whole answer (`Content-Length` or chunked) and timing it, until the workload's
//! `iterations` are taken from a shared counter. It reads the workloads, their defaults
//! (`warmup`) and `expect_status` from `bench/workloads.yaml` as `run.py` does, sends what
//! `run.py` sends (`GET <base><path>`, `Accept: application/fhir+json`), and counts a request
//! as `run.py` does (ok when 2xx, or exactly `expect_status`; a transport failure is status 0,
//! an error). The `warmup` requests are sent and discarded first.
//!
//! The server is the `frevo` binary of this build (`CARGO_BIN_EXE_frevo`, release in the bench
//! profile), started with the packaged configuration and nothing else (`--server.port=<free
//! port>`, an empty environment, an empty working directory), so the access log is on; its
//! standard output, where the access lines go, is `/dev/null`. The client is this process. Each
//! workload is measured [`RUNS`] times against the same server, the warm-up repeated before
//! each run; the recorded `p50_ms`, `p95_ms`, `p99_ms` and `rps` are the medians of the runs'
//! figures, each run's are recorded beside them (`run_p99_ms`, `run_rps`), and `ok`, `errors`
//! and `status_counts` add up every run. Latencies are recorded to the microsecond.
//!
//! The file is the form `run.py --json` writes (`workloads[]` with `name`, `p99_ms`, `rps`,
//! `errors`, ...), plus the commit, the environment and the server's start and memory figures
//! (server.perf.005: `first_metadata_ms`, the time from spawning the process to the first
//! `200` of `GET /fhir/metadata`; `rss_idle_mib`, one second after it; `rss_peak_mib`, the
//! peak resident set after every run, `VmHWM`). Graded by `crates/frevo-server/tests/bench.rs`.

#[path = "../../../bench/micro/record.rs"]
mod record;

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use yaml_rust2::{Yaml, YamlLoader};

/// Measured runs per workload. One run of 5,000 requests takes about 25 ms here, and its p99
/// is its 50th-slowest request, so one run's p99 moves by tens of percent between runs and
/// the first run after the server starts is several times slower than the rest (see
/// `openspec/changes/add-server-skeleton/implementation-notes.md`, task 21). The median of
/// eleven is stable within a few percent across recordings, which the 10% regression policy
/// (server.perf.006) needs; five, as `bench/micro` takes, was not.
const RUNS: usize = 11;

/// The workloads this bench measures by default: the ones that need no dataset.
const DEFAULT_WORKLOADS: [&str; 2] = ["metadata", "unknown-type"];

/// The FHIR base beneath the server (`run.py --base http://host:port/fhir`).
const BASE: &str = "/fhir";

#[derive(Debug, Clone)]
struct Workload {
    name: String,
    scenario: String,
    method: String,
    path: String,
    iterations: usize,
    concurrency: usize,
    warmup: usize,
    timeout: Duration,
    expect_status: Option<u16>,
}

fn int(y: &Yaml) -> Option<i64> {
    y.as_i64()
}

/// The workloads of `bench/workloads.yaml` with `defaults` applied, as `run.py` reads them.
fn workloads(file: &Path, only: &[String]) -> Vec<Workload> {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let doc = YamlLoader::load_from_str(&text)
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        .remove(0);
    let defaults = &doc["defaults"];
    let get = |w: &Yaml, k: &str| -> Yaml {
        if w[k].is_badvalue() {
            defaults[k].clone()
        } else {
            w[k].clone()
        }
    };
    let mut out = Vec::new();
    for w in doc["workloads"].as_vec().expect("workloads") {
        let name = w["name"].as_str().expect("a workload name").to_string();
        if !only.contains(&name) {
            continue;
        }
        let path = w["path"].as_str().expect("path").to_string();
        assert!(
            !path.contains('{'),
            "{name}: a workload with placeholders needs a dataset; this bench measures none"
        );
        let count = |k: &str| -> usize {
            int(&get(w, k))
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or_else(|| panic!("{name}: {k}"))
        };
        out.push(Workload {
            scenario: w["scenario"].as_str().unwrap_or("").to_string(),
            method: get(w, "method").as_str().unwrap_or("GET").to_string(),
            path,
            iterations: count("iterations"),
            concurrency: count("concurrency").max(1),
            warmup: count("warmup"),
            timeout: Duration::from_secs(count("timeout") as u64),
            expect_status: int(&w["expect_status"]).and_then(|s| u16::try_from(s).ok()),
            name,
        });
    }
    for name in only {
        assert!(
            out.iter().any(|w| &w.name == name),
            "{} has no workload {name}",
            file.display()
        );
    }
    out
}

// ---------------------------------------------------------------------------
// The server
// ---------------------------------------------------------------------------

struct Server {
    child: Child,
    port: u16,
    first_metadata: Duration,
    workdir: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.workdir);
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .expect("a free port")
}

fn start_server() -> Server {
    let port = free_port();
    let workdir =
        std::env::temp_dir().join(format!("frevo-server-http-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&workdir);
    std::fs::create_dir_all(&workdir).expect("the server's working directory");
    let spawned = Instant::now();
    let child = Command::new(env!("CARGO_BIN_EXE_frevo"))
        .arg(format!("--server.port={port}"))
        .current_dir(&workdir)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start frevo");
    let mut server = Server {
        child,
        port,
        first_metadata: Duration::ZERO,
        workdir,
    };
    let request = request_bytes("GET", "/metadata", port);
    let deadline = spawned + Duration::from_secs(30);
    loop {
        if let Ok(Some(status)) = server.child.try_wait() {
            panic!("frevo exited with {status} before it answered");
        }
        if let Ok(mut c) = Connection::open(port, Duration::from_secs(5)) {
            if let Ok((200, _)) = c.exchange(&request) {
                server.first_metadata = spawned.elapsed();
                return server;
            }
        }
        assert!(
            Instant::now() < deadline,
            "frevo did not answer GET /fhir/metadata within 30 s"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `VmRSS` or `VmHWM` of `pid` in MiB (Linux only).
fn proc_mib(pid: u32, key: &str) -> Option<f64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kib: f64 = status
        .lines()
        .find(|l| l.starts_with(key))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    Some(kib / 1024.0)
}

// ---------------------------------------------------------------------------
// The client
// ---------------------------------------------------------------------------

fn request_bytes(method: &str, path: &str, port: u16) -> Vec<u8> {
    format!(
        "{method} {BASE}{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/fhir+json\r\nUser-Agent: frevo-bench\r\n\r\n"
    )
    .into_bytes()
}

/// One keep-alive connection and its read buffer.
struct Connection {
    stream: TcpStream,
    buf: Vec<u8>,
    /// Bytes of `buf` already consumed.
    start: usize,
    closed: bool,
}

fn invalid(msg: &str) -> std::io::Error {
    std::io::Error::new(ErrorKind::InvalidData, msg.to_string())
}

impl Connection {
    fn open(port: u16, timeout: Duration) -> std::io::Result<Self> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let stream = TcpStream::connect_timeout(&addr, timeout)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        Ok(Self {
            stream,
            buf: Vec::with_capacity(64 * 1024),
            start: 0,
            closed: false,
        })
    }

    /// Reads more bytes into the buffer; an end of stream is an error.
    fn fill(&mut self) -> std::io::Result<()> {
        if self.start > 0 && self.start == self.buf.len() {
            self.buf.clear();
            self.start = 0;
        }
        let len = self.buf.len();
        self.buf.resize(len + 16 * 1024, 0);
        let n = loop {
            match self.stream.read(&mut self.buf[len..]) {
                Ok(n) => break n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => {
                    self.buf.truncate(len);
                    return Err(e);
                }
            }
        };
        self.buf.truncate(len + n);
        if n == 0 {
            return Err(std::io::Error::new(ErrorKind::UnexpectedEof, "closed"));
        }
        Ok(())
    }

    /// Ensures `n` unconsumed bytes are buffered.
    fn need(&mut self, n: usize) -> std::io::Result<()> {
        while self.buf.len() - self.start < n {
            self.fill()?;
        }
        Ok(())
    }

    /// The position (relative to `start`) just after the next `CRLF`, reading as needed.
    fn line_end(&mut self) -> std::io::Result<usize> {
        let mut from = 0;
        loop {
            let pending = &self.buf[self.start..];
            if let Some(i) = pending[from..].windows(2).position(|w| w == b"\r\n") {
                return Ok(from + i + 2);
            }
            from = pending.len().saturating_sub(1);
            self.fill()?;
        }
    }

    /// Sends `request` and reads its whole answer: the status and the body length.
    fn exchange(&mut self, request: &[u8]) -> std::io::Result<(u16, usize)> {
        self.stream.write_all(request)?;
        // the head
        let head_end = loop {
            let pending = &self.buf[self.start..];
            if let Some(i) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
            self.fill()?;
        };
        let head = std::str::from_utf8(&self.buf[self.start..self.start + head_end])
            .map_err(|_| invalid("a head that is not UTF-8"))?;
        let mut lines = head.split("\r\n");
        let status: u16 = lines
            .next()
            .and_then(|l| l.split(' ').nth(1))
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| invalid("no status"))?;
        let (mut length, mut chunked) = (None, false);
        for line in lines {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim();
            if name.eq_ignore_ascii_case("content-length") {
                length = value.parse::<usize>().ok();
            } else if name.eq_ignore_ascii_case("transfer-encoding") {
                chunked = value.eq_ignore_ascii_case("chunked");
            } else if name.eq_ignore_ascii_case("connection") {
                self.closed = value.eq_ignore_ascii_case("close");
            }
        }
        self.start += head_end;
        // the body
        let body = if chunked {
            let mut total = 0;
            loop {
                let end = self.line_end()?;
                let size_text = std::str::from_utf8(&self.buf[self.start..self.start + end - 2])
                    .map_err(|_| invalid("a chunk size that is not UTF-8"))?;
                let size =
                    usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)
                        .map_err(|_| invalid("a chunk size"))?;
                self.start += end;
                if size == 0 {
                    // trailers, then the empty line
                    loop {
                        let end = self.line_end()?;
                        self.start += end;
                        if end == 2 {
                            break;
                        }
                    }
                    break total;
                }
                self.need(size + 2)?;
                self.start += size + 2;
                total += size;
            }
        } else if let Some(n) = length {
            self.need(n)?;
            self.start += n;
            n
        } else if status == 204 || status == 304 || (100..200).contains(&status) {
            0
        } else {
            // read to the end of the stream
            let mut n = self.buf.len() - self.start;
            self.start = self.buf.len();
            while self.fill().is_ok() {
                n += self.buf.len() - self.start;
                self.start = self.buf.len();
            }
            self.closed = true;
            n
        };
        if self.start == self.buf.len() {
            self.buf.clear();
            self.start = 0;
        }
        Ok((status, body))
    }
}

/// What one client thread saw.
#[derive(Default)]
struct Seen {
    latencies_us: Vec<f64>,
    statuses: BTreeMap<u16, u64>,
    bytes: u64,
}

/// Sends `tickets` requests over `concurrency` keep-alive connections; returns what each
/// thread saw and the wall time from the start barrier to the last answer.
fn drive(w: &Workload, port: u16, tickets: usize) -> (Vec<Seen>, Duration) {
    let request = Arc::new(request_bytes(&w.method, &w.path, port));
    let taken = Arc::new(AtomicUsize::new(0));
    let barrier = Arc::new(Barrier::new(w.concurrency + 1));
    let threads: Vec<_> = (0..w.concurrency)
        .map(|_| {
            let (request, taken, barrier) = (
                Arc::clone(&request),
                Arc::clone(&taken),
                Arc::clone(&barrier),
            );
            let timeout = w.timeout;
            std::thread::spawn(move || {
                let mut seen = Seen {
                    latencies_us: Vec::with_capacity(tickets / 4 + 16),
                    ..Seen::default()
                };
                let mut conn = Connection::open(port, timeout).ok();
                barrier.wait();
                while taken.fetch_add(1, Ordering::Relaxed) < tickets {
                    let t0 = Instant::now();
                    if conn.as_ref().is_none_or(|c| c.closed) {
                        conn = Connection::open(port, timeout).ok();
                    }
                    let outcome = match conn.as_mut() {
                        Some(c) => c.exchange(&request),
                        None => Err(invalid("no connection")),
                    };
                    let elapsed = t0.elapsed();
                    let status = match outcome {
                        Ok((status, n)) => {
                            seen.bytes += n as u64;
                            status
                        }
                        Err(_) => {
                            conn = None;
                            0
                        }
                    };
                    seen.latencies_us.push(elapsed.as_secs_f64() * 1e6);
                    *seen.statuses.entry(status).or_default() += 1;
                }
                seen
            })
        })
        .collect();
    barrier.wait();
    let t0 = Instant::now();
    let seen: Vec<Seen> = threads
        .into_iter()
        .map(|t| t.join().expect("a client thread"))
        .collect();
    (seen, t0.elapsed())
}

struct Run {
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    mean_ms: f64,
    rps: f64,
    ok: u64,
    errors: u64,
    statuses: BTreeMap<u16, u64>,
    bytes: u64,
}

fn is_ok(w: &Workload, status: u16) -> bool {
    match w.expect_status {
        Some(e) => status == e,
        None => (200..300).contains(&status),
    }
}

/// `run.py`'s percentile: the sorted sample at `round(p/100 * (n - 1))`.
fn pct(sorted: &[f64], p: f64) -> f64 {
    let k = ((p / 100.0) * (sorted.len() - 1) as f64).round() as usize;
    sorted[k.min(sorted.len() - 1)]
}

fn run_once(w: &Workload, port: u16) -> Run {
    drive(w, port, w.warmup);
    let (seen, elapsed) = drive(w, port, w.iterations);
    let mut latencies: Vec<f64> = seen
        .iter()
        .flat_map(|s| s.latencies_us.iter().copied())
        .collect();
    latencies.sort_by(f64::total_cmp);
    let mut statuses = BTreeMap::new();
    for s in &seen {
        for (k, v) in &s.statuses {
            *statuses.entry(*k).or_default() += v;
        }
    }
    let ok: u64 = statuses
        .iter()
        .filter(|(s, _)| is_ok(w, **s))
        .map(|(_, n)| n)
        .sum();
    let total: u64 = statuses.values().sum();
    Run {
        p50_ms: pct(&latencies, 50.0) / 1000.0,
        p95_ms: pct(&latencies, 95.0) / 1000.0,
        p99_ms: pct(&latencies, 99.0) / 1000.0,
        mean_ms: latencies.iter().sum::<f64>() / latencies.len() as f64 / 1000.0,
        rps: ok as f64 / elapsed.as_secs_f64(),
        ok,
        errors: total - ok,
        statuses,
        bytes: seen.iter().map(|s| s.bytes).sum(),
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn round(x: f64, decimals: i32) -> f64 {
    let f = 10f64.powi(decimals);
    (x * f).round() / f
}

fn workload_row(w: &Workload, runs: &[Run], rss_peak: Option<f64>) -> Value {
    let figure = |f: fn(&Run) -> f64, d: i32| round(median(runs.iter().map(f).collect()), d);
    let each =
        |f: fn(&Run) -> f64, d: i32| -> Vec<f64> { runs.iter().map(|r| round(f(r), d)).collect() };
    let ok: u64 = runs.iter().map(|r| r.ok).sum();
    let errors: u64 = runs.iter().map(|r| r.errors).sum();
    let mut statuses: BTreeMap<String, u64> = BTreeMap::new();
    for r in runs {
        for (k, v) in &r.statuses {
            *statuses.entry(k.to_string()).or_default() += v;
        }
    }
    let bytes: u64 = runs.iter().map(|r| r.bytes).sum();
    json!({
        "name": w.name,
        "scenario": w.scenario,
        "method": w.method,
        "path": w.path,
        "iterations": w.iterations,
        "concurrency": w.concurrency,
        "warmup": w.warmup,
        "runs": runs.len(),
        "ok": ok,
        "errors": errors,
        "status_counts": statuses,
        "p50_ms": figure(|r| r.p50_ms, 3),
        "p95_ms": figure(|r| r.p95_ms, 3),
        "p99_ms": figure(|r| r.p99_ms, 3),
        "mean_ms": figure(|r| r.mean_ms, 3),
        "rps": figure(|r| r.rps, 1),
        "run_p50_ms": each(|r| r.p50_ms, 3),
        "run_p99_ms": each(|r| r.p99_ms, 3),
        "run_rps": each(|r| r.rps, 1),
        "bytes_mean": bytes.checked_div(ok),
        "rss_peak_mib": rss_peak.map(|m| round(m, 1)),
    })
}

fn main() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = repo.join("bench/results-frevo.json");
    let mut write = true;
    let mut warmup: Option<usize> = None;
    let mut only: Vec<String> = DEFAULT_WORKLOADS.iter().map(|s| s.to_string()).collect();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bench" => {}
            "--out" => out = repo.join(args.next().expect("--out takes a path")),
            "--no-write" => write = false,
            // diagnosis only: another warm-up than the workload's, never recorded
            "--warmup" => {
                warmup = Some(
                    args.next()
                        .and_then(|n| n.parse().ok())
                        .expect("--warmup takes a count"),
                );
                write = false;
            }
            "--only" => {
                only = args
                    .next()
                    .expect("--only takes workload names")
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect()
            }
            other => panic!("unknown argument {other:?}"),
        }
    }
    if cfg!(debug_assertions) {
        panic!(
            "run the HTTP workloads in release: cargo bench -p frevo-server --bench server_http"
        );
    }
    let mut wls = workloads(&repo.join("bench/workloads.yaml"), &only);
    if let Some(n) = warmup {
        for w in &mut wls {
            w.warmup = n;
        }
    }

    let server = start_server();
    let pid = server.child.id();
    std::thread::sleep(Duration::from_secs(1));
    let rss_idle = proc_mib(pid, "VmRSS:");
    println!(
        "frevo pid {pid} on port {}: first /fhir/metadata after {:.1} ms, idle RSS {}",
        server.port,
        server.first_metadata.as_secs_f64() * 1e3,
        rss_idle.map_or("n/a".to_string(), |m| format!("{m:.1} MiB"))
    );

    let mut rows = Vec::new();
    for w in &wls {
        let runs: Vec<Run> = (0..RUNS).map(|_| run_once(w, server.port)).collect();
        let rss_peak = proc_mib(pid, "VmHWM:");
        let row = workload_row(w, &runs, rss_peak);
        println!(
            "{:<14} p50={}ms p99={}ms rps={} errors={} runs p99={} rps={}",
            w.name,
            row["p50_ms"],
            row["p99_ms"],
            row["rps"],
            row["errors"],
            row["run_p99_ms"],
            row["run_rps"]
        );
        rows.push(row);
    }
    let rss_peak = proc_mib(pid, "VmHWM:");
    let first_metadata_ms = server.first_metadata.as_secs_f64() * 1e3;
    drop(server);

    let commit = record::git(&["rev-parse", "HEAD"], &repo).unwrap_or_else(|| "unknown".into());
    let dirty = record::git(
        &[
            "status",
            "--porcelain",
            "--",
            "crates",
            "bench",
            ":(exclude)bench/results-frevo.json",
            ":(exclude)bench/baseline-frevo.json",
            ":(exclude)bench/micro/results.json",
            ":(exclude)bench/micro/baseline.json",
        ],
        &repo,
    )
    .map(|s| !s.is_empty())
    .unwrap_or(true);
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    let payload = json!({
        "label": "frevo (crates/frevo-server/benches/server_http.rs)",
        "base": format!("http://127.0.0.1:<port>{BASE}"),
        "dataset": "none",
        "profile": "release",
        "commit": commit,
        "worktree_dirty": dirty,
        "generated_at": record::utc_now(),
        "environment": { "os": std::env::consts::OS, "arch": std::env::consts::ARCH, "cpus": cpus },
        "method": format!(
            "the frevo binary in its own process, packaged configuration, access log on (stdout to /dev/null); this process the client: per workload {RUNS} runs, each the workload's warmup requests discarded then its iterations over `concurrency` keep-alive HTTP/1.1 connections, one thread each; p50/p95/p99/mean/rps are the medians of the runs' figures, run_* each run's; ok/errors/status_counts add up every run; see the bench's documentation"
        ),
        "server": {
            "first_metadata_ms": round(first_metadata_ms, 1),
            "rss_idle_mib": rss_idle.map(|m| round(m, 1)),
            "rss_peak_mib": rss_peak.map(|m| round(m, 1)),
        },
        "workloads": rows,
    });
    let text = serde_json::to_string_pretty(&payload).expect("JSON") + "\n";
    if write {
        std::fs::write(&out, text).unwrap_or_else(|e| panic!("write {}: {e}", out.display()));
        println!("\nwrote {}", out.display());
    } else {
        print!("{text}");
    }
}
