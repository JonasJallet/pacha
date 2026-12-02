//! Les libellés de la fenêtre, tirés des fichiers de langue (data/langues/<code>.json,
//! partie « ui ») : par clé, la langue d'abord, puis le français, puis la clé elle-même.
use pacha_lib::texts::{Texts, languages};

#[test]
fn un_libelle_dans_chaque_langue() {
    assert_eq!(Texts::new("fr").get("table.quit"), "Quitter");
    assert_eq!(Texts::new("en").get("table.quit"), "Quit");
    assert_eq!(Texts::new("ja").get("table.quit"), "終了");
}

#[test]
fn une_langue_inconnue_vaut_le_francais() {
    let texts = Texts::new("xx");
    assert_eq!(texts.code(), "fr");
    assert_eq!(texts.get("table.quit"), "Quitter");
}

#[test]
fn une_cle_absente_d_une_langue_se_dit_en_francais() {
    let texts = Texts::from_file("ja", r#"{"language": "日本語", "ui": {"table.play": "遊ぶ"}}"#);
    assert_eq!(texts.get("table.play"), "遊ぶ");
    assert_eq!(texts.get("table.quit"), "Quitter");
    let broken = Texts::from_file("ja", "{ pas du json");
    assert_eq!(broken.get("table.quit"), "Quitter");
}

#[test]
fn une_cle_inconnue_se_montre_telle_quelle() {
    assert_eq!(Texts::new("en").get("rien.du.tout"), "rien.du.tout");
    assert!(!Texts::new("en").has("rien.du.tout"));
}

#[test]
fn les_variables_sont_remplies() {
    assert_eq!(Texts::new("fr").fill("table.more", &[("n", "3")]), "… et 3 autres");
    assert_eq!(Texts::new("ja").fill("table.more", &[("n", "3")]), "…ほか3件");
    assert_eq!(Texts::new("ja").fill("settings.seconds", &[("n", "5")]), "5秒");
    // Une variable non donnée reste visible plutôt que de disparaître.
    assert_eq!(Texts::new("fr").fill("table.more", &[]), "… et {n} autres");
}

#[test]
fn les_langues_dans_leur_ordre_et_leur_propre_nom() {
    assert_eq!(languages(), vec![("fr", "Français".to_string()), ("en", "English".to_string()), ("ja", "日本語".to_string())]);
}

/// Toute clé que la fenêtre demande (`texts.get("…")`, `texts.fill("…"`) existe en français,
/// et donc, par l'essai de complétude du noyau, dans chaque langue.
#[test]
fn chaque_cle_demandee_par_la_fenetre_existe() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/src");
    let french = Texts::new("fr");
    let mut asked = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("sources de la fenêtre") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for pattern in ["texts.get(\"", "texts.fill(\""] {
            for (index, _) in source.match_indices(pattern) {
                let rest = &source[index + pattern.len()..];
                let key = &rest[..rest.find('"').unwrap()];
                asked.push((path.file_name().unwrap().to_string_lossy().into_owned(), key.to_string()));
            }
        }
    }
    let missing: Vec<_> = asked.iter().filter(|(_, key)| !french.has(key)).collect();
    assert!(missing.is_empty(), "clés absentes de fr.json : {missing:?}");
}

// ── les drapeaux de la page des réglages (demande de Jonas du 02/12/2026) ─────────────

use pacha_lib::flags::flag;
use pacha_lib::tiny_skia::Pixmap;

/// La couleur d'un point du drapeau, sans le prémultiplié : (r, g, b, a).
fn at(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let pixel = pixmap.pixel(x, y).unwrap().demultiply();
    (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha())
}

#[test]
fn chaque_langue_a_son_drapeau_rond() {
    for (code, _) in languages() {
        let pixmap = flag(code, 60).unwrap_or_else(|| panic!("pas de drapeau pour {code}"));
        assert_eq!((pixmap.width(), pixmap.height()), (60, 60));
        assert_eq!(at(&pixmap, 1, 1).3, 0, "{code} : rond, le coin reste vide");
        assert_eq!(at(&pixmap, 30, 30).3, 255, "{code} : plein au centre");
    }
    assert!(flag("xx", 60).is_none());
}

#[test]
fn les_drapeaux_ont_leurs_couleurs() {
    // Bleu de France (#0055A4) ou bleu marine de l'Union Jack (#012169).
    let blue = |(r, g, b, _): (u8, u8, u8, u8)| b > 90 && b > r.saturating_add(60) && b > g.saturating_add(40);
    let red = |(r, g, b, _): (u8, u8, u8, u8)| r > 150 && g < 90 && b < 90;
    let white = |(r, g, b, _): (u8, u8, u8, u8)| r > 230 && g > 230 && b > 230;
    let france = flag("fr", 60).unwrap();
    assert!(blue(at(&france, 8, 30)) && white(at(&france, 30, 30)) && red(at(&france, 52, 30)), "bleu, blanc, rouge");
    let japan = flag("ja", 60).unwrap();
    assert!(red(at(&japan, 30, 30)) && white(at(&japan, 6, 30)), "le disque rouge sur fond blanc");
    let union = flag("en", 60).unwrap();
    assert!(red(at(&union, 30, 30)), "la croix rouge au centre");
    assert!(blue(at(&union, 18, 8)), "le bleu entre les bras");
}
