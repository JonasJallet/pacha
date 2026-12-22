use super::shapes::bubble;
use super::{NOTHING, T0, drain, laser, named, working};
use pacha_core::director::{Attitude, Cue, Director, Scene};
use pacha_core::engine::{self, Badge, BadgeTone, BubbleKind, Mood, QuotaView, View};

fn shown(kind: BubbleKind, mood: Mood) -> Director {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.drain();
    director.bubble(&Cue::from(&bubble(1, kind, mood)), T0 + 1000.0);
    director
}

#[test]
fn only_a_request_a_failure_an_end_and_a_test_are_heard() {
    for (kind, sound) in [
        (BubbleKind::Permission, "meow"),
        (BubbleKind::Question, "meow"),
        (BubbleKind::Failed, "meowSad"),
        (BubbleKind::Done, "mrrp"),
        (BubbleKind::DoneMany, "mrrp"),
        (BubbleKind::Test, "mrrp"),
    ] {
        let commands = drain(&mut shown(kind, Mood::Waiting));
        assert_eq!(named(&commands, "sound"), [sound], "{kind:?}");
    }
    for kind in [
        BubbleKind::Forgotten,
        BubbleKind::ForgottenMany,
        BubbleKind::Suspended,
        BubbleKind::Decided,
        BubbleKind::Hookup,
        BubbleKind::HookupUpdate,
        BubbleKind::HookupDone,
        BubbleKind::HookupFailed,
        BubbleKind::Hello,
        BubbleKind::Sick,
        BubbleKind::Quota5h,
        BubbleKind::Quota5hHigh,
        BubbleKind::Quota7d,
        BubbleKind::Quota7dHigh,
        BubbleKind::QuotaBack,
        BubbleKind::Context,
        BubbleKind::ContextHigh,
    ] {
        let commands = drain(&mut shown(kind, Mood::Waiting));
        assert_eq!(named(&commands, "sound"), NOTHING, "{kind:?}");
    }
}

#[test]
fn each_mood_of_a_request_has_its_attitude_and_its_meow() {
    for (mood, attitude, sound) in [
        (Mood::Calm, Attitude::Speak, "meow"),
        (Mood::Happy, Attitude::Joy, "meow"),
        (Mood::Error, Attitude::Lament, "meow"),
        (Mood::Waiting, Attitude::Call, "meow"),
        (Mood::Insisting, Attitude::Insist, "meowLong"),
        (Mood::Shouting, Attitude::Scream, "meowDouble"),
        (Mood::Sick, Attitude::Sick, "meow"),
        (Mood::Quota, Attitude::Speak, "meow"),
        (Mood::Context, Attitude::Speak, "meow"),
    ] {
        let mut director = shown(BubbleKind::Permission, mood);
        assert_eq!(director.attitude(), Some(attitude), "{mood:?}");
        assert_eq!(named(&drain(&mut director), "sound"), [sound], "{mood:?}");
    }
}

#[test]
fn a_sick_view_of_the_engine_makes_it_sick() {
    let view = View {
        sessions: Vec::new(),
        badge: Some(Badge {
            count: 1,
            tone: BadgeTone::Info,
        }),
        pose: engine::Pose::Peek,
        mood: Mood::Waiting,
        quota: QuotaView {
            five_hour: None,
            seven_day: None,
        },
        quiet: false,
        discreet: false,
        sick: true,
    };
    let mut director = laser::new_director(laser::base());
    director.view(&Scene::from(&view), T0);
    assert_eq!(director.attitude(), Some(Attitude::Sick));
}
