//! The JVM's system properties, as HAPI's process has them (design.md section 3.6,
//! config.source.023-.025, config.placeholder.012, .013).
//!
//! HAPI's `systemProperties` source is `System.getProperties()`. It holds:
//!
//! 1. the properties the image's JVM defines, which the oracle records from the pinned
//!    image ([`RECORDED`]); of those, `user.dir`, `user.home`, `user.name` and `PID` take
//!    the running process's values, every other one the recorded value;
//! 2. the `-D` options of `JAVA_TOOL_OPTIONS`, then of `JDK_JAVA_OPTIONS`, then the
//!    image's own command line (`--class-path /app/main.war`,
//!    `-Dloader.path=main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes`),
//!    then `_JAVA_OPTIONS`, a later definition replacing an earlier one, as the JVM
//!    applies them (measured on JDK 21.0.13);
//!
//! A `-D` option is `-Dname=value`, or `-Dname` for the empty string. Options are split
//! at white space (C `isspace`: space, `\t`, `\n`, `\v`, `\f`, `\r`) outside quotes, and a
//! run in `"` or `'` is part of the option with its quotes removed, wherever in the
//! option it starts (config.source.024, .025). Other options change no property.
//!
//! The JVM reports each variable it reads on standard error, before anything else:
//! `NOTE: Picked up JDK_JAVA_OPTIONS: <value>` (from the launcher), then
//! `Picked up JAVA_TOOL_OPTIONS: <value>` and `Picked up _JAVA_OPTIONS: <value>` (from
//! the VM), each value verbatim, an empty value included. A quote left open stops the
//! JVM with exit status 1: the launcher prints `Error: Unmatched quote in environment
//! variable JDK_JAVA_OPTIONS`; the VM prints `Unmatched quote in <NAME>`,
//! `Error: Could not create the Java Virtual Machine.` and
//! `Error: A fatal exception has occurred. Program will exit.`
//!
//! Not reproduced, because Frevo is not a JVM: options the JVM refuses
//! (`Unrecognized option: …`, a main class in `JDK_JAVA_OPTIONS`) and `-D` options that
//! change the JVM's own behaviour (`-Djava.home`, `-Djava.class.path`).

/// `System.getProperties()` in the pinned image, as the oracle records it
/// (`harness/config-roundtrip/hapi-8.12.0-results.json`, `system_properties`).
pub const RECORDED: &[(&str, &str)] = &[
    ("APPLICATION_NAME", "hapi-fhir-jpaserver-starter"),
    ("CONSOLE_LOG_CHARSET", "UTF-8"),
    ("FILE_LOG_CHARSET", "UTF-8"),
    ("LOGGED_APPLICATION_NAME", "[hapi-fhir-jpaserver-starter] "),
    ("PID", "1"),
    ("file.encoding", "UTF-8"),
    ("file.separator", "/"),
    ("java.awt.headless", "true"),
    ("java.class.path", "/app/main.war"),
    ("java.class.version", "65.0"),
    ("java.home", "/usr/lib/jvm/temurin-21-jre-amd64"),
    ("java.io.tmpdir", "/tmp"),
    (
        "java.library.path",
        "/usr/java/packages/lib:/usr/lib64:/lib64:/lib:/usr/lib",
    ),
    (
        "java.protocol.handler.pkgs",
        "org.springframework.boot.loader",
    ),
    ("java.runtime.name", "OpenJDK Runtime Environment"),
    ("java.runtime.version", "21.0.12.1+1-LTS"),
    ("java.specification.name", "Java Platform API Specification"),
    ("java.specification.vendor", "Oracle Corporation"),
    ("java.specification.version", "21"),
    ("java.vendor", "Eclipse Adoptium"),
    ("java.vendor.url", "https://adoptium.net/"),
    (
        "java.vendor.url.bug",
        "https://github.com/adoptium/adoptium-support/issues",
    ),
    ("java.vendor.version", "Temurin-21.0.12.1+1"),
    ("java.version", "21.0.12.1"),
    ("java.version.date", "2026-08-18"),
    ("java.vm.compressedOopsMode", "Zero based"),
    ("java.vm.info", "mixed mode, sharing"),
    ("java.vm.name", "OpenJDK 64-Bit Server VM"),
    (
        "java.vm.specification.name",
        "Java Virtual Machine Specification",
    ),
    ("java.vm.specification.vendor", "Oracle Corporation"),
    ("java.vm.specification.version", "21"),
    ("java.vm.vendor", "Eclipse Adoptium"),
    ("java.vm.version", "21.0.12.1+1-LTS"),
    ("jdk.debug", "release"),
    ("line.separator", "\n"),
    (
        "loader.path",
        "main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes",
    ),
    ("native.encoding", "UTF-8"),
    ("org.jboss.logging.provider", "slf4j"),
    ("os.arch", "amd64"),
    ("os.name", "Linux"),
    ("os.version", "6.18.58.1-microsoft-standard-WSL2"),
    ("path.separator", ":"),
    ("stderr.encoding", "UTF-8"),
    ("stdout.encoding", "UTF-8"),
    ("sun.arch.data.model", "64"),
    (
        "sun.boot.library.path",
        "/usr/lib/jvm/temurin-21-jre-amd64/lib",
    ),
    ("sun.cpu.endian", "little"),
    ("sun.io.unicode.encoding", "UnicodeLittle"),
    (
        "sun.java.command",
        "org.springframework.boot.loader.PropertiesLauncher",
    ),
    ("sun.java.launcher", "SUN_STANDARD"),
    ("sun.jnu.encoding", "UTF-8"),
    ("sun.management.compiler", "HotSpot 64-Bit Tiered Compilers"),
    ("user.dir", "/app"),
    ("user.home", "/home/nonroot"),
    ("user.language", "en"),
    ("user.name", "nonroot"),
    ("user.timezone", "GMT"),
];

/// The image ENTRYPOINT's own system properties, which override the `-D` options of
/// `JAVA_TOOL_OPTIONS` and `JDK_JAVA_OPTIONS` but not those of `_JAVA_OPTIONS`.
const COMMAND_LINE: &[(&str, &str)] = &[
    ("java.class.path", "/app/main.war"),
    (
        "loader.path",
        "main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes",
    ),
];

/// The values the running process gives the four process-dependent properties.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessInfo {
    /// `user.dir`: the working directory.
    pub user_dir: String,
    /// `user.home`: the process user's home directory, `?` when it has none.
    pub user_home: String,
    /// `user.name`: the process user's name, `?` when it has none.
    pub user_name: String,
    /// `PID`: the process id.
    pub pid: u32,
}

impl ProcessInfo {
    /// The running process's values. The user is the effective user's password entry,
    /// as the JVM looks it up (`getpwuid`); without one both are `?`, as in the JVM.
    #[must_use]
    pub fn current() -> Self {
        let (user_name, user_home) = current_user().unwrap_or_else(|| ("?".into(), "?".into()));
        Self {
            user_dir: std::env::current_dir()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default(),
            user_home,
            user_name,
            pid: std::process::id(),
        }
    }
}

/// The effective user's name and home directory from `/proc/self/status` and
/// `/etc/passwd` (Linux, where HAPI runs).
fn current_user() -> Option<(String, String)> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let uid = status
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))?
        .split_whitespace()
        .nth(1)?
        .to_owned();
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();
        (fields.len() >= 6 && fields[2] == uid)
            .then(|| (fields[0].to_owned(), fields[5].to_owned()))
    })
}

/// The JVM option variables, by the order the JVM reads them.
const JDK_JAVA_OPTIONS: &str = "JDK_JAVA_OPTIONS";
const JAVA_TOOL_OPTIONS: &str = "JAVA_TOOL_OPTIONS";
const JAVA_OPTIONS: &str = "_JAVA_OPTIONS";

/// What the JVM makes of the option variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JvmStartup {
    /// The system properties, in definition order (a redefinition keeps its place).
    pub system_properties: Vec<(String, String)>,
    /// The lines the JVM writes to standard error before HAPI starts.
    pub stderr: Vec<String>,
}

/// The JVM refused to start: its standard error lines, and exit status 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JvmFailure {
    /// Everything the JVM wrote to standard error.
    pub stderr: Vec<String>,
}

/// C `isspace` in the "C" locale.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}' | '\r')
}

/// The JVM's option tokeniser (`Arguments::parse_options_buffer` in the VM,
/// `JLI_AddArgsFromEnvVar` in the launcher, which agree): `None` for an unmatched quote.
fn tokenize(value: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut chars = value.chars().peekable();
    loop {
        while chars.peek().is_some_and(|&c| is_space(c)) {
            chars.next();
        }
        if chars.peek().is_none() {
            return Some(tokens);
        }
        let mut token = String::new();
        while let Some(&c) = chars.peek() {
            if is_space(c) {
                break;
            }
            chars.next();
            if c == '"' || c == '\'' {
                loop {
                    match chars.next() {
                        Some(q) if q == c => break,
                        Some(other) => token.push(other),
                        None => return None,
                    }
                }
            } else {
                token.push(c);
            }
        }
        tokens.push(token);
    }
}

/// The `-D` definitions of a token list: `-Dname=value`, or `-Dname` for `""`.
fn definitions(tokens: &[String]) -> impl Iterator<Item = (String, String)> + '_ {
    tokens.iter().filter_map(|t| {
        let body = t.strip_prefix("-D")?;
        Some(match body.split_once('=') {
            Some((name, value)) => (name.to_owned(), value.to_owned()),
            None => (body.to_owned(), String::new()),
        })
    })
}

fn define(properties: &mut Vec<(String, String)>, name: &str, value: &str) {
    if let Some(slot) = properties.iter_mut().find(|(n, _)| n == name) {
        value.clone_into(&mut slot.1);
    } else {
        properties.push((name.to_owned(), value.to_owned()));
    }
}

/// Starts "the JVM": its system properties for `process` and the environment `env`
/// (`(name, value)` pairs; the three option variables are read from it).
///
/// # Errors
///
/// A quote left open in one of the variables, with the JVM's standard error.
pub fn start(env: &[(String, String)], process: &ProcessInfo) -> Result<JvmStartup, JvmFailure> {
    let var = |name: &str| env.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    let mut stderr = Vec::new();
    let mut properties: Vec<(String, String)> = RECORDED
        .iter()
        .map(|&(n, v)| (n.to_owned(), v.to_owned()))
        .collect();
    let pid = process.pid.to_string();
    for (name, value) in [
        ("user.dir", process.user_dir.as_str()),
        ("user.home", process.user_home.as_str()),
        ("user.name", process.user_name.as_str()),
        ("PID", pid.as_str()),
    ] {
        define(&mut properties, name, value);
    }

    // The launcher reads JDK_JAVA_OPTIONS first.
    let mut jdk_tokens = Vec::new();
    if let Some(value) = var(JDK_JAVA_OPTIONS) {
        stderr.push(format!("NOTE: Picked up {JDK_JAVA_OPTIONS}: {value}"));
        let Some(tokens) = tokenize(value) else {
            stderr.push(format!(
                "Error: Unmatched quote in environment variable {JDK_JAVA_OPTIONS}"
            ));
            return Err(JvmFailure { stderr });
        };
        jdk_tokens = tokens;
    }
    // Then the VM: JAVA_TOOL_OPTIONS, the command line (JDK_JAVA_OPTIONS' options and the
    // image's), and _JAVA_OPTIONS.
    let vm_variable = |name: &str, stderr: &mut Vec<String>| -> Result<Vec<String>, ()> {
        let Some(value) = var(name) else {
            return Ok(Vec::new());
        };
        stderr.push(format!("Picked up {name}: {value}"));
        tokenize(value).ok_or_else(|| {
            stderr.push(format!("Unmatched quote in {name}"));
            stderr.push("Error: Could not create the Java Virtual Machine.".to_owned());
            stderr.push("Error: A fatal exception has occurred. Program will exit.".to_owned());
        })
    };
    let Ok(tool_tokens) = vm_variable(JAVA_TOOL_OPTIONS, &mut stderr) else {
        return Err(JvmFailure { stderr });
    };
    let Ok(java_tokens) = vm_variable(JAVA_OPTIONS, &mut stderr) else {
        return Err(JvmFailure { stderr });
    };
    for (name, value) in definitions(&tool_tokens).chain(definitions(&jdk_tokens)) {
        define(&mut properties, &name, &value);
    }
    for &(name, value) in COMMAND_LINE {
        define(&mut properties, name, value);
    }
    for (name, value) in definitions(&java_tokens) {
        define(&mut properties, &name, &value);
    }
    Ok(JvmStartup {
        system_properties: properties,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process() -> ProcessInfo {
        ProcessInfo {
            user_dir: "/work".into(),
            user_home: "/home/u".into(),
            user_name: "u".into(),
            pid: 42,
        }
    }

    fn env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|&(n, v)| (n.to_owned(), v.to_owned()))
            .collect()
    }

    fn get<'a>(s: &'a JvmStartup, name: &str) -> Option<&'a str> {
        s.system_properties
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn record() -> serde_json::Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../harness/config-roundtrip/hapi-8.12.0-results.json"
        );
        serde_json::from_str(&std::fs::read_to_string(path).expect("the record")).expect("JSON")
    }

    // covers: config.placeholder.012, config.placeholder.013
    #[test]
    fn the_table_is_the_recorded_set() {
        let record = record();
        let recorded = record["system_properties"].as_object().expect("recorded");
        assert_eq!(recorded.len(), RECORDED.len());
        for &(name, value) in RECORDED {
            assert_eq!(recorded[name], serde_json::json!(value), "{name}");
        }
    }

    // covers: config.placeholder.012
    #[test]
    fn four_properties_take_the_process_values() {
        let s = start(&[], &process()).unwrap();
        assert_eq!(get(&s, "user.dir"), Some("/work"));
        assert_eq!(get(&s, "user.home"), Some("/home/u"));
        assert_eq!(get(&s, "user.name"), Some("u"));
        assert_eq!(get(&s, "PID"), Some("42"));
        assert_eq!(get(&s, "java.io.tmpdir"), Some("/tmp"));
        assert_eq!(get(&s, "java.class.path"), Some("/app/main.war"));
        assert_eq!(s.system_properties.len(), RECORDED.len());
        assert!(s.stderr.is_empty());
    }

    // covers: config.source.023
    #[test]
    fn d_options_define_properties_in_the_jvms_order() {
        let s = start(
            &env(&[(
                "JAVA_TOOL_OPTIONS",
                "-Xmx3g -Dhapi.fhir.default_page_size=6 -XX:+UseG1GC",
            )]),
            &process(),
        )
        .unwrap();
        assert_eq!(get(&s, "hapi.fhir.default_page_size"), Some("6"));
        assert_eq!(
            s.stderr,
            ["Picked up JAVA_TOOL_OPTIONS: -Xmx3g -Dhapi.fhir.default_page_size=6 -XX:+UseG1GC"]
        );
        let s = start(
            &env(&[
                ("JAVA_TOOL_OPTIONS", "-Dhapi.fhir.default_page_size=6"),
                ("JDK_JAVA_OPTIONS", "-Dhapi.fhir.default_page_size=9"),
            ]),
            &process(),
        )
        .unwrap();
        assert_eq!(get(&s, "hapi.fhir.default_page_size"), Some("9"));
        assert_eq!(
            s.stderr,
            [
                "NOTE: Picked up JDK_JAVA_OPTIONS: -Dhapi.fhir.default_page_size=9",
                "Picked up JAVA_TOOL_OPTIONS: -Dhapi.fhir.default_page_size=6"
            ]
        );
        let s = start(
            &env(&[(
                "JAVA_TOOL_OPTIONS",
                "-Dhapi.fhir.default_page_size=6 -Dhapi.fhir.default_page_size=7",
            )]),
            &process(),
        )
        .unwrap();
        assert_eq!(get(&s, "hapi.fhir.default_page_size"), Some("7"));
    }

    #[test]
    fn the_command_line_overrides_all_but_java_options() {
        let s = start(
            &env(&[
                ("JAVA_TOOL_OPTIONS", "-Dloader.path=a -Dx=1"),
                ("JDK_JAVA_OPTIONS", "-Dloader.path=b -Dx=2"),
            ]),
            &process(),
        )
        .unwrap();
        assert_eq!(
            get(&s, "loader.path"),
            Some("main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes")
        );
        assert_eq!(get(&s, "x"), Some("2"));
        let s = start(
            &env(&[
                ("_JAVA_OPTIONS", "-Dloader.path=c -Dx=3"),
                ("JDK_JAVA_OPTIONS", "-Dx=2"),
            ]),
            &process(),
        )
        .unwrap();
        assert_eq!(get(&s, "loader.path"), Some("c"));
        assert_eq!(get(&s, "x"), Some("3"));
        assert_eq!(
            s.stderr,
            [
                "NOTE: Picked up JDK_JAVA_OPTIONS: -Dx=2",
                "Picked up _JAVA_OPTIONS: -Dloader.path=c -Dx=3"
            ]
        );
        // A -D option may replace a process value.
        let s = start(&env(&[("JAVA_TOOL_OPTIONS", "-DPID=7")]), &process()).unwrap();
        assert_eq!(get(&s, "PID"), Some("7"));
    }

    // covers: config.source.024, config.source.025
    #[test]
    fn quoting_and_bare_definitions() {
        let s = start(
            &env(&[(
                "JAVA_TOOL_OPTIONS",
                "-Xmx3g -XX:+UseG1GC -Dhapi.fhir.server_address",
            )]),
            &process(),
        )
        .unwrap();
        assert_eq!(get(&s, "hapi.fhir.server_address"), Some(""));
        assert_eq!(s.system_properties.len(), RECORDED.len() + 1);
        let s = start(
            &env(&[(
                "JAVA_TOOL_OPTIONS",
                "-Dhapi.fhir.server_address=\"a b\" -Dhapi.fhir.custom_content_path='c d' -Dz=a\"b c\"d",
            )]),
            &process(),
        )
        .unwrap();
        assert_eq!(get(&s, "hapi.fhir.server_address"), Some("a b"));
        assert_eq!(get(&s, "hapi.fhir.custom_content_path"), Some("c d"));
        assert_eq!(get(&s, "z"), Some("ab cd"));
        let s = start(
            &env(&[("JDK_JAVA_OPTIONS", "-Dhapi.fhir.server_address=\"x y\"")]),
            &process(),
        )
        .unwrap();
        assert_eq!(get(&s, "hapi.fhir.server_address"), Some("x y"));
        // config.args.009: unquoted, the double quotes of a JSON value are removed.
        let s = start(
            &env(&[(
                "JAVA_TOOL_OPTIONS",
                "-Dspring.application.json={\"hapi\":{\"fhir\":{\"default_page_size\":8}}}",
            )]),
            &process(),
        )
        .unwrap();
        assert_eq!(
            get(&s, "spring.application.json"),
            Some("{hapi:{fhir:{default_page_size:8}}}")
        );
        let s = start(
            &env(&[(
                "JAVA_TOOL_OPTIONS",
                "-Dspring.application.json='{\"hapi\":{\"fhir\":{\"default_page_size\":8}}}'",
            )]),
            &process(),
        )
        .unwrap();
        assert_eq!(
            get(&s, "spring.application.json"),
            Some("{\"hapi\":{\"fhir\":{\"default_page_size\":8}}}")
        );
        // White space is C's: tab, vertical tab, form feed and the line breaks.
        let s = start(
            &env(&[("JAVA_TOOL_OPTIONS", "-Da=1\t-Db=2\u{B}-Dc=3")]),
            &process(),
        )
        .unwrap();
        assert_eq!(
            (get(&s, "a"), get(&s, "b"), get(&s, "c")),
            (Some("1"), Some("2"), Some("3"))
        );
        // `-D=v` defines the empty name, as the JVM does.
        let s = start(&env(&[("JAVA_TOOL_OPTIONS", "-D=v")]), &process()).unwrap();
        assert_eq!(get(&s, ""), Some("v"));
    }

    #[test]
    fn empty_variables_are_still_reported() {
        let s = start(
            &env(&[("JAVA_TOOL_OPTIONS", ""), ("JDK_JAVA_OPTIONS", "")]),
            &process(),
        )
        .unwrap();
        assert_eq!(
            s.stderr,
            [
                "NOTE: Picked up JDK_JAVA_OPTIONS: ",
                "Picked up JAVA_TOOL_OPTIONS: "
            ]
        );
    }

    #[test]
    fn an_unmatched_quote_stops_the_jvm() {
        let f = start(&env(&[("JAVA_TOOL_OPTIONS", "-Dx=\"a")]), &process()).unwrap_err();
        assert_eq!(
            f.stderr,
            [
                "Picked up JAVA_TOOL_OPTIONS: -Dx=\"a",
                "Unmatched quote in JAVA_TOOL_OPTIONS",
                "Error: Could not create the Java Virtual Machine.",
                "Error: A fatal exception has occurred. Program will exit."
            ]
        );
        let f = start(
            &env(&[
                ("JDK_JAVA_OPTIONS", "-Dx='a"),
                ("JAVA_TOOL_OPTIONS", "-Dy=1"),
            ]),
            &process(),
        )
        .unwrap_err();
        assert_eq!(
            f.stderr,
            [
                "NOTE: Picked up JDK_JAVA_OPTIONS: -Dx='a",
                "Error: Unmatched quote in environment variable JDK_JAVA_OPTIONS"
            ]
        );
    }
}
