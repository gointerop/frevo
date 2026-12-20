//! Quantity operations under the server-facing worker: `path.quantity.028` to
//! `path.quantity.041` and `path.quantity.043` (`path.quantity.042`, which needs
//! a process with no UCUM data, is `path_quantity_no_ucum.rs`).
//!
//! ```text
//! cargo test -p frevo-path --test path_quantity_worker
//! ```
//!
//! HAPI FHIR 8.12.0 evaluates FHIRPath on the server through `FhirPathR4` and
//! `SearchParamExtractorR4`, both over `HapiWorkerContext`, whose
//! `getUcumService()` throws `new UnsupportedOperationException(Msg.code(274))`
//! (`reference/hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/HapiWorkerContext.java:372-374`
//! at `7ab4c7c7c49281496faa1b3c2498a652457669ae`). The pinned suite runs under
//! `TestingUtilities.context()`'s worker, which has UCUM. Every value asserted
//! here is the one HAPI 8.12.0's R4 `FHIRPathEngine` records in-process under
//! the same worker (`harness/fhirpath-compare/differential/hapi-observed.json`,
//! probe ids cited), and the spec states it.
//!
//! Every engine here is built through the harness's worker seam
//! (`tests/oracle/engine.rs`, `HarnessWorker`): `Server` is the engine built
//! with no worker chosen, because the server-facing worker is the default
//! (`path.quantity.028`); `Suite` is the explicit choice. No HAPI JUnit test
//! asserts `HAPI-0274` (a `git grep` of `hapi-fhir-structures-r4/src/test` and
//! `hapi-fhir-validation/src/test/java/org/hl7/fhir/r4` at the pin finds
//! neither the code nor `getUcumService`); the one R4 JUnit case that puts
//! quantities through `ctx.newFhirPath()`, `FhirPathEngineR4Test.testComponentCode`,
//! is translated below (`path.quantity.041`).
//!
//! Each evaluation follows `FhirPathR4`: no host service, no application
//! context, no static check (except where a scenario names it), UTC.

// `dead_code` is allowed for the shared harness module and nothing else; see
// `tests/oracle/mod.rs:18-23`.
#[allow(dead_code)]
mod oracle;

use frevo_path::{CheckOptions, EvalError, Evaluator, ServerHostServices};

use oracle::engine::{
    CaseContext, EngineConfig, EngineError, HarnessWorker, StrictnessFlags, check_outcome_in_type,
    engine_under_test, engine_under_test_with_worker, evaluate_items, host_base_evaluator_for,
    java_class, parse_with_host, typed_input,
};
use oracle::input::{self, Document, SuiteInput};
use oracle::value::ResultItem;

use HarnessWorker::{Server, Suite};

/// `Msg.code(274)`: the code, a colon and one space, nothing after it.
const HAPI_0274: &str = "HAPI-0274: ";

/// The class `HapiWorkerContext.getUcumService()` throws.
const UNSUPPORTED_OPERATION: &str = "java.lang.UnsupportedOperationException";

/// `path.quantity.009`'s `NullPointerException`: `doEquivalent` unboxing the
/// `null` `qtyEquivalent` returned.
const NPE_QTY_EQUIVALENT: &str = "Cannot invoke \"java.lang.Boolean.booleanValue()\" because \
     the return value of \"org.hl7.fhir.r4.fhirpath.FHIRPathEngine.qtyEquivalent(\
     org.hl7.fhir.r4.model.Quantity, org.hl7.fhir.r4.model.Quantity)\" is null";

/// `path.quantity.013`'s `NullPointerException`: the recursive `opLessThan`
/// calling `isPrimitive()` on a `null` canonical decimal.
const NPE_LIST_GET_IS_PRIMITIVE: &str = "Cannot invoke \
     \"org.hl7.fhir.r4.model.Base.isPrimitive()\" because the return value of \
     \"java.util.List.get(int)\" is null";

/// `opLessOrEqual`'s `lunit.equals(runit)` on a null `lunit`
/// (`FHIRPathEngine.java:2537`, `path.compare.014`).
const NPE_LUNIT_EQUALS: &str = "Cannot invoke \"String.equals(Object)\" because \"lunit\" is null";

const PQ: &str = "parameters-example-quantities.xml";
const OBS: &str = "observation-example.xml";
const PAT: &str = "patient-example.xml";
const UNIT_TEXT: &str = "parameters-quantity-unit-text.xml";
const NOVALUE: &str = "parameters-quantities-novalue.xml";
const NONUCUM: &str = "parameters-quantities-nonucum.xml";
const AGE: &str = "parameters-quantities-age.xml";

// ---------------------------------------------------------------------------
// Plumbing
// ---------------------------------------------------------------------------

/// An evaluation outcome as the differential writes it: the items rendered
/// `type:value` or `Quantity:value|unit|system|code`, or the failure.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    Items(Vec<String>),
    Failed {
        message: String,
        offset: Option<usize>,
        class: Option<String>,
    },
}

fn render(item: &ResultItem) -> String {
    match item {
        ResultItem::Primitive { fhir_type, value } => format!("{fhir_type}:{value}"),
        ResultItem::Quantity(q) => format!(
            "Quantity:{}|{}|{}|{}",
            q.value,
            q.unit.as_deref().unwrap_or(""),
            q.system.as_deref().unwrap_or(""),
            q.code.as_deref().unwrap_or("")
        ),
        ResultItem::Complex { fhir_type } => fhir_type.clone(),
    }
}

/// The differential's own inputs (`harness/fhirpath-compare/differential/inputs`,
/// written by `probes.py`) or a suite input (`oracles/fhir-test-cases/fetched/r4`).
fn load(file: &str) -> SuiteInput {
    let local = input::repo_path("harness/fhirpath-compare/differential/inputs").join(file);
    if local.exists() {
        let bytes = std::fs::read(&local).unwrap_or_else(|e| panic!("{}: {e}", local.display()));
        let text = String::from_utf8(bytes.clone()).expect("the input is UTF-8");
        let document = if file.ends_with(".json") {
            Document::Json(oracle::json::parse(&text).expect("the input is JSON"))
        } else {
            Document::Xml(oracle::xml::parse(&text).expect("the input is XML"))
        };
        return SuiteInput {
            file: file.to_string(),
            bytes,
            document,
        };
    }
    input::load(file).unwrap_or_else(|e| {
        panic!(
            "the input {file} must load (run `bash oracles/fetch.sh --only fhir-test-cases`): {e}"
        )
    })
}

fn evaluator(worker: HarnessWorker) -> Evaluator<'static> {
    host_base_evaluator_for(worker).expect(
        "the pinned R4 type package must be present to build an evaluator \
         (crates/frevo-path/tests/oracle/engine.rs)",
    )
}

/// `expr` over `inp` on `ev`, unchecked, as `FhirPathR4.evaluate` runs it.
fn outcome_on(ev: &Evaluator<'_>, expr: &str, inp: Option<&SuiteInput>) -> Outcome {
    let parsed = parse_with_host(expr, None).unwrap_or_else(|e| panic!("{expr:?} must parse: {e}"));
    let root = inp.map(|i| typed_input(i).unwrap_or_else(|| panic!("{}: no typed tree", i.file)));
    match ev.evaluate(&parsed, root.as_ref()) {
        Ok(_) => match evaluate_items(ev, &parsed, root.as_ref()) {
            Ok(items) => Outcome::Items(items.iter().map(render).collect()),
            Err(e) => panic!("{expr:?} answered once and then failed: {e}"),
        },
        Err(e) => failed(expr, &e),
    }
}

fn failed(expr: &str, e: &EvalError) -> Outcome {
    assert!(
        !e.is_unsupported(),
        "{expr:?}: the evaluator does not implement what this needs: {e:?}"
    );
    Outcome::Failed {
        message: message_of(e),
        offset: e.offset(),
        class: java_class(e),
    }
}

/// The message an evaluation error carries, as the harness grades it.
fn message_of(e: &EvalError) -> String {
    match oracle::engine::eval_error(e.clone()) {
        EngineError::Diagnostic { message, .. } => message,
        other => panic!("not a graded diagnostic: {other}"),
    }
}

fn outcome(worker: HarnessWorker, expr: &str, inp: Option<&SuiteInput>) -> Outcome {
    outcome_on(&evaluator(worker), expr, inp)
}

fn items(list: &[&str]) -> Outcome {
    Outcome::Items(list.iter().map(|s| s.to_string()).collect())
}

fn t() -> Outcome {
    items(&["boolean:true"])
}

fn f() -> Outcome {
    items(&["boolean:false"])
}

fn none() -> Outcome {
    items(&[])
}

/// A failure that is not `HAPI-0274: `: its message, with no offset. Its class
/// is not graded (`path.quantity.029`).
fn fails_with(message: &str) -> Outcome {
    Outcome::Failed {
        message: message.to_string(),
        offset: None,
        class: None,
    }
}

/// `outcome` must be HAPI's server-facing failure: the exact message, no
/// offset (`path.errors.002`), and the class `java.lang.UnsupportedOperationException`
/// (`path.quantity.029`).
fn assert_0274(o: &Outcome, what: &str) {
    match o {
        Outcome::Failed {
            message,
            offset,
            class,
        } => {
            assert_eq!(
                message, HAPI_0274,
                "{what}: under the server-facing worker the failure is exactly `HAPI-0274: `"
            );
            assert_eq!(
                *offset, None,
                "{what}: the worker throws it, not an expression node, so it has no offset"
            );
            assert_eq!(
                class.as_deref(),
                Some(UNSUPPORTED_OPERATION),
                "{what}: the error identifies its kind as HAPI's \
                 java.lang.UnsupportedOperationException (path.quantity.029)"
            );
        }
        Outcome::Items(items) => panic!(
            "{what}: under the server-facing worker this must fail with `HAPI-0274: `, \
             as HapiWorkerContext.getUcumService() throws, but it answered {items:?}"
        ),
    }
}

/// `expr` raises `HAPI-0274: ` under the server-facing worker.
fn raises(expr: &str, inp: Option<&SuiteInput>) {
    assert_0274(&outcome(Server, expr, inp), expr);
}

/// `expr`'s outcome under `worker` is `expected`. A failure's class is
/// compared only for `HAPI-0274: `.
fn answers(worker: HarnessWorker, expr: &str, inp: Option<&SuiteInput>, expected: Outcome) {
    let got = outcome(worker, expr, inp);
    let got = match (got, &expected) {
        (
            Outcome::Failed {
                message, offset, ..
            },
            Outcome::Failed { class: None, .. },
        ) => Outcome::Failed {
            message,
            offset,
            class: None,
        },
        (g, _) => g,
    };
    assert_eq!(
        got,
        expected,
        "{expr:?} under the {} worker",
        worker.probe_name()
    );
}

/// `expr` answers `expected` under both workers.
fn both(expr: &str, inp: Option<&SuiteInput>, expected: Outcome) {
    answers(Server, expr, inp, expected.clone());
    answers(Suite, expr, inp, expected);
}

/// `expr` raises `HAPI-0274: ` under the server-facing worker and answers
/// `suite` under the suite worker.
fn splits(expr: &str, inp: Option<&SuiteInput>, suite: Outcome) {
    raises(expr, inp);
    answers(Suite, expr, inp, suite);
}

fn param(name: &str) -> String {
    format!("Parameters.parameter.where(name = '{name}').value")
}

// ---------------------------------------------------------------------------
// path.quantity.028
// ---------------------------------------------------------------------------

// covers: path.quantity.028
#[test]
fn the_server_facing_worker_is_the_default_and_the_suite_worker_is_an_explicit_choice() {
    // FhirPathR4 builds its engine over `new HapiWorkerContext(theCtx,
    // validationSupport)` (FhirPathR4.java:34-36), and so does
    // SearchParamExtractorR4.initFhirPath (:99-101): an engine created with no
    // explicit configuration is that one (path.strictness.001). Probe
    // path.quantity.019#01, `server`.
    let model = oracle::engine::r4_model().expect("the pinned R4 type package");
    let default = Evaluator::new(model);
    assert_0274(
        &outcome_on(&default, "1 'mg' = 1 'mg'", None),
        "an engine created with no explicit worker",
    );
    // The same expression with the suite worker selected: `true`
    // (path.quantity.019#01, `suite`).
    answers(Suite, "1 'mg' = 1 'mg'", None, t());
}

// covers: path.quantity.028
#[test]
fn the_worker_is_independent_of_every_other_engine_setting() {
    // The strictness settings, the host service, the application context and
    // the time zone change nothing in path.quantity.029 to .042.
    let patient = load(PAT);
    let host = ServerHostServices;
    let configure = |ev: Evaluator<'static>, variant: usize| -> Evaluator<'static> {
        match variant {
            0 => ev,
            1 => ev.with_as_rules(true, true),
            2 => ev.with_polymorphic_names(true),
            3 => ev.with_application_context(true),
            4 => ev.with_time_zone_offset_minutes(660),
            _ => ev,
        }
    };
    for variant in 0..5 {
        let server = configure(evaluator(Server), variant);
        assert_0274(
            &outcome_on(&server, "1 'mg' = 1 'mg'", Some(&patient)),
            &format!("server-facing worker, settings variant {variant}"),
        );
        assert_0274(
            &outcome_on(
                &server.clone().with_host_services(&host),
                "1 'cm' < 1 's'",
                None,
            ),
            &format!("server-facing worker with ServerHostServices, variant {variant}"),
        );
        let suite = configure(evaluator(Suite), variant);
        assert_eq!(
            outcome_on(&suite, "1 'mg' = 1 'mg'", Some(&patient)),
            t(),
            "suite worker, settings variant {variant}"
        );
        assert_eq!(
            outcome_on(
                &suite.clone().with_host_services(&host),
                "1 'cm' < 1 's'",
                None
            ),
            t(),
            "suite worker with ServerHostServices, variant {variant}"
        );
    }
}

// covers: path.quantity.028
#[test]
fn the_worker_does_not_split_the_non_ucum_differences() {
    // HAPI's two workers also differ outside UCUM: the type-name retry
    // (path.strictness.005, DEV-0026) and `memberOf` (path.utility.024#01, #03,
    // proposed DEV-0051). This change does not split them by worker, so Frevo
    // answers the same under both.
    let patient = load(PAT);
    for expr in [
        "Patient.gender.as(Code)",
        "Patient.gender as Code",
        "Patient.gender.ofType(Code)",
    ] {
        assert_eq!(
            outcome(Server, expr, Some(&patient)),
            outcome(Suite, expr, Some(&patient)),
            "{expr:?}: the type-name retry is the same under both workers (DEV-0026)"
        );
    }
}

// ---------------------------------------------------------------------------
// path.quantity.029
// ---------------------------------------------------------------------------

// covers: path.quantity.029
#[test]
fn the_server_facing_failure_is_an_execution_error_whose_message_is_exactly_hapi_0274() {
    // Stage, message, offset and class (HapiWorkerContext.java:372-374; every
    // probe of .015, .017 to .027 that differs between the workers).
    raises("1 'mg' = 1 'mg'", None);

    // It ends the whole evaluation, wherever the operation sits: inside a
    // `where()` criterion (probe path.quantity.029#01).
    let quantities = load(PQ);
    raises(
        "Parameters.parameter.where(value = 1 'mg').count()",
        Some(&quantities),
    );

    // Never prefixed `HAPI-0255: ` (FhirPathR4 wraps only FHIRException,
    // FhirPathR4.java:66-70), and the result-type check of `HAPI-0256: ` is
    // never reached: evaluate, evaluate-first and typed evaluate all fail with
    // the same error (path.api.001 to .005).
    let ev = evaluator(Server);
    let expr = parse_with_host("1 'mg' = 1 'mg'", None).expect("parses");
    for (surface, result) in [
        ("evaluate", ev.evaluate(&expr, None).map(|_| ())),
        ("evaluate_first", ev.evaluate_first(&expr, None).map(|_| ())),
        (
            "evaluate_as",
            ev.evaluate_as(&expr, None, "boolean").map(|_| ()),
        ),
        (
            "evaluate_first_as",
            ev.evaluate_first_as(&expr, None, "boolean").map(|_| ()),
        ),
        (
            "evaluate_as with a type it is not",
            ev.evaluate_as(&expr, None, "string").map(|_| ()),
        ),
    ] {
        match result {
            Ok(()) => panic!("{surface}: must fail with `HAPI-0274: `"),
            Err(e) => assert_0274(&failed("1 'mg' = 1 'mg'", &e), surface),
        }
    }
}

// covers: path.quantity.029
#[test]
fn the_static_check_never_asks_the_worker_so_the_failure_is_the_evaluations() {
    // Checking `1 'mg' = 1 'mg'` with a context type passes under both workers
    // (probe path.quantity.029#02, check="run" over patient-example.xml): the
    // check pass has no worker at all.
    let expr = parse_with_host("1 'mg' = 1 'mg'", None).expect("parses");
    let checked = check_outcome_in_type(&expr, Some("Patient"), None, CheckOptions::default())
        .expect("the pinned R4 type package");
    assert!(
        checked.is_ok(),
        "the check of `1 'mg' = 1 'mg'` passes: {checked:?}"
    );
    let patient = load(PAT);
    splits("1 'mg' = 1 'mg'", Some(&patient), t());
}

// covers: path.quantity.029
#[test]
fn the_server_facing_failure_never_panics_and_never_returns_a_partial_result() {
    // path.errors.003: a failing operation in the middle of a projection fails
    // the whole evaluation rather than yielding the items before it.
    for expr in [
        "(1 'mg' = 1 'mg') | true",
        "(1 'mg').combine(2 'mg').select($this = 1 'mg')",
        "true and (1 'mg' = 1 'mg')",
    ] {
        let o = std::panic::catch_unwind(|| outcome(Server, expr, None))
            .unwrap_or_else(|_| panic!("{expr:?}: evaluation must not panic"));
        assert_0274(&o, expr);
    }
}

// ---------------------------------------------------------------------------
// path.quantity.030
// ---------------------------------------------------------------------------

// covers: path.quantity.030
#[test]
fn equality_raises_for_every_pair_of_valued_quantities_whatever_their_units() {
    // qtyEqual asks the worker after checking only that both values are
    // present and before it reads any system, code or unit
    // (FHIRPathEngine.java:2258-2265). Observed under `server`.
    for (expr, suite) in [
        // the same UCUM unit (path.quantity.019#01, #03)
        ("1 'mg' = 1 'mg'", t()),
        ("1 'mg' != 2 'mg'", t()),
        // commensurable UCUM units (path.quantity.022#04 to #20)
        ("4.0000 'g' = 4000.0 'mg'", t()),
        ("1 'L' = 1000 'mL'", t()),
        ("60.0 '/min' = 1 '/s'", f()),
        // incommensurable UCUM units (path.quantity.022#01, #02)
        ("1 'cm' = 1 's'", f()),
        ("1 'g' != 1 'm'", t()),
        // unknown units (path.quantity.017#01 to #05, path.quantity.019#10)
        ("1 'zzz' = 1 'zzz'", t()),
        ("1 'zzz' = 1 'cm'", none()),
        ("1 'zzz' = 2 'zzz'", f()),
        ("1 'cm' = 1 'zzz'", none()),
        // no system (path.quantity.018#10, #11)
        ("1 year = 1 year", t()),
    ] {
        splits(expr, None, suite);
    }
    raises("1 'zzz' != 1 'cm'", None);
    raises("1 week = 7 days", None);
    // The non-UCUM quantities of parameters-quantities-nonucum.xml
    // (path.quantity.018#13 to #15).
    let nonucum = load(NONUCUM);
    for (a, b) in [("q1", "q2"), ("q1", "q3"), ("q1", "q4")] {
        raises(&format!("{} = {}", param(a), param(b)), Some(&nonucum));
    }
}

// ---------------------------------------------------------------------------
// path.quantity.031
// ---------------------------------------------------------------------------

// covers: path.quantity.031
#[test]
fn equivalence_raises_for_every_pair_of_valued_quantities_whatever_their_units() {
    // qtyEquivalent asks the worker after the same value checks
    // (FHIRPathEngine.java:2331-2338). Observed for `~` under `server`.
    for expr in [
        "1 'mg' ~ 1 'mg'",
        "1 'cm' ~ 1 's'",
        "1 'kg' ~ 1000 'g'",
        "1 'zzz' ~ 1 'zzz'",
    ] {
        raises(expr, None);
    }
    // A pair the suite worker fails on for another reason fails with
    // `HAPI-0274: ` instead, because the worker is asked first
    // (path.quantity.017#07).
    splits("1 'zzz' ~ 1 'cm'", None, fails_with(NPE_QTY_EQUIVALENT));
    let nonucum = load(NONUCUM);
    for (a, b) in [("q1", "q2"), ("q1", "q3")] {
        raises(&format!("{} ~ {}", param(a), param(b)), Some(&nonucum));
    }

    // `!~` runs the same loop and negates it (opNotEquivalent,
    // FHIRPathEngine.java:2385-2405). Probes path.quantity.031#01 to #03.
    splits("1 'mg' !~ 1 'mg'", None, f());
    splits("1 'mg' !~ 2 'mg'", None, t());
    splits("1 'cm' !~ 1 's'", None, t());
}

// covers: path.quantity.031
#[test]
fn equivalence_of_complex_items_raises_when_a_child_pair_is_two_valued_quantities() {
    // doEquivalent merges the child properties of two complex items and calls
    // itself on each pair of values (FHIRPathEngine.java:2228-2250), so a
    // valued Quantity child reaches qtyEquivalent; doEquals compares complex
    // items with Base.compareDeep (:2199-2200) and never reaches qtyEqual.
    // Probes path.quantity.031#04 to #08, in that order.
    let quantities = load(PQ);
    let q = Some(&quantities);
    // the `1 'tablets'` unit-text parameter
    splits("Parameters.parameter[2] ~ Parameters.parameter[2]", q, t());
    // value `1`, no unit: path.quantity.009's NullPointerException under suite
    splits(
        "Parameters.parameter[0] ~ Parameters.parameter[0]",
        q,
        fails_with(NPE_QTY_EQUIVALENT),
    );
    splits("Parameters.parameter[2] !~ Parameters.parameter[2]", q, f());
    // the converse: `=` over complex items is the same under both workers
    both("Parameters.parameter[2] = Parameters.parameter[2]", q, t());
    // a whole Observation holding `185 '[lb_av]'`
    let observation = load(OBS);
    raises("Observation ~ Observation", Some(&observation));
    assert!(
        !matches!(outcome(Suite, "Observation ~ Observation", Some(&observation)),
            Outcome::Failed { ref message, .. } if message == HAPI_0274),
        "`Observation ~ Observation` under the suite worker never raises `HAPI-0274: `"
    );
}

// ---------------------------------------------------------------------------
// path.quantity.032
// ---------------------------------------------------------------------------

// covers: path.quantity.032
#[test]
fn equality_and_equivalence_that_never_reach_two_valued_quantities_answer_as_under_the_suite_worker()
 {
    // Probes path.quantity.032#01 to #21, in order, each the same under both
    // workers.
    for (expr, expected) in [
        // an empty operand (FHIRPathEngine.java:2104-2106, :2133-2135, :2364-2366, :2386-2388)
        ("1 'mg' = {}", none()),
        ("{} != 1 'mg'", none()),
        ("{} ~ 1 'mg'", f()),
        ("{} !~ 1 'mg'", t()),
        // collections of different sizes
        ("(1 'mg').combine(2 'mg') = 1 'mg'", f()),
        ("(1 'mg').combine(2 'mg') != 1 'mg'", t()),
        ("(1 'mg').combine(2 'mg') ~ 1 'mg'", f()),
        ("(1 'mg').combine(2 'mg') !~ 1 'mg'", t()),
        // a quantity against a non-quantity
        ("1 'mg' = 1", f()),
        ("1 'mg' ~ 1", f()),
    ] {
        both(expr, None, expected);
    }

    // Values absent on both sides are `true` under `=` and `~`; one absent is
    // empty under `=` and fails under `~` with path.quantity.009's message
    // (FHIRPathEngine.java:2259-2264, :2332-2337). Probes #11 to #14.
    let novalue = load(NOVALUE);
    let nv = Some(&novalue);
    both(&format!("{} = {}", param("n1"), param("n2")), nv, t());
    both(&format!("{} ~ {}", param("n1"), param("n2")), nv, t());
    both(&format!("{} = {}", param("n1"), param("v1")), nv, none());
    both(
        &format!("{} ~ {}", param("n1"), param("v1")),
        nv,
        fails_with(NPE_QTY_EQUIVALENT),
    );

    for (expr, expected) in [
        // decided before the quantities are reached (#15 to #17)
        ("(1).combine(1 'mg') = (2).combine(1 'mg')", f()),
        ("(2).combine(1 'mg') ~ (1 'mg').combine(3)", f()),
        ("(2).combine(1 'mg') !~ (1 'mg').combine(3)", t()),
        // an operand that is never evaluated (#18 to #21)
        ("true or (1 'mg' = 1 'mg')", t()),
        ("false and (1 'mg' = 1 'mg')", f()),
        ("false implies (1 'mg' = 1 'mg')", t()),
        ("iif(false, 1 'mg' = 1 'mg', 'x')", items(&["string:x"])),
    ] {
        both(expr, None, expected);
    }

    // The converse: opNotEquals stops only at a `true` pair and opEquals only
    // at a `false` one, so both reach the quantity pair (#22, #23).
    splits("(1).combine(1 'mg') != (2).combine(1 'mg')", None, f());
    splits("(1).combine(1 'mg') = (1).combine(1 'mg')", None, t());
}

// ---------------------------------------------------------------------------
// path.quantity.033 to .036 -- the ordered comparisons
// ---------------------------------------------------------------------------

// covers: path.quantity.033
#[test]
fn less_than_raises_when_the_code_lists_differ_and_compares_values_when_they_are_equal() {
    // FHIRPathEngine.java:2438-2443. Observed under `server`.
    for (expr, suite) in [
        ("1 'cm' < 1 's'", t()),
        ("6 days < 1 week", t()),
        ("1 'kg' < 2000 'g'", t()),
        ("4 'g' < 4040 'mg'", t()),
        ("1 'cm' < 1 'm'", t()),
        ("1 'kg' < 1 'cm'", f()),
        ("1 'zzz' < 1 'cm'", fails_with(NPE_LIST_GET_IS_PRIMITIVE)),
        ("1 'cm' < 1 'zzz'", fails_with(NPE_LIST_GET_IS_PRIMITIVE)),
        ("1 year < 2 'a'", fails_with(NPE_LIST_GET_IS_PRIMITIVE)),
    ] {
        splits(expr, None, suite);
    }
    raises("1 'mo' < 30 'd'", None);
    // Equal code lists: the values are compared and no worker is asked.
    for (expr, expected) in [
        ("1 'cm' < 2 'cm'", t()),
        ("1 'zzz' < 2 'zzz'", t()),
        ("1 year < 2 years", t()),
        ("1 'cm' < 1 'cm'", f()),
    ] {
        both(expr, None, expected);
    }
    let nonucum = load(NONUCUM);
    raises(
        &format!("{} < {}", param("q1"), param("q3")),
        Some(&nonucum),
    );
    both(
        &format!("{} < {}", param("q1"), param("q4")),
        Some(&nonucum),
        t(),
    );
    // testLessThan/testLessThan33: the suite worker's isPrimitive()
    // NullPointerException becomes `HAPI-0274: ` (probe path.quantity.033#01).
    let unit_text = load(UNIT_TEXT);
    splits(
        "Parameters.parameter[0].value < Parameters.parameter[1].value",
        Some(&unit_text),
        fails_with(NPE_LIST_GET_IS_PRIMITIVE),
    );
}

// covers: path.quantity.034
#[test]
fn greater_and_greater_or_equal_raise_when_the_unit_lists_differ() {
    // FHIRPathEngine.java:2485-2490, :2583-2588. Observed under `server`:
    // `8 days > 1 week` (path.quantity.019#05) and `1 year > 1 'a'`
    // (path.quantity.018#02); `>=` owed as probes path.quantity.034#01, #02.
    splits("8 days > 1 week", None, t());
    splits(
        "1 year > 1 'a'",
        None,
        fails_with(NPE_LIST_GET_IS_PRIMITIVE),
    );
    raises("1 year >= 1 'a'", None);
    splits("8 days >= 1 week", None, t());
    // Two quoted-code literals have equal (empty) unit lists: compared by
    // value, never raising, however their codes differ.
    for (expr, expected) in [
        ("2 'cm' > 1 'cm'", t()),
        ("1 'kg' > 999 'g'", f()),
        ("1 'kg' >= 1000 'g'", f()),
        ("2 'zzz' > 1 'cm'", t()),
        ("1 'zzz' >= 1 'cm'", t()),
        ("1 'cm' > 1 's'", f()),
        ("1 'cm' >= 1 's'", t()),
    ] {
        both(expr, None, expected);
    }
    // testGreaterThan/testGreaterThan30, equal unit lists.
    let unit_text = load(UNIT_TEXT);
    both(
        "Parameters.parameter[1].value > Parameters.parameter[0].value",
        Some(&unit_text),
        t(),
    );
}

// covers: path.quantity.035
#[test]
fn less_or_equal_raises_when_the_left_unit_is_present_and_differs() {
    // FHIRPathEngine.java:2533-2540.
    for (expr, expected) in [
        ("1 'cm' <= 2 'cm'", t()),
        ("1 'kg' <= 1000 'g'", t()),
        ("1 'zzz' <= 2 'cm'", t()),
        ("1 'cm' <= 1 's'", t()),
    ] {
        both(expr, None, expected);
    }
    let unit_text = load(UNIT_TEXT);
    both(
        "Parameters.parameter[0].value <= Parameters.parameter[1].value",
        Some(&unit_text),
        t(),
    );
    // The left present and different: path.quantity.018#04, and owed probe
    // path.quantity.035#01.
    raises("1 year <= 2 'a'", None);
    splits("2 days <= 1 week", None, t());
    // The left absent and the right present: the NullPointerException comes
    // first, under both workers (path.quantity.019#17, #18).
    both("1 'kg' <= 1 year", None, fails_with(NPE_LUNIT_EQUALS));
    let quantities = load(PQ);
    both(
        "Parameters.parameter[0].value <= Parameters.parameter[2].value",
        Some(&quantities),
        fails_with(NPE_LUNIT_EQUALS),
    );
}

// covers: path.quantity.036
#[test]
fn ordered_comparisons_that_do_not_reach_the_unit_test_answer_as_under_the_suite_worker() {
    // Probes path.quantity.036#01 to #03.
    for op in ["<", "<=", ">", ">="] {
        both(&format!("{{}} {op} 1 'mg'"), None, none());
        both(
            &format!("(1 'mg').combine(2 'mg') {op} 3 'mg'"),
            None,
            none(),
        );
        both(&format!("1 'mg' {op} 2"), None, none());
    }
}

// ---------------------------------------------------------------------------
// path.quantity.037, .038
// ---------------------------------------------------------------------------

// covers: path.quantity.037
#[test]
fn multiplication_and_division_of_two_quantities_raise_after_the_size_and_type_checks() {
    // FHIRPathEngine.java:2793, :3013. Observed under `server`.
    for expr in [
        "2.0 'cm' * 2.0 'm'",
        "4.0 'g' / 2.0 'm'",
        "1 'zzz' * 1 'm'",
        "1 'm' * 1 'zzz'",
        "1 'zzz' / 1 'm'",
        "1 year * 1 'm'",
        "1 'm' / 1 year",
        "2 'm' * 3 'm'",
        "1 'Cel' / 1 'm'",
        "1 '10000000000' * 1 'm'",
        // anything that uses such a product: its members, children(),
        // descendants() and toString()
        "(2 'cm' * 1 'm').unit",
        "(1 '%' * 1 '1').code",
        "(2 'cm' * 1 'm').children()",
        "(2 'cm' * 1 'm').descendants().count()",
        "(4 'g' * 1 '1').toString()",
    ] {
        raises(expr, None);
    }
    splits(
        "2 'm' * 3 'm'",
        None,
        items(&["Quantity:6||http://unitsofmeasure.org|m2"]),
    );
    let nonucum = load(NONUCUM);
    raises(&format!("{} * 1 'm'", param("q1")), Some(&nonucum));
    raises(&format!("{} / 1 'm'", param("q1")), Some(&nonucum));

    // The checks before the worker call fail first, with the suite worker's
    // message, under both workers (path.quantity.021#28 to #30).
    for expr in ["1 'm' * 2", "1 'm' / 2", "2 * 1 'm'"] {
        let server = outcome(Server, expr, None);
        let suite = outcome(Suite, expr, None);
        assert!(
            matches!(&suite, Outcome::Failed { message, .. } if message != HAPI_0274),
            "{expr:?}: the type check fails first under the suite worker: {suite:?}"
        );
        assert_eq!(
            strip_class(server),
            strip_class(suite),
            "{expr:?}: the same failure under both workers"
        );
    }
    // `+` and `-` never ask the worker.
    for expr in [
        "1 'mg' + 1 'mg'",
        "2 'mg' - 1 'mg'",
        "@2014-01-01 + 1 year",
        "@2014-01-01T10:00:00Z - 2 'h'",
    ] {
        assert_eq!(
            strip_class(outcome(Server, expr, None)),
            strip_class(outcome(Suite, expr, None)),
            "{expr:?}: the same outcome under both workers"
        );
    }
}

fn strip_class(o: Outcome) -> Outcome {
    match o {
        Outcome::Failed {
            message, offset, ..
        } => Outcome::Failed {
            message,
            offset,
            class: None,
        },
        items => items,
    }
}

// covers: path.quantity.038
#[test]
fn comparable_raises_only_for_two_different_ucum_codes() {
    // FHIRPathEngine.java:4609-4631. Observed under `server`:
    // path.quantity.019#09 and path.quantity.017#14; the suite's
    // Comparable/Comparable1 to 3 owed as probes path.quantity.038#01 to #03.
    splits("1 'cm'.comparable(1 '[in_i]')", None, t());
    splits("1 'cm'.comparable(1 '[s]')", None, f());
    splits("1 'cm'.comparable(1 's')", None, f());
    splits("1 'zzz'.comparable(1 'cm')", None, f());
    // Every other case answers without asking, the same under both.
    for (expr, expected) in [
        ("1 'cm'.comparable(2 'cm')", t()),
        ("1 'cm'.comparable(1 'cm')", t()),
        ("1 year.comparable(1 'a')", f()),
        ("2 months.comparable(2 months)", f()),
        ("1 ''.comparable(1 '1')", f()),
    ] {
        both(expr, None, expected);
    }
    let nonucum = load(NONUCUM);
    // Two quantities of the same non-UCUM system: `false` under both workers
    // (path.quantity.018#21, #22).
    both(
        &format!("{}.comparable({})", param("q1"), param("q2")),
        Some(&nonucum),
        f(),
    );
    both(
        &format!("{}.comparable({})", param("q1"), param("q3")),
        Some(&nonucum),
        f(),
    );
}

// ---------------------------------------------------------------------------
// path.quantity.039
// ---------------------------------------------------------------------------

// covers: path.quantity.039
#[test]
fn the_collection_operations_that_test_equality_raise_when_they_compare_two_valued_quantities() {
    // Each comparison goes through doEquals and qtyEqual. Probes
    // path.quantity.039#01 to #08.
    let mg1 = "Quantity:1||http://unitsofmeasure.org|mg";
    let mg2 = "Quantity:2||http://unitsofmeasure.org|mg";
    splits("1 'mg' | 2 'mg'", None, items(&[mg1, mg2]));
    splits("(1 'mg').union(2 'mg')", None, items(&[mg1, mg2]));
    splits(
        "(1 'mg').combine(2 'mg').distinct()",
        None,
        items(&[mg1, mg2]),
    );
    splits("(1 'mg').combine(2 'mg').isDistinct()", None, t());
    splits("(1 'mg').intersect(2 'mg')", None, none());
    splits("(1 'mg').exclude(2 'mg')", None, items(&[mg1]));
    splits("1 'mg' in 2 'mg'", None, f());
    splits("2 'mg' contains 1 'mg'", None, f());
    // They never compare two quantities: #09 to #12.
    both("1 'mg' | {}", None, items(&[mg1]));
    both("(1 'mg').distinct()", None, items(&[mg1]));
    both("(1 'mg').isDistinct()", None, t());
    both("1 'mg' in {}", None, f());
    // combine() compares nothing, subsetOf()/supersetOf() use compareDeep:
    // #13 to #15.
    both(
        "(1 'mg').combine(2 'mg').count()",
        None,
        items(&["integer:2"]),
    );
    both("(1 'mg').subsetOf(1 'mg')", None, t());
    both("(1 'mg').supersetOf(2 'mg')", None, f());
}

// ---------------------------------------------------------------------------
// path.quantity.040
// ---------------------------------------------------------------------------

// covers: path.quantity.040
#[test]
fn quantities_from_resource_data_and_derived_types_follow_the_same_rules() {
    // Probes path.quantity.040#01 to #03, over `185 '[lb_av]'`.
    let observation = load(OBS);
    let o = Some(&observation);
    splits("Observation.value = Observation.value", o, t());
    splits("Observation.value ~ Observation.value", o, t());
    both("Observation.value < Observation.value", o, f());

    // Equality tests `instanceof Quantity`, which Age and Duration pass; the
    // ordered operators test that the FHIR type is exactly `Quantity`
    // (FHIRPathEngine.java:2191, :2205, :2437, :2532). Probes #04 to #08.
    let age = load(AGE);
    let a = Some(&age);
    splits(&format!("{} = {}", param("a1"), param("a2")), a, t());
    splits(&format!("{} ~ {}", param("a1"), param("a2")), a, t());
    splits(&format!("{} = {}", param("a1"), param("d1")), a, t());
    both(&format!("{} < {}", param("a1"), param("a2")), a, none());
    both(&format!("{} <= {}", param("a1"), param("a2")), a, none());
}

// ---------------------------------------------------------------------------
// path.quantity.041
// ---------------------------------------------------------------------------

// covers: path.quantity.041
#[test]
fn operations_that_never_ask_for_ucum_are_the_same_under_both_workers() {
    for (expr, expected) in [
        // a quantity literal and its members (path.quantity.021#41, #42, #44,
        // path.quantity.025#01, path.quantity.027#03)
        ("(1 'cm').code", items(&["code:cm"])),
        ("(1 'cm').value", items(&["decimal:1"])),
        ("(1 'cm').system", items(&["uri:http://unitsofmeasure.org"])),
        ("(1 week).unit", items(&["string:week"])),
        ("(1 'cm').children().count()", items(&["integer:3"])),
        ("1 'cm'.toString()", items(&["string:1 'cm'"])),
        // boundaries and precision (path.boundary.*)
        (
            "1.587 'cm'.lowBoundary(8)",
            items(&["Quantity:1.58650000||http://unitsofmeasure.org|cm"]),
        ),
        ("1 'cm'.precision()", none()),
        // conversion, type tests
        ("'1 \\'mg\\''.convertsToQuantity()", t()),
        ("(1 'mg') is Quantity", t()),
    ] {
        both(expr, None, expected);
    }
    // And the outcome of each of these is the suite worker's under the
    // server-facing worker, whatever it is.
    for expr in [
        "'1 \\'mg\\''.toQuantity()",
        "(1 'mg' as Quantity)",
        "@2014-01-01 + 1 year",
        "(1 year).descendants()",
        "1 'cm'.highBoundary()",
    ] {
        assert_eq!(
            strip_class(outcome(Server, expr, None)),
            strip_class(outcome(Suite, expr, None)),
            "{expr:?}: the same outcome under both workers"
        );
    }
}

// covers: path.quantity.041
#[test]
fn hapis_component_code_junit_case_yields_two_quantities_under_the_server_facing_worker() {
    // hapi-fhir-validation/src/test/java/org/hl7/fhir/r4/utils/FhirPathEngineR4Test.java
    // `testComponentCode` (:74-88, at 7ab4c7c7): through `ctx.newFhirPath()`,
    // that is under HapiWorkerContext, `(Observation.component.value.ofType(FHIR.Quantity))`
    // over two components whose quantities have system `http://bar` yields two
    // results with no failure.
    let text = r#"{
  "resourceType": "Observation",
  "status": "final",
  "code": {"text": "x"},
  "component": [
    {"code": {"coding": [{"system": "http://foo", "code": "code1"}]},
     "valueQuantity": {"value": 200, "system": "http://bar", "code": "code1"}},
    {"code": {"coding": [{"system": "http://foo", "code": "code2"}]},
     "valueQuantity": {"value": 200, "system": "http://bar", "code": "code2"}}
  ]
}"#;
    let observation = SuiteInput {
        file: "testComponentCode.json".to_string(),
        bytes: text.as_bytes().to_vec(),
        document: Document::Json(oracle::json::parse(text).expect("JSON")),
    };
    let expected = items(&[
        "Quantity:200||http://bar|code1",
        "Quantity:200||http://bar|code2",
    ]);
    // The upstream path, with its trailing space.
    both(
        "(Observation.component.value.ofType(FHIR.Quantity)) ",
        Some(&observation),
        expected,
    );
}

// ---------------------------------------------------------------------------
// path.quantity.043
// ---------------------------------------------------------------------------

// covers: path.quantity.043
#[test]
fn the_oracle_harness_runs_the_suite_under_the_suite_worker() {
    // The oracle engine (`engine_under_test`) is the suite worker's: the
    // quantity cases whose answers need UCUM evaluate as the suite expects,
    // and the same engine under the server-facing worker raises instead. The
    // statuses and rate themselves are path.oracle.012's
    // (`fhirpath_oracle.rs`), unchanged.
    let eval_on = |mut engine: Box<dyn oracle::engine::SuiteEngine>, expr: &str| {
        engine
            .configure(&EngineConfig::default())
            .expect("configures");
        let parsed = engine.parse(expr).expect("parses");
        let context = CaseContext::default();
        engine.evaluate(parsed, None, &context, StrictnessFlags::EVALUATE)
    };
    for expr in [
        "4.0000 'g' = 4000.0 'mg'",
        "1 'cm'.comparable(1 '[in_i]')",
        "7 days = 1 week",
        "2.0 'cm' * 2.0 'm' = 0.040 'm2'",
    ] {
        let suite = eval_on(engine_under_test(), expr);
        assert_eq!(
            suite
                .as_ref()
                .map(|i| i.iter().map(render).collect::<Vec<_>>()),
            Ok(vec!["boolean:true".to_string()]),
            "{expr:?}: the oracle harness's engine is the suite worker's"
        );
        let server = eval_on(engine_under_test_with_worker(Server), expr);
        assert_eq!(
            server,
            Err(EngineError::Diagnostic {
                message: HAPI_0274.to_string(),
                offset: None
            }),
            "{expr:?}: an oracle engine under the server-facing worker is not a run of the suite"
        );
    }
}
