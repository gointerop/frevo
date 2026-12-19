//! Frevo server binary.
//!
//! The process starts as HAPI FHIR JPA Server Starter 8.12.0's `Application` starts: the
//! configuration layer of `frevo-config`, then `spring.main.*` and `server.*` and the
//! start-up checks of [`start`] (server.start.*), and only then binds its listener on
//! `server.port` and `server.address` (server.listen.*). A failed start writes HAPI's failure
//! output to standard output and exits with status 1, having bound no socket
//! (server.start.021). `SIGTERM` ends the process with status 143 after the shutdown
//! `server.shutdown` selects (server.listen.009).
#![forbid(unsafe_code)]

use std::io::Write as _;
use std::process::ExitCode;

use frevo_config::config_data::LoadContext;
use frevo_config::failure::Failure;
use frevo_config::sources::{ProcessInfo, ProcessInputs};
use frevo_server::accesslog::{AccessLog, Writer};
use frevo_server::address::{AddressStrategy, Connection};
use frevo_server::listen::{self, Listener};
use frevo_server::negotiate::Defaults;
use frevo_server::start::{self, Shutdown};

use std::sync::Arc;

use axum::Router;
use axum::extract::Request;
#[cfg(test)]
use axum::response::Response;
use frevo_server::capability::{Cache, Generator, Settings, Wiring};
use frevo_server::cors::Cors;
use frevo_server::pipeline::{Handler, Pipeline, RequestContext};
#[cfg(test)]
use serde_json::{Value, json};

/// Software version reported in the startup log line.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The CapabilityStatement this change's wiring generates, as a JSON value (the unit tests'
/// view of [`Generator`]; the server writes its bytes).
#[cfg(test)]
fn capability_statement() -> Value {
    let generated = Generator::new(&Wiring::skeleton(), Settings::default())
        .generate("http://localhost:8080/fhir");
    serde_json::from_slice(generated.encoded().compact()).unwrap_or(Value::Null)
}

/// The conformance handler (`GET`/`HEAD [base]/metadata`, `OPTIONS [base]`): the
/// CapabilityStatement from the cache (generated for the request's server base when the cache
/// holds none, has expired or `Cache-Control: no-cache` asks), written as the request
/// negotiated it, with its `Content-Location` (server.metadata.*, server.header.006).
fn metadata_handler(cache: Arc<Cache>) -> Handler {
    Arc::new(move |context: &RequestContext, request: &Request| {
        cache
            .statement(&context.server_address, request.headers())
            .respond(context)
    })
}

/// The FHIR servlet: every request beneath `/fhir` runs the pipeline (design.md section 4),
/// negotiated with the configured defaults (server.negotiate.008, .011), with CORS when gate
/// `cors` is on (server.cors.*) and the access log (server.log.*); the context path is the
/// listener's ([`listen::mount`]).
fn app(
    defaults: Defaults,
    address: AddressStrategy,
    generator: Generator,
    cors: Option<Cors>,
    access: Option<AccessLog>,
) -> Router {
    Pipeline::new(metadata_handler(Arc::new(Cache::new(generator))))
        .with_defaults(defaults)
        .with_address_strategy(address)
        .with_cors(cors)
        .with_access_log(access)
        .router()
}

/// The FHIR servlet with `metadata` as its conformance handler and the class defaults (the
/// tests' seam for a handler of their own).
#[cfg(test)]
fn app_with(metadata: Handler) -> Router {
    Pipeline::new(metadata).router()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let env: Vec<(String, String)> = std::env::vars_os()
        .map(|(n, v)| {
            (
                n.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect();
    let context = LoadContext::new(&env);
    let inputs = ProcessInputs {
        args,
        env,
        process: ProcessInfo::current(),
    };
    let (stderr, outcome) = start::start(&inputs, &context);
    {
        let mut err = std::io::stderr().lock();
        for line in &stderr {
            let _ = writeln!(err, "{line}");
        }
        let _ = err.flush();
    }
    match outcome {
        Ok(started) => serve(&started),
        Err(failure) => {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(failure.stdout().as_bytes());
            let _ = out.flush();
            ExitCode::from(u8::try_from(Failure::EXIT_STATUS).unwrap_or(1))
        }
    }
}

/// The exit status of a JVM ended by a signal: `128` plus the signal's number.
const EXIT_SIGTERM: u8 = 143;
const EXIT_SIGINT: u8 = 130;

/// Waits for `SIGTERM` or `SIGINT` and returns the exit status the JVM would end with.
async fn termination() -> u8 {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => tokio::select! {
                _ = term.recv() => EXIT_SIGTERM,
                _ = tokio::signal::ctrl_c() => EXIT_SIGINT,
            },
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
                EXIT_SIGINT
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
        EXIT_SIGINT
    }
}

/// Binds the listener and serves until a signal ends the process (server.listen.004, .009).
/// A negative `server.port` starts no connector: the process keeps running and answers
/// nothing (server.start.003). A bind failure is the connector's start failure
/// (server.listen.005).
fn serve(started: &start::Started) -> ExitCode {
    let port = started.server.effective_port();
    // Tomcat's request threads are `http-nio-<port>-exec-<n>`; the access line's thread
    // field shows them (server.log.001)
    let exec = std::sync::atomic::AtomicUsize::new(1);
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name_fn(move || {
            let n = exec.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            format!("http-nio-{port}-exec-{n}")
        })
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "frevo: cannot start the runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let address = started
        .server
        .address()
        .unwrap_or(std::net::IpAddr::from([0, 0, 0, 0]));
    let shutdown = started.server.shutdown();
    let timeout = started.lifecycle.timeout_per_shutdown_phase();
    let app_properties = started.effective.started.properties.bean("hapi.fhir");
    let defaults = Defaults::from_app(app_properties);
    let strategy = AddressStrategy::from_app(app_properties);
    let generator = Generator::new(&Wiring::skeleton(), Settings::from_app(app_properties));
    let writer = match Writer::stdout() {
        Ok(w) => w,
        Err(e) => {
            let _ = writeln!(
                std::io::stderr(),
                "frevo: cannot start the access-log writer: {e}"
            );
            return ExitCode::FAILURE;
        }
    };
    let access = AccessLog::from_app(
        app_properties,
        started.lines.pid,
        &started.lines.application,
        Some(writer.clone()),
    );
    let router = listen::mount_with_valve(
        app(
            defaults,
            strategy,
            generator,
            Cors::from_app(app_properties),
            Some(access),
        ),
        Listener::new(&started.server),
        started.valve.clone(),
    );
    let status = runtime.block_on(async move {
        let Ok(port) = u16::try_from(port) else {
            // `TomcatServletWebServerFactory`: auto-start only when the port is not negative.
            return Ok(termination().await);
        };
        let listener = match tokio::net::TcpListener::bind((address, port)).await {
            Ok(l) => l,
            Err(e) => return Err(started.connector_failure(port, &e)),
        };
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "info".into()),
            )
            .init();
        if let Ok(local) = listener.local_addr() {
            tracing::info!(addr = %local, version = VERSION, "frevo listening");
        }
        // Each waiter registers for the signals itself, so both see the one that comes.
        let signalled = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(EXIT_SIGTERM));
        let recorded = signalled.clone();
        let server = std::future::IntoFuture::into_future(
            axum::serve(
                listener,
                router.into_make_service_with_connect_info::<Connection>(),
            )
            .with_graceful_shutdown(async move {
                recorded.store(termination().await, std::sync::atomic::Ordering::SeqCst);
            }),
        );
        let deadline = async {
            let status = termination().await;
            if shutdown == Shutdown::Graceful {
                // `WebServerGracefulShutdownLifecycle`: no new connection is accepted and
                // every request in flight may complete within `timeout-per-shutdown-phase`;
                // whatever still runs then is aborted with the process.
                tokio::time::sleep(timeout).await;
            }
            status
        };
        let status = tokio::select! {
            _ = server => signalled.load(std::sync::atomic::Ordering::SeqCst),
            status = deadline => status,
        };
        Ok(status)
    });
    match status {
        Ok(code) => {
            // the access lines of the requests answered so far
            writer.flush(std::time::Duration::from_secs(5));
            let _ = std::io::stdout().flush();
            // the connections still open are closed with the process, as the JVM closes them
            std::process::exit(i32::from(code));
        }
        Err(failure) => {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(failure.stdout().as_bytes());
            let _ = out.flush();
            ExitCode::from(u8::try_from(Failure::EXIT_STATUS).unwrap_or(1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// covers: server.metadata.001
    #[test]
    fn capability_statement_is_a_capability_statement() {
        let cs = capability_statement();
        assert_eq!(cs["resourceType"], "CapabilityStatement");
        assert_eq!(cs["status"], "active");
        assert_eq!(cs["fhirVersion"], "4.0.1");
        assert_eq!(cs["software"]["name"], "Frevo");
    }

    /// covers: server.metadata.002
    ///
    /// Rewritten for the MODIFIED scenario (add-server-skeleton): with this change's wiring
    /// `rest[0].resource` holds exactly the `OperationDefinition` entry with `read` that HAPI's
    /// conformance provider contributes, and nothing else is advertised. The same is graded
    /// against the binary in `tests/metadata.rs` and in full by the probe corpus.
    #[test]
    fn only_the_operation_definition_read_is_advertised() {
        let cs = capability_statement();
        assert_eq!(cs["rest"][0]["mode"], "server");
        let resources = cs["rest"][0]["resource"]
            .as_array()
            .expect("rest[0].resource");
        assert_eq!(
            resources.len(),
            1,
            "exactly one entry: OperationDefinition (server.metadata.014)"
        );
        assert_eq!(resources[0]["type"], "OperationDefinition");
        assert_eq!(resources[0]["interaction"], json!([{"code": "read"}]));
        assert!(
            cs["rest"][0].get("interaction").is_none(),
            "no system interaction"
        );
        assert!(cs["rest"][0].get("operation").is_none(), "no operation");
    }
    /// covers: server.error.007
    ///
    /// The in-process test of an internal error whose exception has no message (as an escaped
    /// `StackOverflowError` has none in HAPI). The injected failing handler panics with a
    /// payload that is not a string, the Rust counterpart of a message-less throwable, and
    /// the server's own router (`app_with`, which `app()` is with the bootstrap handler)
    /// runs it as the handler of `GET /fhir/metadata`, so the answer is whatever the server's
    /// error handling makes of it. Expected: `500`, an OperationOutcome whose one issue has
    /// `severity` `error`, `code` `processing` and no `diagnostics`.
    ///
    /// Task 12 moved the handler from a route added to `app()` to the pipeline's handler seam:
    /// an axum route added after the fact bypasses the pipeline (and every layer of the
    /// router), so no error handling of the server can see its panic; a handler of a later
    /// change runs at stage 11, where the pipeline catches it. The assertions are unchanged.
    #[tokio::test]
    async fn an_internal_error_with_no_message_has_no_diagnostics() {
        use std::io::{Read, Write};
        let router = app_with(Arc::new(|_: &RequestContext, _: &Request| -> Response {
            std::panic::panic_any(())
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("address");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        let buf = tokio::task::spawn_blocking(move || {
            let mut s = std::net::TcpStream::connect(addr).expect("connect");
            s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .expect("timeout");
            s.write_all(
                b"GET /fhir/metadata HTTP/1.1\r\nHost: localhost\r\n\
                  Accept: application/fhir+json\r\nConnection: close\r\n\r\n",
            )
            .expect("write");
            let mut buf = Vec::new();
            let _ = s.read_to_end(&mut buf);
            buf
        })
        .await
        .expect("client");
        let text = String::from_utf8_lossy(&buf).into_owned();
        assert!(
            text.starts_with("HTTP/1.1 500 "),
            "an internal error is answered 500 (server.error.007); got {:?}",
            text.lines()
                .next()
                .unwrap_or("<connection closed with no answer>")
        );
        let (head, body) = text.split_once("\r\n\r\n").expect("head and body");
        let body = if head
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked")
        {
            let mut out = String::new();
            let mut rest = body;
            while let Some((size, tail)) = rest.split_once("\r\n") {
                let n = usize::from_str_radix(size.trim(), 16).expect("chunk size");
                if n == 0 {
                    break;
                }
                out.push_str(&tail[..n]);
                rest = &tail[n + 2..];
            }
            out
        } else {
            body.to_string()
        };
        let oo: Value = serde_json::from_str(&body).expect("an OperationOutcome body");
        assert_eq!(oo["resourceType"], "OperationOutcome");
        let issues = oo["issue"].as_array().expect("issue");
        assert_eq!(issues.len(), 1, "exactly one issue: {oo}");
        assert_eq!(issues[0]["severity"], "error");
        assert_eq!(issues[0]["code"], "processing");
        assert!(
            issues[0].get("diagnostics").is_none(),
            "no diagnostics when the error has no message: {oo}"
        );
    }
}
