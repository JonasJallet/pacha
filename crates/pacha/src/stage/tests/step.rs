use std::time::{Duration, Instant};

use pacha_core::brain::Action;
use pacha_core::director::{CatCommand, Ease, Gesture};
use pacha_puppet::anim::DEFAULT_FPS;

use super::live::Live;
use super::samples::{run, sit};

type Scene = fn(&mut Live);

const LONG: f64 = 1000.0;

fn rest(_: &mut Live) {}

fn run_in_the_laser_game(live: &mut Live) {
    live.play((400.0, 0.0));
    live.order(run(900.0, 0.0, LONG), 0.0);
}

fn run_in_the_yarn_game(live: &mut Live) {
    live.spin((400.0, 0.0));
    live.order(run(900.0, 0.0, LONG), 0.0);
}

fn roll_the_ball(live: &mut Live) {
    live.spin((400.0, 0.0));
    let path = vec![[0.0, 400.0, 0.0], [LONG * 1000.0, 900.0, 0.0]];
    live.order(CatCommand::Ball { path }, 0.0);
}

fn sit_down(live: &mut Live) {
    live.order(sit(LONG, Ease::Inout), 0.0);
}

#[test]
fn a_step_asks_to_be_woken_for_all_that_is_due() {
    let frame = Duration::from_secs_f32(1.0 / DEFAULT_FPS);
    let cases: [(Scene, &[Duration], &str); 5] = [
        (rest, &[], "at rest"),
        (run_in_the_laser_game, &[frame], "a run of the laser game"),
        (run_in_the_yarn_game, &[frame], "a run of the yarn game"),
        (roll_the_ball, &[frame], "a ball that rolls"),
        (sit_down, &[frame], "a pose being taken"),
    ];
    for (begin, wanted, name) in cases {
        let mut live = Live::new();
        begin(&mut live);
        assert_eq!(beside_the_brain(&mut live, name), wanted, "{name}");
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mut live = Live::new();
        live.stage.voice.play("purr").unwrap();
        let asked = beside_the_brain(&mut live, "a sound");
        assert_eq!(asked, [Duration::from_millis(100)], "a sound");
    }
}

fn beside_the_brain(live: &mut Live, name: &str) -> Vec<Duration> {
    let started = Instant::now();
    let asked = live.asked_by_a_step();
    let wait = live.stage.cat.wait().expect("a deadline of the brain");
    let latest = wait + started.elapsed() + Duration::from_millis(1);
    let (brain, others): (Vec<Duration>, Vec<Duration>) = asked
        .into_iter()
        .partition(|delay| (wait..=latest).contains(delay));
    assert_eq!(
        brain.len(),
        1,
        "{name}, the brain waits {wait:?}: {brain:?}"
    );
    others
}

#[test]
fn a_step_applies_the_views_before_it_obeys_the_commands() {
    let mut live = Live::new();
    live.stage.cat.action(Action::Sound { value: false });
    live.stage.cat.gesture(Gesture::Pet);
    live.step();
    let told = live.told(&["view: ", "sound: "]);
    let told = Vec::from_iter(told.iter().map(|line| line.split(" {").next().unwrap()));
    assert_eq!(told, ["view: applyPrefs", "sound: purr"]);
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(live.stage.voice.heard(), [""; 0], "muted before the purr");
}
