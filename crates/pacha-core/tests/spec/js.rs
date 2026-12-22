use pacha_core::js::{
    is_space, max, min, number, number_to_string, parse, round_half_up, stringify,
};
use serde_json::{Value, json};

#[test]
fn the_spaces_are_the_twenty_five_of_javascript() {
    let spaces: Vec<u32> = ('\0'..=char::MAX)
        .filter(|c| is_space(*c))
        .map(u32::from)
        .collect();
    let expected: Vec<u32> = (0x9..=0xd)
        .chain([0x20, 0xa0, 0x1680])
        .chain(0x2000..=0x200a)
        .chain([0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff])
        .collect();
    assert_eq!(spaces, expected);
}

#[test]
fn a_positive_fraction_under_one_half_rounds_to_a_positive_zero() {
    assert!(round_half_up(0.2).is_sign_positive());
}

#[test]
fn a_negative_nan_or_a_negative_number_never_hides_nan() {
    assert!(max(-f64::NAN, 1.0).is_nan());
    assert!(min(-1.0, f64::NAN).is_nan());
}

#[test]
fn the_digits_closest_to_a_power_of_two_must_still_read_as_it() {
    assert_eq!(number_to_string(2_f64.powi(-44)), "5.684341886080802e-14");
    assert_eq!(number_to_string(2_f64.powi(122)), "5.316911983139664e+36");
}

#[test]
fn negative_numbers_are_written_with_their_sign_at_both_ends() {
    assert_eq!(number_to_string(f64::NEG_INFINITY), "-Infinity");
    let beyond = number(-9_007_199_254_740_994.0);
    assert!(beyond.is_f64());
    assert_eq!(stringify(&beyond), "-9007199254740994");
}

#[test]
fn only_a_high_half_followed_by_a_low_one_makes_a_character() {
    for (source, text) in [
        (r#""\ud800\udc00""#, "\u{10000}"),
        (r#""\udbff\udfff""#, "\u{10ffff}"),
        (r#""\ud7ff""#, "\u{d7ff}"),
        (r#""\ue000""#, "\u{e000}"),
        (r#""\udfff""#, "\u{fffd}"),
        (r#""\ud800\udbff""#, "\u{fffd}\u{fffd}"),
        (r#""\udc00\udc00""#, "\u{fffd}\u{fffd}"),
        (r#""\ud800\ue000""#, "\u{fffd}\u{e000}"),
        (r#""\ud7ff\udc00""#, "\u{d7ff}\u{fffd}"),
        (r#""\ud83dxude00""#, "\u{fffd}xude00"),
        (r#""\ud83d\nde00""#, "\u{fffd}\nde00"),
    ] {
        assert_eq!(parse(source), Some(json!(text)), "{source}");
    }
}

#[test]
fn json_followed_by_anything_but_spaces_does_not_read() {
    assert_eq!(parse("[1] \n"), Some(json!([1])));
    assert_eq!(parse("{} {}"), None);
    assert_eq!(parse("1 2"), None);
}

#[test]
fn only_the_brackets_still_open_count_in_the_depth() {
    let siblings = format!("[{}{{}}]", "{},".repeat(700));
    assert_eq!(
        parse(&siblings)
            .as_ref()
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(701)
    );
    let brackets = "[".repeat(700);
    assert_eq!(
        parse(&format!(r#"["\"{brackets}"]"#)),
        Some(json!([format!("\"{brackets}")]))
    );
}

#[test]
fn stringify_escapes_quotes_backslashes_and_line_breaks_in_keys_and_texts() {
    assert_eq!(
        stringify(&json!({"a\"b\n": "q\"\\\n\r\t\u{7f}"})),
        "{\"a\\\"b\\n\":\"q\\\"\\\\\\n\\r\\t\u{7f}\"}"
    );
}
