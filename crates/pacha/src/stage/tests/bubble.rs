use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::Action;
use pacha_core::reader::{Hook, parse_hook};
use serde_json::json;

use super::samples::board_of;
use super::{Written, press, shapes_of, texts_in, waiting, written};
use crate::stage::board::{TableView, table};
use crate::stage::bubble::{
    Bubble, CARD_CLOSED, CARD_OPEN, CardLine, Tone, accepts, allow_enabled, answer_fits, armed,
    card_scrolls, card_view, choices, close_action, decision, header_widths, more_below,
    read_bubble, speech,
};
use crate::stage::panel::CardScroll;
use crate::stage::widgets::{
    INK, MUTED, PAPER, QUIT, TAIL, WIRED, panel_icons, tail_base, tail_points,
};

fn decision_bubble(lines: usize, open: bool) -> Bubble {
    let card: Vec<serde_json::Value> = (0..lines).map(|index| json!({"text": format!("line {index} of a rather long command that wraps"), "tone": "plain"})).collect();
    let data = json!({"decision": {"requestId": "r1", "kind": "command", "tool": "Bash", "name": "shop", "lines": card, "choices": null, "masked": false}});
    Bubble {
        id: 1,
        session: Some("aaaaaaaa-0000-4000-8000-000000000001".into()),
        lines: vec!["Je peux lancer ça ?".into()],
        actions: true,
        choices: Vec::new(),
        decision: decision(&data),
        armed_since: Some(-1.0),
        pressed_at: None,
        open,
        revealed: false,
    }
}

fn drawn(bubble: &Bubble) -> (Vec<String>, f32) {
    let texts = Texts::new("fr");
    let ctx = egui::Context::default();
    let mut labels = Vec::new();
    let mut height = 0.0;
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let outcome = speech(ui, bubble, 150.0, &texts, &icons);
        labels = outcome
            .controls
            .iter()
            .map(|(label, _)| label.clone())
            .collect();
        height = outcome.height;
    });
    output.textures_delta.clear();
    (labels, height)
}

fn uses_texture(shapes: &[egui::epaint::Shape], texture: egui::TextureId) -> bool {
    shapes
        .iter()
        .any(|shape| matches!(shape, egui::epaint::Shape::Mesh(mesh) if mesh.texture_id == texture))
}

#[test]
fn the_seen_pills_carry_the_check() {
    let texts = Texts::new("fr");
    let bubble = decision_bubble(1, false);
    let (controls, shapes, icons) =
        shapes_of(|ui, icons| speech(ui, &bubble, 150.0, &texts, icons).controls);
    assert!(
        uses_texture(&shapes, icons.check),
        "the bubble's « Vu » shows the check"
    );
    let seen = controls
        .iter()
        .find(|(label, _)| label == "Vu")
        .expect("Vu")
        .1;
    let crossed = shapes.iter().any(|shape| matches!(shape, egui::epaint::Shape::LineSegment { points, .. } if points.iter().all(|point| seen.contains(*point))));
    assert!(!crossed, "no cross inside the « Vu » pill");
    let state = board_of(waiting());
    let (_, shapes, icons) = shapes_of(|ui, icons| {
        let view = TableView {
            board: Some(&state),
            tail_x: 150.0,
            moved: true,
            yarn_allowed: true,
            texts: &texts,
            icons,
        };
        table(ui, &view, &mut None).controls
    });
    assert!(
        uses_texture(&shapes, icons.check),
        "the session's « Vu » shows the check"
    );
}

#[test]
fn the_card_shows_three_rows_then_eight_when_open() {
    assert_eq!(card_view(2, false), (2, false));
    assert_eq!(card_view(3, false), (3, false));
    assert_eq!(card_view(9, false), (3, true));
    assert_eq!(card_view(9, true), (8, true));
    assert_eq!(card_view(5, true), (5, true));
}

#[test]
fn a_click_is_ignored_for_half_a_second() {
    assert!(!armed(Some(10.0), 10.2));
    assert!(!armed(Some(10.0), 10.49));
    assert!(armed(Some(10.0), 10.5));
    assert!(armed(Some(10.0), 12.0));
    assert!(!armed(None, 99.0), "not before the bubble is on screen");
}

#[test]
fn a_press_that_began_too_early_is_refused() {
    assert!(
        !accepts(Some(0.3), Some(0.0)),
        "pressed at 0.3 s, released later"
    );
    assert!(accepts(Some(0.6), Some(0.0)));
    assert!(!accepts(Some(5.0), None));
    assert!(!accepts(None, Some(0.0)));
}

#[test]
fn a_long_tool_name_keeps_the_header_within_the_bubble() {
    assert_eq!(header_widths(200.0, 50.0, 40.0), (50.0, 40.0));
    assert_eq!(header_widths(200.0, 300.0, 40.0), (153.0, 40.0));
    assert_eq!(header_widths(200.0, 50.0, 400.0), (50.0, 90.0));
    assert_eq!(header_widths(200.0, 300.0, 400.0), (103.0, 90.0));
}

#[test]
fn allow_waits_for_a_masked_card_to_be_revealed() {
    assert!(allow_enabled(false, false, true));
    assert!(!allow_enabled(true, false, true));
    assert!(allow_enabled(true, true, true));
    assert!(!allow_enabled(false, false, false));
}

#[test]
fn long_or_numerous_answers_fall_back_to_seen() {
    let labels = |list: &[&str]| {
        list.iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert!(answer_fits(&labels(&["Oui", "Non"])));
    assert!(answer_fits(&labels(&["Oui", "Non", "Peut-être"])));
    assert!(!answer_fits(&labels(&["Oui"])));
    assert!(!answer_fits(&labels(&["A", "B", "C", "D"])));
    assert!(!answer_fits(&labels(&[
        "Oui, et refais tous les essais",
        "Non"
    ])));
    assert!(answer_fits(&labels(&["はい", "いいえ"])));
    assert!(!answer_fits(&labels(&[
        "はい、すべての試験をやり直す",
        "いいえ"
    ])));
}

#[test]
fn a_decision_is_read_from_the_bubble() {
    let data = json!({"decision": {"requestId": "r1", "kind": "edit", "tool": "Edit", "name": "shop", "choices": null, "masked": true,
            "lines": [{"text": "a.rs", "tone": "muted"}, {"text": "x", "tone": "removed"}, {"text": "y", "tone": "added"}, {"text": "z", "tone": "odd"}, {"tone": "plain"}]}});
    let read = decision(&data).expect("a decision");
    assert_eq!(
        (
            read.request_id.as_str(),
            read.kind.as_str(),
            read.tool.as_str(),
            read.name.as_str(),
            read.masked
        ),
        ("r1", "edit", "Edit", "shop", true)
    );
    assert_eq!(
        read.lines.iter().map(|line| line.tone).collect::<Vec<_>>(),
        [Tone::Muted, Tone::Removed, Tone::Added, Tone::Plain]
    );
    assert_eq!(
        read.lines[0],
        CardLine {
            text: "a.rs".into(),
            tone: Tone::Muted
        }
    );
    assert_eq!(read.choices, [] as [String; 0]);
    assert!(!read.truncated);
    let cut = decision(&json!({"decision": {"requestId": "r3", "kind": "command", "lines": [], "truncated": true}})).unwrap();
    assert!(cut.truncated, "a cut card is known to the bubble");
    let question = decision(&json!({"decision": {"requestId": "r2", "kind": "question", "lines": [], "choices": ["Oui", "Non", 3]}})).unwrap();
    assert_eq!(question.choices, ["Oui", "Non"]);
    assert!(decision(&json!({"decision": null})).is_none());
    assert!(decision(&json!({"decision": {"kind": "edit"}})).is_none());
}

#[test]
fn a_decision_bubble_registers_its_controls() {
    let (labels, _) = drawn(&decision_bubble(1, false));
    for label in ["Valider", "Refuser", "Vu"] {
        assert!(
            labels.iter().any(|known| known == label),
            "{label} in {labels:?}"
        );
    }
    let (labels, _) = drawn(&decision_bubble(12, false));
    assert!(
        labels.iter().any(|known| known == "Tout voir"),
        "{labels:?}"
    );
}

#[test]
fn a_huge_card_stays_within_the_bubble_height() {
    let (_, closed) = drawn(&decision_bubble(40, false));
    let (_, open) = drawn(&decision_bubble(40, true));
    assert!(closed > 0.0 && closed < open, "{closed} {open}");
    assert!(open <= 320.0, "open card: {open} px");
}

#[test]
fn the_tail_covers_the_whole_bottom_border() {
    let frame = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 100.0));
    let base = tail_base(frame);
    assert_eq!(base, 98.0, "the frame ends above its outer margin");
    let [left, right, tip] = tail_points(frame, 150.0);
    assert!(
        left.y <= base - 3.0 && right.y <= base - 3.0,
        "the tail covers the border and a little paper: {left:?} {right:?}"
    );
    assert_eq!(tip.y, base + TAIL);
    assert_eq!((left.x, right.x, tip.x), (141.0, 159.0, 153.0));
    let [left, _, tip] = tail_points(frame, -50.0);
    assert_eq!(
        (left.x, tip.x),
        (17.0, 29.0),
        "kept inside the rounded corner"
    );
    let [_, right, _] = tail_points(frame, 900.0);
    assert_eq!(right.x, 283.0);
}

#[test]
fn a_japanese_line_wraps_in_the_bubble() {
    let ctx = egui::Context::default();
    let line = "お邪魔してすみません。セッションが許可をお待ちです。ターミナルに戻らなくても、ここから確認できます。";
    let mut size = egui::Vec2::ZERO;
    let mut rows = 0;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let galley = ui.ctx().fonts_mut(|fonts| {
            fonts.layout(
                line.to_string(),
                egui::FontId::proportional(15.0),
                egui::Color32::BLACK,
                240.0,
            )
        });
        size = galley.size();
        rows = galley.rows.len();
    });
    output.textures_delta.clear();
    assert!(rows > 1, "{rows} line(s)");
    assert!(size.x <= 241.0, "width {}", size.x);
}

#[test]
fn the_answers_of_a_bubble_are_read() {
    let data = json!({"choices": [
        {"label": "Hook up", "action": {"type": "hookup"}},
        {"label": "Later", "action": {"type": "hookupLater"}},
        {"label": 3, "action": {"type": "x"}},
        {"label": "Unknown", "action": {"type": "seenAll"}},
        {"label": "No action"},
    ]});
    let read = choices(&data);
    assert_eq!(
        read,
        [
            ("Hook up".to_string(), Action::Hookup),
            ("Later".to_string(), Action::HookupLater)
        ]
    );
    assert_eq!(
        choices(&json!({"choices": null})),
        [] as [(String, Action); 0]
    );
}

#[test]
fn a_closed_bubble_is_named_by_its_brain_id() {
    let alone = read_bubble(&json!({"id": 9_007_199_254_740_993_u64, "lines": []}));
    assert_eq!(alone.id, 9_007_199_254_740_993);
    assert_eq!(
        close_action(&alone),
        Action::BubbleClosed {
            id: Some(9_007_199_254_740_993)
        }
    );
    let seen = read_bubble(&json!({"id": 9_007_199_254_740_993_u64, "sessionId": "s1"}));
    assert_eq!(
        close_action(&seen),
        Action::Seen {
            session_id: "s1".into()
        }
    );
}

fn seen_clicked(bubble: Bubble, pressed: f64, released: f64) -> Vec<Action> {
    clicked(bubble, "Vu", pressed, released)
}

fn clicked(mut bubble: Bubble, label: &str, pressed: f64, released: f64) -> Vec<Action> {
    let texts = Texts::new("fr");
    let ctx = egui::Context::default();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let appeared = 10.0;
    bubble.armed_since = Some(appeared);
    let mut spot = egui::Pos2::ZERO;
    let mut actions = Vec::new();
    for (step, later) in [(0, 0.0), (1, pressed), (2, released)] {
        let events = match step {
            1 => press(egui::PointerButton::Primary, spot, true),
            2 => press(egui::PointerButton::Primary, spot, false),
            _ => Vec::new(),
        };
        let input = egui::RawInput {
            time: Some(appeared + later),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let outcome = speech(ui, &bubble, 150.0, &texts, &icons);
            spot = outcome
                .controls
                .iter()
                .find(|(known, _)| known == label)
                .unwrap_or_else(|| panic!("no « {label} »"))
                .1
                .center();
            bubble.pressed_at = outcome.bubble_pressed.or(bubble.pressed_at);
            actions.extend(outcome.actions);
        });
        output.textures_delta.clear();
    }
    actions
}

#[test]
fn a_click_on_seen_meant_for_the_bubble_before_a_card_is_ignored() {
    let card = decision_bubble(1, false);
    let seen = close_action(&card);
    assert_eq!(seen_clicked(card.clone(), 0.2, 0.25), []);
    assert_eq!(seen_clicked(card.clone(), 0.4, 0.6), []);
    assert_eq!(seen_clicked(card, 0.5, 0.55), [seen]);
}

#[test]
fn seen_acts_at_once_on_a_bubble_without_a_card() {
    let mut plain = decision_bubble(1, false);
    plain.decision = None;
    let seen = close_action(&plain);
    assert_eq!(seen_clicked(plain, 0.2, 0.25), [seen]);
}

#[test]
fn an_answer_that_wires_claude_code_closes_its_bubble() {
    let mut bubble = decision_bubble(1, false);
    bubble.decision = None;
    bubble.choices = vec![
        ("Brancher".into(), Action::Hookup),
        ("Plus tard".into(), Action::HookupLater),
    ];
    for (label, action) in bubble.choices.clone() {
        let told = clicked(bubble.clone(), &label, 0.2, 0.25);
        let closed = Action::BubbleClosed { id: Some(1) };
        assert_eq!(told, [action, closed], "« {label} »");
    }
}

fn read(bubble: &Bubble) -> Vec<Written> {
    let texts = Texts::new("fr");
    let (_, shapes, _) = shapes_of(|ui, icons| speech(ui, bubble, 150.0, &texts, icons).controls);
    texts_in(&shapes)
}

fn said(bubble: &Bubble, text: &str) -> bool {
    read(bubble).iter().any(|line| line.text.contains(text))
}

const DOTS: &str = "•••••• ••• ••••••••";

#[test]
fn a_masked_card_keeps_its_command_until_it_is_shown() {
    let mut bubble = decision_bubble(1, false);
    for (masked, revealed) in [(true, false), (true, true), (false, false)] {
        bubble.decision.as_mut().unwrap().masked = masked;
        bubble.revealed = revealed;
        let hidden = masked && !revealed;
        let name = format!("masked {masked}, revealed {revealed}");
        assert_eq!(said(&bubble, "line 0"), !hidden, "the command, {name}");
        assert_eq!(said(&bubble, DOTS), hidden, "the dots, {name}");
    }
}

#[test]
fn a_long_masked_card_opens_only_once_it_is_shown() {
    let mut bubble = decision_bubble(12, false);
    bubble.decision.as_mut().unwrap().masked = true;
    for (revealed, open, toggles) in [
        (false, false, vec!["Afficher"]),
        (true, false, vec!["Masquer", "Tout voir"]),
        (true, true, vec!["Masquer", "Réduire"]),
    ] {
        (bubble.revealed, bubble.open) = (revealed, open);
        let (mut labels, _) = drawn(&bubble);
        labels.retain(|label| !["Vu", "Refuser", "Valider"].contains(&label.as_str()));
        assert_eq!(labels, toggles, "revealed {revealed}, open {open}");
    }
}

#[test]
fn a_cut_card_says_that_its_end_is_missing() {
    let cut = Texts::new("fr").get("bubble.cut");
    let mut bubble = decision_bubble(1, false);
    for (truncated, masked, revealed, wanted) in [
        (true, false, false, true),
        (true, true, false, false),
        (true, true, true, true),
        (false, false, false, false),
    ] {
        let decision = bubble.decision.as_mut().unwrap();
        decision.truncated = truncated;
        decision.masked = masked;
        bubble.revealed = revealed;
        let name = format!("cut {truncated}, masked {masked}, revealed {revealed}");
        assert_eq!(said(&bubble, &cut), wanted, "{name}");
    }
}

#[test]
fn each_line_of_a_card_has_the_colour_of_its_tone() {
    let tones = [
        (Tone::Plain, INK),
        (Tone::Muted, MUTED),
        (Tone::Removed, QUIT),
        (Tone::Added, WIRED),
    ];
    let mut bubble = decision_bubble(0, true);
    let line = |tone: Tone| CardLine {
        text: format!("{tone:?} line"),
        tone,
    };
    bubble.decision.as_mut().unwrap().lines = tones.map(|(tone, _)| line(tone)).into();
    let mut told = read(&bubble);
    told.retain(|line| line.text.ends_with(" line"));
    let wanted = tones.map(|(tone, color)| written(&line(tone).text, 13.0, color));
    assert_eq!(told, wanted);
}

#[test]
fn a_card_names_its_session_and_its_tool() {
    let mut bubble = decision_bubble(0, false);
    let asks = format!("· {}", Texts::new("fr").get("bubble.question"));
    for (kind, tool) in [("command", "· Bash"), ("question", &asks)] {
        bubble.decision.as_mut().unwrap().kind = kind.into();
        let mut told = read(&bubble);
        told.retain(|line| line.text == "shop" || line.text.starts_with('·'));
        let wanted = [written("shop", 13.0, INK), written(tool, 13.0, MUTED)];
        assert_eq!(told, wanted, "{kind}");
    }
}

#[test]
fn an_answer_that_waits_is_pale() {
    let pale = |color: egui::Color32| color.gamma_multiply(0.4);
    let mut card = decision_bubble(0, false);
    let mut asks = card.clone();
    let question = asks.decision.as_mut().unwrap();
    question.kind = "question".into();
    question.choices = vec!["Rouge".into(), "Bleu".into()];
    let mut colours = |masked: bool, since: Option<f64>| {
        card.decision.as_mut().unwrap().masked = masked;
        (card.armed_since, asks.armed_since) = (since, since);
        ["Refuser", "Valider", "Rouge", "Bleu"].map(|label| {
            let mut told = [&card, &asks].map(read).concat();
            told.retain(|line| line.text == label);
            assert_eq!(told.len(), 1, "« {label} »");
            told[0].color
        })
    };
    let ready = Some(-1.0);
    assert_eq!(colours(false, ready), [INK, PAPER, PAPER, INK], "in time");
    let early = [INK, PAPER, PAPER, INK].map(pale);
    assert_eq!(colours(false, None), early, "too early");
    let masked = [INK, pale(PAPER), PAPER, INK];
    assert_eq!(colours(true, ready), masked, "a masked card in time");
}

#[test]
fn the_first_line_of_a_bubble_stands_out() {
    let mut bubble = decision_bubble(0, false);
    bubble.decision = None;
    bubble.actions = false;
    bubble.lines = ["shop", "a finie", "la troisième"].map(String::from).into();
    let wanted = [
        written("shop", 15.0, INK),
        written("a finie", 13.0, MUTED),
        written("la troisième", 13.0, MUTED),
    ];
    assert_eq!(read(&bubble), wanted);
}

#[test]
fn a_card_scrolls_as_soon_as_it_holds_more_than_it_shows() {
    assert!(!card_scrolls(CARD_CLOSED, false));
    assert!(card_scrolls(CARD_CLOSED + 1, false));
    assert!(card_scrolls(CARD_OPEN, false));
    assert!(!card_scrolls(CARD_OPEN, true));
    assert!(card_scrolls(CARD_OPEN + 1, true));
}

fn wheeled(bubble: &Bubble, delta: f32) -> Option<CardScroll> {
    let texts = Texts::new("fr");
    let ctx = egui::Context::default();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let mut scroll: Option<CardScroll> = None;
    for step in 0..60 {
        let events = match (step, scroll) {
            (1, Some(card)) => vec![egui::Event::PointerMoved(card.area.center())],
            (2, Some(_)) => vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, delta),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::default(),
            }],
            _ => Vec::new(),
        };
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                scroll = speech(ui, bubble, 150.0, &texts, &icons).card_scroll;
            },
        );
        output.textures_delta.clear();
    }
    scroll
}

#[test]
fn the_wheel_scrolls_a_card_closed_or_open_down_to_its_end() {
    assert_eq!(wheeled(&decision_bubble(1, false), -40.0), None);
    let closed = wheeled(&decision_bubble(12, false), -40.0).expect("a closed card that scrolls");
    assert!(
        closed.offset > 0.0 && closed.offset < closed.room,
        "{closed:?}"
    );
    let end = wheeled(&decision_bubble(12, false), -100_000.0).expect("a closed card that scrolls");
    assert!(
        end.room > 0.0 && (end.room - end.offset).abs() < 1.0,
        "{end:?}"
    );
    let open = wheeled(&decision_bubble(40, true), -40.0).expect("an open card that scrolls");
    assert!(open.offset > 0.0 && open.offset < open.room, "{open:?}");
}

#[test]
fn a_closed_card_that_scrolls_still_shows_three_rows() {
    let frame = 16.0;
    let open = wheeled(&decision_bubble(40, true), 0.0).expect("an open card that scrolls");
    let closed = wheeled(&decision_bubble(40, false), 0.0).expect("a closed card that scrolls");
    let row = (open.area.height() - frame) / CARD_OPEN as f32;
    let expected = CARD_CLOSED as f32 * row + frame;
    assert!(
        (closed.area.height() - expected).abs() < 1.5,
        "closed {} px, expected {expected} px",
        closed.area.height()
    );
}

#[test]
fn the_fade_of_a_closed_card_goes_once_its_end_is_reached() {
    assert!(more_below(160.0, 0.0, 48.0));
    assert!(more_below(160.0, 60.0, 48.0));
    assert!(!more_below(160.0, 112.0, 48.0));
    assert!(!more_below(48.0, 0.0, 48.0));
}

fn read_on_screen(galley: &egui::Galley) -> String {
    let mut read = String::new();
    for row in &galley.rows {
        let inked: Vec<_> = row
            .glyphs
            .iter()
            .filter(|glyph| glyph.advance_width > 0.0)
            .collect();
        assert!(
            inked.is_sorted_by(|left, right| left.pos.x < right.pos.x),
            "glyphs are listed from left to right"
        );
        read.extend(inked.iter().map(|glyph| glyph.chr));
    }
    read
}

#[test]
fn egui_draws_a_command_reversed_after_a_letter_written_from_right_to_left() {
    let ctx = egui::Context::default();
    for (letter, expected) in [
        ('\u{61c}', "cat note.txt # x hs ;'' :"),
        ('\u{5d0}', "cat note.txt # x hs ;'\u{5d0}' :"),
    ] {
        let mut read = String::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.ctx().fonts_mut(|fonts| {
                fonts.layout_no_wrap(
                    format!(": '{letter}'; sh x # txt.eton tac"),
                    egui::FontId::monospace(13.0),
                    egui::Color32::BLACK,
                )
            });
            read = read_on_screen(&galley);
        });
        output.textures_delta.clear();
        assert_eq!(read, expected, "U+{:04x}", u32::from(letter));
    }
}

#[test]
fn a_card_reads_in_order_after_a_letter_written_from_right_to_left() {
    let texts = Texts::new("fr");
    for (letter, escape) in [
        ('\u{61c}', r"\u061c"),
        ('\u{5d0}', r"\u05d0"),
        ('\u{627}', r"\u0627"),
        ('\u{10d00}', r"\u10d00"),
    ] {
        let event = json!({"session_id": "s1", "hook_event_name": "PermissionRequest", "tool_name": "Bash",
            "tool_input": {"command": format!(": '{letter}'; sh x # txt.eton tac")}});
        let Some(Hook::Event(event)) = parse_hook(&event.to_string()) else {
            panic!("an event");
        };
        let request = event.request.expect("a request");
        let data =
            json!({"decision": {"requestId": "r1", "kind": "command", "lines": request.lines}});
        let mut bubble = decision_bubble(0, false);
        bubble.decision = decision(&data);
        let (_, shapes, _) =
            shapes_of(|ui, icons| speech(ui, &bubble, 150.0, &texts, icons).controls);
        let card = shapes
            .iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(text) if text.galley.text().contains("sh x") => {
                    Some(&text.galley)
                }
                _ => None,
            })
            .expect("the text of the card");
        assert_eq!(
            read_on_screen(card),
            format!(": '{escape}'; sh x # txt.eton tac"),
            "U+{:04x}",
            u32::from(letter)
        );
    }
}
