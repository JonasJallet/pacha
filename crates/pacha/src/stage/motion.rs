use eframe::egui;
use pacha_puppet::paint::View;

use super::games::{Game, home_action};
use super::window::{RIGHT, TOP};
use super::{Stage, note};
use crate::floor::{floor_at, home_after, terrain};

pub(super) const MIDDLE: f32 = 200.0;
pub(super) const CLING_SIDE: f32 = 420.0;
const GRAVITY: f64 = 2500.0;
const HELD_EXTRA: f32 = 130.0;

pub(super) fn fall(from: (f32, f32), ground: f32, start: f64) -> Motion {
    let height = from.1 - ground;
    if height <= 0.5 {
        return Motion {
            from: (from.0, ground),
            to: (from.0, ground),
            peak: 0.0,
            start,
            seconds: 0.0,
            fall: false,
        };
    }
    Motion {
        from,
        to: (from.0, ground),
        peak: 0.0,
        start,
        seconds: (2.0 * f64::from(height) / GRAVITY).sqrt(),
        fall: true,
    }
}
pub(super) const CLING_UP: f32 = 160.0;
pub(super) const CLING_PAD: f32 = 6.0;
pub(super) const CLING_HEAD: f32 = 80.0;
pub(super) const CLING_LIFT: f32 = 220.0;

pub(super) fn cling_support(y: f32, scale: f32) -> f32 {
    (y - CLING_HEAD * scale).max(CLING_LIFT * scale)
}

pub(super) const TILT_UP: f64 = 0.2;
pub(super) const TILT_DOWN: f64 = 0.25;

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

pub(super) fn wall_placement(
    pivot: egui::Pos2,
    right: bool,
    scale: f32,
    ground: f32,
) -> (View, egui::Rect) {
    let support = (
        if right {
            CLING_SIDE - CLING_PAD
        } else {
            CLING_PAD
        },
        CLING_UP,
    );
    let view = View {
        scale,
        dx: (support.0 - MIDDLE) * scale,
        dy: (support.1 - ground) * scale,
        flip: right,
        turn: if right { -90.0 } else { 90.0 },
    };
    let side = CLING_SIDE * scale;
    (
        view,
        egui::Rect::from_min_size(
            pivot - egui::vec2(support.0, support.1) * scale,
            egui::vec2(side, side),
        ),
    )
}

pub(super) fn leaning(
    stand: egui::Pos2,
    wall: egui::Pos2,
    right: bool,
    weight: f32,
    scale: f32,
    ground: f32,
) -> (View, egui::Rect) {
    if weight >= 1.0 {
        return wall_placement(wall, right, scale, ground);
    }
    let (mut view, rect) = wall_placement(stand.lerp(wall, weight), right, scale, ground);
    view.turn = weight * if right { -90.0 } else { 90.0 };
    (view, rect)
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
    pub(super) fn cat_rect(&self, rect: egui::Rect, at: f64) -> egui::Rect {
        let (Some(game), Some(anchor)) = (&self.game, self.anchor) else {
            return rect;
        };
        let scale = self.look.scale(&self.model);
        let (x, y) = game.motion.at(at);
        let base = rect.top() + game.terrain.top + game.terrain.base - anchor.top();
        let size = self.look.window(&self.model);
        if let Some((right, weight)) = game.lean(at) {
            let terrain = &game.terrain;
            let wall = if right {
                rect.left() + terrain.left + terrain.width - anchor.left()
            } else {
                rect.left() + terrain.left - anchor.left()
            };
            let ground = floor_at(&terrain.floors, if right { terrain.width } else { 0.0 })
                .map_or(0.0, |floor| floor.ground);
            let support = egui::pos2(wall, base - ground - cling_support(y - ground, scale));
            let stand = egui::pos2(
                rect.left() + terrain.left + x - anchor.left(),
                base - size.y - y + (TOP + self.model.ground) * scale,
            );
            return leaning(stand, support, right, weight, scale, self.model.ground).1;
        }
        let left =
            game.terrain.left + x - self.view(1.0, at).x(&self.model, MIDDLE) - anchor.left();
        let extra = if game.carried.is_some() || game.falling {
            HELD_EXTRA * scale
        } else {
            0.0
        };
        egui::Rect::from_min_size(
            egui::pos2(rect.left() + left.round(), (base - size.y - y).round()),
            size + egui::vec2(0.0, extra.round()),
        )
    }

    pub(super) fn start_carry(&mut self, ctx: &egui::Context, pointer: egui::Pos2) {
        let (Some(anchor), Some(terrain)) = (self.anchor, terrain(&self.areas)) else {
            return;
        };
        let middle = self.view(1.0, self.time()).x(&self.model, MIDDLE);
        if self.yarn.take().is_some() && self.trace {
            note("yarn: the cat is picked up, the game stops");
        }
        self.yarn_offered = None;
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
            right: false,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: Some((x - held.0, ground - held.1)),
            falling: false,
            hand: pointer,
            abandoned: false,
        });
        self.resize(ctx, size);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        self.menu = false;
        self.page = false;
        self.dirty = true;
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
            self.follow_the_hand(hand, offset);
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

    fn follow_the_hand(&mut self, hand: Option<egui::Pos2>, offset: (f32, f32)) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if let Some(hand) = hand {
            game.hand = hand;
        }
        let terrain = &game.terrain;
        let here = (
            game.hand.x - terrain.left + offset.0,
            terrain.top + terrain.base - game.hand.y + offset.1,
        );
        if game.motion.to != here {
            game.motion = Motion::still(here);
            self.dirty = true;
        }
    }

    fn let_go(&mut self, at: f64) {
        let scale = self.look.scale(&self.model);
        let (low, high_margin) = (
            MIDDLE * scale,
            (self.model.canvas.0 - MIDDLE + RIGHT) * scale,
        );
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let (x, y) = game.motion.at(at);
        let x = x.clamp(low, (game.terrain.width - high_margin).max(low));
        let ground = floor_at(&game.terrain.floors, x).map_or(0.0, |floor| floor.ground);
        game.carried = None;
        game.falling = true;
        game.motion = fall((x, y.max(ground)), ground, at);
        if self.trace {
            note(&format!(
                "carry: dropped at ({x:.0}, {y:.0}), falling for {:.2} s",
                game.motion.seconds
            ));
        }
    }

    fn land(&mut self, ctx: &egui::Context) {
        let scale = self.look.scale(&self.model);
        let size = self.look.window(&self.model);
        let Some(game) = self.game.as_mut() else {
            return;
        };
        game.falling = false;
        game.over = true;
        let here = game.motion.to.0;
        let moved = (here - game.origin).abs() >= 1.0;
        let home = moved
            .then(|| home_after(&game.terrain, &game.areas, here, MIDDLE * scale, size.x))
            .flatten();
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
            self.cat.action(home_action(&home));
            self.home = Some(home);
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
