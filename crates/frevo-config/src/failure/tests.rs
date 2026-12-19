//! Unit tests of the failure output against the `config-roundtrip` record
//! (`harness/config-roundtrip/hapi-8.12.0-results.json`).
//!
//! Every case HAPI fails to start is launched as the integration tests run it (a temporary
//! root with the image's `WORKDIR /app`, design.md section 11), and its rendered standard
//! output is reduced to its config-related lines exactly as the oracle reduces HAPI's
//! (config.oracle.003, `tests/common/mod.rs` `config_lines`: timestamps and process ids
//! masked, the logger field kept, stack frames and every other line dropped, the
//! `Bindable@<hex>` hash masked) and compared with HAPI's recorded standard output reduced
//! the same way, as `assert_parity` compares them. Frevo must
//! write nothing outside the compared lines (config.error.009), and nothing to standard
//! error but the JVM-option notices HAPI's JVM printed (config.dump.006, config.error.007).
//! The process exit itself is the binary's (task 20).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

use super::*;
use crate::config_data::FileSystem;
use crate::config_data::tests::{graded_by_the_server, hapi, image_process, record};

fn harness() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harness/config-roundtrip")
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in entries {
        let entry = entry.expect("entry");
        // A case file name may hold %3A for ':' (config.source.035), which NTFS cannot hold;
        // the copy restores it, as tests/common/mod.rs `copy_tree` does.
        let target = to.join(entry.file_name().to_string_lossy().replace("%3A", ":"));
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

fn file_lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|t| {
            t.split('\n')
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Launches a case as `frevo-config effective` would in the integration tests.
fn launch_case(id: &str) -> Launch {
    let dir = harness().join("cases").join(id);
    launch_with(
        &dir,
        file_lines(&dir.join("args")),
        file_lines(&dir.join("env"))
            .into_iter()
            .map(|l| {
                let (n, v) = l.split_once('=').expect("NAME=value");
                (n.to_owned(), v.to_owned())
            })
            .collect(),
        id,
    )
}

/// Launches over a case directory's `files/` and `root/`, with these inputs.
fn launch_with(dir: &Path, args: Vec<String>, env: Vec<(String, String)>, id: &str) -> Launch {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir()
        .join("frevo-config-failure")
        .join(format!(
            "{id}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("root");
    let workdir = root.join("app");
    std::fs::create_dir_all(&workdir).expect("working directory");
    copy_tree(&dir.join("root"), &root);
    copy_tree(&dir.join("files"), &workdir);
    let inputs = ProcessInputs {
        args,
        env: env.clone(),
        process: image_process(),
    };
    let context = LoadContext {
        fs: FileSystem::at(Some(root), workdir),
        environment: env,
    };
    let launched = launch(&inputs, &context);
    let _ = std::fs::remove_dir_all(&base);
    launched
}

/// Launches inline files (name, content) with these arguments and no environment.
fn launch_files(files: &[(&str, &str)], args: &[&str]) -> Launch {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir()
        .join("frevo-config-failure-cases")
        .join(format!(
            "{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
    let _ = std::fs::remove_dir_all(&dir);
    let files_dir = dir.join("files");
    std::fs::create_dir_all(&files_dir).expect("files");
    for (name, content) in files {
        std::fs::write(files_dir.join(name), content).expect("write");
    }
    let launched = launch_with(
        &dir,
        args.iter().map(|a| (*a).to_owned()).collect(),
        Vec::new(),
        "inline",
    );
    let _ = std::fs::remove_dir_all(&dir);
    launched
}

fn failure(id: &str, launched: Launch) -> Failure {
    match launched.outcome {
        Err(f) => f,
        Ok(_) => panic!("{id}: starts"),
    }
}

// ---------------------------------------------------------------------------------------
// The oracle's reduction of an output to its config-related lines (tests/common/mod.rs)
// ---------------------------------------------------------------------------------------

/// `app` is every bracketed field before the thread: the application name and the
/// application group (config.error.011), each `[<value>] `, as `tests/common/mod.rs` has it.
struct LogLine<'a> {
    level: &'a str,
    pid: &'a str,
    app: &'a str,
    thread: &'a str,
    logger: &'a str,
    message: &'a str,
}

fn parse_log_line(line: &str) -> Option<LogLine<'_>> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}(?:Z|[+-]\d\d:\d\d)\s+([A-Z]+) (\d*) --- ((?:\[[^\]]*\] )*)\[([^\]]*)\] (.{40}) : (.*)$",
        )
        .expect("the log-line pattern")
    });
    let c = re.captures(line)?;
    Some(LogLine {
        level: c.get(1).map_or("", |m| m.as_str()),
        pid: c.get(2).map_or("", |m| m.as_str()),
        app: c.get(3).map_or("", |m| m.as_str()),
        thread: c.get(4).map_or("", |m| m.as_str()),
        logger: c.get(5).map_or("", |m| m.as_str()),
        message: c.get(6).map_or("", |m| m.as_str()),
    })
}

fn is_frame(line: &str) -> bool {
    if !line.starts_with('\t') {
        return false;
    }
    let t = line.trim_start_matches('\t');
    if t.starts_with("at ") {
        return true;
    }
    let Some(rest) = t.strip_prefix("... ") else {
        return false;
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && matches!(&rest[digits..], " more" | " common frames omitted")
}

fn masked(l: &LogLine<'_>) -> String {
    format!(
        "<ts> {:>5} {} --- {}[{}] {} : {}",
        l.level,
        if l.pid.is_empty() { "" } else { "<pid>" },
        l.app,
        l.thread,
        l.logger,
        l.message
    )
}

/// The config-related lines of an output and the lines outside them.
fn config_lines(stdout: &str) -> (Vec<String>, Vec<String>) {
    let lines: Vec<&str> = stdout.split('\n').collect();
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some(l) = parse_log_line(line) {
            if l.level == "ERROR"
                && (l.logger.contains("LoggingFailureAnalysisReporter")
                    || l.logger.contains("o.s.boot.SpringApplication"))
            {
                kept.push(masked(&l));
                for rest in &lines[i + 1..] {
                    if is_frame(rest) {
                        dropped.push((*rest).to_owned());
                    } else {
                        kept.push((*rest).to_owned());
                    }
                }
                while kept.last().is_some_and(String::is_empty) {
                    kept.pop();
                }
                return (kept, dropped);
            }
            if l.level == "WARN" && l.message.contains("cancelling refresh attempt") {
                kept.push(masked(&l));
                i += 1;
                continue;
            }
            if l.level == "INFO" && l.logger.contains("ConditionEvaluationReportLogger") {
                kept.push(masked(&l));
                i += 1;
                while i < lines.len() && parse_log_line(lines[i]).is_none() {
                    kept.push(lines[i].to_owned());
                    i += 1;
                }
                continue;
            }
        }
        if !line.is_empty() {
            dropped.push(line.to_owned());
        }
        i += 1;
    }
    (kept, dropped)
}

fn mask_identity_hash(line: &str) -> String {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"Bindable@[0-9a-f]+").expect("pattern"))
        .replace_all(line, "Bindable@<hex>")
        .into_owned()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("an array of lines")
        .iter()
        .map(|l| l.as_str().expect("a line").to_owned())
        .collect()
}

/// The JVM-option notices of config.source.023, in order.
fn jvm_notices(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .filter(|l| {
            l.starts_with("NOTE: Picked up JDK_JAVA_OPTIONS: ")
                || l.starts_with("Picked up JAVA_TOOL_OPTIONS: ")
        })
        .collect()
}

/// Compares one failing case with HAPI's record; the mismatch, if any.
fn compare(id: &str) -> Option<String> {
    let h = hapi(id);
    let launched = launch_case(id);
    if strings(&h["stdout"]).is_empty() {
        // The JVM refused to start (config.source.040-g, -h, -i): nothing on standard
        // output, and the JVM's whole standard error, as tests/source.rs compares it.
        let theirs = strings(&h["stderr"]);
        if launched.stderr != theirs {
            return Some(format!(
                "{id}: standard error {:?}, HAPI's JVM's {theirs:?}",
                launched.stderr
            ));
        }
        return match launched.outcome {
            Err(f) if f.stage == Stage::Jvm && f.stdout_at(0).is_empty() => None,
            Err(f) => Some(format!(
                "{id}: HAPI's JVM refuses; Frevo fails at {:?}:\n{}",
                f.stage,
                f.stdout_at(0)
            )),
            Ok(_) => Some(format!("{id}: HAPI's JVM refuses; Frevo starts")),
        };
    }
    let notices = jvm_notices(strings(&h["stderr"]));
    if launched.stderr != notices {
        return Some(format!(
            "{id}: standard error {:?}, HAPI's notices {notices:?}",
            launched.stderr
        ));
    }
    let failure = match launched.outcome {
        Err(f) => f,
        Ok(_) => return Some(format!("{id}: Frevo starts")),
    };
    let stdout = failure.stdout_at(1_765_000_000_123);
    let (ours, extra) = config_lines(&stdout);
    let ours: Vec<String> = ours.iter().map(|l| mask_identity_hash(l)).collect();
    // HAPI's standard output reduced the same way, as `assert_parity` does.
    let theirs: Vec<String> = config_lines(&strings(&h["stdout"]).join("\n"))
        .0
        .iter()
        .map(|l| mask_identity_hash(l))
        .collect();
    if theirs.is_empty() {
        return Some(format!("{id}: HAPI's record has no config-related line"));
    }
    if !extra.is_empty() {
        return Some(format!("{id}: lines outside the compared set: {extra:#?}"));
    }
    if ours != theirs {
        return Some(format!(
            "{id}: config-related lines differ\nFrevo:\n{}\nHAPI:\n{}",
            ours.join("\n"),
            theirs.join("\n")
        ));
    }
    None
}

// covers: config.error.001, config.error.002, config.error.003, config.error.004
// covers: config.error.005, config.error.006, config.error.007, config.error.008
/// The failing cases a deviation decides: Frevo's documented outcome is asserted by each
/// deviation's own test, not equality with HAPI's lines.
const DECIDED_BY_A_DEVIATION: [(&str, &str); 21] = [
    (
        "config.args.013",
        "DEV-0037: HAPI's JVM refuses a main class in JDK_JAVA_OPTIONS; Frevo starts",
    ),
    (
        "config.args.013-b",
        "DEV-0037: HAPI's JVM refuses -Xbogus; Frevo starts",
    ),
    (
        "config.args.013-c",
        "DEV-0037: HAPI's JVM stops on -Djava.home=/nonexist; Frevo starts",
    ),
    (
        "config.dump.007",
        "DEV-0035: logging.level.root: off silences HAPI's report; Frevo prints config.gate.005's",
    ),
    (
        "config.dump.007-b",
        "DEV-0035: HAPI's lines take the configured pattern; Frevo prints config.dump.006's",
    ),
    (
        "config.dump.007-c",
        "DEV-0035: HAPI's lines take the configured pattern; Frevo prints config.dump.006's",
    ),
    (
        "config.dump.007-d",
        "DEV-0035: HAPI's lines take the configured pattern; Frevo prints config.dump.006's",
    ),
    (
        "config.dump.007-e",
        "DEV-0035: HAPI's lines take the configured pattern; Frevo prints config.dump.006's",
    ),
    (
        "config.dump.007-f",
        "DEV-0035: HAPI fails on a logging setting; Frevo starts as config.source.002",
    ),
    (
        "config.dump.007-g",
        "DEV-0035: HAPI fails on a logging setting; Frevo starts as config.source.002",
    ),
    (
        "config.dump.007-h",
        "DEV-0035: debug prints HAPI's condition report; Frevo prints config.dump.006's",
    ),
    (
        "config.source.031",
        "DEV-0034: HAPI fetches an http: location; Frevo refuses it",
    ),
    (
        "config.source.031-c",
        "DEV-0034: HAPI fetches an https: location; Frevo refuses it",
    ),
    (
        "config.source.031-d",
        "DEV-0034: HAPI reads a jar: location; Frevo refuses it",
    ),
    (
        "config.source.031-e",
        "DEV-0034: HAPI fetches an ftp: location; Frevo refuses it",
    ),
    (
        "config.source.031-f",
        "DEV-0034: HAPI reads a nested: location; Frevo refuses it",
    ),
    (
        "config.unknown.009-b",
        "DEV-0036: HAPI fails for a name beneath a String; Frevo binds nothing and starts",
    ),
    (
        "config.yaml.017",
        "DEV-0038: SnakeYAML breaks the line at U+0085; Frevo starts",
    ),
    (
        "config.yaml.017-b",
        "DEV-0038: SnakeYAML breaks the line at U+2028; Frevo starts",
    ),
    (
        "config.yaml.017-c",
        "DEV-0038: SnakeYAML breaks the line at U+2029; Frevo starts",
    ),
    (
        "config.yaml.017-d",
        "DEV-0038: SnakeYAML cuts the snippet at its 1023-character window; Frevo by 75 characters",
    ),
];

/// The failing cases HAPI fails for a reason outside this change, which the delta requires
/// Frevo to start: graded by `startup::tests` (`OUTSIDE_THIS_CHANGE`) and `tests/read.rs`.
const OWNED_ELSEWHERE: [(&str, &str); 2] = [
    (
        "config.read.010-c",
        "design.md section 7, F-18 (add-server-skeleton); Frevo starts (config.read.010)",
    ),
    (
        "config.read.010-d",
        "design.md section 7, F-18 (add-server-skeleton); Frevo starts (config.read.010)",
    ),
];

/// The cases the record lists as failing only because the non-web probe cannot run them;
/// HAPI's real `Application` starts (the record's `runner_disagreements`,
/// add-server-skeleton `oracle-findings.md` O-5).
const STARTED_BY_THE_APPLICATION: [(&str, &str); 1] = [(
    "server.start.008-c",
    "web-application-type: servlet: the probe has no servlet container; the Application starts",
)];

/// How HAPI's record begins a failure of [`RENDERED_BY_THE_SERVER`]: its first config-related
/// line, timestamp and process id masked.
#[derive(Clone, Copy)]
enum Head {
    /// The reactive application context's `WARN` line with this exception
    /// (`spring.main.web-application-type: reactive`, server.start.008 and .020).
    Reactive(&'static str),
    /// The `WARN` line of the application context with this logger field (servlet,
    /// `AnnotationConfigApplicationContext` with `web-application-type: none`, reactive) with
    /// this exception.
    Warn(&'static str, &'static str),
    /// The failure analysis reporter's `ERROR` line (`APPLICATION FAILED TO START`).
    Analysis,
    /// `SpringApplication`'s `Application run failed` line.
    RunFailed,
}

impl Head {
    fn line(self) -> String {
        let fields = "<pid> --- [hapi-fhir-jpaserver-starter] [           main]";
        match self {
            Head::Reactive(exception) => format!(
                "<ts>  WARN {fields} onfigReactiveWebServerApplicationContext : Exception \
                 encountered during context initialization - cancelling refresh attempt: \
                 {exception}"
            ),
            Head::Warn(logger, exception) => format!(
                "<ts>  WARN {fields} {logger} : Exception encountered during context \
                 initialization - cancelling refresh attempt: {exception}"
            ),
            Head::Analysis => {
                format!("<ts> ERROR {fields} o.s.b.d.LoggingFailureAnalysisReporter   : ")
            }
            Head::RunFailed => {
                format!(
                    "<ts> ERROR {fields} o.s.boot.SpringApplication               : Application run failed"
                )
            }
        }
    }
}

const UNABLE_TO_START_REACTIVE: Head = Head::Reactive(
    "org.springframework.context.ApplicationContextException: Unable to start reactive web server",
);

/// The failing cases HAPI's real `Application` fails after the configuration layer this module
/// renders has succeeded: `spring.main.*` bound to `ApplicationProperties`, `spring.main.sources`,
/// and the reactive application context (design.md section 5, steps 2, 3 and 5). Their failure
/// is `frevo-server`'s `start` module's, and `crates/frevo-server/tests/startup.rs` grades
/// their whole output. Each entry names how HAPI's recorded config lines begin and one line
/// they hold, which [`rendered_by_the_server`] asserts against the record.
const RENDERED_BY_THE_SERVER: [(&str, &str, Head, &str); 14] = [
    (
        "server.start.007-a",
        "spring.main.banner-mode: bogus fails to bind to ApplicationProperties (server.start.007)",
        Head::Analysis,
        "Failed to bind properties under 'spring.main.banner-mode' to \
         org.springframework.boot.Banner$Mode:",
    ),
    (
        "server.start.007-b",
        "spring.main.web-application-type: bogus fails to bind to ApplicationProperties \
         (server.start.007)",
        Head::Analysis,
        "Failed to bind properties under 'spring.main.web-application-type' to \
         org.springframework.boot.WebApplicationType:",
    ),
    (
        "server.start.007-c",
        "spring.main.allow-circular-references: maybe fails to bind to ApplicationProperties \
         (server.start.007)",
        Head::Analysis,
        "Failed to bind properties under 'spring.main.allow-circular-references' to boolean:",
    ),
    (
        "server.start.007-d",
        "spring.main.lazy-initialization: 2 fails to bind to ApplicationProperties \
         (server.start.007)",
        Head::Analysis,
        "Failed to bind properties under 'spring.main.lazy-initialization' to boolean:",
    ),
    (
        "server.start.008-b",
        "web-application-type: reactive: HAPI has no reactive web server (server.start.008)",
        UNABLE_TO_START_REACTIVE,
        "Web application could not be started as there was no \
         org.springframework.boot.web.reactive.server.ReactiveWebServerFactory bean defined in \
         the context.",
    ),
    (
        "server.start.008-d",
        "reactive with hapi.fhir.custom_interceptor_classes (F-1): the reactive refusal comes first \
         (server.start.008, .020)",
        UNABLE_TO_START_REACTIVE,
        "Web application could not be started as there was no \
         org.springframework.boot.web.reactive.server.ReactiveWebServerFactory bean defined in \
         the context.",
    ),
    (
        "server.start.008-e",
        "reactive with server.port: not-a-number: F-17 fails in the reactive context \
         (server.start.008, .020)",
        Head::Reactive(
            "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process \
             import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: \
             Error processing condition on org.springframework.boot.actuate.autoconfigure.web.\
             server.ManagementContextAutoConfiguration$DifferentManagementContextConfiguration",
        ),
        "Failed to convert to type java.lang.Integer",
    ),
    (
        "server.start.020-m",
        "reactive with spring.main.cloud-platform: ${nope}: Actuator's health condition fails in \
         the reactive context (server.start.008, .020)",
        Head::Reactive(
            "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process \
             import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: \
             Error processing condition on org.springframework.boot.actuate.autoconfigure.health.\
             HealthEndpointAutoConfiguration",
        ),
        "Caused by: org.springframework.util.PlaceholderResolutionException: Could not resolve \
         placeholder 'nope' in value \"${nope}\"",
    ),
    (
        "server.start.026-i",
        "spring.main.sources: an empty source: Spring reads it as an XML resource and fails \
         (server.start.024, .026)",
        Head::RunFailed,
        "org.springframework.beans.factory.xml.XmlBeanDefinitionStoreException: Line 1 in XML \
         document from class path resource [] is invalid",
    ),
    (
        "server.start.020-e",
        "spring.main.banner-mode: bogus with server.port: abc: ApplicationProperties binds \
         before ServerProperties (server.start.020)",
        Head::Analysis,
        "Failed to bind properties under 'spring.main.banner-mode' to \
         org.springframework.boot.Banner$Mode:",
    ),
    (
        "server.start.020-f",
        "spring.main.sources: a.B with server.port: abc: the source fails before ServerProperties \
         binds (server.start.020)",
        Head::RunFailed,
        "java.lang.IllegalArgumentException: Invalid source 'a.B'",
    ),
    (
        "server.start.020-g",
        "spring.main.sources: a.B with server.servlet.context-path: x: the source fails before \
         the context path rule (server.start.020)",
        Head::RunFailed,
        "java.lang.IllegalArgumentException: Invalid source 'a.B'",
    ),
    (
        "server.start.024-a",
        "spring.main.sources: a.B: no such class (server.start.024)",
        Head::RunFailed,
        "java.lang.IllegalArgumentException: Invalid source 'a.B'",
    ),
    (
        "server.start.024-b",
        "spring.main.sources naming HAPI's Application: HAPI registers it twice; DEV-0042 grades \
         it as server.start.024-a (server.start.024)",
        Head::Analysis,
        "The bean 'application' could not be registered. A bean with that name has already been \
         defined and overriding is disabled.",
    ),
];

/// A case of [`RENDERED_BY_THE_SERVER`]: HAPI's real `Application` fails it, its config-related
/// lines begin with the entry's head and hold the entry's line, this module's configuration
/// layer starts it, and `frevo-server`'s start-up tests grade it.
fn rendered_by_the_server(id: &str, why: &str, head: Head, line: &str) -> Result<(), String> {
    let h = hapi(id);
    if h["exit"].as_i64() == Some(0) || h["runner"] != "application" {
        return Err(format!(
            "{id} is excluded ({why}) but it is not a failure of HAPI's real Application"
        ));
    }
    let lines = strings(&h["config_lines"]);
    let first = lines.first().cloned().unwrap_or_default();
    let expected = head.line();
    let matches = match head {
        Head::Reactive(_) | Head::Warn(..) => first.starts_with(&expected),
        Head::Analysis | Head::RunFailed => first == expected,
    };
    if !matches {
        return Err(format!(
            "{id} is excluded ({why}) but HAPI's first config line is {first:?}, not {expected:?}"
        ));
    }
    if !lines.iter().skip(1).any(|l| l == line) {
        return Err(format!(
            "{id} is excluded ({why}) but HAPI's config lines do not hold {line:?}"
        ));
    }
    // The configuration layer succeeds: the failure comes after it, in the server.
    if let Err(f) = launch_case(id).outcome {
        return Err(format!(
            "{id} is excluded ({why}) but the configuration layer fails it at {:?}:\n{}",
            f.stage,
            f.stdout_at(0)
        ));
    }
    graded_by_the_server(id).map_err(|e| format!("{id} is excluded ({why}) but {e}"))
}

const SERVLET: &str = "ConfigServletWebServerApplicationContext";
const REACTIVE: &str = "onfigReactiveWebServerApplicationContext";
const NONE: &str = "s.c.a.AnnotationConfigApplicationContext";
const PAGE_SIZE: &str =
    "Failed to bind properties under 'hapi.fhir.default-page-size' to java.lang.Integer:";
const READ_PARTITION_MODE: &str = "org.springframework.beans.factory.BeanDefinitionStoreException: \
     Failed to read candidate component class: URL \
     [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/common/\
     PartitionModeConfigurer.class]";

/// The failing cases this module's configuration layer fails in its `Refresh` stage while
/// HAPI's real `Application` fails first in a phase of `frevo-server`'s `start` module
/// (`spring.main.*` binding, `server.*` binding, the reactive or `none` application context):
/// the configuration layer's failure is held and reported in the phase where HAPI raises it
/// (add-server-skeleton design.md section 5, step 1; server.start.020, task 31), and
/// `crates/frevo-server/tests/startup.rs` grades the whole output. Each entry names how HAPI's
/// recorded config lines begin, one line they hold, and one line of the configuration layer's
/// own failure, which [`held_for_the_server`] asserts.
const HELD_FOR_THE_SERVER: [(&str, &str, Head, &str, &str); 5] = [
    (
        "server.start.008-f",
        "reactive with hapi.fhir.default_page_size: abc: the component scan fails in the \
         reactive context (server.start.008, .020)",
        Head::Warn(REACTIVE, READ_PARTITION_MODE),
        PAGE_SIZE,
        PAGE_SIZE,
    ),
    (
        "server.start.020-j",
        "spring.main.banner-mode: bogus with hapi.fhir.default_page_size: abc: \
         ApplicationProperties binds before the component scan (server.start.020)",
        Head::Analysis,
        "Failed to bind properties under 'spring.main.banner-mode' to \
         org.springframework.boot.Banner$Mode:",
        PAGE_SIZE,
    ),
    (
        "server.start.020-o",
        "server.address: not a host with hapi.fhir.cr.enabled: maybe: ServerProperties binds in \
         onRefresh, before the Cr property bean is created (server.start.020)",
        Head::Warn(
            SERVLET,
            "org.springframework.context.ApplicationContextException: Unable to start web server",
        ),
        "Failed to bind properties under 'server.address' to java.net.InetAddress:",
        "Failed to bind properties under 'hapi.fhir.cr.enabled' to java.lang.Boolean:",
    ),
    (
        "server.start.025-g",
        "web-application-type: none with hapi.fhir.default_page_size: abc: the component scan \
         fails in the AnnotationConfigApplicationContext (server.start.025, .020)",
        Head::Warn(NONE, READ_PARTITION_MODE),
        PAGE_SIZE,
        PAGE_SIZE,
    ),
    (
        "server.start.025-h",
        "web-application-type: none with hapi.fhir.custom-bean-packages: ${nope}: the import \
         candidates fail in the AnnotationConfigApplicationContext (server.start.025, .020)",
        Head::Warn(
            NONE,
            "org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process \
             import candidates for configuration class \
             [ca.uhn.fhir.jpa.starter.common.FhirServerConfigR4]: Could not resolve placeholder \
             'nope' in value \"${nope}\"",
        ),
        "Caused by: org.springframework.util.PlaceholderResolutionException: Could not resolve \
         placeholder 'nope' in value \"${nope}\"",
        "Caused by: org.springframework.util.PlaceholderResolutionException: Could not resolve \
         placeholder 'nope' in value \"${nope}\"",
    ),
];

/// A case of [`HELD_FOR_THE_SERVER`]: HAPI's real `Application` fails it, its config-related
/// lines begin with the entry's head and hold the entry's line, this module's configuration
/// layer fails it in its `Refresh` stage with output holding the entry's own line and differing
/// from HAPI's (else the case is this module's to compare), and `frevo-server`'s start-up tests
/// grade it.
fn held_for_the_server(
    id: &str,
    why: &str,
    head: Head,
    line: &str,
    ours: &str,
) -> Result<(), String> {
    let h = hapi(id);
    if h["exit"].as_i64() == Some(0) || h["runner"] != "application" {
        return Err(format!(
            "{id} is held ({why}) but it is not a failure of HAPI's real Application"
        ));
    }
    let lines = strings(&h["config_lines"]);
    let first = lines.first().cloned().unwrap_or_default();
    let expected = head.line();
    let matches = match head {
        Head::Reactive(_) | Head::Warn(..) => first.starts_with(&expected),
        Head::Analysis | Head::RunFailed => first == expected,
    };
    if !matches {
        return Err(format!(
            "{id} is held ({why}) but HAPI's first config line is {first:?}, not {expected:?}"
        ));
    }
    if !lines.iter().skip(1).any(|l| l == line) {
        return Err(format!(
            "{id} is held ({why}) but HAPI's config lines do not hold {line:?}"
        ));
    }
    match launch_case(id).outcome {
        Err(f) if f.stage == Stage::Refresh => {
            let out = f.stdout_at(0);
            if !out.split('\n').any(|l| l == ours) {
                return Err(format!(
                    "{id} is held ({why}) but the configuration layer's failure does not hold \
                     {ours:?}:\n{out}"
                ));
            }
        }
        Err(f) => {
            return Err(format!(
                "{id} is held ({why}) but the configuration layer fails it at {:?}, not Refresh",
                f.stage
            ));
        }
        Ok(_) => {
            return Err(format!(
                "{id} is held ({why}) but the configuration layer starts it"
            ));
        }
    }
    if compare(id).is_none() {
        return Err(format!(
            "{id} is held ({why}) but the configuration layer already prints HAPI's lines"
        ));
    }
    graded_by_the_server(id).map_err(|e| format!("{id} is held ({why}) but {e}"))
}

/// The failing cases whose expectation waits for the owner (tasks/blockers.md).
const PENDING_THE_OWNER: [(&str, &str); 1] = [(
    "config.placeholder.016-d",
    "HAPI's StackOverflowError output differs between runs; owner decision open \
     (tasks/blockers.md, 2026-12-16, item 2)",
)];

// covers: config.error.009, config.error.010, config.dump.006
// DEV-0033
#[test]
fn every_failing_case_prints_hapis_config_lines() {
    let cases = record()["cases"].as_object().expect("cases");
    let failing: Vec<&String> = cases
        .iter()
        .filter(|(_, v)| v["exit"].as_i64() != Some(0))
        .map(|(id, _)| id)
        .collect();
    // 315 of the record's 1067 cases: the 305 of the 1026-case record, none of which changed
    // its outcome, and 10 of the 41 cases add-server-skeleton task 30 added (server.start.008-f,
    // 020-j, -m, -n, -o, -p, 025-g, -h, 026-f, -i; counted from the record, exit != 0).
    assert_eq!(failing.len(), 315, "the record's failing cases");
    let excluded = |id: &str| {
        DECIDED_BY_A_DEVIATION
            .iter()
            .chain(&OWNED_ELSEWHERE)
            .chain(&STARTED_BY_THE_APPLICATION)
            .chain(&PENDING_THE_OWNER)
            .any(|(c, _)| *c == id)
            || RENDERED_BY_THE_SERVER.iter().any(|(c, ..)| *c == id)
            || HELD_FOR_THE_SERVER.iter().any(|(c, ..)| *c == id)
    };
    for (id, why) in DECIDED_BY_A_DEVIATION
        .iter()
        .chain(&OWNED_ELSEWHERE)
        .chain(&STARTED_BY_THE_APPLICATION)
        .chain(&PENDING_THE_OWNER)
    {
        assert!(
            failing.iter().any(|f| f == id),
            "{id} is excluded ({why}) but HAPI does not fail it"
        );
    }
    for (id, why, head, line) in RENDERED_BY_THE_SERVER {
        assert!(
            failing.iter().any(|f| *f == id),
            "{id} is excluded ({why}) but HAPI does not fail it"
        );
        if let Err(e) = rendered_by_the_server(id, why, head, line) {
            panic!("{e}");
        }
    }
    for (id, why, head, line, ours) in HELD_FOR_THE_SERVER {
        assert!(
            failing.iter().any(|f| *f == id),
            "{id} is held ({why}) but HAPI does not fail it"
        );
        if let Err(e) = held_for_the_server(id, why, head, line, ours) {
            panic!("{e}");
        }
    }
    let mismatches: Vec<String> = failing
        .iter()
        .filter(|id| !excluded(id))
        .filter_map(|id| compare(id))
        .collect();
    assert!(
        mismatches.is_empty(),
        "{} of {} failing cases differ:\n\n{}",
        mismatches.len(),
        failing.len(),
        mismatches.join("\n\n")
    );
}

// covers: config.error.002, config.dump.006
// DEV-0033
#[test]
fn the_failure_analysis_output_line_by_line() {
    let f = failure("config.error.002", launch_case("config.error.002"));
    assert_eq!(f.stage, Stage::Refresh);
    assert_eq!(f.pid, Some(1));
    assert_eq!(f.application, "[hapi-fhir-jpaserver-starter] ");
    let out = f.stdout_at(1_765_000_000_123);
    let lines: Vec<&str> = out.split('\n').collect();
    assert_eq!(
        lines,
        [
            "2025-12-06T05:46:40.123Z  WARN 1 --- [hapi-fhir-jpaserver-starter] [           main] ConfigServletWebServerApplicationContext : Exception encountered during context initialization - cancelling refresh attempt: org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/common/PartitionModeConfigurer.class]",
            "2025-12-06T05:46:40.123Z ERROR 1 --- [hapi-fhir-jpaserver-starter] [           main] o.s.b.d.LoggingFailureAnalysisReporter   : ",
            "",
            "***************************",
            "APPLICATION FAILED TO START",
            "***************************",
            "",
            "Description:",
            "",
            "Failed to bind properties under 'hapi.fhir.graphql-enabled' to java.lang.Boolean:",
            "",
            "    Property: hapi.fhir.graphql-enabled",
            "    Value: \"Y\"",
            "    Origin: URL [file:config/application.yaml] - 3:22",
            "    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value 'Y')",
            "",
            "Action:",
            "",
            "Update your application's configuration",
            "",
            "",
        ]
    );
}

// covers: config.error.007, config.error.008
// DEV-0033
#[test]
fn the_run_failed_output_before_the_context_has_no_pid_and_no_name() {
    let f = failure("config.yaml.003", launch_case("config.yaml.003"));
    assert_eq!(f.stage, Stage::Environment);
    assert_eq!(f.pid, None);
    assert_eq!(f.application, "");
    let out = f.stdout_at(0);
    assert!(
        out.starts_with(
            "1970-01-01T00:00:00.000Z ERROR  --- [           main] o.s.boot.SpringApplication               : Application run failed\n\nwhile constructing a mapping\n"
        ),
        "{out}"
    );
    assert!(out.ends_with("        ^\n\n\n"), "{out:?}");
    let f = failure("config.gate.005", launch_case("config.gate.005"));
    assert_eq!(f.stage, Stage::Refresh);
    assert_eq!(
        f.application, "",
        "the gate.005 family sets no application name"
    );
    let out = f.stdout_at(0);
    assert!(
        out.ends_with(
            "Caused by: java.lang.NullPointerException: Cannot invoke \"String.toUpperCase()\" because the return value of \"org.springframework.core.env.Environment.getProperty(String)\" is null\n\n"
        ),
        "{out}"
    );
}

// covers: config.error.008
// DEV-0033
#[test]
fn the_condition_report_line() {
    let f = failure("config.unknown.005", launch_case("config.unknown.005"));
    let out = f.stdout_at(0);
    assert!(out.contains(
        "1970-01-01T00:00:00.000Z  INFO 1 --- [hapi-fhir-jpaserver-starter] [           main] .s.b.a.l.ConditionEvaluationReportLogger : \n\nError starting ApplicationContext. To display the condition evaluation report re-run your application with 'debug' enabled.\n1970-01-01T00:00:00.000Z ERROR 1 "
    ), "{out}");
}

#[test]
fn timestamps_are_utc_with_milliseconds() {
    assert_eq!(timestamp(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(timestamp(1_765_000_000_123), "2025-12-06T05:46:40.123Z");
    assert_eq!(timestamp(951_782_400_007), "2000-02-29T00:00:00.007Z");
}

// covers: config.error.002
#[test]
fn an_invalid_config_data_value_is_reported_as_a_binding_failure() {
    // Unrecorded (tasks/blockers.md, task 11 A.2, task 12 B.1 and B.7): Spring Boot's
    // `BindFailureAnalyzer` over the lenient enum and Boolean converters.
    let f = failure(
        "on-not-found",
        launch_files(&[], &["--spring.config.on-not-found=bogus"]),
    );
    assert_eq!(f.stage, Stage::Environment);
    let out = f.stdout_at(0);
    let want = "Failed to bind properties under 'spring.config.on-not-found' to org.springframework.boot.context.config.ConfigDataNotFoundAction:\n\n    Property: spring.config.on-not-found\n    Value: \"bogus\"\n    Origin: \"spring.config.on-not-found\" from property source \"commandLineArgs\"\n    Reason: failed to convert java.lang.String to org.springframework.boot.context.config.ConfigDataNotFoundAction (caused by java.lang.IllegalArgumentException: No enum constant org.springframework.boot.context.config.ConfigDataNotFoundAction.bogus)\n\nAction:\n\nUpdate your application's configuration. The following values are valid:\n\n    FAIL\n    IGNORE\n";
    assert!(out.contains(want), "{out}");
    assert!(out.starts_with(
        "1970-01-01T00:00:00.000Z ERROR  --- [           main] o.s.b.d.LoggingFailureAnalysisReporter   : \n\n"
    ));

    let f = failure(
        "validate",
        launch_files(&[], &["--spring.profiles.validate=maybe"]),
    );
    let out = f.stdout_at(0);
    assert!(
        out.contains("    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value 'maybe')\n\nAction:\n\nUpdate your application's configuration\n"),
        "{out}"
    );

    let f = failure(
        "cloud",
        launch_files(
            &[(
                "application.yaml",
                "spring.config.activate.on-cloud-platform: kube\n",
            )],
            &[],
        ),
    );
    let out = f.stdout_at(0);
    assert!(
        out.contains("(caused by java.lang.IllegalArgumentException: No enum constant org.springframework.boot.cloud.CloudPlatform.kube)\n\nAction:\n\nUpdate your application's configuration. The following values are valid:\n\n    AZURE_APP_SERVICE\n    CLOUD_FOUNDRY\n    HEROKU\n    KUBERNETES\n    NOMAD\n    NONE\n    SAP\n"),
        "{out}"
    );
}

// covers: config.error.008
// DEV-0033
#[test]
fn the_application_name_and_group_fields_follow_the_logging_system() {
    // `LoggingSystemProperties`: `spring.application.group` is a field too, and
    // `logging.include-application-*: false` drops a field (tasks/blockers.md, task 19).
    let bad = "hapi.fhir.default_page_size: abc\n";
    let app = |args: &[&str]| {
        failure("app", launch_files(&[("application.yaml", bad)], args)).application
    };
    assert_eq!(app(&[]), "[hapi-fhir-jpaserver-starter] ");
    assert_eq!(
        app(&["--spring.application.group=g"]),
        "[hapi-fhir-jpaserver-starter] [g] "
    );
    assert_eq!(app(&["--logging.include-application-name=false"]), "");
    assert_eq!(
        app(&[
            "--logging.include-application-name=no",
            "--spring.application.group=g"
        ]),
        "[g] "
    );
    assert_eq!(app(&["--spring.application.name="]), "");
    assert_eq!(
        app(&["--spring.application.name=${nope}"]),
        "[${nope}] ",
        "read leniently"
    );
    let out = failure("app", launch_files(&[("application.yaml", bad)], &[])).stdout_at(0);
    assert!(out.contains(" WARN 1 --- [hapi-fhir-jpaserver-starter] [           main] "));

    // A name the logging system cannot resolve fails before the context, in the run-failed
    // form.
    let f = failure(
        "circular",
        launch_files(
            &[],
            &["--spring.application.name=${spring.application.name}"],
        ),
    );
    assert_eq!(f.stage, Stage::Environment);
    assert!(
        f.stdout_at(0).contains(
            "\n\norg.springframework.util.PlaceholderResolutionException: Circular placeholder reference 'spring.application.name' in value \"${spring.application.name}\""
        ),
        "{}",
        f.stdout_at(0)
    );
    let f = failure(
        "include",
        launch_files(&[], &["--logging.include-application-name=maybe"]),
    );
    assert_eq!(f.stage, Stage::Environment);
    let out = f.stdout_at(0);
    assert!(
        out.contains("\n\norg.springframework.core.convert.ConversionFailedException: Failed to convert from type [java.lang.String] to type [java.lang.Boolean] for value [maybe]\nCaused by: java.lang.IllegalArgumentException: Invalid boolean value 'maybe'\n\n"),
        "{out}"
    );
}

// covers: config.error.001, config.dump.006
// DEV-0033
#[test]
fn a_valid_configuration_starts_and_a_jvm_failure_writes_only_to_standard_error() {
    let launched = launch_files(&[], &[]);
    assert!(launched.stderr.is_empty());
    let effective = launched.outcome.expect("the packaged configuration starts");
    assert_eq!(
        effective.started.reads.get(startup::FHIR_VERSION),
        Some("R4")
    );

    let dir = std::env::temp_dir().join(format!("frevo-config-failure-jvm-{}", std::process::id()));
    let launched = launch_with(
        &dir,
        Vec::new(),
        vec![("JAVA_TOOL_OPTIONS".to_owned(), "-Dx='a".to_owned())],
        "jvm",
    );
    let f = failure("jvm", launched.clone());
    assert_eq!(f.stage, Stage::Jvm);
    assert_eq!(f.stdout_at(0), "");
    assert!(!launched.stderr.is_empty());
    assert_eq!(Failure::EXIT_STATUS, 1);
}

// covers: config.error.006
#[test]
fn a_property_spelled_two_ways_fails_in_the_run_failed_form() {
    // DEV-0032: Frevo's own failure, naming both spellings and their origins.
    let f = failure("config.relaxed.007", launch_case("config.relaxed.007"));
    let out = f.stdout_at(0);
    assert_eq!(f.events.len(), 1, "no WARN or INFO line: {out}");
    assert!(
        out.contains(": Application run failed\n\nProperty 'hapi.fhir.default-page-size'"),
        "{out}"
    );
    assert!(out.contains("defaultPageSize") && out.contains("default_page_size"));
    assert!(out.contains("application.yaml"));
}
