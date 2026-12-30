use pacha_core::director::{Animation, Pose, Stroll};
use pacha_puppet::cat::Act;

use crate::stage::actor::{Actor, Room, act_of};

const FRAME: f64 = 1.0 / 60.0;
const WIDE: Room = Room {
    left: -900.0,
    right: 900.0,
};

struct Walked {
    actor: Actor,
    at: f64,
}

impl Walked {
    fn new() -> Walked {
        let mut actor = Actor::new(9);
        actor.advance(0.0);
        Walked { actor, at: 0.0 }
    }

    fn live(&mut self, seconds: f64) -> Vec<Act> {
        let mut acts = vec![self.actor.act()];
        for _ in 0..(seconds / FRAME).ceil() as usize {
            self.at += FRAME;
            self.actor.advance(self.at);
            if acts.last() != Some(&self.actor.act()) {
                acts.push(self.actor.act());
            }
        }
        acts
    }

    fn stroll(&mut self, gait: Stroll, far: f64, toward: f64, room: Room) {
        self.actor.stroll((gait, far, toward), Pose::Loaf, room);
    }
}

const TIMED: [Animation; 29] = [
    Animation::Groom,
    Animation::Chest,
    Animation::Scratch,
    Animation::Yawn,
    Animation::Look,
    Animation::Tilt,
    Animation::Fly,
    Animation::TailWatch,
    Animation::Listen,
    Animation::Nod,
    Animation::Stretch,
    Animation::Arch,
    Animation::Spin,
    Animation::Sniff,
    Animation::Quiver,
    Animation::Knead,
    Animation::Dream,
    Animation::Shift,
    Animation::SideBat,
    Animation::SideStretch,
    Animation::Wake,
    Animation::Wave,
    Animation::Knock,
    Animation::Meow,
    Animation::Joy,
    Animation::Sad,
    Animation::Sick,
    Animation::Wiggle,
    Animation::Swat,
];

#[test]
fn the_brain_and_the_drawing_agree_on_how_long_a_gesture_lasts() {
    for animation in TIMED {
        let drawn = act_of(animation).lasts() * 1000.0;
        let known = animation.lasts();
        assert!((drawn - known).abs() < 1.0, "{animation:?}: {drawn}");
    }
}

#[test]
fn a_stroll_goes_as_far_as_asked_then_the_cat_rests() {
    for (gait, act) in [(Stroll::Walk, Act::Walk), (Stroll::Trot, Act::Trot)] {
        for (toward, right) in [(0.1, true), (0.9, false)] {
            let mut cat = Walked::new();
            cat.stroll(gait, 200.0, toward, WIDE);
            assert!(cat.actor.is_away(), "{gait:?}");
            let acts = cat.live(9.0);
            assert!(acts.contains(&act), "{gait:?}: {acts:?}");
            let gone = cat.actor.offset();
            let wanted = if right { 200.0 } else { -200.0 };
            assert!((gone - wanted).abs() < 45.0, "{gait:?}: {gone}");
            assert_eq!(cat.actor.is_right(), right, "{gait:?}");
            assert!(!cat.actor.is_away(), "{gait:?}");
            assert_eq!(cat.actor.act(), Act::Loaf, "{gait:?}: {acts:?}");
        }
    }
}

#[test]
fn a_stroll_never_leaves_the_screen() {
    let beside_the_edge = Room {
        left: -30.0,
        right: 500.0,
    };
    let mut cat = Walked::new();
    cat.stroll(Stroll::Walk, 300.0, 0.99, beside_the_edge);
    cat.live(9.0);
    assert!(cat.actor.offset() > 200.0, "{}", cat.actor.offset());

    let narrow = Room {
        left: -10.0,
        right: 15.0,
    };
    let mut cat = Walked::new();
    cat.stroll(Stroll::Trot, 300.0, 0.5, narrow);
    assert!(!cat.actor.is_away(), "no room for a stroll");
    assert_eq!(cat.live(0.5), [Act::Look], "it looks around");
}

#[test]
fn a_new_mood_ends_a_stroll_however_far_it_is() {
    for gait in [Stroll::Walk, Stroll::Trot, Stroll::Stalk] {
        for begun in [0.0, 0.3, 0.9, 1.5] {
            let mut cat = Walked::new();
            cat.stroll(gait, 460.0, 0.5, WIDE);
            cat.live(begun);
            let from = cat.actor.offset();
            cat.actor.pose(Pose::Loaf, false);
            cat.live(3.0);
            let gone = (cat.actor.offset() - from).abs();
            assert!(gone < 60.0, "{gait:?} after {begun} s: {gone}");
            assert_eq!(cat.actor.act(), Act::Loaf, "{gait:?} after {begun} s");
        }
    }
}

#[test]
fn a_stalk_ends_with_a_pounce_where_there_is_room() {
    let mut cat = Walked::new();
    cat.stroll(Stroll::Stalk, 0.0, 0.5, WIDE);
    let acts = cat.live(12.0);
    let found = [Act::Stalk, Act::Wiggle, Act::Pounce].map(|act| {
        let place = acts.iter().position(|seen| *seen == act);
        place.unwrap_or_else(|| panic!("no {act:?} among {acts:?}"))
    });
    assert!(found.is_sorted(), "{acts:?}");
    assert_eq!(cat.actor.act(), Act::Sit, "{acts:?}");
    assert!(!cat.actor.is_away());

    let short = Room {
        left: -300.0,
        right: 300.0,
    };
    let mut cat = Walked::new();
    cat.stroll(Stroll::Stalk, 0.0, 0.5, short);
    let acts = cat.live(1.0);
    assert!(acts.contains(&Act::TailWatch), "{acts:?}");
    assert!(!cat.actor.is_away());
}

#[test]
fn a_call_stops_a_stroll_where_the_cat_is() {
    let mut cat = Walked::new();
    cat.stroll(Stroll::Walk, 300.0, 0.1, WIDE);
    cat.live(2.5);
    let here = cat.actor.offset();
    assert!(here > 20.0, "on its way: {here}");
    cat.actor.stay();
    assert!(!cat.actor.is_away());
    cat.live(3.0);
    assert!((cat.actor.offset() - here).abs() < 45.0);
    assert_eq!(cat.actor.act(), Act::Sit);
    cat.actor.is_home();
    assert_eq!(cat.actor.offset(), 0.0);
}

#[test]
fn a_game_gives_the_cat_back_its_place_even_when_its_size_changed() {
    let mut cat = Walked::new();
    cat.stroll(Stroll::Walk, 120.0, 1.0, WIDE);
    cat.live(12.0);
    let place = cat.actor.offset();
    assert!(place.abs() > 60.0, "{place}");
    cat.actor.carry_to(2_667.0, 0.0);
    cat.live(0.5);
    cat.actor.carry_to(1_734.0, 0.0);
    cat.live(0.5);
    cat.actor.put_down();
    let after = cat.actor.offset();
    assert!((after - place).abs() < 1.0, "{place} then {after}");
}

#[test]
fn a_still_portrait_neither_plays_nor_strolls() {
    let mut cat = Walked::new();
    cat.actor.be_still(true, true);
    for animation in TIMED {
        cat.actor.play(animation, true);
    }
    cat.stroll(Stroll::Walk, 300.0, 0.1, WIDE);
    assert_eq!(cat.live(1.0), [Act::Sit]);
    assert_eq!(cat.actor.next_change(0.4), None, "nothing to draw again");
    cat.actor.pose(Pose::Loaf, false);
    assert_eq!(cat.actor.act(), Act::Loaf, "shown at once");
}

#[test]
fn a_living_cat_asks_for_a_picture_twice_a_second_at_least() {
    let mut cat = Walked::new();
    for _ in 0..200 {
        cat.live(0.05);
        let wait = cat.actor.next_change(130.0 / 300.0).expect("alive");
        assert!((FRAME..=0.5).contains(&wait), "{wait}");
    }
}

#[test]
fn a_cat_asked_to_be_still_does_not_stay_on_its_back() {
    let mut cat = Walked::new();
    cat.actor.pose(Pose::Belly, true);
    cat.live(4.0);
    assert_eq!(cat.actor.act(), Act::Belly);
    cat.actor.be_still(true, false);
    cat.live(6.0);
    assert_eq!(cat.actor.act(), Act::Loaf);
    assert_eq!(cat.actor.next_change(0.4), None, "nothing to draw again");
}

#[test]
fn a_cat_gone_for_a_stroll_comes_back_on_a_screen_that_shrinks() {
    let mut cat = Walked::new();
    cat.stroll(Stroll::Walk, 300.0, 0.1, WIDE);
    cat.live(9.0);
    assert!(cat.actor.offset() > 200.0);
    let narrow = Room {
        left: -500.0,
        right: 40.0,
    };
    cat.actor.stay_in(narrow);
    assert_eq!(cat.actor.offset(), 40.0);
    cat.actor.stay_in(WIDE);
    assert_eq!(cat.actor.offset(), 40.0, "it has room, it stays there");
}
