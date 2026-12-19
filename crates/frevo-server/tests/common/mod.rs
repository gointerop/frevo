//! Shared harness of the `frevo` tests of add-server-skeleton (tasks.md task 3).
//!
//! Three recorded oracles are graded here against the `frevo` binary:
//!
//! - the live differential and the server probe (`harness/server-probe/hapi-8.12.0-results.json`,
//!   recorded by `harness/server-probe/run.py` from `harness/corpus/server-skeleton.yaml` and
//!   `server-probe.yaml`): every recorded request is sent to `frevo`, started with the packaged
//!   configuration (plus the case's `server_args`), and both answers are compared after the
//!   case's wire rules (server.oracle.001, .002, .004);
//! - the `config-roundtrip` cases `server.*` (`harness/config-roundtrip/hapi-8.12.0-results.json`,
//!   recorded by its `application` runner): `frevo` is started with the case's files,
//!   environment and arguments, and either fails as HAPI's real `Application` failed (the
//!   config-related lines of config.oracle.003) or starts and answers the case's requests as
//!   HAPI answered them (server.oracle.005).
//!
//! `frevo` is started in a fresh working directory with a cleared environment, as
//! `frevo-config`'s tests start `frevo-config` (`FREVO_CONFIG_TEST_ROOT` is the same test seam).
//! Unless the case's configuration sets `server.port` itself, `--server.port=<free port>` is
//! added so tests can run in parallel; requests carry `Host: localhost:8080`, so the server base
//! is `http://localhost:8080/fhir` on both sides whatever the port.

#![allow(dead_code)]

pub mod wire;

use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wire::{Normalizer, Side, WireResponse};

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

/// The `frevo` version that DEV-0040's identity strings carry.
pub const FREVO_VERSION: &str = env!("CARGO_PKG_VERSION");

fn read_json(p: &Path) -> Value {
    let text = std::fs::read_to_string(p)
        .unwrap_or_else(|e| panic!("{} cannot be read ({e}); record it first", p.display()));
    let mut v: Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} is not JSON: {e}", p.display()));
    wire::unpack(&mut v);
    v
}

/// `harness/server-probe/hapi-8.12.0-results.json`.
pub fn probe_record() -> &'static Value {
    static R: OnceLock<Value> = OnceLock::new();
    R.get_or_init(|| {
        let r = read_json(&repo().join("harness/server-probe/hapi-8.12.0-results.json"));
        // The record must be the record of the corpora as they are now.
        for (name, text) in r["corpora"].as_object().expect("corpora") {
            let now = std::fs::read_to_string(repo().join("harness/corpus").join(name))
                .expect("corpus file")
                .replace("\r\n", "\n");
            assert_eq!(
                text.as_str().unwrap().replace("\r\n", "\n"),
                now,
                "harness/corpus/{name} changed since it was recorded: rerun harness/server-probe/run.py record"
            );
        }
        assert_eq!(
            r["self_test"]["differing"],
            Value::Array(vec![]),
            "the record's own self-test (server.oracle.001) found cases that differ between two HAPI runs"
        );
        r
    })
}

/// `harness/config-roundtrip/hapi-8.12.0-results.json`.
pub fn config_record() -> &'static Value {
    static R: OnceLock<Value> = OnceLock::new();
    R.get_or_init(|| read_json(&repo().join("harness/config-roundtrip/hapi-8.12.0-results.json")))
}

pub fn probe_case(id: &str) -> &'static Value {
    probe_record()["cases"]
        .get(id)
        .unwrap_or_else(|| panic!("no recorded probe/live case {id}"))
}

/// Whether a recorded case sets `reset_cache` in its corpus (`harness/corpus/server-*.yaml`,
/// as the record holds the corpora): it leaves a CapabilityStatement generated for another
/// base in the cache, which the runner then regenerates with the default base. The record's
/// cases do not carry the field; `harness/server-probe/run.py` reads it from the corpus.
pub fn resets_cache(id: &str) -> bool {
    static IDS: OnceLock<Vec<String>> = OnceLock::new();
    IDS.get_or_init(|| {
        let mut ids = Vec::new();
        for (name, text) in probe_record()["corpora"].as_object().expect("corpora") {
            let docs = yaml_rust2::YamlLoader::load_from_str(text.as_str().expect("corpus text"))
                .unwrap_or_else(|e| panic!("harness/corpus/{name} is not YAML: {e}"));
            for case in docs[0]["cases"].as_vec().expect("cases") {
                if case["reset_cache"].as_bool() == Some(true) {
                    ids.push(case["id"].as_str().expect("a case id").to_string());
                }
            }
        }
        ids
    })
    .iter()
    .any(|c| c == id)
}

/// Whether a recorded case sets `listen_8080` in its corpus: its request carries no `Host`
/// header, so HAPI's answer holds the connector's own port (8080) and Frevo is graded listening
/// on 8080 (server.address.001-i), under [`PortLock`].
pub fn listens_on_8080(id: &str) -> bool {
    corpus_flag(id, "listen_8080")
}

fn corpus_flag(id: &str, flag: &str) -> bool {
    for text in probe_record()["corpora"]
        .as_object()
        .expect("corpora")
        .values()
    {
        let docs = yaml_rust2::YamlLoader::load_from_str(text.as_str().expect("corpus text"))
            .expect("a corpus is YAML");
        for case in docs[0]["cases"].as_vec().expect("cases") {
            if case["id"].as_str() == Some(id) {
                return case[flag].as_bool() == Some(true);
            }
        }
    }
    false
}

/// Recorded probe/live case ids covering a scenario.
pub fn probe_cases_for(scenario: &str) -> Vec<String> {
    let mut v: Vec<String> = probe_record()["cases"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, c)| {
            c["scenarios"]
                .as_array()
                .map(|a| a.iter().any(|s| s == scenario))
                .unwrap_or(false)
        })
        .map(|(k, _)| k.clone())
        .collect();
    v.sort();
    v
}

// ---------------------------------------------------------------------------------------
// the frevo process
// ---------------------------------------------------------------------------------------

pub fn frevo_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_frevo"))
}

pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[derive(Default, Clone)]
pub struct Launch {
    /// Copied into the working directory (`files/` of a config-roundtrip case).
    pub files: Option<PathBuf>,
    /// Copied to the test file-system root (`root/`).
    pub root: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub args: Vec<String>,
    /// `--server.port=<port>` is added (the case does not set the port itself).
    pub port: Option<u16>,
    /// The port whose listener means "started", when the configuration sets it itself
    /// (default: `port`).
    pub watch: Option<u16>,
}

pub struct Frevo {
    child: Child,
    pub port: Option<u16>,
    stdout: Arc<Mutex<Vec<String>>>,
    stderr: Arc<Mutex<Vec<String>>>,
    pub workdir: PathBuf,
}

/// How a start ended: listening on the port, or exited (status), or still running with no
/// listener after the wait.
pub enum Started {
    Listening(Frevo),
    Exited {
        status: i32,
        stdout: Vec<String>,
        stderr: Vec<String>,
    },
    Running(Frevo),
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn copy_tree(from: &Path, to: &Path) {
    if !from.is_dir() {
        return;
    }
    for entry in std::fs::read_dir(from).expect("read directory") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name().to_string_lossy().replace("%3A", ":"));
        if entry.file_type().expect("type").is_dir() {
            std::fs::create_dir_all(&target).expect("mkdir");
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::create_dir_all(to).expect("mkdir");
            std::fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

fn pump(r: impl std::io::Read + Send + 'static, into: Arc<Mutex<Vec<String>>>) {
    std::thread::spawn(move || {
        for line in BufReader::new(r).split(b'\n') {
            let Ok(line) = line else { break };
            let mut s = String::from_utf8_lossy(&line).into_owned();
            if s.ends_with('\r') {
                s.pop();
            }
            into.lock().unwrap().push(s);
        }
    });
}

impl Frevo {
    /// Starts `frevo` and waits until it listens on `port` (when given), exits, or `wait`
    /// passes.
    pub fn start(l: &Launch, wait: Duration) -> Started {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let base = std::env::temp_dir()
            .join("frevo-server-tests")
            .join(format!("{}-{}", std::process::id(), n));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("root");
        let workdir = root.join("app");
        std::fs::create_dir_all(&workdir).unwrap();
        if let Some(r) = &l.root {
            copy_tree(r, &root);
        }
        if let Some(f) = &l.files {
            copy_tree(f, &workdir);
        }
        let mut cmd = Command::new(frevo_bin());
        cmd.args(&l.args)
            .current_dir(&workdir)
            .env_clear()
            .env("FREVO_CONFIG_TEST_ROOT", &root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(p) = l.port {
            cmd.arg(format!("--server.port={p}"));
        }
        for (k, v) in &l.env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().expect("start frevo");
        let stdout = Arc::new(Mutex::new(Vec::new()));
        let stderr = Arc::new(Mutex::new(Vec::new()));
        pump(child.stdout.take().unwrap(), stdout.clone());
        pump(child.stderr.take().unwrap(), stderr.clone());
        let mut f = Frevo {
            child,
            port: l.watch.or(l.port),
            stdout,
            stderr,
            workdir,
        };
        let deadline = Instant::now() + wait;
        loop {
            if let Ok(Some(status)) = f.child.try_wait() {
                std::thread::sleep(Duration::from_millis(200)); // let the pumps drain
                return Started::Exited {
                    status: status.code().unwrap_or(-1),
                    stdout: f.stdout.lock().unwrap().clone(),
                    stderr: f.stderr.lock().unwrap().clone(),
                };
            }
            if let Some(p) = f.port {
                if TcpStream::connect(("127.0.0.1", p)).is_ok() {
                    return Started::Listening(f);
                }
            }
            if Instant::now() > deadline {
                return Started::Running(f);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Starts `frevo` that must listen; panics naming the missing capability otherwise.
    pub fn listening(l: &Launch) -> Frevo {
        match Frevo::start(l, Duration::from_secs(15)) {
            Started::Listening(f) => f,
            Started::Exited {
                status,
                stdout,
                stderr,
            } => panic!(
                "frevo exited with status {status} instead of listening on port {:?} \
                 (server.start.*, server.listen.001)\nstdout:\n{}\nstderr:\n{}",
                l.port,
                stdout.join("\n"),
                stderr.join("\n")
            ),
            Started::Running(f) => panic!(
                "frevo is running but does not listen on port {:?} (it must bind server.port, \
                 server.listen.004)\nstdout:\n{}",
                l.port,
                f.stdout().join("\n")
            ),
        }
    }

    pub fn stdout(&self) -> Vec<String> {
        self.stdout.lock().unwrap().clone()
    }

    pub fn stdout_len(&self) -> usize {
        self.stdout.lock().unwrap().len()
    }

    /// Sends one request and returns the answer with the standard output lines written
    /// meanwhile (the access line is written after the answer: wait until output is quiet).
    pub fn exchange(&self, req: &Value) -> (WireResponse, Vec<String>) {
        let port = self.port.expect("a port");
        let before = self.stdout_len();
        let resp = wire::send(port, req);
        let mut last = self.stdout_len();
        let mut quiet = 0;
        let until = Instant::now() + Duration::from_secs(3);
        while quiet < 3 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
            let now = self.stdout_len();
            quiet = if now == last { quiet + 1 } else { 0 };
            last = now;
        }
        let lines = self.stdout.lock().unwrap()[before..].to_vec();
        (resp, lines)
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn try_wait(&mut self) -> Option<i32> {
        self.child
            .try_wait()
            .ok()
            .flatten()
            .map(|s| s.code().unwrap_or(-1))
    }

    pub fn wait_exit(&mut self, timeout: Duration) -> Option<i32> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(c) = self.try_wait() {
                return Some(c);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    /// Sends SIGTERM (Unix); elsewhere the process is killed.
    pub fn terminate(&mut self) {
        self.signal("TERM");
    }

    /// Sends the signal named (`TERM`, `INT`; Unix); elsewhere the process is killed.
    pub fn signal(&mut self, name: &str) {
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .args([&format!("-{name}"), &self.child.id().to_string()])
                .status();
        }
        #[cfg(not(unix))]
        {
            let _ = name;
            let _ = self.child.kill();
        }
    }
}

impl Drop for Frevo {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------------------------------
// grading the probe and live corpora
// ---------------------------------------------------------------------------------------

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// A recorded case's exchanges, normalised as the HAPI side.
pub fn hapi_normalised(case: &Value) -> Vec<Value> {
    let rules = strings(&case["rules"]);
    let masks = strings(&case["access_log_masks"]);
    let cmp_log = case["compare_access_log"].as_bool().unwrap_or(false);
    let mut n = Normalizer::new(&rules, Some(wire::BASE), Side::Hapi);
    case["exchanges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|ex| {
            n.exchange(
                &wire::recorded(&ex["response"]),
                &strings(&ex["access_log"]),
                &masks,
                cmp_log,
            )
        })
        .collect()
}

/// Runs a recorded case against a running `frevo` and returns the normalised answers.
pub fn frevo_normalised(f: &Frevo, case: &Value) -> Vec<Value> {
    frevo_normalised_with(f, case, false)
}

/// [`frevo_normalised`], comparing the access lines also where the case does not
/// (`force_access_log`: DEV-0050 grades "no access line" on every case it names).
pub fn frevo_normalised_with(f: &Frevo, case: &Value, force_access_log: bool) -> Vec<Value> {
    let rules = strings(&case["rules"]);
    let masks = strings(&case["access_log_masks"]);
    let cmp_log = force_access_log || case["compare_access_log"].as_bool().unwrap_or(false);
    let logger = case["logger_name"].as_str().unwrap_or("fhirtest.access");
    let mut n = Normalizer::new(&rules, Some(wire::BASE), Side::Frevo);
    let mut out = Vec::new();
    for ex in case["exchanges"].as_array().unwrap() {
        let wait = ex["wait_s"].as_f64().unwrap_or(0.0);
        if wait > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(wait));
        }
        let (resp, lines) = f.exchange(&ex["request"]);
        out.push(n.exchange(&resp, &wire::access_lines(&lines, logger), &masks, cmp_log));
    }
    out
}

/// Starts one `frevo` per distinct `server_args` and grades every recorded case covering
/// `scenario`; panics with every difference.
pub fn grade_scenario(scenario: &str) {
    let ids = probe_cases_for(scenario);
    assert!(
        !ids.is_empty(),
        "no recorded case covers {scenario}: add one to harness/corpus/server-*.yaml and record it"
    );
    grade_cases(&ids);
}

pub fn grade_cases(ids: &[String]) {
    // (server arguments, listens on 8080) -> case ids
    type Group = ((Vec<String>, bool), Vec<String>);
    let mut groups: Vec<Group> = Vec::new();
    for id in ids {
        let key = (strings(&probe_case(id)["server_args"]), listens_on_8080(id));
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(id.clone()),
            None => groups.push((key, vec![id.clone()])),
        }
    }
    let mut failures = Vec::new();
    for ((args, on_8080), group) in groups {
        let _lock = on_8080.then(PortLock::take);
        let f = Frevo::listening(&Launch {
            args: args.clone(),
            port: Some(if on_8080 { 8080 } else { free_port() }),
            ..Default::default()
        });
        for id in group {
            if let Some(failure) = grade_one(&f, &id, probe_case(&id)) {
                failures.push(failure);
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) differ from HAPI 8.12.0:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Grades one recorded case (`case`, under the id `id`) against a running `frevo`: `None` when
/// both answers agree after the case's rules, else the difference. A case `id` names in
/// [`DEV0050_CASES`] is graded against DEV-0050's documented answer
/// ([`expected_by_dev0050`]); every other case against HAPI's own record, unchanged.
pub fn grade_one(f: &Frevo, id: &str, case: &Value) -> Option<String> {
    let dev0050 = DEV0050_CASES.contains(&id);
    let expected = if dev0050 {
        expected_by_dev0050(id, case)
    } else {
        match case["expect_as"].as_str() {
            // a DEV-nnnn case: Frevo answers what HAPI answers to the named case
            Some(other) => hapi_normalised(probe_case(other)),
            None => hapi_normalised(case),
        }
    };
    let actual = frevo_normalised_with(f, case, dev0050);
    if resets_cache(id) {
        // `harness/server-probe/run.py` `run_case`: regenerate the cached
        // CapabilityStatement with the default base; the answer is not compared.
        f.exchange(&serde_json::json!({
            "target": "/fhir/metadata",
            "headers": [["Cache-Control", "no-cache"]],
        }));
    }
    let deviation = if dev0050 {
        Some("DEV-0050")
    } else {
        case["deviation"].as_str()
    };
    (actual != expected).then(|| {
        format!(
            "case {id}{}:\n  HAPI : {}\n  frevo: {}",
            deviation.map(|d| format!(" ({d})")).unwrap_or_default(),
            serde_json::to_string(&expected).unwrap(),
            serde_json::to_string(&actual).unwrap()
        )
    })
}

// ---------------------------------------------------------------------------------------
// DEV-0050: the request targets the HTTP layer refuses
// ---------------------------------------------------------------------------------------

/// The recorded cases graded against DEV-0050 (docs/deviations.md; owner decision of
/// 2026-12-19, add-server-skeleton tasks.md task 34): requests whose target holds a byte
/// Tomcat refuses with its `400` page and `hyper` refuses with its own empty `400`. Exactly
/// these; any other case is compared with HAPI's record unchanged. The list lives here, not as
/// a `deviation:` tag in `harness/corpus/server-probe.yaml`, because the record holds the
/// corpus text and the tag would need a new HAPI recording to change nothing HAPI answers.
///
/// `server.listen.006-f` (config-roundtrip, `relaxed-query-chars` `{` and `|`) is not here:
/// `hyper` accepts both bytes, so Frevo answers those requests and they are graded unchanged.
pub const DEV0050_CASES: &[&str] = &["server.params.009-a", "server.params.009-b"];

/// The headers of Tomcat's error page that `hyper`'s empty `400` does not carry (DEV-0050:
/// "an empty body, no `Content-Type` and no `Server` header"; `Content-Language` is the
/// page's language, which an empty body does not have).
const DEV0050_PAGE_HEADERS: &[&str] = &["content-type", "content-language", "server"];

/// DEV-0050's documented answer to a recorded case: HAPI's own recorded exchange, normalised
/// with the case's rules, with only what DEV-0050 declares replaced: the body is empty and
/// Tomcat's page headers are absent. The status, every other header and the access lines are
/// HAPI's record; the access lines are compared even where the case does not compare them, and
/// must be none (no FHIR processing, no access line). Panics if HAPI's record is not Tomcat's
/// refusal page, so the entry cannot grade a case it does not describe.
pub fn expected_by_dev0050(id: &str, case: &Value) -> Vec<Value> {
    assert!(
        case["expect_as"].is_null() && case["deviation"].is_null(),
        "case {id}: graded against DEV-0050 but its corpus entry names another deviation"
    );
    let rules = strings(&case["rules"]);
    let masks = strings(&case["access_log_masks"]);
    let mut n = Normalizer::new(&rules, Some(wire::BASE), Side::Hapi);
    case["exchanges"]
        .as_array()
        .expect("exchanges")
        .iter()
        .enumerate()
        .map(|(i, ex)| {
            let resp = wire::recorded(&ex["response"]);
            let access = strings(&ex["access_log"]);
            assert!(
                resp.status == 400
                    && resp
                        .header("content-type")
                        .is_some_and(|t| t.starts_with("text/html"))
                    && String::from_utf8_lossy(&resp.body).contains("HTTP Status 400"),
                "case {id}: exchange {i} is graded against DEV-0050 but HAPI did not answer \
                 Tomcat's 400 page (status {})",
                resp.status
            );
            assert!(
                access.is_empty(),
                "case {id}: exchange {i} is graded against DEV-0050 but HAPI wrote an access \
                 line: {access:?}"
            );
            let mut own = n.exchange(&resp, &access, &masks, true);
            own["body"] = Value::String(String::new());
            own["headers"].as_array_mut().expect("headers").retain(|h| {
                let name = h[0].as_str().unwrap_or("").to_ascii_lowercase();
                !DEV0050_PAGE_HEADERS.contains(&name.as_str())
            });
            own
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// the fixed port
// ---------------------------------------------------------------------------------------

/// Held while a test runs a `frevo` whose configuration fixes the port itself (8080, the
/// packaged default): test binaries run in parallel, so they take turns through a lock file.
pub struct PortLock(PathBuf);

impl PortLock {
    pub fn take() -> PortLock {
        let p = std::env::temp_dir().join("frevo-server-tests-port-8080.lock");
        let until = Instant::now() + Duration::from_secs(600);
        loop {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&p)
            {
                Ok(_) => return PortLock(p),
                Err(_) => {
                    // a lock left by a killed run is stale after ten minutes
                    if let Ok(m) = std::fs::metadata(&p).and_then(|m| m.modified()) {
                        if m.elapsed()
                            .map(|e| e > Duration::from_secs(600))
                            .unwrap_or(false)
                        {
                            let _ = std::fs::remove_file(&p);
                        }
                    }
                    assert!(
                        Instant::now() < until,
                        "waited ten minutes for {}",
                        p.display()
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }
}

impl Drop for PortLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
