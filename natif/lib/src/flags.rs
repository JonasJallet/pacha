//! Les drapeaux des langues, ronds comme les pastilles de pelage, pour la page des réglages
//! (demande de Jonas du 02/12/2026 : « plus esthétique, comme le drapeau »). egui ne compose
//! pas les drapeaux-émojis (deux lettres régionales) : ils sont dessinés ici, en SVG, et
//! rendus une fois à la taille voulue.
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

/// Côté du dessin d'un drapeau, en unités du SVG.
const SIDE: f32 = 60.0;

/// Le dessin du drapeau d'une langue, dans un carré de 60, avant d'être arrondi.
fn design(code: &str) -> Option<&'static str> {
    Some(match code {
        // Bleu, blanc, rouge.
        "fr" => r##"<rect width="20" height="60" fill="#0055A4"/><rect x="20" width="20" height="60" fill="#FFFFFF"/><rect x="40" width="20" height="60" fill="#EF4135"/>"##,
        // L'Union Jack, simplifié pour un rond : sautoirs blanc et rouge, croix blanche et rouge.
        "en" => r##"<rect width="60" height="60" fill="#012169"/><path d="M0 0L60 60M60 0L0 60" stroke="#FFFFFF" stroke-width="10"/><path d="M0 0L60 60M60 0L0 60" stroke="#C8102E" stroke-width="4"/><rect x="22" width="16" height="60" fill="#FFFFFF"/><rect y="22" width="60" height="16" fill="#FFFFFF"/><rect x="25" width="10" height="60" fill="#C8102E"/><rect y="25" width="60" height="10" fill="#C8102E"/>"##,
        // Le disque rouge sur fond blanc.
        "ja" => r##"<rect width="60" height="60" fill="#FFFFFF"/><circle cx="30" cy="30" r="15" fill="#BC002D"/>"##,
        _ => return None,
    })
}

/// Le drapeau rond d'une langue (« fr », « en », « ja »), en `size` × `size` pixels ; rien
/// pour une langue sans drapeau.
pub fn flag(code: &str, size: u32) -> Option<Pixmap> {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60" viewBox="0 0 60 60"><clipPath id="rond"><circle cx="30" cy="30" r="30"/></clipPath><g clip-path="url(#rond)">{}</g></svg>"#,
        design(code)?
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = Pixmap::new(size, size)?;
    let scale = size as f32 / SIDE;
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(pixmap)
}
