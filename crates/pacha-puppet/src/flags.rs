use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

const SIDE: f32 = 60.0;

fn design(code: &str) -> Option<&'static str> {
    Some(match code {
        "fr" => {
            concat!(
                r##"<rect width="20" height="60" fill="#0055A4"/>"##,
                r##"<rect x="20" width="20" height="60" fill="#FFFFFF"/>"##,
                r##"<rect x="40" width="20" height="60" fill="#EF4135"/>"##,
            )
        }
        "en" => {
            concat!(
                r##"<rect width="60" height="60" fill="#012169"/>"##,
                r##"<path d="M0 0L60 60M60 0L0 60" stroke="#FFFFFF" stroke-width="10"/>"##,
                r##"<path d="M0 0L60 60M60 0L0 60" stroke="#C8102E" stroke-width="4"/>"##,
                r##"<rect x="22" width="16" height="60" fill="#FFFFFF"/>"##,
                r##"<rect y="22" width="60" height="16" fill="#FFFFFF"/>"##,
                r##"<rect x="25" width="10" height="60" fill="#C8102E"/>"##,
                r##"<rect y="25" width="60" height="10" fill="#C8102E"/>"##,
            )
        }
        "ja" => {
            concat!(
                r##"<rect width="60" height="60" fill="#FFFFFF"/>"##,
                r##"<circle cx="30" cy="30" r="15" fill="#BC002D"/>"##,
            )
        }
        _ => return None,
    })
}

pub fn flag(code: &str, size: u32) -> Option<Pixmap> {
    let svg = format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" "#,
            r#"width="60" height="60" viewBox="0 0 60 60">"#,
            r#"<clipPath id="round"><circle cx="30" cy="30" r="30"/></clipPath>"#,
            r#"<g clip-path="url(#round)">{}</g></svg>"#,
        ),
        design(code)?
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = Pixmap::new(size, size)?;
    let scale = size as f32 / SIDE;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(pixmap)
}
