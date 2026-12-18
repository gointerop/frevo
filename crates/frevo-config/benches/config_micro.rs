//! The `bench/micro/` configuration workloads of `design.md` section 9 in
//! `openspec/changes/archive/2026-12-18-add-config-application-yaml/`: `config-load-packaged` and
//! `config-get`.
//!
//! ```text
//! cargo bench -p frevo-config --bench config_micro                 # merges into bench/micro/results.json
//! cargo bench -p frevo-config --bench config_micro -- --out bench/micro/baseline.json
//! ```
//!
//! Their budgets are `config.perf.001` and `config.perf.002`, graded by
//! `crates/frevo-config/tests/perf.rs` against the figures this writes; the
//! regression policy over them is `config.perf.003`.
//!
//! - `config-load-packaged` is one whole configuration start, as
//!   `frevo-config effective` performs it ([`failure::launch`]): the command
//!   line `--spring.config.additional-location=file:<fixture>` and an empty
//!   environment, so the packaged `application.yaml` is loaded, the fixture's
//!   `spring.profiles.active: cds,elastic` activates the packaged
//!   `application-cds.yaml` and `application-elastic.yaml`, and the fixture
//!   itself is read from disk; then every properties bean is bound and the
//!   named reads and gates are evaluated.
//! - `config-get` reads `hapi.fhir.default-page-size` from that loaded
//!   configuration, frozen as a [`Config`] and held behind an `Arc` as a
//!   consumer holds it, through the typed read path of design.md section 10
//!   (`Config::app`, then `BeanValue::read` with the key
//!   `config::app::DEFAULT_PAGE_SIZE`). Its allocations are counted by this
//!   binary's global allocator over every measured operation. The same read by
//!   name (`BoundProperties::bean`, `BeanValue::get`) is measured beside it and
//!   recorded as `by_name_median_us`, not graded.
//!
//! The harness (warm-up, batch calibration, median of 201 samples, five cold
//! runs) is `crates/frevo-path/benches/path_micro.rs`'s, unchanged; see
//! `bench/micro/README.md`.

#[path = "../../../bench/micro/record.rs"]
mod record;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use frevo_config::binder::Bound;
use frevo_config::config::{Config, app};
use frevo_config::config_data::LoadContext;
use frevo_config::convert::Converted;
use frevo_config::failure::{self, Effective};
use frevo_config::sources::{ProcessInfo, ProcessInputs};

use record::Row;

const WARMUP: Duration = Duration::from_millis(300);
const MIN_BATCH: Duration = Duration::from_micros(500);
const SAMPLES: usize = 201;

const OWNED: [&str; 2] = ["config-load-packaged", "config-get"];

/// The fixture, relative to `bench/micro/`.
const FIXTURE: &str = "fixtures/config-all-keys.yaml";
/// What the fixture sets `hapi.fhir.default_page_size` to: the value both workloads
/// check before they are timed, so a start that failed or bound nothing cannot pass.
const FIXTURE_PAGE_SIZE: i32 = 21;
/// The bean and the property `config-get` reads.
const BEAN: &str = "hapi.fhir";
const PROPERTY: &str = "default-page-size";

// ---------------------------------------------------------------------------
// Allocation counting (config.perf.002)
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

// ---------------------------------------------------------------------------
// The harness (crates/frevo-path/benches/path_micro.rs's, unchanged)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Stats {
    median_us: f64,
    p10_us: f64,
    p90_us: f64,
    min_us: f64,
    batch: usize,
    samples: usize,
    /// Allocations counted over every measured operation (not the warm-up or the
    /// calibration).
    allocations: u64,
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
    let mut allocated = 0u64;
    for _ in 0..samples {
        let before = allocations();
        let started = Instant::now();
        for _ in 0..batch {
            op();
        }
        let elapsed = started.elapsed();
        allocated += allocations() - before;
        per_op.push(elapsed.as_secs_f64() * 1e6 / batch as f64);
    }
    per_op.sort_by(f64::total_cmp);
    let at = |q: f64| per_op[((per_op.len() - 1) as f64 * q).round() as usize];
    Stats {
        median_us: at(0.5),
        p10_us: at(0.1),
        p90_us: at(0.9),
        min_us: per_op[0],
        batch,
        samples,
        allocations: allocated,
        operations: (batch * samples) as u64,
    }
}

// ---------------------------------------------------------------------------
// The workloads
// ---------------------------------------------------------------------------

/// The process inputs of `frevo-config effective --spring.config.additional-location=…`
/// with an empty environment.
fn inputs(fixture: &Path) -> ProcessInputs {
    ProcessInputs {
        args: vec![format!(
            "--spring.config.additional-location=file:{}",
            fixture.display()
        )],
        env: Vec::new(),
        process: ProcessInfo::current(),
    }
}

/// One configuration start, required to succeed.
fn start(inputs: &ProcessInputs, context: &LoadContext) -> Box<Effective> {
    match failure::launch(inputs, context).outcome {
        Ok(effective) => effective,
        Err(f) => panic!(
            "the configuration must start before it is measured:\n{}",
            f.stdout()
        ),
    }
}

/// `hapi.fhir.default-page-size`, through the typed read path.
#[inline(never)]
fn default_page_size(config: &Config) -> Option<i32> {
    config.app().read(app::DEFAULT_PAGE_SIZE)
}

/// `hapi.fhir.default-page-size`, by name.
#[inline(never)]
fn default_page_size_by_name(config: &Effective, bean: &str, property: &str) -> Option<i32> {
    match config.started.properties.bean(bean)?.get(property)? {
        Bound::Value(Converted::Integer(i)) => Some(*i),
        _ => None,
    }
}

fn stats_row(name: &str, scenario: &str, budget: &str, s: &Stats, method: &str) -> Row {
    Row::new(name)
        .str("scenario", scenario)
        .str("budget", budget)
        .str("fixture", FIXTURE)
        .num("median_us", s.median_us, 6)
        .num("p10_us", s.p10_us, 6)
        .num("p90_us", s.p90_us, 6)
        .num("min_us", s.min_us, 6)
        .int("batch", s.batch as u64)
        .int("samples", s.samples as u64)
        .str("method", method)
}

fn method(per: &str) -> String {
    format!(
        "{per}; median of {SAMPLES} samples, each a batch of at least {} us, after {} ms warmup; per-operation figures in microseconds",
        MIN_BATCH.as_micros(),
        WARMUP.as_millis()
    )
}

fn config_load_packaged(fixture: &Path, samples: usize) -> Row {
    let inputs = inputs(fixture);
    let context = LoadContext::new(&[]);
    let first = start(&inputs, &context);
    assert_eq!(
        default_page_size_by_name(&first, BEAN, PROPERTY),
        Some(FIXTURE_PAGE_SIZE),
        "the fixture's hapi.fhir.default_page_size must be bound"
    );
    assert_eq!(
        first.environment.profiles.active(),
        ["cds".to_owned(), "elastic".to_owned()],
        "the fixture activates the packaged cds and elastic profiles"
    );
    drop(first);
    let s = measure(samples, || {
        black_box(start(black_box(&inputs), &context));
    });
    let fixture_lines = std::fs::read_to_string(fixture)
        .expect("the fixture")
        .lines()
        .count();
    stats_row(
        "config-load-packaged",
        "config.perf.001",
        "median <= 5 ms",
        &s,
        &method(
            "one frevo_config::failure::launch per operation: the packaged application.yaml, application-cds.yaml and application-elastic.yaml plus the fixture read from disk, no environment, every bean bound, the reads and gates evaluated",
        ),
    )
    .int("fixture_lines", fixture_lines as u64)
}

fn config_get(fixture: &Path, samples: usize) -> Row {
    let inputs = inputs(fixture);
    let context = LoadContext::new(&[]);
    let config: Arc<Config> = Arc::new(Config::new(*start(&inputs, &context)));
    assert_eq!(
        default_page_size(&config),
        Some(FIXTURE_PAGE_SIZE),
        "config-get must read the bound value"
    );
    assert_eq!(
        default_page_size_by_name(config.effective(), BEAN, PROPERTY),
        Some(FIXTURE_PAGE_SIZE),
        "the read by name must read the same value"
    );
    counting_allocator_counts();
    let s = measure(samples, || {
        black_box(default_page_size(black_box(&config)));
    });
    let by_name = measure(samples, || {
        black_box(default_page_size_by_name(
            black_box(config.effective()),
            black_box(BEAN),
            black_box(PROPERTY),
        ));
    });
    stats_row(
        "config-get",
        "config.perf.002",
        "median <= 5 ns, zero allocations",
        &s,
        &method(
            "one read of hapi.fhir.default-page-size per operation (Config::app then BeanValue::read with config::app::DEFAULT_PAGE_SIZE) from the loaded configuration behind an Arc; allocations counted by the global allocator over every measured operation; by_name_median_us is the same read by name (BoundProperties::bean then BeanValue::get), not graded",
        ),
    )
    .int("allocations", s.allocations)
    .int("operations", s.operations)
    .num("by_name_median_us", by_name.median_us, 6)
    .int("by_name_allocations", by_name.allocations)
}

/// `--diagnose`: the median time of each stage [`failure::launch`] runs, printed only.
/// Not a recorded figure; it says where `config-load-packaged`'s time goes.
fn diagnose(fixture: &Path, samples: usize) {
    use frevo_config::placeholder::PropertySources;
    use frevo_config::{config_data, sources, startup};

    let inputs = inputs(fixture);
    let context = LoadContext::new(&[]);
    let assembled = || {
        sources::assemble(&inputs)
            .outcome
            .unwrap_or_else(|_| panic!("the sources assemble"))
    };
    let loaded = |s: &[Arc<sources::PropertySource>]| {
        config_data::load(s, &context).unwrap_or_else(|_| panic!("the config data loads"))
    };
    let base = assembled();
    let environment = loaded(&base);
    let resolver = PropertySources::environment(&environment.sources).expect("a resolver");
    let report = |stage: &str, s: Stats| println!("{stage:<34} median_us={:.1}", s.median_us);
    let app: Arc<str> = Arc::from("application.yaml");
    let packaged = include_bytes!("../packaged/application.yaml");
    report(
        "yaml::load(packaged application.yaml)",
        measure(samples, || {
            black_box(frevo_config::yaml::load(black_box(packaged), &app).ok());
        }),
    );
    report(
        "sources::assemble",
        measure(samples, || {
            black_box(assembled());
        }),
    );
    report(
        "config_data::load",
        measure(samples, || {
            black_box(loaded(black_box(&base)));
        }),
    );
    report(
        "PropertySources::environment",
        measure(samples, || {
            black_box(PropertySources::environment(black_box(&environment.sources)).ok());
        }),
    );
    report(
        "startup::start",
        measure(samples, || {
            black_box(startup::start(black_box(&resolver)).ok());
        }),
    );
    report(
        "binder::bind_all",
        measure(samples, || {
            black_box(frevo_config::binder::bind_all(black_box(&resolver)).ok());
        }),
    );
}

fn main() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = repo
        .join("bench/micro")
        .join(FIXTURE)
        .canonicalize()
        .expect("bench/micro/fixtures/config-all-keys.yaml");
    let mut out = repo.join("bench/micro/results.json");
    let mut samples = SAMPLES;
    let mut write = true;
    let mut cold = false;
    let mut diagnose = false;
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
            "--diagnose" => diagnose = true,
            record::COLD_RUN_FLAG => cold = true,
            other => panic!("unknown argument {other:?}"),
        }
    }
    if cfg!(debug_assertions) {
        panic!(
            "run the bench/micro workloads in release: cargo bench -p frevo-config --bench config_micro"
        );
    }

    if diagnose {
        self::diagnose(&fixture, samples);
        return;
    }
    if cold {
        // One run of both workloads in this fresh process, printed for the parent.
        record::print_cold_run(
            &[
                config_load_packaged(&fixture, samples),
                config_get(&fixture, samples),
            ],
            &[],
        );
        return;
    }
    // `record::RUNS` runs, each its own cold process; each row is the median run
    // with every run's median recorded (`model.perf.006`).
    let (runs, _) = record::cold_runs(&["--samples".to_string(), samples.to_string()]);
    let rows = record::median_of_runs(&runs);
    for r in &rows {
        let members: Vec<String> = r
            .members
            .iter()
            .filter(|(k, _)| !matches!(*k, "method" | "budget"))
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        println!("{:<22} {}", r.name, members.join(" "));
    }
    if write {
        record::write_merged(
            &out,
            &repo,
            "config_micro",
            &|name| OWNED.contains(&name),
            &rows,
        );
        println!("\nwrote {}", out.display());
    }
}
