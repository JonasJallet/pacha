use eframe::egui;

use super::cat::{CLIMB_BELOW, HELD_BELOW, Spot};
use super::games::Game;
use super::window::{ASIDE, BELOW, BESIDE};
use super::{Stage, note};
use crate::floor::{floor_at, home_after, terrain};

pub(super) const WALL: f32 = 76.0;
pub(super) const TILT_UP: f64 = 0.2;
pub(super) const TILT_DOWN: f64 = 0.25;
const GRAVITY: f64 = 2500.0;
pub(super) const SCRUFF: f32 = 214.0;
pub(super) const HANGS: f32 = 50.0;
const TAKEN: f64 = 0.35;
const FASTEST_FALL: f64 = 1800.0;
const TOWARD_HAND: f64 = 14.0;
const STILL_HAND: f32 = 4.0;

pub(super) fn fall(from: (f32, f32), to: (f32, f32), start: f64) -> Motion {
    let height = from.1 - to.1;
    if height <= 0.5 {
        return Motion {
            from: to,
            to,
            peak: 0.0,
            start,
            seconds: 0.0,
            fall: false,
        };
    }
    Motion {
        from,
        to,
        peak: 0.0,
        start,
        seconds: (2.0 * f64::from(height) / GRAVITY).sqrt(),
        fall: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tilt {
    pub(super) right: bool,
    from: f32,
    pub(super) to: f32,
    start: f64,
    pub(super) seconds: f64,
}

impl Tilt {
    pub(super) fn weight(&self, at: f64) -> f32 {
        if self.seconds <= 0.0 || at >= self.start + self.seconds {
            return self.to;
        }
        let t = ((at - self.start) / self.seconds).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * t * t * (3.0 - 2.0 * t)
    }

    pub(super) fn done(&self, at: f64) -> bool {
        at >= self.start + self.seconds
    }
}

pub(super) fn tilt_toward(
    previous: Option<&Tilt>,
    was: Option<bool>,
    wall: Option<bool>,
    at: f64,
) -> Option<Tilt> {
    if was == wall {
        return previous.copied();
    }
    let right = wall.or(was)?;
    let from = previous
        .filter(|tilt| !tilt.done(at))
        .map_or(if was.is_some() { 1.0 } else { 0.0 }, |tilt| {
            tilt.weight(at)
        });
    let to = if wall.is_some() { 1.0 } else { 0.0 };
    let full = if wall.is_some() { TILT_UP } else { TILT_DOWN };
    Some(Tilt {
        right,
        from,
        to,
        start: at,
        seconds: full * f64::from((to - from).abs()),
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Motion {
    pub(super) from: (f32, f32),
    pub(super) to: (f32, f32),
    pub(super) peak: f32,
    pub(super) start: f64,
    pub(super) seconds: f64,
    pub(super) fall: bool,
}

impl Motion {
    pub(super) fn still(at: (f32, f32)) -> Motion {
        Motion {
            from: at,
            to: at,
            peak: 0.0,
            start: 0.0,
            seconds: 0.0,
            fall: false,
        }
    }

    pub(super) fn at(&self, at: f64) -> (f32, f32) {
        if self.seconds <= 0.0 || at >= self.start + self.seconds {
            return self.to;
        }
        if at <= self.start {
            return self.from;
        }
        let t = ((at - self.start) / self.seconds) as f32;
        let x = self.from.0 + (self.to.0 - self.from.0) * t;
        if self.fall {
            return (x, self.from.1 - (self.from.1 - self.to.1) * t * t);
        }
        let lift = self.from.1.max(self.to.1) + self.peak - f32::midpoint(self.from.1, self.to.1);
        let y = self.from.1
            + (self.to.1 - self.from.1) * t
            + if self.peak > 0.0 {
                4.0 * lift * t * (1.0 - t)
            } else {
                0.0
            };
        (x, y)
    }

    pub(super) fn gliding(&self, at: f64) -> bool {
        at < self.start + self.seconds
    }
}

impl Stage {
    pub(super) fn cat_spot(&self, whole: egui::Rect, at: f64) -> Spot {
        let scale = self.look.scale();
        let (Some(game), Some(anchor)) = (&self.game, self.anchor) else {
            return Spot::at_home(whole, scale);
        };
        let (x, y) = game.feet(at, scale);
        let feet = egui::pos2(
            whole.left() + game.terrain.left + x - anchor.left(),
            whole.top() + game.terrain.top + game.terrain.base - anchor.top() - y - BELOW * scale,
        );
        let below = if game.carried.is_some() || game.falling {
            HELD_BELOW
        } else if game.lean(at).is_some() {
            CLIMB_BELOW
        } else {
            BELOW
        };
        Spot::around(feet, scale, below, self.density)
    }

    pub(super) fn start_carry(&mut self, ctx: &egui::Context, pointer: egui::Pos2) {
        let (Some(anchor), Some(terrain)) = (self.anchor, terrain(&self.areas)) else {
            return;
        };
        let middle = ASIDE * self.look.scale();
        if self.yarn.is_some() && self.trace {
            note("yarn: the cat is picked up, the game stops");
        }
        self.end_the_yarn(self.time());
        let x = anchor.left() - terrain.left + middle;
        let ground = floor_at(&terrain.floors, x).map_or(0.0, |floor| floor.ground);
        let held = (
            pointer.x - terrain.left,
            terrain.top + terrain.base - pointer.y,
        );
        let size = egui::vec2(terrain.width, terrain.height);
        self.game = Some(Game {
            terrain,
            areas: self.areas.clone(),
            origin: x,
            motion: Motion::still((x, ground)),
            wall: None,
            tilt: None,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: Some((x - held.0, ground - held.1)),
            under: ground,
            taken_at: self.time(),
            moved_at: self.time(),
            falling: false,
            hand: pointer,
            taken_by: pointer,
            abandoned: false,
        });
        self.resize(ctx, size);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        self.menu = false;
        self.page = false;
        self.dirty = true;
        self.actor.hang(true);
        self.cat.carry(true);
        if self.trace {
            note(&format!("carry: picked up from ({x:.0}, {ground:.0})"));
            note("cursor: grabbing");
        }
    }

    pub(super) fn carry_input(&mut self, ctx: &egui::Context, whole: egui::Rect, at: f64) {
        let corner = self.anchor.map_or(whole.min, |anchor| anchor.min);
        let (latest, down, moved) = ctx.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_down(),
                input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::PointerMoved(_))),
            )
        });
        let veiled = self.veil.is_some();
        if self.trace {
            note_the_buttons(ctx, veiled, down);
        }
        let Some(game) = self.game.as_ref() else {
            return;
        };
        if let Some(offset) = game.carried {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            let hand = latest
                .filter(|_| moved && !veiled)
                .map(|position| corner + (position - whole.min));
            self.follow_the_hand(hand, offset, at);
            if !down {
                self.let_go(at);
            }
            return;
        }
        if !game.falling || game.motion.gliding(at) {
            return;
        }
        self.land(ctx);
    }

    fn follow_the_hand(&mut self, hand: Option<egui::Pos2>, offset: (f32, f32), at: f64) {
        let scale = self.look.scale();
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let share = (1.0 - (-(at - game.moved_at) * TOWARD_HAND).exp()) as f32;
        let offset = if at - game.taken_at < TAKEN {
            (
                offset.0 * (1.0 - share),
                offset.1 + (-SCRUFF * scale - offset.1) * share,
            )
        } else {
            offset
        };
        game.moved_at = at;
        game.carried = Some(offset);
        if let Some(hand) = hand {
            game.hand = hand;
        }
        let terrain = &game.terrain;
        let x = game.hand.x - terrain.left + offset.0;
        let ground = floor_at(&terrain.floors, x).map_or(0.0, |floor| floor.ground);
        game.under += (ground + HANGS * scale - game.under) * share;
        let y = terrain.top + terrain.base - game.hand.y + offset.1;
        let here = (x, y.max(game.under));
        if game.motion.to != here {
            game.motion = Motion::still(here);
            self.dirty = true;
        }
    }

    fn let_go(&mut self, at: f64) {
        let low = BESIDE * self.look.scale();
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let (x, y) = game.motion.at(at);
        let to = if game.hand.distance(game.taken_by) < STILL_HAND {
            game.origin
        } else {
            x.clamp(low, (game.terrain.width - low).max(low))
        };
        let ground = floor_at(&game.terrain.floors, to).map_or(0.0, |floor| floor.ground);
        game.carried = None;
        game.falling = true;
        game.motion = fall((x, y.max(ground)), (to, ground), at);
        if self.trace {
            note(&format!(
                "carry: dropped at ({x:.0}, {y:.0}), falling for {:.2} s",
                game.motion.seconds
            ));
        }
    }

    fn land(&mut self, ctx: &egui::Context) {
        let scale = self.look.scale();
        let size = self.look.window();
        let Some(game) = self.game.as_mut() else {
            return;
        };
        game.falling = false;
        game.over = true;
        let here = game.motion.to.0;
        let moved = (here - game.origin).abs() >= 1.0;
        let home = moved
            .then(|| home_after(&game.terrain, &game.areas, here, BESIDE * scale))
            .flatten();
        let speed = GRAVITY * game.motion.seconds / f64::from(scale);
        self.actor.land(speed.min(FASTEST_FALL));
        self.actor.put_down();
        self.resize(ctx, size);
        self.dirty = true;
        self.cat.carry(false);
        if self.trace {
            note(&format!(
                "carry: landed{}",
                home.as_ref().map_or_default(|home| format!(
                    ", screen {}",
                    home.screen.as_deref().unwrap_or("?")
                ))
            ));
        }
        if let Some(home) = home {
            self.keep_home(home);
        }
    }
}

fn note_the_buttons(ctx: &egui::Context, veiled: bool, down: bool) {
    let seen: Vec<String> = ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::PointerButton {
                    pressed,
                    button,
                    pos,
                    ..
                } => Some(format!(
                    "button {button:?} {} at {:.0},{:.0}",
                    if *pressed { "pressed" } else { "released" },
                    pos.x,
                    pos.y
                )),
                egui::Event::PointerGone => Some("pointer left".into()),
                _ => None,
            })
            .collect()
    });
    if !seen.is_empty() {
        note(&format!(
            "carry: {} (veil {veiled}, button held {down})",
            seen.join(", ")
        ));
    }
}
