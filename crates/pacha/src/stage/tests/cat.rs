use eframe::egui;
use pacha_core::brain::{Board, Output};
use pacha_core::director::{Animation, Pose};
use pacha_core::engine::{Badge, BadgeTone};

use super::live::Live;
use super::samples::{board, waiting_board};
use super::{INFO, URGENT};
use crate::stage::cat::{RING, Spot};

fn at_home(live: &Live) -> Spot {
    let look = live.stage.look;
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, look.window());
    Spot::at_home(window, look.scale())
}

#[test]
fn the_badge_takes_clicks_where_it_is_drawn() {
    for right in [false, true] {
        let mut live = Live::new();
        live.show(Output::View(waiting_board()));
        live.stage.actor.face(right);
        live.stage.actor.advance(0.0);
        for beat in 1..=4 {
            live.stage.actor.advance(f64::from(beat) * 0.5);
        }
        let spot = at_home(&live);
        let (center, count, urgent) = live.stage.badge_spot(spot).unwrap();
        assert_eq!((count, urgent), (1, true));
        assert!(spot.rect.contains(center), "{center:?} in {:?}", spot.rect);
        assert!(live.stage.on_badge(spot, center));
        let square = live.stage.badge_square(2.0).unwrap();
        let (left, top, width, height) = square;
        let middle = egui::pos2(left + width / 2.0, top + height / 2.0) / 2.0;
        assert!(
            middle.distance(center) < 1.0,
            "facing right {right}: square around {middle:?}, badge drawn at {center:?}"
        );
    }
}

const SHOWN: [Pose; 15] = [
    Pose::Loaf,
    Pose::Doze,
    Pose::Curl,
    Pose::Side,
    Pose::Belly,
    Pose::Sit,
    Pose::Alert,
    Pose::Sad,
    Pose::Wave,
    Pose::Scream,
    Pose::Happy,
    Pose::Stand,
    Pose::Held,
    Pose::Crouch,
    Pose::Curious,
];

const MOVING: [Animation; 24] = [
    Animation::Groom,
    Animation::Chest,
    Animation::Scratch,
    Animation::Yawn,
    Animation::Look,
    Animation::Tilt,
    Animation::TailWatch,
    Animation::Listen,
    Animation::Nod,
    Animation::Stretch,
    Animation::Arch,
    Animation::Spin,
    Animation::Sniff,
    Animation::Quiver,
    Animation::Knead,
    Animation::Wave,
    Animation::Knock,
    Animation::Meow,
    Animation::Joy,
    Animation::Sad,
    Animation::Sick,
    Animation::Purr,
    Animation::Run,
    Animation::Walk,
];

fn badge_is_clear(live: &mut Live, at: f64, doing: &str) {
    let spot = at_home(live);
    live.stage.dirty = true;
    live.stage.render(1.0, spot, at);
    let (center, ..) = live.stage.badge_spot(spot).unwrap();
    let reach = live.stage.badge_radius() + RING;
    let around = (0..48).map(|step| {
        let angle = step as f32 / 48.0 * std::f32::consts::TAU;
        center + egui::Vec2::angled(angle) * reach
    });
    let height = live.stage.look.height;
    for point in around.chain([center]) {
        assert!(
            spot.rect.contains(point),
            "{doing}, {height} tall: the badge is cut at {point:?}"
        );
        assert!(
            !live.stage.on_cat(&live.ctx, spot.rect, point),
            "{doing}, {height} tall: the badge covers the cat at {point:?}"
        );
    }
}

#[test]
fn the_badge_never_covers_the_cat() {
    for height in [80.0, 130.0, 300.0] {
        for right in [false, true] {
            let mut live = Live::new();
            live.show(Output::View(waiting_board()));
            live.stage.look.height = height;
            live.stage.actor.face(right);
            let mut at = 0.0;
            for pose in SHOWN {
                live.stage.actor.pose(pose, true);
                for _ in 0..8 {
                    at += 0.4;
                    live.stage.actor.advance(at);
                    badge_is_clear(&mut live, at, &format!("{pose:?}, right {right}"));
                }
            }
            live.stage.actor.pose(Pose::Sit, true);
            for animation in MOVING {
                live.stage.actor.play(animation, true);
                for _ in 0..12 {
                    at += 0.25;
                    live.stage.actor.advance(at);
                    badge_is_clear(&mut live, at, &format!("{animation:?}, right {right}"));
                }
            }
        }
    }
}

#[test]
fn the_badge_follows_the_head_as_it_lies_down() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    let sitting = live.stage.badge_spot(at_home(&live)).unwrap().0;
    live.stage.actor.advance(0.0);
    live.stage.actor.pose(Pose::Loaf, false);
    for beat in 1..=10 {
        live.stage.actor.advance(f64::from(beat) * 0.5);
    }
    let lying = live.stage.badge_spot(at_home(&live)).unwrap().0;
    assert!(lying.y > sitting.y + 20.0, "{sitting:?} then {lying:?}");
}

fn badge_of(shown: Option<Board>) -> (Option<egui::Color32>, Option<String>) {
    let mut live = Live::new();
    if let Some(shown) = shown {
        live.show(Output::View(shown));
    }
    let spot = at_home(&live);
    let mut output = super::context().run_ui(egui::RawInput::default(), |ui| {
        live.stage.badge(ui, spot);
    });
    output.textures_delta.clear();
    let mut color = None;
    let mut count = None;
    for clipped in output.shapes {
        match clipped.shape {
            egui::Shape::Circle(circle) => color = Some(circle.fill),
            egui::Shape::Text(text) => count = Some(text.galley.text().to_string()),
            _ => {}
        }
    }
    (color, count)
}

#[test]
fn the_badge_shows_its_count_in_the_colour_of_its_tone() {
    let counting = |count, tone| {
        let mut shown = board();
        shown.view.badge = Some(Badge { count, tone });
        Some(shown)
    };
    assert_eq!(badge_of(None), (None, None), "before the first board");
    assert_eq!(badge_of(Some(board())), (None, None), "no badge");
    assert_eq!(badge_of(counting(0, BadgeTone::Urgent)), (None, None));
    for (count, tone, color, said) in [
        (1, BadgeTone::Urgent, URGENT, "1"),
        (2, BadgeTone::Info, INFO, "2"),
        (9, BadgeTone::Info, INFO, "9"),
        (10, BadgeTone::Urgent, URGENT, "9+"),
    ] {
        assert_eq!(
            badge_of(counting(count, tone)),
            (Some(color), Some(said.to_string())),
            "{count} {tone:?}"
        );
    }
}

#[test]
fn a_still_cat_is_not_drawn_again_and_a_living_one_is_never_late() {
    let mut live = Live::new();
    live.stage.actor.be_still(true, false);
    live.later(1.0);
    live.stage.actor.advance(1.0);
    live.later(1.0);
    let drawn = live.stage.drawn.0;
    for _ in 0..60 {
        live.later(1.0 / 60.0);
    }
    assert_eq!(live.stage.drawn.0, drawn, "nothing moves");
    live.stage.dirty = true;
    live.later(1.0 / 60.0);
    assert_eq!(live.stage.drawn.0, drawn + 1, "its coat may have changed");

    live.stage.actor.be_still(false, false);
    let scale = f64::from(live.stage.look.scale());
    let mut at = live.stage.time();
    for _ in 0..300 {
        at += 1.0 / 60.0;
        live.stage.actor.advance(at);
        live.later(1.0 / 60.0);
        let (shown, _) = live.stage.shown.unwrap();
        let late = live.stage.actor.marks().away_from(&shown) * scale;
        assert!(late < 0.01, "{late} dots late");
    }
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn the_outline_of_a_still_cat_catches_up_with_its_drawing() {
    let mut live = Live::new();
    live.stage.actor.be_still(true, false);
    live.later(1.0);
    live.later(1.0);
    assert!(live.stage.outline.is_current, "at rest");
    live.stage.dirty = true;
    live.later(1.0);
    assert!(
        live.stage.outline.is_current,
        "drawn long after the last outline"
    );
    live.stage.dirty = true;
    live.later(0.1);
    assert!(
        !live.stage.outline.is_current,
        "drawn just after an outline"
    );
    assert!(live.next.as_secs_f64() < 0.6, "woken in {:?}", live.next);
    live.later(0.5);
    assert!(live.stage.outline.is_current, "caught up");
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn the_clicks_follow_the_cat_as_it_turns() {
    for right in [true, false] {
        let mut live = Live::new();
        live.stage.actor.face(!right);
        for beat in 1..=20 {
            live.stage.actor.advance(f64::from(beat) * 0.1);
            live.later(0.1);
        }
        live.stage.actor.face(right);
        let scale = f64::from(live.stage.look.scale());
        let mut late = 0;
        let mut furthest: f64 = 0.0;
        for image in 1..=60 {
            live.stage.actor.advance(2.0 + f64::from(image) / 60.0);
            live.later(1.0 / 60.0);
            let (shown, _) = live.stage.shown.unwrap();
            let away = shown.away_from(&live.stage.outline.marks.unwrap()) * scale;
            furthest = furthest.max(away);
            late = if away > 8.0 { late + 1 } else { 0 };
            assert!(
                late <= 7,
                "right {right}: {away} dots away for {late} images"
            );
        }
        assert!(furthest > 8.0, "it did turn: {furthest}");
    }
}
