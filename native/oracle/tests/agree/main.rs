mod engine;
mod js;
mod reader;
mod settings;
mod steps;
mod text;

use pacha_oracle::{Js, Run, agree, difference, replay_hint, same};
use serde_json::{Value, json};

#[test]
#[should_panic(expected = "disagree")]
fn the_oracle_sees_a_disagreement() {
    let js = Js::new();
    agree("the_oracle_sees_a_disagreement", 1, 50, |draw| {
        let x = draw.number();
        (
            json!(x),
            js.call("Math.round", &[json!(x)]).unwrap(),
            json!(x + 1.0),
        )
    });
}

#[test]
fn same_compares_numbers_by_value_and_objects_by_keys() {
    assert!(same(&json!(1), &json!(1.0)));
    assert!(same(
        &json!({"a": 1, "b": [2]}),
        &json!({"b": [2.0], "a": 1})
    ));
    assert!(!same(&json!(1), &json!(2)));
    assert!(!same(&json!([1, 2]), &json!([2, 1])));
}

#[test]
fn the_interpreter_has_the_limits_of_the_brain() {
    let js = Js::new();
    assert_eq!(js.eval("1 + 1").unwrap(), json!(2));
    assert!(js.eval("'x'.repeat(64 * 1024 * 1024).length").is_err());
    assert!(
        Js::new()
            .eval("(function deep(n) { return deep(n + 1) + 1; })(0)")
            .is_err()
    );
}

#[test]
fn the_engine_module_is_loaded() {
    assert_eq!(
        Js::new().eval("typeof engine.Engine").unwrap(),
        json!("function")
    );
}

#[test]
fn a_run_reads_its_seed_and_cases_from_the_environment() {
    assert_eq!(
        Run::read(7, 3000, None, None),
        Ok(Run {
            seed: 7,
            cases: 3000
        })
    );
    assert_eq!(
        Run::read(7, 3000, Some("42"), Some("1")),
        Ok(Run { seed: 42, cases: 1 })
    );
    assert!(Run::read(7, 3000, Some("x"), None).is_err());
    assert!(Run::read(7, 3000, None, Some("-1")).is_err());
}

#[test]
fn difference_names_the_first_path_that_differs() {
    assert_eq!(
        difference(&json!({"a": [1, {"b": 2}]}), &json!({"a": [1, {"b": 2}]})),
        None
    );
    assert!(
        difference(&json!({"a": [1]}), &json!({"a": [1.0]}))
            .is_some_and(|text| text.starts_with("$.a[0]"))
    );
    assert!(
        difference(&json!({"a": {"b": 1}}), &json!({"a": {}}))
            .is_some_and(|text| text.starts_with("$.a.b"))
    );
}

#[test]
fn the_replay_line_runs_the_cases_up_to_the_failing_one() {
    assert_eq!(
        replay_hint("x", Run { seed: 3, cases: 9 }, 64),
        "PACHA_ORACLE_SEED=3 PACHA_ORACLE_CASES=65 tools/cargo-capped.sh test -p pacha-oracle --locked -- x"
    );
}

#[test]
#[should_panic(
    expected = "PACHA_ORACLE_CASES=1 tools/cargo-capped.sh test -p pacha-oracle --locked -- a_disagreement_prints_the_line_that_replays_it"
)]
fn a_disagreement_prints_the_line_that_replays_it() {
    agree(
        "a_disagreement_prints_the_line_that_replays_it",
        1,
        50,
        |_| (Value::Null, json!(1), json!(2)),
    );
}

#[test]
fn difference_names_the_first_item_missing_on_one_side() {
    assert_eq!(
        difference(&json!({"a": [1, 2, 3]}), &json!({"a": [1, 2]})),
        Some("$.a[2]\n  JavaScript: 3\n  Rust: absent".to_owned())
    );
    assert_eq!(
        difference(&json!([1]), &json!([1, {"b": 2}])),
        Some("$[1]\n  JavaScript: absent\n  Rust: {\"b\":2}".to_owned())
    );
}
