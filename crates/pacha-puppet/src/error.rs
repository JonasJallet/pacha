use resvg::usvg;

#[derive(Debug, thiserror::Error)]
pub enum PuppetError {
    #[error("unreadable coats: {0}")]
    UnreadableCoats(serde_json::Error),
    #[error("coats: an object is expected")]
    CoatsNotAnObject,
    #[error("coat {coat}: no label")]
    NoLabel { coat: String },
    #[error("coat {coat}: color \"{role}\" missing or malformed")]
    BadColor { coat: String, role: &'static str },
    #[error("coats: no coat")]
    NoCoat,
    #[error("unreadable drawing: {0}")]
    UnreadableDrawing(usvg::Error),
    #[error("the drawing has no group \"{0}\"")]
    MissingGroup(String),
    #[error("a drawing of no size")]
    NoSize,
    #[error("three layers expected")]
    NotThreeLayers,
}
