mod conductor;
mod director;
mod engine;
mod js;
mod place;
mod play;
mod reader;
mod scenes;
mod settings;
mod steps;
mod text;
mod track;
mod yarn;

use pacha_oracle::{Js, Run, agree_run, case_seed, difference, guarded, replay_hint, same};
use serde_json::{Value, json};

#[test]
#[should_panic(
    expected = "the_oracle_sees_a_disagreement: the JavaScript and Rust answers differ on case"
)]
fn the_oracle_sees_a_disagreement() {
    let js = Js::new();
    agree_run(
        "the_oracle_sees_a_disagreement",
        Run {
            seed: 1,
            cases: 50,
            case: None,
        },
        false,
        |draw| {
            let x = draw.number();
            (
                json!(x),
                js.call("Math.round", &[json!(x)]).unwrap(),
                json!(x + 1.0),
            )
        },
    );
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
fn the_director_and_yarn_modules_are_loaded() {
    assert_eq!(
        Js::new()
            .eval("[typeof director.Director, typeof yarn.roll, typeof __revive]")
            .unwrap(),
        json!(["function", "function", "function"])
    );
}

#[test]
fn a_run_reads_its_seed_cases_and_case_from_the_environment() {
    assert_eq!(
        Run::read(7, 3000, None, None, None),
        Ok(Run {
            seed: 7,
            cases: 3000,
            case: None
        })
    );
    assert_eq!(
        Run::read(7, 3000, Some("42"), Some("1"), Some("5")),
        Ok(Run {
            seed: 42,
            cases: 1,
            case: Some(5)
        })
    );
    assert!(Run::read(7, 3000, Some("x"), None, None).is_err());
    assert!(Run::read(7, 3000, None, Some("-1"), None).is_err());
    assert!(Run::read(7, 3000, None, None, Some("one")).is_err());
    assert_eq!(
        Run {
            seed: 7,
            cases: 3,
            case: None
        }
        .indexes(),
        0..3
    );
    assert_eq!(
        Run {
            seed: 7,
            cases: 3,
            case: Some(9)
        }
        .indexes(),
        9..10
    );
    assert!(
        Run {
            seed: 7,
            cases: 500,
            case: None
        }
        .covers(7, 50)
    );
    assert!(
        !Run {
            seed: 7,
            cases: 49,
            case: None
        }
        .covers(7, 50)
    );
    assert!(
        !Run {
            seed: 7,
            cases: 500,
            case: Some(3)
        }
        .covers(7, 50)
    );
    assert!(
        !Run {
            seed: 8,
            cases: 500,
            case: None
        }
        .covers(7, 50)
    );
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
fn the_replay_line_runs_the_failing_case_alone() {
    assert_eq!(
        replay_hint(
            "x",
            Run {
                seed: 3,
                cases: 9,
                case: None
            },
            64
        ),
        "PACHA_ORACLE_SEED=3 PACHA_ORACLE_CASE=64 tools/cargo-capped.sh test -p pacha-oracle --locked -- x"
    );
}

#[test]
#[should_panic(
    expected = "a_disagreement_prints_the_line_that_replays_it: the JavaScript and Rust answers differ on case 0 of seed 1\n  input: 0\n  JavaScript: 1\n  Rust: 2\n  replay: PACHA_ORACLE_SEED=1 PACHA_ORACLE_CASE=0 tools/cargo-capped.sh test -p pacha-oracle --locked -- a_disagreement_prints_the_line_that_replays_it"
)]
fn a_disagreement_prints_the_line_that_replays_it() {
    agree_run(
        "a_disagreement_prints_the_line_that_replays_it",
        Run {
            seed: 1,
            cases: 50,
            case: None,
        },
        false,
        |_| (json!(0), json!(1), json!(2)),
    );
}

#[test]
#[should_panic(
    expected = "a_strict_disagreement_names_its_first_difference: the JavaScript and Rust answers differ on case 0 of seed 1\n  input: null\n  whole JavaScript: [1]\n  whole Rust: [2]\n  first difference: $[0]\n  JavaScript: 1\n  Rust: 2\n  replay: PACHA_ORACLE_SEED=1 PACHA_ORACLE_CASE=0 tools/cargo-capped.sh test -p pacha-oracle --locked -- a_strict_disagreement_names_its_first_difference"
)]
fn a_strict_disagreement_names_its_first_difference() {
    agree_run(
        "a_strict_disagreement_names_its_first_difference",
        Run {
            seed: 1,
            cases: 50,
            case: None,
        },
        true,
        |_| (json!(null), json!([1]), json!([2])),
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

#[test]
fn each_case_draws_from_its_own_seed() {
    assert_eq!(case_seed(1, 0), 2_693_262_067);
    assert_eq!(case_seed(111, 0), 4_252_508_304);
    assert_eq!(case_seed(111, 1), 1_634_877_709);
    assert_eq!(case_seed(3, 64), 3_866_102_682);
}

#[test]
fn a_panic_is_caught_with_its_message() {
    assert_eq!(guarded(|| 4), Ok(4));
    assert_eq!(
        guarded(|| -> u32 { panic!("static") }),
        Err("static".to_owned())
    );
    assert_eq!(
        guarded(|| -> u32 { panic!("lost {}", 7) }),
        Err("lost 7".to_owned())
    );
}

#[test]
#[should_panic(
    expected = "a_panicking_case_prints_the_line_that_replays_it: case 2 of seed 1 panicked: broken\n  replay: PACHA_ORACLE_SEED=1 PACHA_ORACLE_CASE=2 tools/cargo-capped.sh test -p pacha-oracle --locked -- a_panicking_case_prints_the_line_that_replays_it"
)]
fn a_panicking_case_prints_the_line_that_replays_it() {
    let mut index = 0;
    agree_run(
        "a_panicking_case_prints_the_line_that_replays_it",
        Run {
            seed: 1,
            cases: 50,
            case: None,
        },
        false,
        |_| {
            index += 1;
            assert!(index < 3, "broken");
            (Value::Null, json!(1), json!(1))
        },
    );
}
