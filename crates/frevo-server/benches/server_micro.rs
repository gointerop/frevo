//! The `bench/micro/` server workloads of `design.md` section 10 in
//! `openspec/changes/add-server-skeleton/`: `server-pipeline` and `server-negotiate`.
//!
//! ```text
//! cargo bench -p frevo-server --bench server_micro                 # merges into bench/micro/results.json
//! cargo bench -p frevo-server --bench server_micro -- --out bench/micro/baseline.json
//! cargo bench -p frevo-server --bench server_micro -- --no-write   # print only
//! ```
//!
//! Their budgets are `server.perf.003` and `server.perf.004`, graded by
//! `crates/frevo-server/tests/bench.rs` against the figures this writes; the regression policy
//! over them is `server.perf.006`.
//!
//! - `server-pipeline` is one in-process request through the pipeline the `frevo` binary builds
//!   for the packaged configuration ([`Pipeline::handle`]): `GET /fhir/metadata` with
//!   `Host`, `User-Agent` and `Accept: application/fhir+json`, the CapabilityStatement already
//!   in the cache. The pipeline is assembled as `main.rs` assembles it: the `hapi.fhir`
//!   defaults, server-address strategy and CORS of the packaged configuration, the conformance
//!   handler of [`frevo_server::capability::metadata_handler`], and the access log with its
//!   writer thread handing every line to a sink that discards it. Building the request and
//!   dropping the answer are inside the timed operation. JSON encodes and parses are counted
//!   by `frevo_server::respond::work` (every JSON encoder of the crate counts itself; the
//!   crate has no JSON parser on a request path) over the measured operations, and the row
//!   records the count per request, rounded up, as `json_encodes` and `json_parses`.
//! - `server-negotiate` is [`negotiate::negotiate`] alone for a request with
//!   `_format=json&_pretty=true` and one `Accept` header of three values with `q`
//!   (`application/fhir+json;q=0.9, application/json;q=0.8, application/xml;q=0.1`), the
//!   parameter map built once beforehand. Its allocations are counted by this binary's global
//!   allocator over every measured operation. With `_format` present HAPI never reads
//!   `Accept` for the encoding (`determineResponseEncodingNoDefault`), so the same negotiation
//!   without the parameters is recorded beside it as `accept_only_median_us` (and its
//!   allocations), not graded.
//!
//! The harness (warm-up, batch calibration, median of 201 samples, five cold runs) is
//! `crates/frevo-config/benches/config_micro.rs`'s, unchanged; see `bench/micro/README.md`.

#[path = "../../../bench/micro/record.rs"]
mod record;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::Request;
use axum::http::header::{ACCEPT, HOST, USER_AGENT};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use frevo_config::config_data::LoadContext;
use frevo_config::sources::{ProcessInfo, ProcessInputs};
use frevo_server::accesslog::{AccessLog, Writer};
use frevo_server::address::AddressStrategy;
use frevo_server::capability::{Cache, Generator, Settings, Wiring, metadata_handler};
use frevo_server::cors::Cors;
use frevo_server::negotiate::{self, Defaults, Encoding};
use frevo_server::params::{self, Params};
use frevo_server::pipeline::Pipeline;
use frevo_server::respond::work;
use frevo_server::start;

use record::Row;

const WARMUP: Duration = Duration::from_millis(300);
const MIN_BATCH: Duration = Duration::from_micros(500);
const SAMPLES: usize = 201;

const OWNED: [&str; 2] = ["server-pipeline", "server-negotiate"];

/// The `Accept` header of `server-negotiate` (bench/micro/workloads.yaml).
const ACCEPT_VALUES: &str =
    "application/fhir+json;q=0.9, application/json;q=0.8, application/xml;q=0.1";
/// The query of `server-negotiate`.
const NEGOTIATE_QUERY: &str = "_format=json&_pretty=true";

// ---------------------------------------------------------------------------
// Allocation counting (server.perf.004)
// ---------------------------------------------------------------------------

/// The system allocator, counting every allocation it is asked for.
struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

// SAFETY: every method forwards its arguments unchanged to `System`, which
// upholds `GlobalAlloc`'s contract; the only addition is a relaxed atomic
// increment, which neither allocates nor touches the memory handed out.
// `counting_allocator_counts` below exercises the counter before any figure
// that depends on it is recorded.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller's contract for `alloc` is passed on unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller's contract for `alloc_zeroed` is passed on unchanged.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: `ptr` was allocated by `System` through this allocator with
        // `layout`; the caller's contract for `realloc` is passed on unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` through this allocator with
        // `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocations() -> u64 {
    ALLOCATIONS.load(Ordering::Relaxed)
}

/// The counter sees an allocation it is known to be asked for, so a zero it
/// reports later is a measurement and not a counter that never moves.
fn counting_allocator_counts() {
    let before = allocations();
    let boxed = black_box(Box::new(black_box(7u64)));
    let after = allocations();
    drop(boxed);
    assert!(
        after > before,
        "the counting allocator did not count a Box allocation ({before} -> {after})"
    );
}

/// The JSON-work counters see an encode they are known to be asked for (one generation of the
/// CapabilityStatement), so a zero they report later is a measurement.
fn json_counters_count() {
    let before = work::encodes();
    let generated =
        black_box(Generator::new(&Wiring::skeleton(), Settings::default())).generate("http://x/");
    let after = work::encodes();
    drop(generated);
    assert!(
        after > before,
        "frevo_server::respond::work did not count a generation ({before} -> {after})"
    );
}

// ---------------------------------------------------------------------------
// The harness (crates/frevo-config/benches/config_micro.rs's, unchanged)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Stats {
    median_us: f64,
    p10_us: f64,
    p90_us: f64,
    p99_us: f64,
    min_us: f64,
    batch: usize,
    samples: usize,
    /// Allocations counted over every measured operation (not the warm-up or the
    /// calibration).
    allocations: u64,
    /// JSON encodes and parses counted over every measured operation.
    encodes: u64,
    parses: u64,
    /// The number of measured operations.
    operations: u64,
}

fn calibrate(op: &mut dyn FnMut()) -> usize {
    let mut batch = 1usize;
    loop {
        let started = Instant::now();
        for _ in 0..batch {
            op();
        }
        if started.elapsed() >= MIN_BATCH {
            return batch;
        }
        batch *= 2;
    }
}

fn measure(samples: usize, mut op: impl FnMut()) -> Stats {
    let warm_until = Instant::now() + WARMUP;
    while Instant::now() < warm_until {
        op();
    }
    let batch = calibrate(&mut op);
    let mut per_op: Vec<f64> = Vec::with_capacity(samples);
    let (mut allocated, mut encodes, mut parses) = (0u64, 0u64, 0u64);
    for _ in 0..samples {
        let before = allocations();
        let (e, p) = (work::encodes(), work::parses());
        let started = Instant::now();
        for _ in 0..batch {
            op();
        }
        let elapsed = started.elapsed();
        allocated += allocations() - before;
        encodes += work::encodes() - e;
        parses += work::parses() - p;
        per_op.push(elapsed.as_secs_f64() * 1e6 / batch as f64);
    }
    per_op.sort_by(f64::total_cmp);
    let at = |q: f64| per_op[((per_op.len() - 1) as f64 * q).round() as usize];
    Stats {
        median_us: at(0.5),
        p10_us: at(0.1),
        p90_us: at(0.9),
        p99_us: at(0.99),
        min_us: per_op[0],
        batch,
        samples,
        allocations: allocated,
        encodes,
        parses,
        operations: (batch * samples) as u64,
    }
}

fn stats_row(name: &str, scenario: &str, budget: &str, fixture: &str, s: &Stats) -> Row {
    Row::new(name)
        .str("scenario", scenario)
        .str("budget", budget)
        .str("fixture", fixture)
        .num("median_us", s.median_us, 6)
        .num("p10_us", s.p10_us, 6)
        .num("p90_us", s.p90_us, 6)
        .num("p99_us", s.p99_us, 6)
        .num("min_us", s.min_us, 6)
        .int("batch", s.batch as u64)
        .int("samples", s.samples as u64)
}

fn method(per: &str) -> String {
    format!(
        "{per}; median of {SAMPLES} samples, each a batch of at least {} us, after {} ms warmup; per-operation figures in microseconds; p99_us is the 99th percentile of the {SAMPLES} batch means, not of single operations",
        MIN_BATCH.as_micros(),
        WARMUP.as_millis()
    )
}

/// Per operation, rounded up: any work at all shows as at least 1.
fn per_op(total: u64, operations: u64) -> u64 {
    total.div_ceil(operations.max(1))
}

// ---------------------------------------------------------------------------
// The workloads
// ---------------------------------------------------------------------------

/// The pipeline `frevo` builds for the packaged configuration (`main.rs`, `serve` and `app`),
/// its access log writing to a sink that discards the lines.
fn packaged_pipeline() -> Pipeline {
    let inputs = ProcessInputs {
        args: Vec::new(),
        env: Vec::new(),
        process: ProcessInfo::current(),
    };
    let context = LoadContext::new(&[]);
    let (_, outcome) = start::start(&inputs, &context);
    let started = match outcome {
        Ok(started) => started,
        Err(f) => panic!(
            "the packaged configuration must start before it is measured:\n{}",
            f.stdout()
        ),
    };
    let app = started.effective.started.properties.bean("hapi.fhir");
    let writer = Writer::spawn(|bytes| {
        black_box(bytes);
    })
    .expect("the access-log writer thread");
    let access = AccessLog::from_app(
        app,
        started.lines.pid,
        &started.lines.application,
        Some(writer),
    );
    Pipeline::new(metadata_handler(Arc::new(Cache::new(Generator::new(
        &Wiring::skeleton(),
        Settings::from_app(app),
    )))))
    .with_defaults(Defaults::from_app(app))
    .with_address_strategy(AddressStrategy::from_app(app))
    .with_cors(Cors::from_app(app))
    .with_access_log(Some(access))
}

fn metadata_request() -> Request {
    let mut request = Request::new(Body::empty());
    *request.method_mut() = Method::GET;
    *request.uri_mut() = "/fhir/metadata".parse().expect("a URI");
    let headers = request.headers_mut();
    headers.insert(HOST, HeaderValue::from_static("localhost:8080"));
    headers.insert(USER_AGENT, HeaderValue::from_static("frevo-bench"));
    headers.insert(ACCEPT, HeaderValue::from_static("application/fhir+json"));
    request
}

fn server_pipeline(samples: usize) -> Row {
    let pipeline = packaged_pipeline();
    // the first request generates and stores the statement; every later one is served from
    // the cache (60 s; a cold run takes about a second)
    let first = pipeline.handle(metadata_request());
    assert_eq!(first.status(), StatusCode::OK, "GET /fhir/metadata");
    assert!(
        first.headers().contains_key("content-location"),
        "the answer is the CapabilityStatement's (server.header.006)"
    );
    drop(first);
    json_counters_count();
    let s = measure(samples, || {
        black_box(pipeline.handle(black_box(metadata_request())));
    });
    stats_row(
        "server-pipeline",
        "server.perf.003",
        "median <= 5 us per request, json_encodes = 0, json_parses = 0",
        "the packaged configuration; GET /fhir/metadata with the cache warm",
        &s,
    )
    .str(
        "method",
        &method(
            "one Pipeline::handle of GET /fhir/metadata (Host, User-Agent, Accept: application/fhir+json) per operation, the request built and the answer dropped inside it, on the pipeline main.rs builds for the packaged configuration (defaults, address strategy, CORS, the conformance handler over the CapabilityStatement cache, the access log with its writer thread discarding the lines); json_encodes and json_parses are frevo_server::respond::work's counts over every measured operation, per request rounded up; allocations are counted by the global allocator, recorded, not graded",
        ),
    )
    .int("json_encodes", per_op(s.encodes, s.operations))
    .int("json_parses", per_op(s.parses, s.operations))
    .int("json_encodes_total", s.encodes)
    .int("json_parses_total", s.parses)
    .int("allocations_per_request", per_op(s.allocations, s.operations))
    .int("operations", s.operations)
}

fn negotiation_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static(ACCEPT_VALUES));
    headers
}

fn query_params(query: Option<&str>) -> Params {
    params::build(&Method::GET, query, &HeaderMap::new(), None)
        .unwrap_or_else(|e| panic!("the parameters of {query:?}: {}", e.message()))
        .params
}

fn server_negotiate(samples: usize) -> Row {
    let defaults = Defaults::default();
    let headers = negotiation_headers();
    let with_format = query_params(Some(NEGOTIATE_QUERY));
    let none = query_params(None);
    let n = negotiate::negotiate(&with_format, &headers, false, &defaults);
    assert_eq!(n.requested, Some(Encoding::Json), "_format=json decides");
    assert!(n.pretty, "_pretty=true");
    let a = negotiate::negotiate(&none, &headers, false, &defaults);
    assert_eq!(a.requested, Some(Encoding::Json), "Accept q=0.9 decides");
    counting_allocator_counts();
    let s = measure(samples, || {
        black_box(negotiate::negotiate(
            black_box(&with_format),
            black_box(&headers),
            false,
            &defaults,
        ));
    });
    let accept_only = measure(samples, || {
        black_box(negotiate::negotiate(
            black_box(&none),
            black_box(&headers),
            false,
            &defaults,
        ));
    });
    stats_row(
        "server-negotiate",
        "server.perf.004",
        "median <= 1 us, zero allocations",
        "_format=json&_pretty=true and Accept: application/fhir+json;q=0.9, application/json;q=0.8, application/xml;q=0.1",
        &s,
    )
    .str(
        "method",
        &method(
            "one frevo_server::negotiate::negotiate per operation over a parameter map built once beforehand; allocations counted by the global allocator over every measured operation; accept_only_median_us is the same negotiation with no parameters, so the Accept header decides, not graded",
        ),
    )
    .int("allocations", s.allocations)
    .int("operations", s.operations)
    .num("accept_only_median_us", accept_only.median_us, 6)
    .int("accept_only_allocations", accept_only.allocations)
}

fn main() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = repo.join("bench/micro/results.json");
    let mut samples = SAMPLES;
    let mut write = true;
    let mut cold = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bench" => {}
            "--out" => out = repo.join(args.next().expect("--out takes a path")),
            "--samples" => {
                samples = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .expect("--samples takes a count")
            }
            "--no-write" => write = false,
            record::COLD_RUN_FLAG => cold = true,
            other => panic!("unknown argument {other:?}"),
        }
    }
    if cfg!(debug_assertions) {
        panic!(
            "run the bench/micro workloads in release: cargo bench -p frevo-server --bench server_micro"
        );
    }

    if cold {
        // One run of both workloads in this fresh process, printed for the parent.
        record::print_cold_run(&[server_pipeline(samples), server_negotiate(samples)], &[]);
        return;
    }
    // `record::RUNS` runs, each its own cold process; each row is the median run with every
    // run's median recorded (`model.perf.006`).
    let (runs, _) = record::cold_runs(&["--samples".to_string(), samples.to_string()]);
    let rows = record::median_of_runs(&runs);
    for r in &rows {
        let members: Vec<String> = r
            .members
            .iter()
            .filter(|(k, _)| !matches!(*k, "method" | "budget" | "fixture"))
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        println!("{:<18} {}", r.name, members.join(" "));
    }
    if write {
        record::write_merged(
            &out,
            &repo,
            "server_micro",
            &|name| OWNED.contains(&name),
            &rows,
        );
        println!("\nwrote {}", out.display());
    }
}
