use pacha_core::director::{Animation, Pose, Side, Sound, Stroll};
use pacha_core::engine::{BubbleKind, LoggedState, NoticeKind, SessionState};
use serde::Serialize;
use serde_json::json;
use std::fmt::Debug;

fn check<T>(all: &[T], name_of: fn(T) -> &'static str, names: &[(T, &str)])
where
    T: Serialize + Copy + PartialEq + Debug,
{
    let listed: Vec<T> = names.iter().map(|&(value, _)| value).collect();
    assert_eq!(all, listed);
    for &(value, name) in names {
        assert_eq!(serde_json::to_value(value).ok(), Some(json!(name)));
        assert_eq!(name_of(value), name);
    }
}

#[test]
fn the_names_written_to_disk_do_not_change() {
    check(
        SessionState::ALL,
        SessionState::name,
        &[
            (SessionState::Busy, "busy"),
            (SessionState::Permission, "permission"),
            (SessionState::Question, "question"),
            (SessionState::Done, "done"),
            (SessionState::Idle, "idle"),
            (SessionState::Failed, "failed"),
        ],
    );
    for &state in SessionState::ALL {
        assert_eq!(SessionState::named(state.name()), Some(state));
    }
    assert_eq!(SessionState::named("gone"), None);
    check(
        NoticeKind::ALL,
        NoticeKind::name,
        &[
            (NoticeKind::Permission, "permission"),
            (NoticeKind::Question, "question"),
            (NoticeKind::Failed, "failed"),
            (NoticeKind::Done, "done"),
            (NoticeKind::Suspended, "suspended"),
            (NoticeKind::Forgotten, "forgotten"),
            (NoticeKind::Hookup, "hookup"),
            (NoticeKind::Say, "say"),
            (NoticeKind::Test, "test"),
            (NoticeKind::Hello, "hello"),
            (NoticeKind::Quota, "quota"),
            (NoticeKind::QuotaHigh, "quotaHigh"),
            (NoticeKind::Context, "context"),
            (NoticeKind::ContextHigh, "contextHigh"),
            (NoticeKind::QuotaBack, "quotaBack"),
        ],
    );
    check(
        LoggedState::ALL,
        LoggedState::name,
        &[
            (LoggedState::Busy, "busy"),
            (LoggedState::Permission, "permission"),
            (LoggedState::Question, "question"),
            (LoggedState::Done, "done"),
            (LoggedState::Idle, "idle"),
            (LoggedState::Failed, "failed"),
            (LoggedState::Gone, "gone"),
            (LoggedState::Suspended, "suspended"),
            (LoggedState::Uncertain, "uncertain"),
        ],
    );
    check(
        BubbleKind::ALL,
        BubbleKind::name,
        &[
            (BubbleKind::Permission, "permission"),
            (BubbleKind::Question, "question"),
            (BubbleKind::Failed, "failed"),
            (BubbleKind::Done, "done"),
            (BubbleKind::DoneMany, "doneMany"),
            (BubbleKind::Forgotten, "forgotten"),
            (BubbleKind::ForgottenMany, "forgottenMany"),
            (BubbleKind::Suspended, "suspended"),
            (BubbleKind::Decided, "decided"),
            (BubbleKind::Hookup, "hookup"),
            (BubbleKind::HookupUpdate, "hookupUpdate"),
            (BubbleKind::HookupDone, "hookupDone"),
            (BubbleKind::HookupFailed, "hookupFailed"),
            (BubbleKind::Test, "test"),
            (BubbleKind::Hello, "hello"),
            (BubbleKind::Sick, "sick"),
            (BubbleKind::Quota5h, "quota5h"),
            (BubbleKind::Quota5hHigh, "quota5hHigh"),
            (BubbleKind::Quota7d, "quota7d"),
            (BubbleKind::Quota7dHigh, "quota7dHigh"),
            (BubbleKind::QuotaBack, "quotaBack"),
            (BubbleKind::Context, "context"),
            (BubbleKind::ContextHigh, "contextHigh"),
        ],
    );
}

#[test]
fn the_names_the_window_reads_do_not_change() {
    check(
        Pose::ALL,
        Pose::name,
        &[
            (Pose::Loaf, "loaf"),
            (Pose::Doze, "doze"),
            (Pose::Curl, "curl"),
            (Pose::Side, "side"),
            (Pose::Belly, "belly"),
            (Pose::Sit, "sit"),
            (Pose::Alert, "alert"),
            (Pose::Sad, "sad"),
            (Pose::Wave, "wave"),
            (Pose::Scream, "scream"),
            (Pose::Happy, "happy"),
            (Pose::Stand, "stand"),
            (Pose::Held, "held"),
            (Pose::Crouch, "crouch"),
            (Pose::Curious, "curious"),
        ],
    );
    check(
        Stroll::ALL,
        Stroll::name,
        &[
            (Stroll::Walk, "walk"),
            (Stroll::Trot, "trot"),
            (Stroll::Stalk, "stalk"),
        ],
    );
    check(
        Animation::ALL,
        Animation::name,
        &[
            (Animation::Groom, "groom"),
            (Animation::Chest, "chest"),
            (Animation::Scratch, "scratch"),
            (Animation::Yawn, "yawn"),
            (Animation::Look, "look"),
            (Animation::Tilt, "tilt"),
            (Animation::Fly, "fly"),
            (Animation::TailWatch, "tailWatch"),
            (Animation::Listen, "listen"),
            (Animation::Nod, "nod"),
            (Animation::Stretch, "stretch"),
            (Animation::Arch, "arch"),
            (Animation::Spin, "spin"),
            (Animation::Sniff, "sniff"),
            (Animation::Quiver, "quiver"),
            (Animation::Knead, "knead"),
            (Animation::Dream, "dream"),
            (Animation::Shift, "shift"),
            (Animation::SideBat, "sideBat"),
            (Animation::SideStretch, "sideStretch"),
            (Animation::Wake, "wake"),
            (Animation::Wave, "wave"),
            (Animation::Knock, "knock"),
            (Animation::Meow, "meow"),
            (Animation::Joy, "joy"),
            (Animation::Sad, "sad"),
            (Animation::Sick, "sick"),
            (Animation::Purr, "purr"),
            (Animation::Run, "run"),
            (Animation::Walk, "walk"),
            (Animation::Climb, "climb"),
            (Animation::Wiggle, "wiggle"),
            (Animation::Swat, "swat"),
            (Animation::Juggle, "juggle"),
            (Animation::Nibble, "nibble"),
        ],
    );
    check(
        Sound::ALL,
        Sound::name,
        &[
            (Sound::Meow, "meow"),
            (Sound::MeowLong, "meowLong"),
            (Sound::MeowDouble, "meowDouble"),
            (Sound::MeowSad, "meowSad"),
            (Sound::Mrrp, "mrrp"),
            (Sound::Purr, "purr"),
        ],
    );
    check(
        Side::ALL,
        Side::name,
        &[(Side::Left, "left"), (Side::Right, "right")],
    );
}
