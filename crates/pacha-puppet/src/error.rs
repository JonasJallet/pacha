use resvg::usvg;

#[derive(Debug, thiserror::Error)]
pub enum PuppetError {
    #[error("unreadable rig.json: {0}")]
    UnreadableRig(serde_json::Error),
    #[error("unreadable moves.json: {0}")]
    UnreadableMoves(serde_json::Error),
    #[error("rig.json: part \"{part}\" is its own ancestor")]
    OwnAncestor { part: String },
    #[error("rig.json: unknown parent \"{parent}\" for \"{part}\"")]
    UnknownParent { parent: String, part: String },
    #[error("rig.json: two parts have the same name")]
    SameName,
    #[error("pose \"{pose}\": unknown part \"{part}\"")]
    UnknownPosePart { pose: String, part: String },
    #[error("moves.json: rest pose \"{pose}\" does not exist")]
    NoRestPose { pose: String },
    #[error("animation \"{animation}\": unknown ease \"{ease}\"")]
    UnknownEase { animation: String, ease: String },
    #[error("animation \"{animation}\": unknown pose \"{pose}\"")]
    UnknownPose { animation: String, pose: String },
    #[error("animation \"{animation}\": unknown part \"{part}\"")]
    UnknownPart { animation: String, part: String },
    #[error("animation \"{animation}\", \"{part}\": wave without amplitude")]
    WaveWithoutAmplitude { animation: String, part: String },
    #[error("animation \"{animation}\", \"{part}\": empty track")]
    EmptyTrack { animation: String, part: String },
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
    #[error("unknown coat: {0}")]
    UnknownCoat(String),
    #[error("unterminated color role")]
    UnterminatedRole,
    #[error("unknown color role: {0}")]
    UnknownRole(String),
    #[error("unreadable drawing: {0}")]
    UnreadableDrawing(usvg::Error),
    #[error("the drawing has no group \"{0}\"")]
    MissingGroup(String),
    #[error("a drawing of no size")]
    NoSize,
    #[error("three layers expected")]
    NotThreeLayers,
}
