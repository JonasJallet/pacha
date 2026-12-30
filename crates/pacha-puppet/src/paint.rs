use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

use crate::error::PuppetError;

pub const ICON_IDS: [&str; 9] = [
    "icon-laser",
    "icon-ball",
    "icon-corner",
    "icon-seen",
    "icon-settings",
    "icon-quit",
    "icon-check",
    "icon-back",
    "icon-pencil",
];

pub fn render_groups(svg: &str, ids: &[&str], scale: f32) -> Result<Vec<Pixmap>, PuppetError> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())
        .map_err(PuppetError::UnreadableDrawing)?;
    let side = (tree.size().width() * scale).ceil().max(1.0) as u32;
    ids.iter()
        .map(|id| {
            let node = tree
                .node_by_id(id)
                .ok_or_else(|| PuppetError::MissingGroup((*id).to_string()))?;
            let mut pixmap = Pixmap::new(side, side).ok_or(PuppetError::NoSize)?;
            if let Some(bounds) = node.abs_layer_bounding_box() {
                resvg::render_node(
                    node,
                    Transform::from_scale(scale, scale).pre_translate(bounds.x(), bounds.y()),
                    &mut pixmap.as_mut(),
                );
            }
            Ok(pixmap)
        })
        .collect()
}

pub fn yarn_layers(svg: &str, scale: f32) -> Result<[Pixmap; 3], PuppetError> {
    let [under, strands, over]: [Pixmap; 3] =
        render_groups(svg, &["yarn-under", "yarn-strands", "yarn-over"], scale)?
            .try_into()
            .map_err(|_| PuppetError::NotThreeLayers)?;
    Ok([under, strands, over])
}
