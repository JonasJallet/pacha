use std::time::{Duration, Instant};

use eframe::egui;
use pacha_core::brain::{Action, Point};
use pacha_core::director::{CatCommand, Field};
use pacha_puppet::builtin;
use pacha_puppet::paint::yarn_layers;

use super::motion::{HEADROOM, Motion, Rise, Tilt, UPRIGHT, WALL};
use super::widgets::LASER;
use super::window::{ASIDE, BELOW, BESIDE, overlay};
use super::{Stage, note};
use crate::floor::{Area, Home, Terrain, floor_at, game_field_of, terrain};
use crate::yarn::{
    BALL_RADIUS, Ball, BallView, ball_rect, ball_view, capped_turn, cat_window, on_screens,
    paint_ball, spin, yarn_field,
};

const POINTER_GAP: f64 = 0.09;
pub(super) const UNDER_THE_SCREENS: f32 = if cfg!(target_os = "linux") { 1.0 } else { 0.0 };
const BALL_TURN: f32 = std::f32::consts::FRAC_PI_6;

pub(super) fn offer_refused(offered: bool, commands: &[CatCommand], wanted: &CatCommand) -> bool {
    offered && !commands.contains(wanted)
}

pub(super) fn yarn_look(ball: egui::Pos2, anchor: egui::Pos2, window: egui::Pos2) -> egui::Pos2 {
    window + (ball - anchor)
}

pub(super) struct Game {
    pub(super) terrain: Terrain,
    pub(super) areas: Vec<Area>,
    pub(super) origin: f32,
    pub(super) motion: Motion,
    pub(super) wall: Option<bool>,
    pub(super) tilt: Option<Tilt>,
    pub(super) dot: Option<egui::Pos2>,
    pub(super) sent: f64,
    #[expect(
        clippy::option_option,
        reason = "None: nothing to send, Some(None): the dot is gone, Some(Some(at)): it moved"
    )]
    pub(super) unsent: Option<Option<(f32, f32)>>,
    pub(super) over: bool,
    pub(super) carried: Option<(f32, f32)>,
    pub(super) under: f32,
    pub(super) taken_at: f64,
    pub(super) moved_at: f64,
    pub(super) falling: bool,
    pub(super) hand: egui::Pos2,
    pub(super) taken_by: egui::Pos2,
    pub(super) abandoned: bool,
}

pub(super) struct Yarn {
    pub(super) terrain: Terrain,
    pub(super) areas: Vec<Area>,
    pub(super) origin: f32,
    pub(super) motion: Motion,
    pub(super) ball: Option<Ball>,
}

impl Yarn {
    pub(super) fn offered(terrain: Terrain, areas: Vec<Area>, here: f32, ground: f32) -> Yarn {
        Yarn {
            terrain,
            areas,
            origin: here,
            motion: Motion::still((here, ground)),
            ball: None,
        }
    }

    pub(super) fn roll(&mut self, at: f64, path: Vec<(f64, f32, f32)>) {
        match &mut self.ball {
            Some(ball) => ball.follow(at, path),
            None => self.ball = Ball::thrown(at, path),
        }
    }

    pub(super) fn ball_center(
        &self,
        shown: Option<BallView>,
        at: f64,
        scale: f32,
    ) -> Option<egui::Pos2> {
        let ball = self.ball.as_ref()?;
        let radius = BALL_RADIUS * scale;
        let view = shown
            .unwrap_or_else(|| ball_view(None, &self.terrain, ball, at, radius, BELOW * scale));
        Some(ball_rect(view, radius, &self.areas).1)
    }
}

pub(super) fn stalled(playing: bool, wide: bool, veiled: bool) -> bool {
    playing && !wide && !veiled
}

pub(super) fn window_over(terrain: &Terrain) -> egui::Vec2 {
    egui::vec2(terrain.width, terrain.height + UNDER_THE_SCREENS)
}

impl Game {
    pub(super) fn fills(&self, width: f32, height: f32) -> bool {
        (width - self.terrain.width).abs() < 8.0 && (height - self.terrain.height).abs() < 8.0
    }

    pub(super) fn x(&self, at: f64) -> f32 {
        self.motion.at(at).0
    }

    pub(super) fn feet(&self, at: f64, scale: f32, rise: Rise) -> (f32, f32) {
        let (x, y) = self.motion.at(at);
        let Some(right) = self.lean(at) else {
            return (x, y);
        };
        let wall = if right {
            self.terrain.width - WALL * scale
        } else {
            WALL * scale
        };
        let top = floor_at(&self.terrain.floors, x).map_or(self.terrain.height, |floor| floor.top);
        let highest = top - (HEADROOM + rise.lift) * scale;
        let above = (UPRIGHT * rise.upright - rise.lift).max(0.0);
        let height = (y + above * scale).min(highest.max(y));
        (x + (wall - x) * rise.upright, height)
    }

    pub(super) fn gliding(&self, at: f64) -> bool {
        self.motion.gliding(at) || self.tilt.is_some_and(|tilt| !tilt.done(at))
    }

    pub(super) fn lean(&self, at: f64) -> Option<bool> {
        let leaving = || self.tilt.filter(|tilt| !tilt.done(at));
        self.wall.or_else(|| leaving().map(|tilt| tilt.right))
    }
}

impl Stage {
    pub(super) fn keep_home(&mut self, home: Home) {
        self.cat.action(Action::Home {
            screen: home.screen.clone(),
            fraction: f64::from(home.fraction),
        });
        self.home = Some(home);
        self.actor.is_home();
    }

    fn game_field(&self) -> Result<(Terrain, f32, f32, Field), &'static str> {
        let anchor = self.anchor.ok_or("no place yet")?;
        let terrain = terrain(&self.areas).ok_or("no screen")?;
        let scale = self.look.scale();
        let window = self.look.window();
        let here = anchor.left() - terrain.left + ASIDE * scale;
        let (low, high) = (BESIDE * scale, terrain.width - BESIDE * scale);
        if high - low < window.x {
            return Err("no room to run");
        }
        let ground = floor_at(&terrain.floors, here).map_or(0.0, |floor| floor.ground);
        let field = game_field_of(&terrain, here, (low, high), scale, window.y);
        Ok((terrain, here, ground, field))
    }

    pub(super) fn offer_yarn(&mut self) {
        let busy = if self.yarn.is_some() || self.game.is_some() {
            Some("a game is already there")
        } else if self.yarn_offered.is_some() || self.offered.is_some() {
            Some("an offer is already waiting for its answer")
        } else {
            None
        };
        let prepared = match busy {
            Some(why) => Err(why),
            None => self.game_field(),
        };
        let (terrain, here, ground, mut field) = match prepared {
            Ok(prepared) => prepared,
            Err(why) => {
                if self.trace {
                    note(&format!("yarn: request dropped, {why}"));
                }
                return;
            }
        };
        field.yarn_points = Some(yarn_field(self.look.scale()));
        self.yarn_offered = Some(Yarn::offered(terrain, self.areas.clone(), here, ground));
        self.cat.yarn(Some(field));
        if self.trace {
            note("yarn: offered to the brain");
        }
    }

    pub(super) fn offer_game(&mut self) {
        if self.anchor.is_some()
            && terrain(&self.areas).is_some()
            && (self.game.is_some() || self.offered.is_some())
        {
            self.note_play(if self.game.is_some() {
                "a game is already there"
            } else {
                "an offer is already waiting for its answer"
            });
            return;
        }
        let (terrain, here, ground, field) = match self.game_field() {
            Ok(prepared) => prepared,
            Err(why) => {
                self.note_play(why);
                return;
            }
        };
        self.offered = Some(Game {
            terrain,
            areas: self.areas.clone(),
            origin: here,
            motion: Motion::still((here, ground)),
            wall: None,
            tilt: None,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: None,
            under: 0.0,
            taken_at: 0.0,
            moved_at: 0.0,
            falling: false,
            hand: egui::Pos2::ZERO,
            taken_by: egui::Pos2::ZERO,
            abandoned: false,
        });
        self.cat.play(Some(field));
        if self.trace {
            note("game: offered to the brain");
        }
    }

    pub(super) fn ball_center(&self, at: f64) -> Option<egui::Pos2> {
        self.yarn
            .as_ref()?
            .ball_center(self.ball_view, at, self.look.scale())
    }

    fn ensure_ball_layers(&mut self, ctx: &egui::Context) {
        let scale = self.look.scale() * ctx.pixels_per_point() * 2.0;
        if self
            .ball_layers
            .as_ref()
            .is_some_and(|(done, _)| (done - scale).abs() < 1e-4)
        {
            return;
        }
        let started = Instant::now();
        match yarn_layers(builtin::YARN, scale) {
            Ok(layers) => {
                let [under, strands, over] = layers.map(|pixmap| {
                    let size = [pixmap.width() as usize, pixmap.height() as usize];
                    egui::ColorImage::from_rgba_premultiplied(size, pixmap.data())
                });
                let load =
                    |name: &str, image| ctx.load_texture(name, image, egui::TextureOptions::LINEAR);
                self.ball_layers = Some((
                    scale,
                    [
                        load("ball-under", under),
                        load("ball-strands", strands),
                        load("ball-over", over),
                    ],
                ));
                if self.trace {
                    note(&format!(
                        "ball layers: 3 images at {scale:.2} pixels per unit, painted in {:.1} ms",
                        started.elapsed().as_secs_f64() * 1000.0
                    ));
                }
            }
            Err(error) => note(&format!("ball layers: {error}")),
        }
    }

    pub(super) fn yarn_frame(&mut self, ctx: &egui::Context, frame: &eframe::Frame, at: f64) {
        let size = self.look.window();
        let middle = ASIDE * self.look.scale();
        let Some(yarn) = self.yarn.as_ref() else {
            self.yarn_shown = false;
            return;
        };
        let (x, y) = yarn.motion.at(at);
        let corner = on_screens(
            egui::Rect::from_min_size(cat_window(&yarn.terrain, x, y, middle, size), size),
            &yarn.areas,
        )
        .min;
        if let Some(window) = frame.winit_window() {
            let pixels = window.scale_factor();
            let physical = (
                (f64::from(corner.x) * pixels).round() as i32,
                (f64::from(corner.y) * pixels).round() as i32,
            );
            if self.placed_at != Some(physical) {
                window
                    .set_outer_position(winit::dpi::PhysicalPosition::new(physical.0, physical.1));
                self.placed_at = Some(physical);
            }
        }
        self.anchor = Some(egui::Rect::from_min_size(corner, size));
        let Some(ball) = yarn.ball.as_ref() else {
            return;
        };
        let scale = self.look.scale();
        let radius = BALL_RADIUS * scale;
        let view = ball_view(
            self.ball_view,
            &yarn.terrain,
            ball,
            at,
            radius,
            BELOW * scale,
        );
        let (rect, center) = ball_rect(view, radius, &yarn.areas);
        self.ball_view = Some(view);
        let target = spin(ball.travel(at), radius);
        self.ball_angle = capped_turn(self.ball_angle, self.ball_mark, target, BALL_TURN);
        self.ball_mark = Some(target);
        let angle = self.ball_angle;
        self.ensure_ball_layers(ctx);
        let Some(layers) = self
            .ball_layers
            .as_ref()
            .map(|(_, layers)| layers.each_ref().map(eframe::egui::TextureHandle::id))
        else {
            return;
        };
        if !self.yarn_shown {
            self.yarn_shown = true;
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                self.clear_tries = 3;
            }
        }
        let builder = overlay("Pacha")
            .with_inner_size(rect.size())
            .with_position(rect.min)
            .with_mouse_passthrough(true);
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("pacha-yarn"),
            builder,
            |ui, _class| {
                paint_ball(
                    ui.painter(),
                    ui.max_rect().min + (center - rect.min),
                    radius,
                    angle,
                    layers,
                );
            },
        );
    }

    pub(super) fn paint_dot(&self, ui: &egui::Ui) {
        if let Some(dot) = self
            .game
            .as_ref()
            .filter(|game| !game.over)
            .and_then(|game| game.dot)
        {
            let painter = ui.painter();
            painter.circle_filled(
                dot,
                11.0,
                egui::Color32::from_rgba_unmultiplied(0xff, 0x2d, 0x2d, 50),
            );
            painter.circle_filled(dot, 5.5, LASER);
            painter.circle_filled(
                dot + egui::vec2(-1.6, -1.6),
                1.5,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 210),
            );
        }
    }

    fn note_play(&self, why: &str) {
        if self.trace {
            note(&format!("game: request dropped, {why}"));
        }
    }

    pub(super) fn play_input(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        strip: egui::Rect,
        at: f64,
    ) {
        let hover = response.hover_pos();
        let mut send = None;
        if let Some(game) = self.game.as_mut() {
            if game.dot != hover {
                game.dot = hover;
                let corner = self.anchor.map_or(strip.min, |anchor| anchor.min);
                let terrain = &game.terrain;
                game.unsent = Some(hover.map(|position| {
                    let (x, y) = (
                        corner.x + position.x - strip.left(),
                        corner.y + position.y - strip.top(),
                    );
                    (x - terrain.left, (terrain.top + terrain.base - y).max(0.0))
                }));
            }
            if let Some(place) = game.unsent {
                let wait = POINTER_GAP - (at - game.sent);
                if place.is_none() || wait <= 0.0 {
                    game.sent = at;
                    game.unsent = None;
                    send = Some(place);
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(wait));
                }
            }
        }
        if let Some(place) = send {
            self.cat.pointer(place.map(|(x, y)| Point {
                x: f64::from(x),
                y: f64::from(y),
            }));
        }
        let pressed = ctx.input(|input| input.pointer.any_pressed());
        if self.trace {
            let (down, up) =
                ctx.input(|input| (input.pointer.any_pressed(), input.pointer.any_released()));
            if down || up {
                note(&format!(
                    "game: button pressed {down}, released {up}, over the window {}, click {}",
                    response.hovered(),
                    response.clicked()
                ));
            }
        }
        if pressed
            || response.clicked()
            || response.secondary_clicked()
            || response.middle_clicked()
        {
            if self.trace {
                note("game: click, the game stops");
            }
            self.cat.play(None);
        }
    }
}
