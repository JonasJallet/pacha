use super::{
    Lcg, NOTHING, T0, advance, calm, count, drain, failed, finished, moves, named, plays, poses,
    scene, stops, truthy, waiting, working,
};
use pacha_core::director::{
    Attitude, Cue, CueKind, CueMood, Director, DirectorSettings, Field, Gesture, Life, Scene,
    sound_for,
};
use pacha_core::engine::{Mood, SessionState};
use serde_json::{Value, json};

const DOZE: f64 = 20_000.0;
const SOUND_NAMES: [&str; 6] = ["meow", "meowLong", "meowDouble", "meowSad", "mrrp", "purr"];
const LIVES: [Life; 3] = [Life::Lively, Life::Calm, Life::Frozen];
const MOODS: [CueMood; 11] = [
    CueMood::Waiting,
    CueMood::Insisting,
    CueMood::Shouting,
    CueMood::Error,
    CueMood::Happy,
    CueMood::Party,
    CueMood::Other,
    CueMood::Other,
    CueMood::Other,
    CueMood::Sick,
    CueMood::Other,
];

pub(super) fn base() -> DirectorSettings {
    DirectorSettings {
        life: Life::Lively,
        doze_ms: DOZE,
        ..DirectorSettings::default()
    }
}

pub(super) fn new_director(settings: DirectorSettings, seed: u32) -> Director {
    Director::new(settings, seed, false)
}

pub(super) fn cue(id: u64, kind: CueKind, mood: CueMood) -> Cue {
    Cue { id, kind, mood }
}

pub(super) fn first_idle(name: &str, wanted: &Scene) -> Option<f64> {
    let mut director = new_director(base(), 7);
    director.view(wanted, T0);
    director.drain();
    for _ in 0..20_000 {
        let next = director.next_deadline()?;
        director.tick(next);
        if plays(&drain(&mut director))
            .iter()
            .any(|play| play.starts_with(name))
        {
            return Some(next);
        }
    }
    None
}

struct Watch<'a> {
    moves: &'a Value,
    seed: u32,
    safe: bool,
    last_pose: Option<String>,
    looping: Vec<String>,
    purring: bool,
}

impl Watch<'_> {
    fn see(&mut self, command: &Value) {
        let seed = self.seed;
        let kind = command
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("undefined");
        let name = command
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("undefined");
        let animation = self
            .moves
            .get("animations")
            .and_then(|table| table.get(name));
        if kind == "pose" {
            assert!(
                self.moves
                    .get("poses")
                    .and_then(|table| table.get(name))
                    .is_some_and(truthy),
                "unknown pose: {name}"
            );
            assert!(
                self.last_pose.as_deref() != Some(name),
                "pose \"{name}\" requested twice in a row (seed {seed})"
            );
            assert!(
                command
                    .get("seconds")
                    .and_then(Value::as_f64)
                    .is_some_and(|seconds| (0.0..2.0).contains(&seconds))
                    && command.get("ease").is_some_and(Value::is_string)
            );
            self.last_pose = Some(name.to_owned());
        } else if kind == "play" || kind == "stop" {
            assert!(animation.is_some_and(truthy), "unknown animation: {name}");
            assert!(!self.safe, "move in safe mode: {name} (seed {seed})");
            if kind == "stop" {
                self.looping.retain(|item| item != name);
            } else if animation
                .and_then(|animation| animation.get("loop"))
                .is_some_and(truthy)
                && !self.looping.iter().any(|item| item == name)
            {
                self.looping.push(name.to_owned());
            }
            assert!(
                self.looping.len() <= 1,
                "loops at the same time: {} (seed {seed})",
                self.looping.join(",")
            );
        } else {
            assert!(
                kind == "sound" || kind == "hush",
                "unknown command: {command}"
            );
            assert!(!self.safe, "sound in safe mode (seed {seed})");
            if kind == "sound" {
                assert!(SOUND_NAMES.contains(&name), "unknown sound: {name}");
                if name == "purr" {
                    assert!(
                        !self.purring,
                        "purr restarted without having been hushed (seed {seed})"
                    );
                    self.purring = true;
                }
            } else {
                assert!(self.purring, "hush requested without a purr (seed {seed})");
                self.purring = false;
            }
        }
    }
}

#[test]
fn with_no_session_at_work_the_cat_sleeps() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    let commands = drain(&mut director);
    assert_eq!(poses(&commands), ["loaf"]);
    assert_eq!(
        commands[0]["seconds"], 0,
        "at start, it is already lying down"
    );
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
}

#[test]
fn the_same_state_repeated_gives_no_new_command() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.view(&calm(), T0 + 10.0);
    director.view(&scene(&[], false, Mood::Calm), T0 + 20.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn a_session_at_work_wakes_it_up_it_sits_and_stretches() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.view(&working(), T0 + 5000.0);
    let commands = advance(&mut director, T0 + 6000.0);
    assert_eq!(poses(&commands), ["sit"]);
    assert!(
        plays(&commands).contains(&"stretch"),
        "{:?}",
        plays(&commands)
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn it_waits_for_the_calm_to_last_before_lying_down_again() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.view(&calm(), T0 + 1000.0);
    assert_eq!(
        poses(&advance(&mut director, T0 + 1000.0 + DOZE - 1.0)),
        NOTHING,
        "not yet"
    );
    let commands = advance(&mut director, T0 + 1000.0 + DOZE + 500.0);
    assert_eq!(poses(&commands), ["loaf"]);
    assert!(plays(&commands).contains(&"plop"));
}

#[test]
fn if_work_resumes_before_that_it_stays_seated() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.view(&working(), T0 + 5000.0);
    assert_eq!(
        poses(&advance(&mut director, T0 + 3.0 * DOZE))
            .into_iter()
            .filter(|pose| *pose == "loaf")
            .collect::<Vec<_>>(),
        NOTHING
    );
}

#[test]
fn a_session_waiting_for_the_user_it_stands_alert() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    assert_eq!(poses(&drain(&mut director)), ["alert"]);
    assert_eq!(director.attitude(), Some(Attitude::Waiting));
}

#[test]
fn a_request_bubble_paw_raised_it_calls_then_calls_again_from_time_to_time() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 100.0);
    let first = advance(&mut director, T0 + 1500.0);
    assert_eq!(poses(&first), ["wave"]);
    assert!(
        plays(&first).contains(&"waving") && plays(&first).contains(&"talk"),
        "{:?}",
        plays(&first)
    );
    let next = advance(&mut director, T0 + 3000.0);
    assert!(
        stops(&next).contains(&"waving"),
        "it lowers its paw between two calls"
    );
    let later = advance(&mut director, T0 + 12000.0);
    assert!(plays(&later).contains(&"waving"), "it calls again");

    director.bubble_gone(1, T0 + 12500.0);
    let after = drain(&mut director);
    assert_eq!(
        poses(&after),
        ["alert"],
        "once the bubble is gone, it stays alert"
    );
    assert_eq!(
        count(&plays(&advance(&mut director, T0 + 60000.0)), "waving"),
        0,
        "no more calls without a bubble"
    );
}

#[test]
fn closing_a_bubble_other_than_the_one_shown_is_ignored() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.bubble(&cue(4, CueKind::Permission, CueMood::Waiting), T0);
    director.drain();
    director.bubble_gone(3, T0 + 100.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Call));
}

#[test]
fn it_insists_then_shouts() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Insisting), T0);
    let insist = advance(&mut director, T0 + 1000.0);
    assert_eq!(poses(&insist), ["alert", "wave"]);
    assert!(plays(&insist).contains(&"hop"));
    director.bubble(&cue(2, CueKind::Permission, CueMood::Shouting), T0 + 2000.0);
    let scream = advance(&mut director, T0 + 6000.0);
    assert_eq!(poses(&scream), ["scream"]);
    assert!(
        count(&plays(&scream), "shake") >= 2,
        "it shakes several times"
    );
}

#[test]
fn good_news_it_jumps_for_joy_then_sits_back_down_to_tell_it() {
    let mut director = new_director(base(), 7);
    director.view(&finished(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Done, CueMood::Happy), T0);
    let commands = advance(&mut director, T0 + 3000.0);
    assert_eq!(poses(&commands), ["happy", "sit"]);
    assert!(plays(&commands).contains(&"hop") && plays(&commands).contains(&"talk"));
    director.bubble_gone(1, T0 + 9000.0);
    assert_eq!(poses(&drain(&mut director)), NOTHING, "already seated");
    assert_eq!(director.attitude(), Some(Attitude::Pleased));
}

#[test]
fn a_failed_session_it_is_sad() {
    let mut director = new_director(base(), 7);
    director.view(&failed(), T0);
    director.bubble(&cue(1, CueKind::Failed, CueMood::Error), T0 + 10.0);
    let commands = advance(&mut director, T0 + 1000.0);
    assert_eq!(poses(&commands), ["sad"]);
    assert!(plays(&commands).contains(&"droop"));
}

#[test]
fn when_sick_it_sways_sadly_from_time_to_time_and_does_nothing_else() {
    let mut director = new_director(base(), 7);
    director.view(
        &Scene {
            sick: true,
            ..calm()
        },
        T0,
    );
    let commands = advance(&mut director, T0 + 120_000.0);
    assert_eq!(poses(&commands), ["sad"]);
    let mut unique: Vec<&str> = Vec::new();
    for play in plays(&commands) {
        if !unique.contains(&play) {
            unique.push(play);
        }
    }
    assert_eq!(unique, ["sway"]);
    let sways = count(&plays(&commands), "sway");
    assert!((5..=14).contains(&sways), "sways in two minutes: {sways}");
    assert_eq!(
        stops(&commands),
        NOTHING,
        "a sway ends on its own, nothing loops"
    );
    assert!(
        !truthy(&moves()["animations"]["sway"]["loop"]),
        "played from time to time, \"sway\" must not be a loop"
    );
    director.view(&working(), T0 + 121_000.0);
    assert_eq!(
        count(&plays(&advance(&mut director, T0 + 240_000.0)), "sway"),
        0,
        "once healed, it no longer sways"
    );
}

#[test]
fn sick_with_life_frozen_the_sad_pose_without_a_single_move() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(
        &Scene {
            sick: true,
            ..calm()
        },
        T0,
    );
    let commands = advance(&mut director, T0 + 120_000.0);
    assert_eq!(poses(&commands), ["sad"]);
    assert_eq!(plays(&commands), NOTHING);
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn awake_and_idle_it_blinks_and_swishes_its_tail() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    let commands = advance(&mut director, T0 + 60000.0);
    assert_eq!(poses(&commands), ["sit"]);
    assert!(
        count(&plays(&commands), "blink") >= 6,
        "blinks: {}",
        count(&plays(&commands), "blink")
    );
    assert!(
        count(&plays(&commands), "tailSwish") >= 2,
        "{:?}",
        plays(&commands)
    );
    assert_eq!(count(&plays(&commands), "snooze"), 0);
}

#[test]
fn asleep_it_breathes_and_does_not_blink() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    let commands = advance(&mut director, T0 + 60000.0);
    assert!(
        count(&plays(&commands), "snooze") >= 4,
        "{:?}",
        plays(&commands)
    );
    assert_eq!(count(&plays(&commands), "blink"), 0);
}

#[test]
fn life_frozen_when_idle_nothing_moves_and_nothing_is_scheduled() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.drain();
    assert_eq!(director.next_deadline(), None);
    assert_eq!(advance(&mut director, T0 + 600_000.0), Vec::<Value>::new());
    director.bubble(
        &cue(1, CueKind::Permission, CueMood::Waiting),
        T0 + 600_001.0,
    );
    assert!(
        plays(&drain(&mut director)).contains(&"waving"),
        "the useful signals remain"
    );
}

#[test]
fn life_calm_the_same_moves_much_less_often() {
    let mut lively = new_director(
        DirectorSettings {
            life: Life::Lively,
            ..base()
        },
        7,
    );
    let mut quiet = new_director(
        DirectorSettings {
            life: Life::Calm,
            ..base()
        },
        7,
    );
    lively.view(&working(), T0);
    quiet.view(&working(), T0);
    let many = count(&plays(&advance(&mut lively, T0 + 600_000.0)), "blink");
    let few = count(&plays(&advance(&mut quiet, T0 + 600_000.0)), "blink");
    assert!(few > 5 && few * 2 <= many, "{few} versus {many}");
}

#[test]
fn an_unknown_life_setting_means_lively() {
    let mut director = new_director(
        DirectorSettings::read(
            json!({"life": "turbo", "dozeMs": 20000})
                .as_object()
                .unwrap(),
        ),
        7,
    );
    director.view(&working(), T0);
    assert!(count(&plays(&advance(&mut director, T0 + 60000.0)), "blink") >= 6);
}

#[test]
fn configure_changes_the_life_setting_live() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    advance(&mut director, T0 + 10000.0);
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: DOZE,
            ..DirectorSettings::default()
        },
        T0 + 10000.0,
    );
    assert_eq!(plays(&advance(&mut director, T0 + 300_000.0)), NOTHING);
    director.configure(
        &DirectorSettings {
            life: Life::Lively,
            doze_ms: DOZE,
            ..DirectorSettings::default()
        },
        T0 + 300_000.0,
    );
    assert!(plays(&advance(&mut director, T0 + 330_000.0)).contains(&"blink"));
}

#[test]
fn a_pet_it_purrs_then_goes_back_to_its_place() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    let start = drain(&mut director);
    assert_eq!(poses(&start), ["happy"]);
    assert_eq!(plays(&start), ["purr"]);
    director.gesture(Gesture::Pet, T0 + 1800.0);
    assert_eq!(
        drain(&mut director),
        Vec::<Value>::new(),
        "the petting goes on"
    );
    let end = advance(&mut director, T0 + 4000.0);
    assert!(stops(&end).contains(&"purr"));
    assert_eq!(poses(&end), ["sit"]);
}

#[test]
fn petted_while_asleep_it_purrs_without_getting_up() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    let commands = drain(&mut director);
    assert_eq!(poses(&commands), NOTHING);
    assert_eq!(plays(&commands), ["purr"]);
}

#[test]
fn hovered_it_tilts_its_head_asleep_it_twitches_an_ear() {
    let mut awake = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    awake.view(&working(), T0);
    awake.drain();
    awake.gesture(Gesture::Hover, T0 + 1000.0);
    assert_eq!(plays(&drain(&mut awake)), ["headTilt"]);
    awake.gesture(Gesture::Hover, T0 + 2000.0);
    assert_eq!(drain(&mut awake), Vec::<Value>::new(), "not twice in a row");
    awake.gesture(Gesture::Hover, T0 + 9000.0);
    assert_eq!(plays(&drain(&mut awake)), ["headTilt"]);

    let mut asleep = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    asleep.view(&calm(), T0);
    asleep.drain();
    asleep.gesture(Gesture::Hover, T0 + 1000.0);
    let joined = plays(&drain(&mut asleep)).join(",");
    assert!(joined.starts_with("earTwitch"), "{joined:?}");
}

#[test]
fn the_bubble_that_closely_follows_the_failure_does_not_replay_the_droop() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&failed(), T0 + 5000.0);
    let before = advance(&mut director, T0 + 5600.0);
    director.bubble(&cue(1, CueKind::Failed, CueMood::Error), T0 + 5700.0);
    let after = advance(&mut director, T0 + 8000.0);
    let all = [before, after].concat();
    assert_eq!(poses(&all), ["sit", "sad"]);
    assert_eq!(count(&plays(&all), "droop"), 1, "{:?}", plays(&all));
}

#[test]
fn a_second_bubble_with_the_same_mood_is_said_again() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    let first = advance(&mut director, T0 + 1000.0);
    director.bubble(&cue(2, CueKind::Question, CueMood::Waiting), T0 + 10000.0);
    let second = advance(&mut director, T0 + 11000.0);
    assert_eq!(count(&plays(&first), "talk"), 1);
    assert_eq!(count(&plays(&second), "talk"), 1, "it says it again");
    assert_eq!(poses(&second), NOTHING, "without changing pose");
}

#[test]
fn petted_while_asleep_it_does_not_lie_down_again_it_never_moved() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&calm(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    let commands = advance(&mut director, T0 + 5000.0);
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
    assert_eq!(poses(&commands), NOTHING);
    assert_eq!(plays(&commands), ["purr"]);
    assert_eq!(stops(&commands), ["purr"]);
}

#[test]
fn while_petted_it_does_not_lie_down_the_wait_resumes_when_the_hand_leaves() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            doze_ms: 1000.0,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 100.0);
    director.gesture(Gesture::Pet, T0 + 200.0);
    let petted = advance(&mut director, T0 + 1699.0);
    assert_eq!(
        poses(&petted),
        ["sit", "happy"],
        "the delay has passed, but the hand is still there"
    );
    let released = advance(&mut director, T0 + 2699.0);
    assert_eq!(
        poses(&released),
        ["sit"],
        "once the hand is gone, it sits back down and waits again"
    );
    let asleep = advance(&mut director, T0 + 2700.0);
    assert_eq!(poses(&asleep), ["loaf"]);
    assert!(plays(&asleep).contains(&"plop"), "{:?}", plays(&asleep));
}

#[test]
fn hovered_just_before_tilting_its_head_on_its_own_it_tilts_it_only_once() {
    let due = first_idle("headTilt", &working()).unwrap();
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    advance(&mut director, due - 300.0);
    director.gesture(Gesture::Hover, due - 200.0);
    assert_eq!(plays(&drain(&mut director)), ["headTilt"]);
    assert_eq!(
        count(&plays(&advance(&mut director, due + 4000.0)), "headTilt"),
        0,
        "the planned move is postponed"
    );
}

#[test]
fn hovered_just_after_tilting_its_head_on_its_own_it_does_not_do_it_again() {
    let due = first_idle("headTilt", &working()).unwrap();
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    assert_eq!(count(&plays(&advance(&mut director, due)), "headTilt"), 1);
    director.gesture(Gesture::Hover, due + 400.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn asleep_and_hovered_just_before_twitching_an_ear_on_its_own_it_twitches_it_only_once() {
    let due = first_idle("earTwitch", &calm()).unwrap();
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    advance(&mut director, due - 300.0);
    director.gesture(Gesture::Hover, due - 200.0);
    let joined = plays(&drain(&mut director)).join(",");
    assert!(
        joined == "earTwitch" || joined == "earTwitchL",
        "{joined:?}"
    );
    assert_eq!(
        plays(&advance(&mut director, due + 4000.0))
            .into_iter()
            .filter(|play| play.starts_with("earTwitch"))
            .count(),
        0
    );
}

#[test]
fn it_stops_talking_when_changing_attitude() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 100.0);
    advance(&mut director, T0 + 400.0);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Shouting), T0 + 500.0);
    let commands = drain(&mut director);
    assert!(
        stops(&commands).contains(&"talk"),
        "{}",
        Value::from(commands.clone())
    );
    let names: Vec<String> = commands
        .iter()
        .map(|command| {
            format!(
                "{} {}",
                command["type"].as_str().unwrap_or("undefined"),
                command["name"].as_str().unwrap_or("undefined")
            )
        })
        .collect();
    let index = |wanted: &str| names.iter().position(|name| name == wanted);
    assert!(
        index("stop talk") < index("pose scream"),
        "it stops talking before changing pose"
    );
}

#[test]
fn without_having_talked_there_is_nothing_to_silence() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&waiting(), T0 + 1000.0);
    director.view(&finished(), T0 + 2000.0);
    assert_eq!(stops(&advance(&mut director, T0 + 3000.0)), NOTHING);
}

#[test]
fn safe_mode_immediate_poses_no_moves_no_needless_wakeups() {
    let mut director = Director::new(base(), 7, true);
    director.view(&calm(), T0);
    director.view(&working(), T0 + 1000.0);
    let mut commands = advance(&mut director, T0 + 60000.0);
    assert_eq!(
        director.next_deadline(),
        None,
        "awake and idle, nothing is scheduled"
    );
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 60000.0);
    commands.extend(advance(&mut director, T0 + 90000.0));
    director.bubble(&cue(2, CueKind::Done, CueMood::Happy), T0 + 90000.0);
    commands.extend(advance(&mut director, T0 + 95000.0));
    director.bubble_gone(2, T0 + 95000.0);
    director.gesture(Gesture::Pet, T0 + 96000.0);
    commands.extend(advance(&mut director, T0 + 98000.0));
    director.gesture(Gesture::Hover, T0 + 99000.0);
    director.view(
        &Scene {
            sick: true,
            ..calm()
        },
        T0 + 100_000.0,
    );
    commands.extend(advance(&mut director, T0 + 200_000.0));
    assert_eq!(
        commands
            .iter()
            .filter(|command| command["type"] != "pose")
            .collect::<Vec<_>>(),
        Vec::<&Value>::new()
    );
    assert_eq!(
        poses(&commands),
        ["loaf", "sit", "wave", "happy", "sit", "happy", "sit", "sad"]
    );
    assert!(
        commands.iter().all(|command| command["seconds"] == 0),
        "without transitions"
    );
}

#[test]
fn configure_updates_the_wait_before_lying_down_again_shorter() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: 5000.0,
            ..DirectorSettings::default()
        },
        T0 + 2000.0,
    );
    assert_eq!(director.next_deadline(), Some(T0 + 6000.0));
    assert_eq!(poses(&advance(&mut director, T0 + 5999.0)), ["sit"]);
    assert_eq!(poses(&advance(&mut director, T0 + 6000.0)), ["loaf"]);
}

#[test]
fn configure_updates_the_wait_before_lying_down_again_already_over_it_lies_down() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.drain();
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: 500.0,
            ..DirectorSettings::default()
        },
        T0 + 4000.0,
    );
    assert_eq!(poses(&drain(&mut director)), ["loaf"]);
}

#[test]
fn configure_updates_the_wait_before_lying_down_again_longer() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: 60000.0,
            ..DirectorSettings::default()
        },
        T0 + 2000.0,
    );
    assert_eq!(poses(&advance(&mut director, T0 + 60999.0)), ["sit"]);
    assert_eq!(poses(&advance(&mut director, T0 + 61000.0)), ["loaf"]);
}

#[test]
fn configure_before_the_first_state_decides_nothing() {
    let mut director = new_director(base(), 7);
    director.configure(
        &DirectorSettings {
            life: Life::Calm,
            doze_ms: DOZE,
            ..DirectorSettings::default()
        },
        T0,
    );
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), None);
}

#[test]
fn after_a_long_absence_late_moves_do_not_all_start_at_once() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.tick(T0 + 3_600_000.0);
    assert_eq!(plays(&drain(&mut director)), NOTHING);
    assert!(
        director
            .next_deadline()
            .is_some_and(|next| next > T0 + 3_600_000.0)
    );
    let commands = advance(&mut director, T0 + 3_660_000.0);
    let resumed = plays(&commands);
    assert!(count(&resumed, "blink") >= 6, "life then goes on as usual");
    assert!(
        count(&resumed, "tailSwish") <= 8 && count(&resumed, "headTilt") <= 2,
        "{resumed:?}"
    );
}

#[test]
fn a_barely_late_wakeup_still_plays_its_move() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    let next = director.next_deadline().unwrap();
    director.tick(next + 250.0);
    assert_eq!(plays(&drain(&mut director)).len(), 1);
}

#[test]
fn an_animation_that_does_not_loop_starts_from_rest_and_returns_to_it() {
    let moves = moves();
    for (name, animation) in moves["animations"].as_object().unwrap() {
        if truthy(&animation["loop"]) {
            continue;
        }
        for (part, tracks) in animation["tracks"].as_object().unwrap() {
            for (key, track) in tracks.as_object().unwrap() {
                let Some(wave) = track.get("wave").and_then(Value::as_array) else {
                    continue;
                };
                let phase = wave.get(1).map_or(Some(0.0), Value::as_f64);
                let cycles = wave.get(2).map_or(Some(1.0), Value::as_f64);
                assert_eq!(
                    phase,
                    Some(0.0),
                    "{name}: wave out of phase on {part}.{key}"
                );
                assert!(
                    cycles.is_some_and(|cycles| cycles.fract() == 0.0),
                    "{name}: {cycles:?} cycles on {part}.{key}"
                );
            }
        }
    }
}

#[test]
fn an_unknown_gesture_is_ignored() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn the_same_seed_gives_the_same_life() {
    let run = |seed: u32| {
        let mut director = new_director(base(), seed);
        director.view(&working(), T0);
        Value::from(advance(&mut director, T0 + 120_000.0)).to_string()
    };
    assert_eq!(run(3), run(3));
    assert_ne!(run(3), run(4));
}

#[test]
fn whatever_happens_every_command_names_a_pose_or_an_animation_of_the_cat() {
    let moves = moves();
    let states = [
        calm(),
        working(),
        waiting(),
        finished(),
        failed(),
        Scene {
            sick: true,
            ..calm()
        },
        scene(
            &[
                SessionState::Busy,
                SessionState::Done,
                SessionState::Question,
            ],
            false,
            Mood::Calm,
        ),
    ];
    for seed in 1..=40_u32 {
        let mut roll = Lcg(u32::try_from(u64::from(seed) * 2_654_435_761 % 4_294_967_296).unwrap());
        let safe = seed % 5 == 0;
        let mut director = Director::new(
            DirectorSettings {
                life: *roll.pick(&LIVES),
                doze_ms: DOZE,
                ..DirectorSettings::default()
            },
            seed,
            safe,
        );
        let mut at = T0;
        let mut bubble_id: u64 = 0;
        let mut watch = Watch {
            moves: &moves,
            seed,
            safe,
            last_pose: None,
            looping: Vec::new(),
            purring: false,
        };
        for _ in 0..150 {
            let spread = roll.next();
            let range = if roll.next() < 0.2 { 120_000.0 } else { 4000.0 };
            at += (spread * range).floor() + 1.0;
            let mut commands = advance(&mut director, at);
            let choice = roll.next();
            if choice < 0.35 {
                director.view(roll.pick(&states), at);
            } else if choice < 0.55 {
                bubble_id += 1;
                director.bubble(&cue(bubble_id, CueKind::Other, *roll.pick(&MOODS)), at);
            } else if choice < 0.7 {
                let id = if roll.next() < 0.8 {
                    bubble_id
                } else {
                    bubble_id.saturating_sub(1)
                };
                director.bubble_gone(id, at);
            } else if choice < 0.9 {
                match *roll.pick(&["pet", "hover", "leave", "other"]) {
                    "pet" => director.gesture(Gesture::Pet, at),
                    "hover" => director.gesture(Gesture::Hover, at),
                    _ => {}
                }
            } else {
                director.configure(
                    &DirectorSettings {
                        life: *roll.pick(&LIVES),
                        doze_ms: DOZE,
                        ..DirectorSettings::default()
                    },
                    at,
                );
            }
            commands.extend(drain(&mut director));
            assert!(
                commands.len() < 400,
                "too many commands at once: {} (seed {seed})",
                commands.len()
            );
            for command in &commands {
                watch.see(command);
            }
            let next = director.next_deadline();
            assert!(
                next.is_none_or(|next| next > at),
                "deadline in the past (seed {seed})"
            );
        }
    }
}

fn sounds(commands: &[Value]) -> Vec<&str> {
    named(commands, "sound")
}

fn hushes(commands: &[Value]) -> usize {
    commands
        .iter()
        .filter(|command| command.get("type").and_then(Value::as_str) == Some("hush"))
        .count()
}

#[test]
fn a_permission_makes_it_meow() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    assert_eq!(sounds(&drain(&mut director)), ["meow"]);
}

#[test]
fn the_reminder_insists_then_shouts() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Question, CueMood::Insisting), T0);
    assert_eq!(sounds(&drain(&mut director)), ["meowLong"]);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Shouting), T0 + 6000.0);
    assert_eq!(sounds(&drain(&mut director)), ["meowDouble"]);
}

#[test]
fn an_error_makes_a_sad_meow() {
    let mut director = new_director(base(), 7);
    director.view(&failed(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Failed, CueMood::Error), T0);
    assert_eq!(sounds(&drain(&mut director)), ["meowSad"]);
}

#[test]
fn an_end_of_turn_makes_a_mrrp() {
    for kind in [CueKind::Done, CueKind::DoneMany, CueKind::Test] {
        let mut director = new_director(base(), 7);
        director.view(&finished(), T0);
        director.drain();
        director.bubble(&cue(1, kind, CueMood::Happy), T0);
        assert_eq!(sounds(&drain(&mut director)), ["mrrp"], "{kind:?}");
    }
}

#[test]
fn the_other_bubbles_stay_silent() {
    for kind in [
        "cleared",
        "welcomeBack",
        "quotaBack",
        "playEnd",
        "pet",
        "quota5h",
        "context",
    ] {
        let mut director = new_director(base(), 7);
        director.view(&working(), T0);
        director.drain();
        director.bubble(&cue(1, CueKind::Other, CueMood::Happy), T0);
        assert_eq!(sounds(&drain(&mut director)), NOTHING, "{kind}");
        assert_eq!(sound_for(CueKind::Other, CueMood::Happy), None, "{kind}");
    }
}

#[test]
fn two_meows_within_5_s_make_only_one() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Waiting), T0 + 4000.0);
    assert_eq!(sounds(&drain(&mut director)), ["meow"]);
    director.bubble(&cue(3, CueKind::Permission, CueMood::Waiting), T0 + 9100.0);
    assert_eq!(sounds(&drain(&mut director)), ["meow"]);
}

#[test]
fn in_safe_mode_no_sound() {
    let mut director = Director::new(base(), 7, true);
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    director.gesture(Gesture::Pet, T0 + 100.0);
    let commands = advance(&mut director, T0 + 5000.0);
    assert_eq!(sounds(&commands), NOTHING);
    assert_eq!(hushes(&commands), 0);
}

#[test]
fn petting_purrs_then_goes_quiet() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    director.gesture(Gesture::Pet, T0 + 1400.0);
    director.gesture(Gesture::Pet, T0 + 1800.0);
    assert_eq!(sounds(&drain(&mut director)), ["purr"]);
    let end = advance(&mut director, T0 + 5000.0);
    assert_eq!(sounds(&end), NOTHING);
    assert_eq!(hushes(&end), 1);
}

#[test]
fn asleep_and_petted_a_single_purr_and_it_goes_quiet_when_the_hand_leaves() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    assert_eq!(sounds(&drain(&mut director)), ["purr"]);
    assert_eq!(hushes(&advance(&mut director, T0 + 5000.0)), 1);
}

#[test]
fn a_bubble_during_petting_meows_without_restarting_the_purr() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 1200.0);
    assert_eq!(sounds(&drain(&mut director)), ["purr", "meow"]);
}

#[test]
fn a_mrrp_does_not_prevent_the_meow_of_a_session_waiting_right_after() {
    let mut director = new_director(base(), 7);
    director.view(&finished(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Done, CueMood::Happy), T0);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Waiting), T0 + 2000.0);
    assert_eq!(sounds(&drain(&mut director)), ["mrrp", "meow"]);
    director.bubble(&cue(3, CueKind::DoneMany, CueMood::Happy), T0 + 3000.0);
    assert_eq!(
        sounds(&drain(&mut director)),
        NOTHING,
        "two \"mrrp\" within 5 s make only one"
    );
}

#[test]
fn carried_dangling_no_idle_life_no_game() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.carry(true, T0 + 1000.0);
    let start = drain(&mut director);
    assert_eq!(poses(&start), ["held"]);
    assert!(plays(&start).contains(&"dangle"), "{}", json!(start));
    assert_eq!(director.attitude(), Some(Attitude::Held));
    director.gesture(Gesture::Pet, T0 + 1500.0);
    director.play(
        true,
        Some(&Field {
            x: 100.0,
            min: 0.0,
            max: 500.0,
            scale: 0.5,
            top: None,
            left: None,
            right: None,
            floors: Vec::new(),
            yarn_points: None,
        }),
        T0 + 1600.0,
    );
    let during = advance(&mut director, T0 + 60000.0);
    assert_eq!(poses(&during), NOTHING, "it keeps dangling");
    assert_eq!(plays(&during), NOTHING, "no idle life, no purr, no game");
    assert!(
        !during
            .iter()
            .any(|command| command["type"] == "playing" || command["type"] == "sound"),
        "{}",
        json!(during)
    );
}

#[test]
fn dropped_it_crouches_then_sits() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.carry(true, T0 + 1000.0);
    director.drain();
    director.carry(false, T0 + 5000.0);
    let landing = drain(&mut director);
    assert!(stops(&landing).contains(&"dangle"), "{}", json!(landing));
    assert_eq!(poses(&landing), ["crouch"]);
    let after = advance(&mut director, T0 + 5400.0);
    assert_eq!(poses(&after), ["sit"]);
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn being_carried_while_asleep_wakes_it_up() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    advance(&mut director, T0 + DOZE + 5000.0);
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
    director.carry(true, T0 + DOZE + 6000.0);
    director.carry(false, T0 + DOZE + 8000.0);
    advance(&mut director, T0 + DOZE + 9000.0);
    assert_eq!(
        director.attitude(),
        Some(Attitude::Watch),
        "it does not lie down again right away"
    );
}
