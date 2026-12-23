use eframe::egui;
use eframe::egui::epaint::{ClippedPrimitive, Mesh, Primitive, Vertex, WHITE_UV};

use crate::stage::bubble::{Bubble, speech};
use crate::stage::widgets::panel_icons;
use crate::texts::Texts;

pub(super) struct Picture {
    pub(super) shapes: Vec<egui::epaint::ClippedShape>,
    pub(super) density: f32,
    width: usize,
    pixels: Vec<[f32; 3]>,
}

fn edge(from: egui::Pos2, to: egui::Pos2, at: egui::Pos2) -> f32 {
    (to.x - from.x) * (at.y - from.y) - (to.y - from.y) * (at.x - from.x)
}

fn share(from: egui::Pos2, to: egui::Pos2, at: egui::Pos2) -> Option<f32> {
    let share = edge(from, to, at);
    let along = to - from;
    let owns = along.y < 0.0 || (along.y == 0.0 && along.x > 0.0);
    (share > 0.0 || (share == 0.0 && owns)).then_some(share)
}

fn shares(triangle: &[Vertex; 3], at: egui::Pos2) -> Option<[f32; 3]> {
    let [first, second, third] = triangle.map(|corner| corner.pos);
    let area = edge(first, second, third);
    let shares = [
        share(second, third, at)?,
        share(third, first, at)?,
        share(first, second, at)?,
    ];
    Some(shares.map(|share| share / area))
}

impl Picture {
    fn mesh(&mut self, clip: egui::Rect, mesh: &Mesh) {
        for corners in mesh.indices.as_chunks::<3>().0 {
            let mut triangle = corners.map(|corner| mesh.vertices[corner as usize]);
            if triangle.iter().any(|corner| corner.uv != WHITE_UV) {
                continue;
            }
            let area = edge(triangle[0].pos, triangle[1].pos, triangle[2].pos);
            if area < 0.0 {
                triangle.swap(1, 2);
            }
            if area != 0.0 {
                self.triangle(clip, &triangle);
            }
        }
    }

    fn triangle(&mut self, clip: egui::Rect, triangle: &[Vertex; 3]) {
        let density = self.density;
        let around = egui::Rect::from_points(&triangle.map(|corner| corner.pos));
        let pixel = |at: f32| (at * density).max(0.0) as usize;
        let clipped = |at: f32| (at * density).round().max(0.0) as usize;
        let bottom = clipped(clip.bottom()).min(self.pixels.len() / self.width);
        let right = clipped(clip.right()).min(self.width);
        let rows =
            pixel(around.top()).max(clipped(clip.top()))..(pixel(around.bottom()) + 2).min(bottom);
        let columns =
            pixel(around.left()).max(clipped(clip.left()))..(pixel(around.right()) + 2).min(right);
        let colors = triangle.map(|corner| corner.color.to_array().map(f32::from));
        for (y, x) in rows.flat_map(|y| columns.clone().map(move |x| (y, x))) {
            let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5) / density;
            let Some(shares) = shares(triangle, at) else {
                continue;
            };
            let mix = |part: usize| -> f32 {
                let parts = shares.iter().zip(&colors);
                parts.map(|(share, color)| share * color[part]).sum()
            };
            let stays = 1.0 - mix(3) / 255.0;
            let under = &mut self.pixels[y * self.width + x];
            for (part, value) in under.iter_mut().enumerate() {
                *value = *value * stays + mix(part);
            }
        }
    }

    pub(super) fn at(&self, spot: egui::Pos2) -> egui::Color32 {
        let [column, row] = [spot.x, spot.y].map(|at| (at * self.density).floor() as usize);
        let [r, g, b] = self.pixels[row * self.width + column].map(|part| part.round() as u8);
        egui::Color32::from_rgb(r, g, b)
    }
}

pub(super) fn picture(bubble: &Bubble, down: f32, density: f32) -> Picture {
    let texts = Texts::new("fr");
    let ctx = egui::Context::default();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let size = egui::vec2(320.0, 420.0);
    let mut shapes = Vec::new();
    let mut area: Option<egui::Rect> = None;
    for step in 0..60 {
        let events = match (step, area) {
            (1, Some(area)) => vec![egui::Event::PointerMoved(area.center())],
            (2, Some(_)) => super::wheel_at(area.unwrap().center(), -down),
            _ => Vec::new(),
        };
        let screen = egui::ViewportInfo {
            native_pixels_per_point: Some(density),
            ..Default::default()
        };
        let input = egui::RawInput {
            viewports: std::iter::once((egui::ViewportId::ROOT, screen)).collect(),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let scroll = speech(ui, bubble, 150.0, &texts, &icons).card_scroll;
            area = scroll.map(|scroll| scroll.area);
        });
        output.textures_delta.clear();
        assert_eq!(output.pixels_per_point, density);
        shapes = output.shapes;
    }
    let [width, height] = [size.x, size.y].map(|side| (side * density) as usize);
    let mut picture = Picture {
        shapes: shapes.clone(),
        density,
        width,
        pixels: vec![[255.0; 3]; width * height],
    };
    for ClippedPrimitive {
        clip_rect,
        primitive,
    } in ctx.tessellate(shapes, density)
    {
        if let Primitive::Mesh(mesh) = primitive {
            picture.mesh(clip_rect, &mesh);
        }
    }
    picture
}
