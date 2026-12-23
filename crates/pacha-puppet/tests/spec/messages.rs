use std::fmt::Display;

use pacha_puppet::builtin;
use pacha_puppet::coat::Coats;
use pacha_puppet::error::PuppetError;
use pacha_puppet::paint::{Painter, render_groups};
use pacha_puppet::skin::Model;

const RIG: &str =
    r#"{"canvas":[10,10],"ground":1,"parts":[{"id":"a","pivot":[0,0],"z":0,"art":"a"}]}"#;
const MOVES: &str = r#"{"poses":{"sit":{}},"animations":{}}"#;

fn told<T, E: Display>(result: Result<T, E>) -> String {
    match result {
        Ok(_) => "no error".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn moves(animation: &str) -> String {
    format!(r#"{{"poses":{{"sit":{{}}}},"animations":{{"n":{animation}}}}}"#)
}

fn the_rig() {
    for (rig, expected) in [
        (
            r#"{"canvas":[10,10],"ground":1,"parts":[{"id":"a","parent":"b","pivot":[0,0],"z":0},{"id":"b","parent":"a","pivot":[0,0],"z":0}]}"#,
            "rig.json: part \"b\" is its own ancestor",
        ),
        (
            r#"{"canvas":[10,10],"ground":1,"parts":[{"id":"a","parent":"ghost","pivot":[0,0],"z":0}]}"#,
            "rig.json: unknown parent \"ghost\" for \"a\"",
        ),
        (
            r#"{"canvas":[10,10],"ground":1,"parts":[{"id":"a","pivot":[0,0],"z":0},{"id":"a","pivot":[0,0],"z":0}]}"#,
            "rig.json: two parts have the same name",
        ),
        (
            "",
            "unreadable rig.json: EOF while parsing a value at line 1 column 0",
        ),
    ] {
        assert_eq!(told(Model::parse(rig, MOVES)), expected);
    }
}

fn the_moves() {
    for (given, expected) in [
        (
            String::new(),
            "unreadable moves.json: EOF while parsing a value at line 1 column 0",
        ),
        (
            r#"{"poses":{"sit":{"z":{}}},"animations":{}}"#.to_owned(),
            "pose \"sit\": unknown part \"z\"",
        ),
        (
            r#"{"poses":{},"animations":{}}"#.to_owned(),
            "moves.json: rest pose \"sit\" does not exist",
        ),
        (
            moves(r#"{"duration":1,"ease":"bounce","tracks":{}}"#),
            "animation \"n\": unknown ease \"bounce\"",
        ),
        (
            moves(r#"{"duration":1,"tracks":{"a":{"ease":"jump"}}}"#),
            "animation \"n\": unknown ease \"jump\"",
        ),
        (
            moves(r#"{"duration":1,"pose":"up","tracks":{}}"#),
            "animation \"n\": unknown pose \"up\"",
        ),
        (
            moves(r#"{"duration":1,"tracks":{"z":{}}}"#),
            "animation \"n\": unknown part \"z\"",
        ),
        (
            moves(r#"{"duration":1,"tracks":{"a":{"r":{"wave":[]}}}}"#),
            "animation \"n\", \"a\": wave without amplitude",
        ),
        (
            moves(r#"{"duration":1,"tracks":{"a":{"r":[]}}}"#),
            "animation \"n\", \"a\": empty track",
        ),
    ] {
        assert_eq!(told(Model::parse(RIG, &given)), expected);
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
    let coats = Coats::parse(builtin::COATS).unwrap();
    for (template, coat, expected) in [
        ("", "violet", "unknown coat: violet"),
        ("@ink", "taupe", "unterminated color role"),
        ("@nose@", "taupe", "unknown color role: nose"),
    ] {
        assert_eq!(told(coats.dress(template, coat)), expected);
    }
}

fn the_drawings() {
    let model = Model::parse(RIG, MOVES).unwrap();
    let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect id="g" width="1" height="1"/></svg>"#;
    let unreadable =
        "unreadable drawing: SVG data parsing failed cause the document does not have a root node";
    assert_eq!(told(Painter::new("", &model)), unreadable);
    assert_eq!(told(render_groups("", &[], 1.0)), unreadable);
    let missing = "the drawing has no group \"a\"";
    assert_eq!(told(Painter::new(drawing, &model)), missing);
    assert_eq!(told(render_groups(drawing, &["a"], 1.0)), missing);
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
    the_rig();
    the_moves();
    the_coats();
    the_drawings();
}
