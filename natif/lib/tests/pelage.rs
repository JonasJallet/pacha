//! Essais des pelages et des motifs : le chat d'origine reste le même, chaque
//! combinaison se dessine, un nom ou un rôle inconnu est refusé.
use std::sync::Arc;

use pacha_lib::builtin;
use pacha_lib::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};
use pacha_lib::paint::{Painter, View};
use pacha_lib::skin::Model;
use resvg::tiny_skia::Pixmap;

/// Le dessin de référence : `skins/poli/chat.svg`, que `tools/dessine.py` écrit en pelage
/// taupe et motif taches (le chat d'origine). Jusqu'au 28/11/2026, une copie figée du chat
/// d'avant les pelages ; la tête a changé ce jour-là (menton arrondi).
const BEFORE: &str = builtin::ART;

fn model() -> Arc<Model> {
    Arc::new(Model::parse(builtin::RIG, builtin::MOVES).expect("le chat livré se lit"))
}

fn coats() -> Coats {
    Coats::parse(builtin::COATS).expect("les pelages livrés se lisent")
}

fn render(svg: &str, model: &Model, pose: &str) -> Pixmap {
    let painter = Painter::new(svg, model).expect("le dessin se prépare");
    let mut pixmap = Pixmap::new(400, 400).expect("image");
    painter.paint(model, model.pose(pose).expect("pose"), &View::framed(1.0, 0.0, 0.0, false), &mut pixmap);
    pixmap
}

#[test]
fn taupe_et_taches_donnent_le_dessin_de_reference() {
    let model = model();
    let dressed = coats().dress(builtin::pattern("taches").expect("motif taches"), "taupe").expect("habillé");
    for pose in ["sit", "loaf", "wave"] {
        assert!(render(&dressed, &model, pose).data() == render(BEFORE, &model, pose).data(), "pose {pose}");
    }
}

#[test]
fn les_36_combinaisons_se_chargent() {
    let (model, coats) = (model(), coats());
    for (pattern, _, template) in builtin::PATTERNS {
        for coat in coats.names() {
            let svg = coats.dress(template, coat).unwrap_or_else(|error| panic!("{coat} {pattern} : {error}"));
            assert!(Painter::new(&svg, &model).is_ok(), "{coat} {pattern}");
        }
    }
}

#[test]
fn aucun_role_ne_reste() {
    let coats = coats();
    for (pattern, _, template) in builtin::PATTERNS {
        for coat in coats.names() {
            assert!(!coats.dress(template, coat).unwrap().contains('@'), "{coat} {pattern}");
        }
    }
}

#[test]
fn un_pelage_inconnu_est_refuse() {
    assert!(coats().dress(builtin::pattern("taches").unwrap(), "zebre").is_err());
}

#[test]
fn un_role_inconnu_est_refuse() {
    let error = coats().dress(r#"<path fill="@violet@"/>"#, "taupe").unwrap_err();
    assert!(error.contains("violet"), "{error}");
}

#[test]
fn six_pelages_six_motifs() {
    let coats = coats();
    assert_eq!(coats.names(), ["taupe", "noir", "gris-bleu", "roux", "creme", "chocolat"]);
    let patterns: Vec<&str> = builtin::PATTERNS.iter().map(|(id, _, _)| *id).collect();
    assert_eq!(patterns, ["taches", "uni", "tigre", "siamois", "smoking", "tricolore"]);
    let labels: Vec<&str> = builtin::PATTERNS.iter().map(|(_, label, _)| *label).collect();
    assert_eq!(labels, ["Taches", "Uni", "Tigré", "Siamois", "Smoking", "Tricolore"]);
    assert_eq!(coats.label("gris-bleu"), Some("Gris bleu"));
    assert_eq!(coats.label("creme"), Some("Crème"));
    assert_eq!(coats.swatch("taupe"), Some(([0x6c, 0x5a, 0x58], [0xfd, 0xf6, 0xf2])));
    assert_eq!(coats.swatch("zebre"), None);
    assert_eq!((DEFAULT_COAT, DEFAULT_PATTERN), ("taupe", "taches"));
    assert!(builtin::pattern("zebre").is_none());
}
