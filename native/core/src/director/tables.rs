use super::input::{CueKind, CueMood};
use super::output::Sound;

pub fn sound_for(kind: CueKind, mood: CueMood) -> Option<Sound> {
    match kind {
        CueKind::Permission | CueKind::Question => Some(call_sound(mood)),
        CueKind::Failed => Some(Sound::MeowSad),
        CueKind::Done | CueKind::DoneMany | CueKind::Test => Some(Sound::Mrrp),
        CueKind::Other => None,
    }
}

fn call_sound(mood: CueMood) -> Sound {
    match mood {
        CueMood::Insisting => Sound::MeowLong,
        CueMood::Shouting => Sound::MeowDouble,
        _ => Sound::Meow,
    }
}
