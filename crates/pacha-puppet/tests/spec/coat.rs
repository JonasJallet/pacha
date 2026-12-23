#![expect(clippy::expect_used, reason = "a failed step fails the test")]

use std::sync::Arc;

use pacha_puppet::builtin;
use pacha_puppet::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};
use pacha_puppet::paint::{Painter, View};
use pacha_puppet::skin::Model;
use resvg::tiny_skia::Pixmap;

const BEFORE: &str = builtin::ART;

fn model() -> Arc<Model> {
    Arc::new(Model::parse(builtin::RIG, builtin::MOVES).expect("the shipped cat parses"))
}

fn coats() -> Coats {
    Coats::parse(builtin::COATS).expect("the shipped coats parse")
}

fn render(svg: &str, model: &Model, pose: &str) -> Pixmap {
    let painter = Painter::new(svg, model).expect("the drawing is prepared");
    let mut pixmap = Pixmap::new(400, 400).expect("image");
    painter.paint(
        model,
        model.pose(pose).expect("pose"),
        &View::framed(1.0, 0.0, 0.0, false),
        &mut pixmap,
    );
    pixmap
}

#[test]
fn taupe_and_spots_give_the_reference_drawing() {
    let model = model();
    let dressed = coats()
        .dress(builtin::pattern("spots").expect("spots pattern"), "taupe")
        .expect("dressed");
    for pose in ["sit", "loaf", "wave"] {
        assert!(
            render(&dressed, &model, pose).data() == render(BEFORE, &model, pose).data(),
            "pose {pose}"
        );
    }
}

#[test]
fn all_36_combinations_load() {
    let (model, coats) = (model(), coats());
    for (pattern, _, template) in builtin::PATTERNS {
        for coat in coats.names() {
            let svg = coats
                .dress(template, coat)
                .unwrap_or_else(|error| panic!("{coat} {pattern}: {error}"));
            assert!(Painter::new(&svg, &model).is_ok(), "{coat} {pattern}");
        }
    }
}

#[test]
fn no_role_is_left() {
    let coats = coats();
    for (pattern, _, template) in builtin::PATTERNS {
        for coat in coats.names() {
            assert!(
                !coats.dress(template, coat).unwrap().contains('@'),
                "{coat} {pattern}"
            );
        }
    }
}

#[test]
fn an_unknown_coat_is_refused() {
    assert!(
        coats()
            .dress(builtin::pattern("spots").unwrap(), "zebra")
            .is_err()
    );
}

#[test]
fn an_unknown_role_is_refused() {
    let error = coats()
        .dress(r#"<path fill="@violet@"/>"#, "taupe")
        .unwrap_err();
    assert!(error.to_string().contains("violet"), "{error}");
}

#[test]
fn six_coats_six_patterns() {
    let coats = coats();
    assert_eq!(
        coats.names(),
        [
            "taupe",
            "black",
            "blue-grey",
            "ginger",
            "cream",
            "chocolate"
        ]
    );
    let patterns: Vec<&str> = builtin::PATTERNS.iter().map(|(id, _, _)| *id).collect();
    assert_eq!(
        patterns,
        ["spots", "plain", "tabby", "siamese", "tuxedo", "calico"]
    );
    let labels: Vec<&str> = builtin::PATTERNS
        .iter()
        .map(|(_, label, _)| *label)
        .collect();
    assert_eq!(
        labels,
        ["Spots", "Plain", "Tabby", "Siamese", "Tuxedo", "Calico"]
    );
    assert_eq!(coats.label("blue-grey"), Some("Blue grey"));
    assert_eq!(coats.label("cream"), Some("Cream"));
    assert_eq!(
        coats.swatch("taupe"),
        Some(([0x6c, 0x5a, 0x58], [0xfd, 0xf6, 0xf2]))
    );
    assert_eq!(coats.swatch("zebra"), None);
    assert_eq!((DEFAULT_COAT, DEFAULT_PATTERN), ("taupe", "spots"));
    assert!(builtin::pattern("zebra").is_none());
}
