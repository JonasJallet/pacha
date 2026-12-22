use std::sync::Arc;

use eframe::egui;
use pacha_core::director::YarnPoints as FieldPoints;
use pacha_puppet::anim::Player;
use pacha_puppet::paint::locate;
use pacha_puppet::skin::{Ease, Model};

use crate::floor::{Area, Terrain};

pub(crate) const BALL_RADIUS: f32 = 30.0;
pub(crate) const BALL_PAD: f32 = 8.0;
pub(crate) const HALO: f32 = 1.19;
pub(crate) const ZONE_WIDE: f32 = 3.0;
pub(crate) const ZONE_HIGH: f32 = 4.0;
pub(crate) const RELAX: f32 = 0.5;
const LAYER_HALF: f32 = 40.0 / 30.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Ball {
    start: f64,
    path: Vec<(f64, f32, f32)>,
    turned: f32,
}

impl Ball {
    pub(crate) fn thrown(at: f64, path: Vec<(f64, f32, f32)>) -> Option<Ball> {
        let mut ball = Ball::default();
        ball.follow(at, path);
        (!ball.path.is_empty()).then_some(ball)
    }

    pub(crate) fn follow(&mut self, at: f64, path: Vec<(f64, f32, f32)>) {
        let path: Vec<(f64, f32, f32)> = path
            .into_iter()
            .filter(|(ms, x, y)| ms.is_finite() && x.is_finite() && y.is_finite())
            .map(|(ms, x, y)| (ms / 1000.0, x, y))
            .collect();
        if path.is_empty() {
            return;
        }
        self.turned = self.travel(at);
        self.start = at;
        self.path = path;
    }

    pub(crate) fn at(&self, at: f64) -> (f32, f32) {
        let local = at - self.start;
        let Some(&(_, x, y)) = self.path.first() else {
            return (0.0, 0.0);
        };
        if local <= 0.0 {
            return (x, y);
        }
        for pair in self.path.windows(2) {
            let ((from, x0, y0), (to, x1, y1)) = (pair[0], pair[1]);
            if local <= to {
                let share = if to > from {
                    ((local - from) / (to - from)) as f32
                } else {
                    1.0
                };
                return (x0 + (x1 - x0) * share, y0 + (y1 - y0) * share);
            }
        }
        let &(_, x, y) = self.path.last().unwrap_or(&(0.0, x, y));
        (x, y)
    }

    pub(crate) fn moving(&self, at: f64) -> bool {
        at - self.start < self.path.last().map_or(0.0, |&(time, _, _)| time)
    }

    pub(crate) fn span(&self) -> (f32, f32, f32, f32) {
        self.path.iter().fold(
            (
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            ),
            |(left, low, right, high), &(_, x, y)| {
                (left.min(x), low.min(y), right.max(x), high.max(y))
            },
        )
    }

    pub(crate) fn travel(&self, at: f64) -> f32 {
        let local = at - self.start;
        let mut total = self.turned;
        for pair in self.path.windows(2) {
            let ((from, x0, _), (to, x1, _)) = (pair[0], pair[1]);
            if local >= to {
                total += x1 - x0;
            } else {
                if local > from && to > from {
                    total += (x1 - x0) * ((local - from) / (to - from)) as f32;
                }
                break;
            }
        }
        total
    }
}

pub(crate) fn capped_turn(shown: f32, mark: Option<f32>, target: f32, cap: f32) -> f32 {
    mark.map_or(shown, |mark| shown + (target - mark).clamp(-cap, cap))
}

const PAW_REACH: f32 = 84.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct YarnPoints {
    pub near: (f32, f32),
    pub far: (f32, f32),
    pub belly: (f32, f32),
}

pub(crate) fn yarn_points(model: &Arc<Model>) -> Option<YarnPoints> {
    let root = model.part("cat")?;
    let (middle, ground) = model.parts[root].pivot;
    let tip = |player: &Player, part: &str, at: f64| {
        let index = model.part(part)?;
        let (px, py) = model.parts[index].pivot;
        Some(locate(
            model,
            &player.values(at),
            index,
            (px, py + PAW_REACH),
        ))
    };
    let mut juggling = Player::new(model.clone());
    if !juggling.set_pose("sitPlay", 0.0, 0.0, Ease::Lin) || !juggling.play("swatUp", 0.0) {
        return None;
    }
    let resting = |(x, y): (f32, f32)| (x - 4.0 - middle, ground - (y + 6.0));
    let near = resting(tip(&juggling, "legFN", 1.2)?);
    let far = resting(tip(&juggling, "legFF", 1.5)?);
    let mut lying = Player::new(model.clone());
    if !lying.set_pose("belly", 0.0, 0.0, Ease::Lin) {
        return None;
    }
    let front = tip(&lying, "legFN", 0.0)?
        .0
        .min(tip(&lying, "legFF", 0.0)?.0);
    Some(YarnPoints {
        near,
        far,
        belly: (front - BALL_RADIUS * 0.8 - middle, 0.0),
    })
}

pub(crate) fn yarn_field(points: &YarnPoints, scale: f32) -> FieldPoints {
    let scaled = |(x, y): (f32, f32)| [f64::from(x * scale), f64::from(y * scale)];
    FieldPoints {
        near: scaled(points.near),
        far: scaled(points.far),
        belly: scaled(points.belly),
    }
}

pub(crate) fn spin(travel: f32, radius: f32) -> f32 {
    if radius > 0.0 { travel / radius } else { 0.0 }
}

pub(crate) fn on_screens(rect: egui::Rect, areas: &[Area]) -> egui::Rect {
    let center = rect.center();
    let inside = |area: &Area| {
        area.left <= center.x
            && center.x <= area.right()
            && area.top <= center.y
            && center.y <= area.bottom()
    };
    if areas.iter().any(inside) {
        return rect;
    }
    let spanning = areas
        .iter()
        .filter(|area| area.left <= center.x && center.x <= area.right())
        .max_by(|a, b| a.bottom().total_cmp(&b.bottom()));
    let nearest = || {
        areas.iter().min_by(|a, b| {
            let gap = |area: &Area| {
                if center.x < area.left {
                    area.left - center.x
                } else {
                    center.x - area.right()
                }
            };
            gap(a).total_cmp(&gap(b))
        })
    };
    let Some(area) = spanning.or_else(nearest) else {
        return rect;
    };
    let moved = egui::pos2(
        center.x.clamp(area.left, area.right()),
        center.y.clamp(area.top, area.bottom()),
    );
    rect.translate(moved - center)
}

pub(crate) fn cat_window(
    terrain: &Terrain,
    x: f32,
    y: f32,
    middle: f32,
    size: egui::Vec2,
) -> egui::Pos2 {
    egui::pos2(
        terrain.left + x - middle,
        terrain.top + terrain.base - y - size.y,
    )
}

pub(crate) fn ball_size(radius: f32) -> egui::Vec2 {
    let edge = 2.0 * (HALO * radius + BALL_PAD);
    egui::vec2(edge + ZONE_WIDE * radius, edge + ZONE_HIGH * radius)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BallView {
    pub window: egui::Pos2,
    pub offset: egui::Vec2,
}

#[expect(
    clippy::similar_names,
    reason = "left is the edge of the ball, lift raises the whole scene"
)]
pub(crate) fn ball_view(
    previous: Option<BallView>,
    terrain: &Terrain,
    ball: &Ball,
    at: f64,
    radius: f32,
    lift: f32,
) -> BallView {
    let screen = |x: f32, y: f32| {
        egui::pos2(
            terrain.left + x,
            terrain.top + terrain.base - y - lift - radius,
        )
    };
    let (x, y) = ball.at(at);
    let center = screen(x, y);
    let resting = egui::vec2(0.0, ZONE_HIGH / 2.0 * radius);
    let Some(previous) = previous else {
        return BallView {
            window: center - resting,
            offset: resting,
        };
    };
    let (left, low, right, high) = ball.span();
    let zone = egui::Rect::from_center_size(
        previous.window,
        egui::vec2(ZONE_WIDE * radius, ZONE_HIGH * radius),
    )
    .expand(0.01);
    if zone.contains(screen(left, low)) && zone.contains(screen(right, high)) {
        return BallView {
            window: previous.window,
            offset: center - previous.window,
        };
    }
    let gap = resting - previous.offset;
    let offset = if gap.length() > RELAX {
        previous.offset + gap * (RELAX / gap.length())
    } else {
        resting
    };
    BallView {
        window: center - offset,
        offset,
    }
}

pub(crate) fn ball_rect(view: BallView, radius: f32, areas: &[Area]) -> (egui::Rect, egui::Pos2) {
    let rect = egui::Rect::from_center_size(view.window, ball_size(radius));
    let placed = on_screens(rect, areas);
    (placed, placed.center() + view.offset)
}

pub(crate) fn turned_square(center: egui::Pos2, half: f32, angle: f32) -> [egui::Pos2; 4] {
    let (cos, sin) = (angle.cos(), angle.sin());
    [(-half, -half), (half, -half), (half, half), (-half, half)]
        .map(|(x, y)| center + egui::vec2(x * cos - y * sin, x * sin + y * cos))
}

pub(crate) fn paint_ball(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    angle: f32,
    layers: [egui::TextureId; 3],
) {
    let half = radius * LAYER_HALF;
    for (index, texture) in layers.into_iter().enumerate() {
        let corners = turned_square(center, half, if index == 1 { angle } else { 0.0 });
        let mut mesh = egui::Mesh::with_texture(texture);
        for (corner, (u, v)) in
            corners
                .into_iter()
                .zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
        {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: corner,
                uv: egui::pos2(u, v),
                color: egui::Color32::WHITE,
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        painter.add(egui::Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::floor::terrain;

    fn screens() -> Vec<Area> {
        vec![
            Area {
                name: "A".into(),
                left: 0.0,
                top: 0.0,
                width: 1280.0,
                height: 720.0,
                primary: true,
            },
            Area {
                name: "B".into(),
                left: 1280.0,
                top: 0.0,
                width: 1024.0,
                height: 768.0,
                primary: false,
            },
        ]
    }

    fn shipped_model() -> std::sync::Arc<pacha_puppet::skin::Model> {
        std::sync::Arc::new(
            pacha_puppet::skin::Model::parse(
                pacha_puppet::builtin::RIG,
                pacha_puppet::builtin::MOVES,
            )
            .unwrap(),
        )
    }

    fn path(from: (f32, f32), to: (f32, f32), ms: f64, lift: f32) -> Vec<(f64, f32, f32)> {
        let steps = (ms / 40.0).ceil() as usize;
        (0..=steps)
            .map(|step| {
                let share = step as f32 / steps as f32;
                (
                    ms * step as f64 / steps as f64,
                    from.0 + (to.0 - from.0) * share,
                    from.1 + (to.1 - from.1) * share + lift * 4.0 * share * (1.0 - share),
                )
            })
            .collect()
    }

    #[expect(clippy::type_complexity, reason = "test data")]
    fn a_bout() -> Vec<(f64, Vec<(f64, f32, f32)>, &'static str)> {
        let (near, far, hop) = ((461.7, 23.7), (465.5, 26.0), 18.2);
        let mut juggle = Vec::new();
        for beat in 0..10 {
            let (from, to) = if beat % 2 == 0 {
                (near, far)
            } else {
                (far, near)
            };
            for (ms, x, y) in path(from, to, 300.0, hop) {
                if ms > 0.0 || beat == 0 {
                    juggle.push((f64::from(beat) * 300.0 + ms, x, y));
                }
            }
        }
        vec![
            (0.0, path((300.0, 0.0), (450.0, 0.0), 500.0, 0.0), "roll"),
            (0.8, path((450.0, 0.0), near, 300.0, 0.0), "glide"),
            (1.1, juggle, "juggle"),
            (4.1, path(near, (461.7, 0.0), 300.0, 0.0), "fall"),
            (
                4.4,
                path((461.7, 0.0), (250.0, 0.0), 600.0, 0.0),
                "roll back",
            ),
        ]
    }

    fn resting(x: f32, y: f32) -> Ball {
        Ball {
            start: 0.0,
            path: vec![(0.0, x, y)],
            turned: 0.0,
        }
    }

    fn film(lift: f32, areas: &[Area]) -> Vec<(f64, &'static str, egui::Rect, egui::Pos2)> {
        let terrain = terrain(&screens()).unwrap();
        let mut ball = resting(300.0, 0.0);
        let mut phases = a_bout().into_iter().peekable();
        let (mut view, mut phase, mut frames) = (None, "rest", Vec::new());
        for frame in 0..330 {
            let at = f64::from(frame) / 60.0;
            while phases.peek().is_some_and(|(start, _, _)| *start <= at) {
                let (start, steps, name) = phases.next().unwrap();
                ball.follow(start, steps);
                phase = name;
            }
            let next = ball_view(view, &terrain, &ball, at, 11.4, lift);
            view = Some(next);
            let (rect, center) = ball_rect(next, 11.4, areas);
            frames.push((at, phase, rect, center));
        }
        frames
    }

    fn open() -> Vec<Area> {
        vec![Area {
            name: "all".into(),
            left: -5000.0,
            top: -5000.0,
            width: 20000.0,
            height: 20000.0,
            primary: true,
        }]
    }

    #[test]
    fn the_window_never_moves_while_the_ball_shifts_inside_it() {
        let frames = film(5.0, &open());
        for pair in frames.windows(2) {
            let ((_, _, before, was), (at, phase, after, is)) = (pair[0], pair[1]);
            if after.min != before.min {
                let shift = ((is - after.min) - (was - before.min)).length();
                assert!(
                    shift <= RELAX + 1e-3,
                    "at {at:.3} s ({phase}) the window moves and the ball shifts {shift} inside it"
                );
            }
        }
    }

    #[test]
    fn on_the_spot_the_window_stays_still() {
        let frames = film(5.0, &open());
        let spot: Vec<_> = frames
            .iter()
            .filter(|(_, phase, _, _)| ["glide", "juggle", "fall"].contains(phase))
            .collect();
        assert!(spot.len() > 200, "{} frames on the spot", spot.len());
        assert!(
            spot.iter().all(|(_, _, rect, _)| *rect == spot[0].2),
            "the window moved on the spot"
        );
    }

    #[test]
    fn the_whole_ball_stays_in_its_window() {
        let reach = egui::vec2(HALO * 11.4, HALO * 11.4);
        for (at, phase, rect, center) in film(5.0, &open()) {
            assert!(
                rect.contains(center - reach) && rect.contains(center + reach),
                "at {at:.3} s ({phase}): {center:?} in {rect:?}"
            );
            assert!(
                (rect.size() - ball_size(11.4)).length() < 1e-3,
                "at {at:.3} s the window changes size: {rect:?}"
            );
        }
    }

    #[test]
    fn a_rolling_ball_carries_its_window() {
        let frames = film(5.0, &open());
        let rolling: Vec<_> = frames
            .iter()
            .filter(|(_, phase, _, _)| *phase == "roll")
            .collect();
        let first = rolling[0].3 - rolling[0].2.center();
        assert!(
            (first - egui::vec2(0.0, ZONE_HIGH / 2.0 * 11.4)).length() < 1e-3,
            "it starts at the bottom middle of its window: {first:?}"
        );
        for (at, _, rect, center) in rolling {
            assert!(
                ((*center - rect.center()) - first).length() < 1e-3,
                "at {at:.3} s the ball left its place in the window"
            );
        }
        assert!(rolling_moves(&frames) > 20);
    }

    fn rolling_moves(frames: &[(f64, &str, egui::Rect, egui::Pos2)]) -> usize {
        frames
            .windows(2)
            .filter(|pair| pair[1].1 == "roll" && pair[1].2 != pair[0].2)
            .count()
    }

    #[test]
    fn near_an_edge_the_window_and_its_ball_come_back_together() {
        let free = film(-80.0, &open());
        let kept = film(-80.0, &screens());
        for ((at, _, free_rect, free_center), (_, _, rect, center)) in free.iter().zip(&kept) {
            let middle = rect.center();
            assert!(
                screens().iter().any(|area| area.left <= middle.x
                    && middle.x <= area.right()
                    && area.top <= middle.y
                    && middle.y <= area.bottom()),
                "at {at:.3} s: {rect:?}"
            );
            assert!(
                ((*center - rect.min) - (*free_center - free_rect.min)).length() < 1e-3,
                "at {at:.3} s the ball does not move with its window"
            );
        }
        assert_ne!(
            free[0].2, kept[0].2,
            "the window had its center below the screen"
        );
    }

    #[test]
    fn the_strands_turn_the_rest_stays_upright() {
        let c = egui::pos2(50.0, 60.0);
        let upright = turned_square(c, 10.0, 0.0);
        assert_eq!(
            upright,
            [
                egui::pos2(40.0, 50.0),
                egui::pos2(60.0, 50.0),
                egui::pos2(60.0, 70.0),
                egui::pos2(40.0, 70.0)
            ]
        );
        let quarter = turned_square(c, 10.0, std::f32::consts::FRAC_PI_2);
        for (turned, corner) in quarter.iter().zip(upright) {
            let expected = egui::pos2(c.x - (corner.y - c.y), c.y + (corner.x - c.x));
            assert!(
                (*turned - expected).length() < 1e-4,
                "{turned:?} vs {expected:?}"
            );
        }
    }

    #[test]
    fn the_contact_points_are_in_front_of_the_cat() {
        let points = yarn_points(&shipped_model()).expect("contact points");
        for (name, (x, y)) in [("near", points.near), ("far", points.far)] {
            assert!(x < -60.0, "{name} in front of the cat: {x}");
            assert!((10.0..=160.0).contains(&y), "{name} above the ground: {y}");
        }
        let gap = ((points.near.0 - points.far.0).powi(2) + (points.near.1 - points.far.1).powi(2))
            .sqrt();
        assert!(gap >= 3.0, "two distinct touches: {points:?}");
        assert_eq!(points.belly.1, 0.0);
        assert!(points.belly.0 < -60.0, "{points:?}");
    }

    #[test]
    fn the_field_carries_the_contact_points() {
        let points = yarn_points(&shipped_model()).unwrap();
        let field: FieldPoints = yarn_field(&points, 0.38);
        for (sent, point) in [
            (field.near[0], points.near.0),
            (field.far[1], points.far.1),
            (field.belly[0], points.belly.0),
        ] {
            assert!((sent - f64::from(point * 0.38)).abs() < 1e-3, "{field:?}");
        }
    }

    #[test]
    fn a_ball_follows_its_path_then_rests() {
        let mut ball = resting(0.0, 0.0);
        ball.follow(
            10.0,
            vec![(0.0, 100.0, 0.0), (40.0, 110.0, 0.0), (80.0, 115.0, 0.0)],
        );
        assert_eq!(ball.at(10.0), (100.0, 0.0));
        let (x, _) = ball.at(10.02);
        assert!((x - 105.0).abs() < 1e-3, "{x}");
        assert_eq!(ball.at(11.0), (115.0, 0.0));
        assert!(ball.moving(10.05));
        assert!(!ball.moving(10.2));
    }

    #[test]
    fn a_turn_never_exceeds_its_cap_per_frame() {
        let cap = 30f32.to_radians();
        assert_eq!(
            capped_turn(2.0, None, 7.0, cap),
            2.0,
            "the first frame only takes its mark"
        );
        assert!(
            (capped_turn(2.0, Some(1.0), 1.1, cap) - 2.1).abs() < 1e-6,
            "a small turn is shown whole"
        );
        assert!(
            (capped_turn(2.0, Some(1.0), 4.0, cap) - (2.0 + cap)).abs() < 1e-6,
            "a large one is capped"
        );
        assert!(
            (capped_turn(2.0, Some(4.0), 1.0, cap) - (2.0 - cap)).abs() < 1e-6,
            "backward too"
        );
    }

    #[test]
    fn once_the_ball_stops_its_strands_stop() {
        let cap = 30f32.to_radians();
        let (mut shown, mut mark, mut target) = (0.0f32, None, 0.0f32);
        for frame in 0..40 {
            if frame < 20 {
                target += 1.2;
            }
            let next = capped_turn(shown, mark, target, cap);
            assert!(
                (next - shown).abs() <= cap + 1e-6,
                "frame {frame}: {shown} → {next}"
            );
            if frame >= 20 {
                assert_eq!(
                    next, shown,
                    "frame {frame}: the ball no longer rolls, its strands stay still"
                );
            }
            shown = next;
            mark = Some(target);
        }
    }

    #[test]
    fn the_ball_turns_with_the_distance_rolled() {
        let mut ball = resting(100.0, 0.0);
        ball.follow(0.0, vec![(0.0, 100.0, 0.0), (500.0, 160.0, 0.0)]);
        assert!((ball.travel(0.25) - 30.0).abs() < 1e-3);
        assert!((ball.travel(1.0) - 60.0).abs() < 1e-3);
        assert!((spin(ball.travel(1.0), 12.0) - 5.0).abs() < 1e-4);
        ball.follow(2.0, vec![(0.0, 160.0, 0.0), (500.0, 130.0, 0.0)]);
        assert!(
            (ball.travel(3.0) - 30.0).abs() < 1e-3,
            "it turns back: {}",
            ball.travel(3.0)
        );
    }

    #[test]
    #[expect(clippy::float_cmp, reason = "the window lands on whole pixels")]
    fn a_window_past_an_edge_or_in_the_gap_comes_back_on_a_screen() {
        let areas = screens();
        let size = egui::vec2(52.0, 52.0);
        let past = on_screens(
            egui::Rect::from_min_size(egui::pos2(-40.0, 600.0), size),
            &areas,
        );
        assert_eq!(past.center(), egui::pos2(0.0, 626.0), "{past:?}");
        let beyond = on_screens(
            egui::Rect::from_min_size(egui::pos2(2290.0, 700.0), size),
            &areas,
        );
        assert_eq!(beyond.center().x, 2304.0, "{beyond:?}");
        let gap = on_screens(
            egui::Rect::from_min_size(egui::pos2(1200.0, 725.0), size),
            &areas,
        );
        assert!(gap.center().y <= 720.0 && gap.min.x == 1200.0, "{gap:?}");
        let inside = egui::Rect::from_min_size(egui::pos2(1500.0, 700.0), size);
        assert_eq!(on_screens(inside, &areas), inside);
    }

    #[test]
    fn a_window_across_two_screens_stays_where_it_is() {
        let areas = screens();
        let cat = egui::Rect::from_min_size(egui::pos2(1250.0, 560.0), egui::vec2(167.0, 173.0));
        assert_eq!(on_screens(cat, &areas), cat, "its center is on screen B");
        let other = egui::Rect::from_min_size(egui::pos2(1113.0, 540.0), egui::vec2(167.0, 173.0));
        assert_eq!(
            on_screens(other, &areas),
            other,
            "its center is on screen A"
        );
    }

    #[test]
    fn the_cat_window_sits_on_the_floor_of_its_screen() {
        let terrain = terrain(&screens()).unwrap();
        let size = egui::vec2(167.0, 173.0);
        let ground =
            |x: f32| crate::floor::floor_at(&terrain.floors, x).map_or(0.0, |floor| floor.ground);
        let on_b = cat_window(&terrain, 1600.0, ground(1600.0), 76.0, size);
        assert_eq!(on_b.y + size.y, 768.0);
        assert_eq!(on_b.x, 1600.0 - 76.0);
        let on_a = cat_window(&terrain, 600.0, ground(600.0), 76.0, size);
        assert_eq!(on_a.y + size.y, 720.0);
        let leaping = cat_window(&terrain, 600.0, ground(600.0) + 30.0, 76.0, size);
        assert_eq!(leaping.y + size.y, 690.0);
        let (_, ball) = ball_rect(
            ball_view(None, &terrain, &resting(1600.0, 0.0), 0.0, 11.4, 5.0),
            11.4,
            &screens(),
        );
        assert!((ball.y - (768.0 - 5.0 - 11.4)).abs() < 1e-3, "{ball:?}");
        assert!((ball.x - 1600.0).abs() < 1e-3, "{ball:?}");
    }
}
