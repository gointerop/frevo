//! `frevo-config effective [ARG...]`: starts the configuration layer as HAPI FHIR JPA Server
//! Starter 8.12.0 starts, over this process's environment, working directory and the
//! arguments after `effective`, and prints the effective-configuration document
//! (config.dump.001-.005) or fails as HAPI fails (config.error.001-.010, config.dump.006).
//!
//! Standard error carries only the JVM's lines of [`frevo_config::failure::Launch::stderr`]
//! (config.source.023); a failure's log lines go to standard output, as the starter's
//! logback console appender writes them, and the exit status is
//! [`frevo_config::failure::Failure::EXIT_STATUS`]. Nothing else is started: no
//! connection is opened and no socket is bound (config.error.001).
#![forbid(unsafe_code)]

use std::io::Write as _;
use std::process::ExitCode;

use frevo_config::config_data::LoadContext;
use frevo_config::failure::{self, Failure};
use frevo_config::sources::{ProcessInfo, ProcessInputs};

/// The exit status of a command line that names no subcommand this binary has.
const USAGE_STATUS: u8 = 2;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("effective")) {
        let _ = writeln!(std::io::stderr(), "usage: frevo-config effective [ARG...]");
        return ExitCode::from(USAGE_STATUS);
    }
    let args: Vec<String> = args.map(|a| a.to_string_lossy().into_owned()).collect();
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
    let launch = failure::launch(&inputs, &context);

    let mut stderr = std::io::stderr().lock();
    for line in &launch.stderr {
        let _ = writeln!(stderr, "{line}");
    }
    let _ = stderr.flush();
    drop(stderr);

    let mut stdout = std::io::stdout().lock();
    match launch.outcome {
        Ok(effective) => {
            let _ = writeln!(stdout, "{}", effective.to_json());
            let _ = stdout.flush();
            ExitCode::SUCCESS
        }
        Err(failure) => {
            let _ = stdout.write_all(failure.stdout().as_bytes());
            let _ = stdout.flush();
            ExitCode::from(exit_status())
        }
    }
}

/// [`Failure::EXIT_STATUS`] as a process exit code.
fn exit_status() -> u8 {
    u8::try_from(Failure::EXIT_STATUS).unwrap_or(1)
}
