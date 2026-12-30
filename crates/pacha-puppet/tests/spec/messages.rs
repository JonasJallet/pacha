use std::fmt::Display;

use pacha_puppet::PuppetError;
use pacha_puppet::coat::Coats;
use pacha_puppet::paint::render_groups;

fn told<T, E: Display>(result: Result<T, E>) -> String {
    match result {
        Ok(_) => "no error".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn the_coats() {
    let bad_color = r#"{"c":{"label":"C","ink":"red"}}"#;
    for (json, expected) in [
        (
            "",
            "unreadable coats: EOF while parsing a value at line 1 column 0",
        ),
        ("[]", "coats: an object is expected"),
        (r#"{"c":{}}"#, "coat c: no label"),
        (bad_color, "coat c: color \"ink\" missing or malformed"),
        ("{}", "coats: no coat"),
    ] {
        assert_eq!(told(Coats::parse(json)), expected);
    }
}

fn the_drawings() {
    let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect id="g" width="1" height="1"/></svg>"#;
    let unreadable =
        "unreadable drawing: SVG data parsing failed cause the document does not have a root node";
    assert_eq!(told(render_groups("", &[], 1.0)), unreadable);
    assert_eq!(
        told(render_groups(drawing, &["a"], 1.0)),
        "the drawing has no group \"a\""
    );
    assert_eq!(
        told(render_groups(drawing, &["g"], 1e9)),
        "a drawing of no size"
    );
    assert_eq!(
        PuppetError::NotThreeLayers.to_string(),
        "three layers expected"
    );
}

#[test]
fn every_message_of_the_drawings_is_kept() {
    the_coats();
    the_drawings();
}
