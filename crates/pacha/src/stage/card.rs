use std::ops::Range;
use std::sync::Arc;

use crate::texts::Texts;
use eframe::egui;
use eframe::egui::emath::GuiRounding;
use pacha_core::reader::{Line, RequestKind, Tone};

use super::bubble::{Bubble, Decision};
use super::panel::{CardScroll, Outcome};
use super::widgets::{INK, MUTED, PAPER, QUIT, SOFT, WIRED};

pub(super) const FOLDER_SIZE: f32 = 11.5;
pub(super) const CARD_CLOSED: usize = 3;
pub(super) const CARD_OPEN: usize = 8;
pub(super) const CARD_MOST: usize = 16;
pub(super) const CARD_EDGE_ROOM: f32 = 7.0;
pub(super) const CARD_FILL: egui::Color32 = egui::Color32::from_rgb(0xf4, 0xed, 0xe7);
pub(super) const CARD_EDGE: egui::Color32 = egui::Color32::from_rgb(0xe6, 0xda, 0xd1);

fn card_limit(open: bool, red: usize) -> usize {
    let (least, after) = if open {
        (CARD_OPEN, 8)
    } else {
        (CARD_CLOSED, 2)
    };
    least.max(red + after).min(CARD_MOST)
}

pub(super) fn card_view(rows: usize, open: bool, red: usize) -> (usize, bool) {
    let closed = card_limit(false, red);
    let more = rows > closed && closed < card_limit(true, red);
    (rows.min(card_limit(open, red)), more)
}

pub(super) fn card_scrolls(rows: usize, open: bool, red: usize) -> bool {
    rows > card_limit(open, red)
}

pub(super) fn red_lines(decision: &Decision, hidden: bool) -> usize {
    let can_run = matches!(decision.kind, RequestKind::Command | RequestKind::Other);
    if hidden || !can_run {
        return 0;
    }
    let is_red = |line: &&Line| line.tone == Tone::Removed;
    decision.lines.iter().take_while(is_red).count()
}

fn rows_of(galley: &egui::Galley, lines: usize) -> usize {
    let mut left = lines;
    let is_one = |row: &&egui::epaint::text::PlacedRow| {
        let one = left > 0;
        left -= usize::from(one && row.ends_with_newline);
        one
    };
    galley.rows.iter().take_while(is_one).count()
}

fn strip_of_the_text(
    galley: &egui::Galley,
    text: &Range<usize>,
    from: f32,
    inside: egui::Rect,
) -> Option<egui::Rect> {
    let top_of = |line| Some(from + galley.rows.get(rows_of(galley, line))?.pos.y);
    let sight = inside.y_range().shrink(CARD_EDGE_ROOM + 1.0);
    let start = top_of(text.start).filter(|start| *start < sight.max)?;
    let end = top_of(text.end).unwrap_or(f32::INFINITY);
    let top = if start < sight.min {
        inside.top()
    } else {
        start
    };
    let bottom = if end > sight.max {
        inside.bottom()
    } else {
        end
    };
    (end > sight.min).then(|| egui::Rect::from_x_y_ranges(inside.x_range(), top..=bottom))
}

pub(super) fn more_below(content: f32, top: f32, height: f32) -> bool {
    content - top - height > 1.0
}

const STEP_IN: f32 = 10.0;
const INNER_ROUND: u8 = 7;

pub(super) fn is_hidden(bubble: &Bubble, decision: &Decision) -> bool {
    decision.masked && !bubble.revealed
}

pub(super) fn card(
    ui: &mut egui::Ui,
    bubble: &Bubble,
    decision: &Decision,
    texts: &Texts,
    outcome: &mut Outcome,
) {
    let hidden = is_hidden(bubble, decision);
    let inner = ui.available_width() - 2.0 * 5.0 - 2.0;
    let red = red_lines(decision, hidden);
    let job = card_text(decision, hidden);
    let (galley, scrolls, red) = lay_out(ui, job, inner, bubble.open, red);
    let rows = galley.rows.len();
    let row = galley.size().y / rows.max(1) as f32;
    let (visible, long) = card_view(rows, bubble.open, red);
    let shown = egui::Frame::new()
        .fill(CARD_FILL)
        .stroke(egui::Stroke::new(1.0, CARD_EDGE))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(5, 0))
        .show(ui, |ui| {
            ui.set_width(inner);
            let behind = ui.painter().add(egui::Shape::Noop);
            let height = visible as f32 * row;
            (behind, show_text(ui, bubble.id, &galley, height, scrolls))
        });
    let (behind, text) = shown.inner;
    let inside = shown.response.rect.shrink(1.0);
    let written = decision.text_at.as_ref().filter(|_| !hidden);
    let strip = written.and_then(|lines| strip_of_the_text(&galley, lines, text.from, inside));
    if let Some(strip) = strip {
        let ground = egui::Shape::rect_filled(inside, INNER_ROUND, PAPER);
        ui.painter().with_clip_rect(strip).set(behind, ground);
    }
    if scrolls {
        outcome.card_scroll = Some(CardScroll {
            area: shown.response.rect,
            offset: text.offset,
            room: (text.content - text.height).max(0.0),
        });
    }
    let grounds = [inside.top(), inside.bottom()].map(|edge| {
        let light = strip.is_some_and(|strip| strip.y_range().contains(edge));
        if light { PAPER } else { CARD_FILL }
    });
    fade_the_edges(ui, &text, inside, grounds);
    if scrolls && more_below(text.content, text.top, text.height) {
        fade_the_end(ui, inside, grounds[1]);
    }
    let toggles = card_toggles(bubble, decision, texts, long && !hidden);
    if toggles.is_empty() {
        return;
    }
    show_toggles(ui, toggles, bubble, outcome);
}

fn card_text(decision: &Decision, hidden: bool) -> egui::text::LayoutJob {
    let font = egui::FontId::monospace(13.0);
    let mut job = egui::text::LayoutJob::default();
    let format = |color: egui::Color32| egui::TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    if hidden {
        job.append("•••••• ••• ••••••••", 0.0, format(SOFT));
    } else {
        for (index, line) in decision.lines.iter().enumerate() {
            let color = match line.tone {
                Tone::Plain => INK,
                Tone::Muted => MUTED,
                Tone::Removed => QUIT,
                Tone::Added => WIRED,
            };
            let text = if index + 1 < decision.lines.len() {
                format!("{}\n", line.text)
            } else {
                line.text.clone()
            };
            job.append(&text, 0.0, format(color));
        }
    }
    job
}

fn lay_out(
    ui: &egui::Ui,
    mut job: egui::text::LayoutJob,
    inner: f32,
    open: bool,
    red_lines: usize,
) -> (Arc<egui::Galley>, bool, usize) {
    job.wrap.max_width = inner - STEP_IN;
    job.wrap.break_anywhere = true;
    let mut galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job.clone()));
    let mut red = rows_of(&galley, red_lines);
    let scrolls = card_scrolls(galley.rows.len(), open, red);
    if scrolls {
        job.wrap.max_width = inner - STEP_IN - 12.0;
        galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
        red = rows_of(&galley, red_lines);
    }
    step_in(&mut galley);
    (galley, scrolls, red)
}

fn step_in(galley: &mut Arc<egui::Galley>) {
    let mut continued = false;
    for row in &mut Arc::make_mut(galley).rows {
        if continued {
            row.pos.x += STEP_IN;
        }
        continued = !row.ends_with_newline;
    }
}

fn mark_what_goes_on(painter: &egui::Painter, from: egui::Pos2, galley: &egui::Galley) {
    for pair in galley.rows.windows(2) {
        let [before, row] = pair else { continue };
        if before.ends_with_newline {
            continue;
        }
        let place = row.rect().translate(from.to_vec2());
        let line = egui::Rect::from_x_y_ranges(from.x - 4.0..=from.x - 2.0, place.y_range());
        if line.intersects(painter.clip_rect()) {
            painter.rect_filled(line, 0.0, SOFT);
        }
    }
}

pub(super) fn show_folder(ui: &mut egui::Ui, folder: &str) {
    let font = egui::FontId::proportional(FOLDER_SIZE);
    let width = ui.available_width() - STEP_IN;
    let mut job = egui::text::LayoutJob::simple(folder.to_owned(), font, MUTED, width);
    job.wrap.break_anywhere = true;
    let mut galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
    step_in(&mut galley);
    let label = ui.add(egui::Label::new(galley.clone()).selectable(false));
    mark_what_goes_on(ui.painter(), label.rect.min, &galley);
}

fn top_of_the_nearest_row(galley: &egui::Galley, offset: f32) -> f32 {
    let tops = galley.rows.iter().map(|row| row.pos.y);
    tops.min_by(|one, other| (one - offset).abs().total_cmp(&(other - offset).abs()))
        .unwrap_or_default()
}

struct ShownText {
    offset: f32,
    top: f32,
    from: f32,
    content: f32,
    height: f32,
    area: egui::Rect,
}

fn show_text(
    ui: &mut egui::Ui,
    id: u64,
    galley: &Arc<egui::Galley>,
    height: f32,
    scrolls: bool,
) -> ShownText {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
    ui.spacing_mut().scroll.fade.strength = 0.0;
    let place = ui.available_rect_before_wrap();
    let first_row = place.min + egui::vec2(0.0, CARD_EDGE_ROOM);
    let rows = egui::Rect::from_min_size(first_row, egui::vec2(place.width(), height));
    let rooms = egui::vec2(0.0, 2.0 * CARD_EDGE_ROOM);
    let first_row = first_row.round_to_pixels(ui.pixels_per_point());
    let area = egui::ScrollArea::vertical()
        .id_salt(("card", id))
        .max_height(height + rooms.y)
        .scroll_bar_rect(rows)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true])
        .scroll_source(if scrolls {
            egui::scroll_area::ScrollSource::ALL
        } else {
            egui::scroll_area::ScrollSource::NONE
        })
        .scroll_bar_visibility(if scrolls {
            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
        } else {
            egui::scroll_area::ScrollBarVisibility::AlwaysHidden
        })
        .show_viewport(ui, |ui, seen| {
            ui.allocate_exact_size(galley.size() + rooms, egui::Sense::hover());
            let top = top_of_the_nearest_row(galley, seen.top());
            let from = first_row - egui::vec2(0.0, top);
            let (margin, letters) = ui.clip_rect().split_left_right_at_x(from.x - 2.0);
            let painter = ui.painter();
            painter
                .with_clip_rect(letters)
                .galley(from, galley.clone(), INK);
            let margin = margin.shrink2(egui::vec2(0.0, CARD_EDGE_ROOM / 2.0));
            mark_what_goes_on(&painter.with_clip_rect(margin), from, galley);
            top
        });
    ShownText {
        offset: area.state.clamped_offset().y,
        top: area.inner,
        from: first_row.y - area.inner,
        content: area.content_size.y,
        height: area.inner_rect.height(),
        area: area.inner_rect,
    }
}

fn painter_on(ui: &egui::Ui, inside: egui::Rect, ground: egui::Color32) -> egui::Painter {
    let around = ui.clip_rect();
    let within = if ground == PAPER { inside } else { around };
    ui.painter().with_clip_rect(within)
}

fn fade_the_edges(
    ui: &egui::Ui,
    text: &ShownText,
    inside: egui::Rect,
    [above, below]: [egui::Color32; 2],
) {
    let egui::style::ScrollFadeStyle { strength, size } = egui::style::ScrollFadeStyle::default();
    let top = text.area.with_max_y(text.area.top() + size);
    let bottom = text.area.with_min_y(text.area.bottom() - size);
    let hidden_below = text.content - text.height - text.offset;
    for (hidden, edge, inwards, ground) in [
        (text.offset, top, egui::Direction::TopDown, above),
        (hidden_below, bottom, egui::Direction::BottomUp, below),
    ] {
        if hidden > 0.0 {
            let shade = ground.gamma_multiply((hidden / size).min(1.0) * strength);
            let shades = [shade, egui::Color32::TRANSPARENT];
            let fade = egui::Shape::gradient_rect(edge, inwards, shades);
            painter_on(ui, inside, ground).add(fade);
        }
    }
}

fn fade_the_end(ui: &egui::Ui, rect: egui::Rect, ground: egui::Color32) {
    let painter = painter_on(ui, rect, ground);
    for step in 0..6 {
        let top = rect.bottom() - 22.0 + step as f32 * 3.0;
        let band = egui::Rect::from_min_max(
            egui::pos2(rect.left(), top),
            egui::pos2(rect.right(), (top + 3.0).min(rect.bottom() - 6.0)),
        );
        painter.rect_filled(band, 0.0, ground.gamma_multiply(0.15 + 0.15 * step as f32));
    }
    let last = rect.with_min_y(rect.bottom() - 6.0);
    if ground == PAPER {
        let painter = painter.with_clip_rect(last);
        painter.rect_filled(rect, INNER_ROUND, ground);
    } else {
        let round = egui::CornerRadius {
            sw: INNER_ROUND,
            se: INNER_ROUND,
            ..Default::default()
        };
        painter.rect_filled(last, round, ground);
    }
    let (middle, low) = (rect.center().x, rect.bottom() - 2.0);
    let arrow = [(-5.0, -3.0), (0.0, 0.0), (5.0, -3.0)];
    painter.line(
        arrow.map(|(x, y)| egui::pos2(middle + x, low + y)).into(),
        egui::Stroke::new(1.5, MUTED),
    );
}

pub(super) fn say_what_is_missing(ui: &mut egui::Ui, decision: &Decision, texts: &Texts) {
    let note = texts.get(if decision.unread {
        "bubble.unread"
    } else {
        "bubble.cut"
    });
    ui.add(egui::Label::new(egui::RichText::new(note).size(11.5).italics().color(MUTED)).wrap());
}

fn card_toggles(
    bubble: &Bubble,
    decision: &Decision,
    texts: &Texts,
    long: bool,
) -> Vec<(String, bool)> {
    let mut toggles = Vec::new();
    if decision.masked {
        toggles.push((
            texts.get(if bubble.revealed {
                "bubble.hide"
            } else {
                "bubble.show"
            }),
            true,
        ));
    }
    if long {
        toggles.push((
            texts.get(if bubble.open {
                "bubble.less"
            } else {
                "bubble.more"
            }),
            false,
        ));
    }
    toggles
}

fn show_toggles(
    ui: &mut egui::Ui,
    toggles: Vec<(String, bool)>,
    bubble: &Bubble,
    outcome: &mut Outcome,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 18.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            for (label, reveal) in toggles {
                let response = ui.add(
                    egui::Button::new(egui::RichText::new(&label).size(12.0).color(MUTED))
                        .frame(false),
                );
                outcome.controls.push((label, response.rect));
                if response.clicked_by(egui::PointerButton::Primary) {
                    if reveal {
                        outcome.bubble_revealed = Some(!bubble.revealed);
                    } else {
                        outcome.bubble_open = Some(!bubble.open);
                    }
                }
            }
        },
    );
}
