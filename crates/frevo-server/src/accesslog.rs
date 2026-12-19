// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/LoggingInterceptor.java
// (`handleException`, `processingCompletedNormally`, `MyLookup`) and
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/interceptor/api/Pointcut.java
// (`SERVER_PROCESSING_COMPLETED_NORMALLY`'s log-and-swallow),
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/util/UrlUtil.java (`escapeUrlParam`) and
// hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/model/primitive/IdDt.java
// (`toUnqualified`, simplified) at 7ab4c7c7c49281496faa1b3c2498a652457669ae,
// hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java
// (`loggingInterceptor`) at 377e6eba316920082e6a90551b488e4599a71eb8, and
// org.hl7.fhir.core/org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/model/IdType.java
// (`setParts`, `getValue`) at 73c432b5f43ddbce979978a760ec4aa81e929094 (pinned in
// `reference/PINS.md`; the path as `frevo-path`'s `src/eval/navigate.rs` cites it).
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., Copyright 2014-present University
// Health Network, and Copyright HL7, Inc. and contributors, licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: the lookup reads the pipeline's request context; the
// expansion restates the behaviour of commons-text `StringSubstitutor` with its defaults and
// the console line restates Spring Boot's console pattern (config.error.011), neither of
// which is in `reference/`; lines are written by one writer thread; no Java code is
// translated.

//! The access log (server.log.*): HAPI's `LoggingInterceptor`, as the starter configures it
//! from `hapi.fhir.logger.*`, writing to standard output in the console layout of HAPI's
//! packaged logback configuration.
//!
//! - A request that completes normally (pipeline stage 12) writes one line from
//!   `logger.format` (server.log.001); one that ends in an error (stage E2) writes one line
//!   from `logger.error_format` when `logger.log_exceptions` is on (server.log.004). A
//!   pre-processing answer (a CORS preflight or rejection) and every request outside the FHIR
//!   servlet write none (server.log.005).
//! - The template is expanded as commons-text `StringSubstitutor` expands it with
//!   `LoggingInterceptor`'s arguments (`${`, `}`, escape `\`) and its defaults: the
//!   value delimiter `:-`, a substituted value expanded again, a variable that refers to
//!   itself an `IllegalStateException` (server.log.002). [`expand`] runs that algorithm on
//!   the line's own buffer.
//! - A failure while expanding the normal line is swallowed, as
//!   `SERVER_PROCESSING_COMPLETED_NORMALLY` logs and swallows every `Throwable` of its hooks:
//!   the answer is already written and no access line is written (server.log.009, case
//!   `server.log.009-a`).
//! - Each line is formatted on the request's task into a buffer reused per thread, with the
//!   lookup's scratch space, so a line allocates nothing once the buffers have grown, and is
//!   appended to the buffer of one writer thread (design.md section 10): a slow standard
//!   output stalls requests only once that buffer is full, and lines keep the order requests
//!   completed in.
//! - `logging.*` settings do not reach it (`DEV-0035`, server.log.007).

use std::cell::RefCell;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::http::header::{CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, Method};
use frevo_config::binder::BeanValue;
use frevo_config::config::{Key, OptBool, Str, app as keys};
use frevo_config::descriptor::app_properties::LOGGER;

use crate::error::FhirError;
use crate::negotiate;
use crate::params;
use crate::pipeline::RequestContext;
use crate::route::SERVLET_PATH;

/// `AppProperties.Logger.name`.
const NAME: Key<Str> = Key::new(&LOGGER, "name");
/// `AppProperties.Logger.format`.
const FORMAT: Key<Str> = Key::new(&LOGGER, "format");
/// `AppProperties.Logger.error_format`.
const ERROR_FORMAT: Key<Str> = Key::new(&LOGGER, "error-format");
/// `AppProperties.Logger.log_exceptions`.
const LOG_EXCEPTIONS: Key<OptBool> = Key::new(&LOGGER, "log-exceptions");

/// `AppProperties.Logger`'s class default of `name`.
pub const DEFAULT_NAME: &str = "fhirtest.access";
/// `AppProperties.Logger`'s class default of `error_format`.
pub const DEFAULT_ERROR_FORMAT: &str = "ERROR - ${requestVerb} ${requestUrl}";
/// `AppProperties.Logger`'s class default of `format` (config.key.002: its second half repeats
/// its first).
pub const DEFAULT_FORMAT: &str = concat!(
    "Path[${servletPath}] Source[${requestHeader.x-forwarded-for}] ",
    "Operation[${operationType} ${operationName} ${idOrResourceName}] ",
    "UA[${requestHeader.user-agent}] Params[${requestParameters}] ",
    "ResponseEncoding[${responseEncodingNoDefault}] ",
    "Operation[${operationType} ${operationName} ${idOrResourceName}] ",
    "UA[${requestHeader.user-agent}] Params[${requestParameters}] ",
    "ResponseEncoding[${responseEncodingNoDefault}]",
);

/// What one request tells the lookup (`MyLookup`'s request, response, request details and
/// exception).
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// The request context of the pipeline.
    pub context: &'a RequestContext,
    /// The request headers, as the servlet sees them (after the forwarded-header valve).
    pub headers: &'a HeaderMap,
    /// The response headers written so far (`${responseId}` reads `Location`).
    pub response: Option<&'a HeaderMap>,
    /// `RequestDetails.getRestOperationType()`'s code, once handler selection chose a binding.
    pub operation: Option<&'static str>,
    /// The resource name `populateRequestDetailsFromRequestPath` set, also when the path was
    /// then refused.
    pub resource_name: Option<&'a str>,
    /// The raw request body, when the pipeline read it (`${requestBodyFhir}`).
    pub body: Option<&'a axum::body::Bytes>,
    /// The exception of the error line; `None` on the normal line.
    pub exception: Option<&'a FhirError>,
}

/// The `LoggingInterceptor` the starter registers, with its writer.
#[derive(Debug)]
pub struct AccessLog {
    format: Box<str>,
    error_format: Box<str>,
    log_exceptions: bool,
    /// ` INFO <pid> --- <application fields>`.
    level_pid_app: Box<str>,
    /// `<logger, %-40.40logger{39}> : `.
    logger_field: Box<str>,
    writer: Option<Writer>,
}

impl AccessLog {
    /// The interceptor `StarterJpaConfig.loggingInterceptor` builds from `hapi.fhir.logger`
    /// (server.log.008): a `null` or blank setting, which fails HAPI's start
    /// (`Validate.notBlank`, server.start.*), keeps the class default here. `pid` and
    /// `application` are the console line's process id and application fields; `writer`
    /// receives the lines (`None` formats them and drops them, for tests).
    #[must_use]
    pub fn from_app(
        app: Option<&BeanValue>,
        pid: u32,
        application: &str,
        writer: Option<Writer>,
    ) -> Self {
        let logger = app.and_then(|a| a.read(keys::LOGGER));
        let text = |key: Key<Str>, default: &str| -> Box<str> {
            logger
                .and_then(|l| l.read(key))
                .filter(|s| !is_blank(s))
                .unwrap_or(default)
                .into()
        };
        Self::new(
            &text(NAME, DEFAULT_NAME),
            &text(FORMAT, DEFAULT_FORMAT),
            &text(ERROR_FORMAT, DEFAULT_ERROR_FORMAT),
            logger.and_then(|l| l.read(LOG_EXCEPTIONS)).unwrap_or(true),
            pid,
            application,
            writer,
        )
    }

    /// The interceptor with the given settings.
    #[must_use]
    pub fn new(
        name: &str,
        format: &str,
        error_format: &str,
        log_exceptions: bool,
        pid: u32,
        application: &str,
        writer: Option<Writer>,
    ) -> Self {
        Self {
            format: format.into(),
            error_format: error_format.into(),
            log_exceptions,
            level_pid_app: format!("  INFO {pid} --- {application}").into(),
            logger_field: format!("{} : ", logger_field(name)).into(),
            writer,
        }
    }

    /// Stage 12 (`processingCompletedNormally`): the normal line, unless its expansion fails
    /// (server.log.009).
    pub fn completed_normally(&self, facts: &Facts<'_>) {
        // `SERVER_PROCESSING_COMPLETED_NORMALLY` logs and swallows a failure
        let _ = self.log(&self.format, facts);
    }

    /// Stage E2 (`handleException`): the error line when `log_exceptions` is on
    /// (server.log.004). `false` when expanding it fails: the exception escapes
    /// `handleRequest`, since `SERVER_HANDLE_EXCEPTION` swallows nothing, and the container
    /// answers instead of the FHIR server (records `server.log.004-c`, `server.log.002-k`).
    pub fn handle_exception(&self, facts: &Facts<'_>) -> bool {
        if !self.log_exceptions {
            return true;
        }
        self.log(&self.error_format, facts)
    }

    /// Formats the line in this thread's buffer and hands its bytes to the writer; `false`
    /// when expanding it fails, and nothing is written.
    fn log(&self, template: &str, facts: &Facts<'_>) -> bool {
        LINE.with(|buffer| {
            let mut line = buffer.borrow_mut();
            line.clear();
            let written = self.write_line(template, facts, &mut line);
            if written {
                if let Some(w) = &self.writer {
                    w.write(line.as_bytes());
                }
            }
            written
        })
    }

    /// The whole console line for `template`, `None` when expanding it fails.
    #[must_use]
    pub fn line(&self, template: &str, facts: &Facts<'_>) -> Option<String> {
        let mut line = String::new();
        self.write_line(template, facts, &mut line).then_some(line)
    }

    /// Appends the console line for `template` to `line`; `false` when expanding it fails.
    fn write_line(&self, template: &str, facts: &Facts<'_>, line: &mut String) -> bool {
        line.reserve(96 + self.level_pid_app.len() + self.logger_field.len() + 2 * template.len());
        write_timestamp(line, now_millis());
        line.push_str(&self.level_pid_app);
        THREAD_FIELD.with(|t| line.push_str(t));
        line.push(' ');
        line.push_str(&self.logger_field);
        let start = line.len();
        line.push_str(template);
        let mut failed = false;
        let expanded = SCRATCH.with(|s| {
            let mut scratch = s.borrow_mut();
            expand(line, start, &mut scratch, &mut |key, out| {
                lookup_checked(facts, key, out, &mut failed)
            })
        });
        line.push('\n');
        expanded.is_ok() && !failed
    }

    /// The normal-line template.
    #[must_use]
    pub fn format(&self) -> &str {
        &self.format
    }

    /// The error-line template.
    #[must_use]
    pub fn error_format(&self) -> &str {
        &self.error_format
    }
}

// ---------------------------------------------------------------------------------------
// the writer thread
// ---------------------------------------------------------------------------------------

/// How many bytes of lines may wait for the writer before a request blocks.
const CAPACITY: usize = 4 * 1024 * 1024;

/// How long the writer sleeps between polls while lines keep coming.
const POLL: Duration = Duration::from_millis(1);

/// How many empty polls the writer makes before it waits to be woken.
const IDLE_POLLS: u32 = 100;

/// What the requests and the writer share: the lines not yet written, in completion order.
#[derive(Debug, Default)]
struct State {
    pending: Vec<u8>,
    /// Bytes appended and bytes written since the start (for [`Writer::flush`]).
    appended: u64,
    written: u64,
    /// The writer waits on [`Shared::wake`] and must be woken.
    writer_waiting: bool,
    /// Requests blocked on a full buffer and flushes waiting, on [`Shared::drained`].
    drain_waiters: usize,
}

#[derive(Debug, Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    drained: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The access log's writer: one thread writing the lines requests append to a shared buffer,
/// in the order they were appended. Appending copies the line under a lock and allocates
/// nothing once the buffer has grown; the thread polls while lines keep coming, so a request
/// never wakes it, and a request blocks only while [`CAPACITY`] bytes wait (design.md
/// section 10).
#[derive(Debug, Clone)]
pub struct Writer {
    shared: Arc<Shared>,
}

impl Writer {
    /// Starts the writer thread for standard output.
    ///
    /// # Errors
    ///
    /// When the operating system refuses the thread.
    pub fn stdout() -> std::io::Result<Self> {
        Self::spawn(|bytes| {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(bytes);
            let _ = out.flush();
        })
    }

    /// Starts a writer thread handing each batch of lines to `sink`.
    ///
    /// # Errors
    ///
    /// When the operating system refuses the thread.
    pub fn spawn(mut sink: impl FnMut(&[u8]) + Send + 'static) -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let theirs = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("access-log".into())
            .spawn(move || run_writer(&theirs, &mut sink))?;
        Ok(Self { shared })
    }

    /// Appends one line; while the buffer is full, waits for the writer, as a blocking
    /// appender waits.
    fn write(&self, line: &[u8]) {
        let shared = &*self.shared;
        let mut state = shared.lock();
        while state.pending.len() >= CAPACITY {
            if state.writer_waiting {
                state.writer_waiting = false;
                shared.wake.notify_one();
            }
            state.drain_waiters += 1;
            state = shared
                .drained
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            state.drain_waiters -= 1;
        }
        state.pending.extend_from_slice(line);
        state.appended += line.len() as u64;
        if state.writer_waiting {
            state.writer_waiting = false;
            shared.wake.notify_one();
        }
    }

    /// Waits, at most `timeout`, until every line appended before has been written.
    pub fn flush(&self, timeout: Duration) {
        let shared = &*self.shared;
        let deadline = std::time::Instant::now() + timeout;
        let mut state = shared.lock();
        // the lines appended so far woke the writer if it waited
        let target = state.appended;
        state.drain_waiters += 1;
        while state.written < target {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            state = shared
                .drained
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        state.drain_waiters -= 1;
    }
}

/// The writer's loop: swaps the shared buffer for its own and writes it outside the lock.
/// While lines keep coming it polls every [`POLL`]; after [`IDLE_POLLS`] empty polls it waits
/// to be woken by the next line.
fn run_writer(shared: &Shared, sink: &mut dyn FnMut(&[u8])) {
    let mut batch: Vec<u8> = Vec::with_capacity(64 * 1024);
    let mut idle = 0;
    loop {
        let mut state = shared.lock();
        if state.pending.is_empty() {
            if idle < IDLE_POLLS {
                drop(state);
                idle += 1;
                std::thread::sleep(POLL);
                continue;
            }
            while state.pending.is_empty() {
                state.writer_waiting = true;
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            state.writer_waiting = false;
        }
        idle = 0;
        std::mem::swap(&mut state.pending, &mut batch);
        drop(state);
        sink(&batch);
        let written = batch.len() as u64;
        batch.clear();
        let mut state = shared.lock();
        state.written += written;
        let notify = state.drain_waiters > 0;
        drop(state);
        if notify {
            shared.drained.notify_all();
        }
    }
}

// ---------------------------------------------------------------------------------------
// the console line
// ---------------------------------------------------------------------------------------

thread_local! {
    /// `[%15.15t]` of the current thread: its name right-aligned in fifteen characters,
    /// truncated from the left.
    static THREAD_FIELD: String = {
        let current = std::thread::current();
        let name = current.name().unwrap_or("main");
        let chars: Vec<char> = name.chars().collect();
        let tail: String = chars[chars.len().saturating_sub(15)..].iter().collect();
        format!("[{tail:>15}]")
    };

    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default());

    /// The line being formatted on this thread, reused.
    static LINE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// `%-40.40logger{39}`: the name abbreviated towards 39 characters as logback's
/// `TargetLengthBasedClassNameAbbreviator` does, truncated from the left to 40 characters,
/// padded on the right to 40.
#[must_use]
pub fn logger_field(name: &str) -> String {
    let abbreviated = abbreviate(name, 39);
    let chars: Vec<char> = abbreviated.chars().collect();
    let tail: String = chars[chars.len().saturating_sub(40)..].iter().collect();
    format!("{tail:<40}")
}

/// logback's `TargetLengthBasedClassNameAbbreviator.abbreviate`: package segments shortened
/// to their first character, left to right, until the name fits `target`; the last segment
/// is never shortened.
fn abbreviate(name: &str, target: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    let len = chars.len();
    if len < target {
        return name.to_owned();
    }
    let Some(rightmost_dot) = chars.iter().rposition(|&c| c == '.') else {
        return name.to_owned();
    };
    let last_segment = len - rightmost_dot;
    let left_target = target.saturating_sub(last_segment);
    let left_len = len - last_segment;
    let max_trim = left_len.saturating_sub(left_target);
    let mut out = String::with_capacity(len);
    let mut trimmed = 0;
    let mut in_dot = true;
    let mut i = 0;
    while i < rightmost_dot {
        let c = chars[i];
        if c == '.' {
            if trimmed >= max_trim {
                break;
            }
            out.push(c);
            in_dot = true;
        } else if in_dot {
            out.push(c);
            in_dot = false;
        } else {
            trimmed += 1;
        }
        i += 1;
    }
    out.extend(&chars[i..]);
    out
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// [`write_timestamp`] of `epoch_millis` as a string.
pub(crate) fn iso_timestamp(epoch_millis: i64) -> String {
    let mut out = String::with_capacity(24);
    write_timestamp(&mut out, epoch_millis);
    out
}

/// `yyyy-MM-dd'T'HH:mm:ss.SSSXXX` in UTC (config.error.011).
fn write_timestamp(out: &mut String, epoch_millis: i64) {
    let days = epoch_millis.div_euclid(86_400_000);
    let ms = epoch_millis.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let secs = ms / 1000;
    let _ = write!(
        out,
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        ms % 1000
    );
}

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------------------------------------------------------------------------------------
// `StringSubstitutor`
// ---------------------------------------------------------------------------------------

/// The expansion's reusable space: the looked-up value and the stack of variable names being
/// substituted (`priorVariables`).
#[derive(Debug, Default)]
pub struct Scratch {
    value: String,
    names: String,
    stack: Vec<usize>,
}

/// `IllegalStateException: Infinite loop in property interpolation of …` (server.log.009).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle;

const PREFIX: &[u8] = b"${";
const SUFFIX: u8 = b'}';
const ESCAPE: u8 = b'\\';
const DELIMITER: &[u8] = b":-";

/// `StringSubstitutor.replace` of `buf[offset..]` in place, with prefix `${`, suffix `}`,
/// escape `\` and the defaults: the value delimiter `:-`, no substitution in variable names,
/// substitution in values, no exception for an undefined variable, escapes not preserved.
/// `lookup` writes a variable's value and returns `false` for `null`.
///
/// # Errors
///
/// [`Cycle`] when a variable's value refers to the variable itself.
pub fn expand(
    buf: &mut String,
    offset: usize,
    scratch: &mut Scratch,
    lookup: &mut dyn FnMut(&str, &mut String) -> bool,
) -> Result<(), Cycle> {
    scratch.names.clear();
    scratch.stack.clear();
    let length = buf.len() - offset;
    substitute(buf, offset, length, scratch, lookup).map(|_| ())
}

/// `StringSubstitutor.substitute(builder, offset, length, priorVariables)`: the change in
/// length.
fn substitute(
    buf: &mut String,
    offset: usize,
    length: usize,
    scratch: &mut Scratch,
    lookup: &mut dyn FnMut(&str, &mut String) -> bool,
) -> Result<isize, Cycle> {
    let mut buf_end = offset + length;
    let mut pos = offset;
    let mut esc_pos: Option<usize> = None;
    let mut length_change: isize = 0;
    'outer: while pos < buf_end {
        if !matches_at(buf.as_bytes(), pos, buf_end, PREFIX) {
            pos += 1;
            continue;
        }
        if pos > offset && buf.as_bytes()[pos - 1] == ESCAPE {
            // mark the escape for deletion if a complete variable follows
            esc_pos = Some(pos - 1);
        }
        let start_pos = pos;
        pos += PREFIX.len();
        while pos < buf_end {
            if buf.as_bytes()[pos] != SUFFIX {
                pos += 1;
                continue;
            }
            if let Some(escape) = esc_pos.take() {
                // delete the escape; scanning resumes inside the variable
                buf.remove(escape);
                length_change -= 1;
                buf_end -= 1;
                pos = start_pos + 1;
                continue 'outer;
            }
            let name_start = start_pos + PREFIX.len();
            let name_end = pos;
            pos += 1;
            let end_pos = pos;
            // the name and the default: the first `:-` before any `${`
            let expr = &buf.as_bytes()[name_start..name_end];
            let mut split = None;
            for i in 0..expr.len() {
                if expr[i..].starts_with(PREFIX) {
                    break;
                }
                if expr[i..].starts_with(DELIMITER) {
                    split = Some(i);
                    break;
                }
            }
            let (name_range, default_range) = match split {
                Some(i) => (
                    name_start..name_start + i,
                    Some(name_start + i + DELIMITER.len()..name_end),
                ),
                None => (name_start..name_end, None),
            };
            // `checkCyclicSubstitution`, then push the name
            let name = &buf[name_range];
            let mut from = 0;
            for &end in &scratch.stack {
                if &scratch.names[from..end] == name {
                    return Err(Cycle);
                }
                from = end;
            }
            let mark = scratch.names.len();
            scratch.names.push_str(name);
            scratch.stack.push(scratch.names.len());
            // resolve
            scratch.value.clear();
            let found = lookup(&scratch.names[mark..], &mut scratch.value);
            let resolved = if found {
                true
            } else if let Some(range) = default_range {
                scratch.value.push_str(&buf[range]);
                true
            } else {
                false
            };
            if resolved {
                let var_len = scratch.value.len();
                buf.replace_range(start_pos..end_pos, &scratch.value);
                let mut change = substitute(buf, start_pos, var_len, scratch, lookup)?;
                change += signed(var_len) - signed(end_pos - start_pos);
                pos = offset_by(pos, change);
                buf_end = offset_by(buf_end, change);
                length_change += change;
            }
            scratch.stack.pop();
            scratch.names.truncate(mark);
            continue 'outer;
        }
    }
    Ok(length_change)
}

fn matches_at(bytes: &[u8], pos: usize, end: usize, pattern: &[u8]) -> bool {
    pos + pattern.len() <= end && &bytes[pos..pos + pattern.len()] == pattern
}

fn signed(n: usize) -> isize {
    isize::try_from(n).unwrap_or(isize::MAX)
}

fn offset_by(n: usize, change: isize) -> usize {
    n.checked_add_signed(change).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------
// `MyLookup`
// ---------------------------------------------------------------------------------------

/// `LoggingInterceptor.MyLookup.lookup` (server.log.002): writes the value of `key` to `out`;
/// `false` is Java's `null` (`exceptionMessage` on the normal line), which leaves the
/// variable as it is unless it has a default.
pub fn lookup(facts: &Facts<'_>, key: &str, out: &mut String) -> bool {
    lookup_checked(facts, key, out, &mut false)
}

/// [`lookup`], setting `failed` when the value cannot be produced: `${requestBodyFhir}` of a
/// body that does not decompress (`ServletRequestDetails.loadRequestContents` throws; record
/// `server.log.002-k`).
fn lookup_checked(facts: &Facts<'_>, key: &str, out: &mut String, failed: &mut bool) -> bool {
    let context = facts.context;
    match key {
        "operationType" => out.push_str(facts.operation.unwrap_or_default()),
        // no extended operation is wired: any other operation type has no name
        "operationName" => {}
        "id" => {
            write_id(context, out);
        }
        "servletPath" => out.push_str(SERVLET_PATH),
        "idOrResourceName" => {
            if !write_id(context, out) {
                out.push_str(facts.resource_name.unwrap_or_default());
            }
        }
        "requestParameters" => write_parameters(&context.params, out),
        "remoteAddr" => out.push_str(&context.servlet.remote_addr),
        "responseEncodingNoDefault" => {
            if let Some(encoding) = context.negotiated.requested {
                out.push_str(encoding.name());
            }
        }
        "exceptionMessage" => match facts.exception.and_then(FhirError::exception_message) {
            Some(message) => out.push_str(message),
            None => return false,
        },
        "requestUrl" => context.servlet.write_request_url(out),
        "requestVerb" => out.push_str(method_name(&context.method)),
        "requestBodyFhir" => {
            if !write_body(facts, out) {
                *failed = true;
            }
        }
        "processingTimeMillis" => {
            let _ = write!(out, "{}", context.elapsed().as_millis());
        }
        "requestId" => out.push_str(&context.request_id),
        "responseId" => {
            if let Some(location) = facts
                .response
                .and_then(|h| h.get(LOCATION))
                .map(|v| latin1_str(v.as_bytes()))
            {
                if !is_blank(&location) {
                    out.push_str(&unqualified_id(&location));
                }
            }
        }
        _ => match key.strip_prefix("requestHeader.") {
            // `getHeader`: the first value of the name in any case, its bytes ISO-8859-1
            Some(name) => {
                if let Some(value) = facts.headers.get(name) {
                    push_latin1(out, value.as_bytes());
                }
            }
            None => out.push_str("!VAL!"),
        },
    }
    true
}

fn method_name(method: &Method) -> &str {
    method.as_str()
}

/// `RequestDetails.getId().getValue()`: a `PUT`'s `Content-Location` as set, else
/// `IdType.setParts(null, resourceName, id, version)` as written; `false` when the request
/// has no id.
fn write_id(context: &RequestContext, out: &mut String) -> bool {
    // `id.setValue(contentLocation)`: the value as it was set
    if let Some(value) = context.path.content_location.as_deref() {
        out.push_str(value);
        return true;
    }
    let Some(id) = context.path.id.as_deref() else {
        return false;
    };
    if id.starts_with("urn:") {
        out.push_str(id);
        return true;
    }
    let start = out.len();
    if let Some(resource) = context
        .path
        .resource_name
        .as_deref()
        .filter(|r| !is_blank(r))
    {
        out.push_str(resource);
    }
    if out.len() > start && !is_blank(id) {
        out.push('/');
    }
    if !is_blank(id) {
        out.push_str(id);
    } else if context
        .path
        .version
        .as_deref()
        .is_some_and(|v| !is_blank(v))
    {
        out.push('/');
    }
    if let Some(version) = context.path.version.as_deref().filter(|v| !is_blank(v)) {
        out.push_str("/_history/");
        out.push_str(version);
    }
    true
}

/// `${requestParameters}` (server.log.006): `?` then `name=value` for each value, joined by
/// `&`, in the map's order, each escaped by `UrlUtil.escapeUrlParam`.
fn write_parameters(params: &params::Params, out: &mut String) {
    let mut first = true;
    for (name, values) in params.iter() {
        for value in values {
            out.push(if first { '?' } else { '&' });
            first = false;
            escape_url_param(name, out);
            out.push('=');
            escape_url_param(value, out);
        }
    }
}

/// `UrlUtil.escapeUrlParam`: `URLEncoder.encode(…, UTF-8)` with `+` written as `%20`: only
/// `A`-`Z`, `a`-`z`, `0`-`9`, `-`, `_`, `.` and `*` unescaped, every other UTF-8 byte as
/// `%XX` in upper case.
pub fn escape_url_param(s: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'*') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0xF)]));
        }
    }
}

/// `${requestBodyFhir}`: the request contents as UTF-8 when the request's `Content-Type`,
/// before any `;` and trimmed, is a FHIR content type (`EncodingEnum.forContentType`).
/// `false` when the contents cannot be loaded: a `Content-Encoding: gzip` body that does not
/// decompress.
fn write_body(facts: &Facts<'_>, out: &mut String) -> bool {
    if !reads_body(facts.headers) {
        return true;
    }
    let contents = match &facts.context.contents {
        Some(contents) => Some(contents.clone()),
        None => match facts.body {
            Some(raw) => match params::request_contents(facts.headers, raw.clone()) {
                Ok(contents) => Some(contents),
                Err(_) => return false,
            },
            None => None,
        },
    };
    if let Some(contents) = contents {
        out.push_str(&String::from_utf8_lossy(&contents));
    }
    true
}

/// Whether `${requestBodyFhir}` would load the request's contents: its `Content-Type`, before
/// any `;` and trimmed, is a FHIR content type. The pipeline then reads the body first.
#[must_use]
pub fn reads_body(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .is_some_and(|v| is_fhir_type(v.as_bytes()))
}

fn is_fhir_type(content_type: &[u8]) -> bool {
    let before = content_type
        .iter()
        .position(|&b| b == b';')
        .map_or(content_type, |i| &content_type[..i]);
    negotiate::for_content_type(java_trim(before), false).is_some()
}

/// `new IdDt(location).toUnqualified().getValue()`: `<type>/<id>` or
/// `<type>/<id>/_history/<version>` from the end of the URL.
fn unqualified_id(location: &str) -> String {
    let (head, version) = match location.find("/_history/") {
        Some(i) => (&location[..i], Some(&location[i + "/_history/".len()..])),
        None => (location, None),
    };
    let id_index = head.rfind('/');
    let id = id_index.map_or(head, |i| &head[i + 1..]);
    let resource = id_index.filter(|&i| i > 0).map(|i| {
        let before = &head[..i];
        before.rfind('/').map_or(before, |t| &before[t + 1..])
    });
    let mut out = String::new();
    if let Some(r) = resource.filter(|r| !r.is_empty()) {
        out.push_str(r);
        out.push('/');
    }
    out.push_str(id);
    if let Some(v) = version {
        out.push_str("/_history/");
        out.push_str(v);
    }
    out
}

fn push_latin1(out: &mut String, bytes: &[u8]) {
    if bytes.is_ascii() {
        // ASCII is its own ISO-8859-1 and UTF-8
        out.push_str(std::str::from_utf8(bytes).unwrap_or_default());
    } else {
        out.extend(bytes.iter().map(|&b| char::from(b)));
    }
}

fn latin1_str(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// commons-lang `isBlank`.
fn is_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// `String.trim`.
fn java_trim(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&b| b > b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&b| b > b' ').map_or(start, |e| e + 1);
    &s[start..end]
}

#[cfg(test)]
mod tests;
