mod js;
mod reader;
mod settings;
mod text;

use pacha_oracle::{Js, agree, same};
use serde_json::json;

#[test]
#[should_panic(expected = "disagree")]
fn the_oracle_sees_a_disagreement() {
    let js = Js::new();
    agree("disagree", 1, 50, |draw| {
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
