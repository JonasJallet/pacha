use super::{NOTHING, T0, drain, named};
use pacha_core::director::{Cue, CueKind, CueMood, Director, DirectorSettings, Life};

#[test]
fn a_bubble_at_an_unreadable_time_stays_silent_then_meows_like_javascript() {
    let mut director = Director::new(
        DirectorSettings {
            life: Life::Lively,
            doze_ms: 20_000.0,
            ..DirectorSettings::default()
        },
        7,
        false,
    );
    let permission = |id| Cue {
        id,
        kind: CueKind::Permission,
        mood: CueMood::Waiting,
    };
    director.bubble(&permission(1), f64::NAN);
    assert_eq!(named(&drain(&mut director), "sound"), NOTHING);
    director.bubble(&permission(2), T0 + 10_000.0);
    assert_eq!(named(&drain(&mut director), "sound"), ["meow"]);
}
