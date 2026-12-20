//! `path.quantity.042`: the server-facing worker reads no UCUM data.
//!
//! ```text
//! cargo test -p frevo-path --test path_quantity_no_ucum
//! ```
//!
//! The engine's UCUM data is process-wide (`FREVO_UCUM_ESSENCE`, or data
//! installed with `install_ucum_essence`, fixed by the first quantity
//! operation that needs it). So the scenario needs a process in which the file
//! the variable names does not exist and nothing has been installed. The test
//! re-runs this test binary with exactly that environment, filtered to the one
//! child test, and grades the child's verdict; the child is the same test
//! function, which recognises the environment it was started with. That works
//! under `cargo test`, which shares one process between the tests of a binary,
//! and under `cargo nextest`, without `unsafe` `std::env::set_var` (edition
//! 2024).
//!
//! Graded in-process only: `HapiWorkerContext` holds no UCUM service at all
//! (`reference/hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/HapiWorkerContext.java:372-379`
//! at `7ab4c7c7c49281496faa1b3c2498a652457669ae`; `setUcumService` throws
//! `HAPI-0275: `), and this is Frevo's own behaviour with no HAPI counterpart
//! beyond it.

// `dead_code` is allowed for the shared harness module and nothing else; see
// `tests/oracle/mod.rs:18-23`.
#[allow(dead_code)]
mod oracle;

use std::process::Command;

use frevo_path::{Evaluator, UCUM_ESSENCE_ENV};

use oracle::engine::{HarnessWorker, host_base_evaluator_for, java_class, parse_with_host};
use oracle::input;

const HAPI_0274: &str = "HAPI-0274: ";
const UNSUPPORTED_OPERATION: &str = "java.lang.UnsupportedOperationException";

/// Names the child run and which of its two halves it runs.
const CHILD_ENV: &str = "FREVO_TEST_QUANTITY_042_CHILD";

/// A file that does not exist.
fn missing_essence() -> std::path::PathBuf {
    input::repo_path("oracles/fhir-test-cases/fetched/ucum/path-quantity-042-does-not-exist.xml")
}

fn evaluator(worker: HarnessWorker) -> Evaluator<'static> {
    host_base_evaluator_for(worker).expect("the pinned R4 type package")
}

/// `expr` under `worker`: the boolean it answers, or the failure's message and
/// the class it identifies.
fn run(worker: HarnessWorker, expr: &str) -> Result<bool, (String, Option<String>)> {
    let parsed = parse_with_host(expr, None).expect("parses");
    match evaluator(worker).evaluate(&parsed, None) {
        Ok(values) => match values.as_slice() {
            [frevo_path::Value::Boolean(b)] => Ok(*b),
            other => panic!("{expr:?}: expected one boolean, got {other:?}"),
        },
        Err(e) => {
            assert!(
                !e.is_unsupported(),
                "{expr:?}: the evaluator does not implement what this needs: {e:?}"
            );
            let message = match &e {
                frevo_path::EvalError::Execution { message, .. } => message.clone(),
                other => other.to_string(),
            };
            Err((message, java_class(&e)))
        }
    }
}

/// The child's half `server-then-suite`: the server-facing worker first, then
/// the suite worker in the same process state.
fn server_then_suite() {
    let missing = missing_essence();
    assert!(!missing.exists(), "{} must not exist", missing.display());

    // Under the server-facing worker the file is never read: `HAPI-0274: `, not
    // a UCUM load error, and equal codes need no data at all.
    assert_eq!(
        run(HarnessWorker::Server, "1 'mg' = 1 'mg'"),
        Err((
            HAPI_0274.to_string(),
            Some(UNSUPPORTED_OPERATION.to_string())
        )),
        "with no UCUM data, the server-facing worker fails with `HAPI-0274: `, \
         not with a load error"
    );
    assert_eq!(run(HarnessWorker::Server, "1 'cm' < 2 'cm'"), Ok(true));

    // Under the suite worker, in the same process state: the load error of
    // path.quantity.016, naming the file; equal codes still need no data.
    match run(HarnessWorker::Suite, "1 'mg' = 1 'mg'") {
        Ok(b) => panic!("the suite worker has no UCUM data here, but answered {b}"),
        Err((message, _)) => {
            assert_ne!(
                message, HAPI_0274,
                "the suite worker never raises HAPI-0274"
            );
            assert!(
                message.contains("path-quantity-042-does-not-exist.xml"),
                "the suite worker's load error names the file: {message:?}"
            );
        }
    }
    assert_eq!(run(HarnessWorker::Suite, "1 'cm' < 2 'cm'"), Ok(true));
}

/// The child's half `server-leaves-the-data-unfixed`: after every
/// server-facing quantity operation, the process's UCUM data is still not
/// fixed, so the server-facing worker cannot have read (or tried to read) the
/// file.
fn server_leaves_the_data_unfixed() {
    for expr in [
        "1 'mg' = 1 'mg'",
        "1 'mg' ~ 1 'mg'",
        "1 'cm' < 1 's'",
        "8 days > 1 week",
        "2 'cm' * 1 'm'",
        "1 'cm'.comparable(1 '[in_i]')",
        "1 'cm' < 2 'cm'",
        "1 'mg' | 2 'mg'",
    ] {
        let _ = run(HarnessWorker::Server, expr);
    }
    let pinned = input::repo_path("oracles/fhir-test-cases/fetched/ucum/ucum-essence.xml");
    let essence = frevo_path::UcumEssence::load(&pinned).unwrap_or_else(|e| {
        panic!("the pinned essence must load (bash oracles/fetch.sh --only fhir-test-cases): {e}")
    });
    assert!(
        frevo_path::install_ucum_essence(essence),
        "no server-facing evaluation may fix the process's UCUM data: the server-facing \
         worker never reads ucum-essence.xml"
    );
}

const TEST_NAME: &str = "the_server_facing_worker_reads_no_ucum_data";

// covers: path.quantity.042
#[test]
fn the_server_facing_worker_reads_no_ucum_data() {
    match std::env::var(CHILD_ENV).as_deref() {
        Ok("server-then-suite") => return server_then_suite(),
        Ok("server-leaves-the-data-unfixed") => return server_leaves_the_data_unfixed(),
        Ok(other) => panic!("{CHILD_ENV}={other:?} names no half of this test"),
        Err(_) => {}
    }
    let exe = std::env::current_exe().expect("the test binary's own path");
    for half in ["server-then-suite", "server-leaves-the-data-unfixed"] {
        let out = Command::new(&exe)
            .args([TEST_NAME, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, half)
            .env(UCUM_ESSENCE_ENV, missing_essence())
            .output()
            .expect("the test binary re-runs");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && stdout.contains("1 passed"),
            "path.quantity.042 ({half}), in a process where {UCUM_ESSENCE_ENV} names a \
             missing file and nothing is installed, failed:\n{stdout}\n{stderr}"
        );
    }
}
