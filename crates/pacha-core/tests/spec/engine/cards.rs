use super::answers::confirmed;
use super::{
    A, T0, advance, bubbles, command, discreet, hook, new_engine, question, record, replies,
    session, settings, shown_at,
};
use crate::reader::line;
use pacha_core::engine::{
    Action, Bubble, DecisionCard, Effect, Engine, ReplyBody, Verdict, folder_has_only_the_cut_mark,
};
use pacha_core::reader::{
    Hook, HookEvent, Line, RegistryEntry, Request, RequestKind, Tone, parse_hook,
};
use pacha_core::time::Millis;
use serde_json::{Value, json};

fn request(kind: RequestKind, lines: Vec<Line>) -> Request {
    Request {
        kind,
        lines,
        questions: Vec::new(),
        truncated: false,
        fields_at: None,
    }
}

fn card(kind: RequestKind, tool: &str, lines: Vec<Line>) -> DecisionCard {
    let runs_somewhere = matches!(kind, RequestKind::Command | RequestKind::Other);
    DecisionCard {
        request_id: "r1".into(),
        kind,
        tool: tool.to_owned(),
        name: "test".to_owned(),
        folder: runs_somewhere.then(|| "/home/x/Dev/test".to_owned()),
        lines,
        choices: None,
        masked: false,
        truncated: false,
        fields_at: None,
    }
}

fn asking(request: Request, tool: &str, detail: &str) -> HookEvent {
    HookEvent {
        tool: Some(tool.to_owned()),
        tool_detail: detail.to_owned(),
        request_id: Some("r1".into()),
        request: Some(request),
        ..hook(A, "PermissionRequest")
    }
}

fn ask(engine: &mut Engine, request: Request, tool: &str, detail: &str) -> Vec<Bubble> {
    engine.hook_event(&asking(request, tool, detail), T0);
    bubbles(&advance(engine, shown_at()))
}

fn asked_from(cwd: Option<&str>, request: Request) -> HookEvent {
    HookEvent {
        cwd: cwd.map(str::to_owned),
        ..asking(request, "Tool", "x")
    }
}

fn shown_card(engine: &mut Engine) -> Option<DecisionCard> {
    let shown = bubbles(&advance(engine, shown_at()));
    shown.into_iter().next()?.decision
}

fn decide(engine: &mut Engine, value: Verdict, at: Millis) {
    let action = Action::Decide {
        request_id: "r1".into(),
        value,
    };
    engine.action(&action, at);
}

fn answer(engine: &mut Engine, label: &str, at: Millis) {
    let action = Action::Answer {
        request_id: "r1".into(),
        label: label.to_owned(),
    };
    engine.action(&action, at);
}

fn reply(body: ReplyBody) -> Effect {
    Effect::Reply {
        request_id: "r1".into(),
        body,
    }
}

pub(super) fn request_end(session_id: &str, request_id: Option<&str>) -> HookEvent {
    HookEvent {
        request_id: request_id.map(Into::into),
        ..hook(session_id, "RequestEnd")
    }
}

#[test]
fn an_edit_request_shows_the_edit_card() {
    let lines = vec![line("- old", Tone::Removed), line("+ new", Tone::Added)];
    let edit = request(RequestKind::Edit, lines.clone());
    let shown = ask(&mut new_engine(json!({})), edit, "Edit", "src/main.rs");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].lines, ["Je peux modifier ce fichier ?"]);
    assert_eq!(
        shown[0].decision,
        Some(card(RequestKind::Edit, "Edit", lines))
    );
}

#[test]
fn a_write_request_shows_the_write_card() {
    let lines = vec![line("hello", Tone::Added)];
    let write = request(RequestKind::Write, lines.clone());
    let shown = ask(&mut new_engine(json!({})), write, "Write", "notes.txt");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].lines, ["Je peux écrire ce fichier ?"]);
    assert_eq!(
        shown[0].decision,
        Some(card(RequestKind::Write, "Write", lines))
    );
}

#[test]
fn another_tool_request_shows_the_generic_card() {
    let lines = vec![line("https://example.com", Tone::Plain)];
    let other = request(RequestKind::Other, lines.clone());
    let shown = ask(
        &mut new_engine(json!({})),
        other,
        "WebFetch",
        "https://example.com",
    );
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].lines, ["Je peux utiliser WebFetch ?"]);
    assert_eq!(
        shown[0].decision,
        Some(card(RequestKind::Other, "WebFetch", lines))
    );
}

#[test]
fn a_click_on_the_card_of_any_tool_is_answered() {
    for kind in [
        RequestKind::Command,
        RequestKind::Edit,
        RequestKind::Write,
        RequestKind::Other,
    ] {
        for (value, body) in [
            (Verdict::Allow, ReplyBody::Allow),
            (Verdict::Deny, ReplyBody::Deny),
        ] {
            let mut engine = new_engine(json!({}));
            ask(&mut engine, request(kind, Vec::new()), "Tool", "x");
            decide(&mut engine, value, shown_at() + Millis(1000));
            let replied = replies(&engine.drain_effects());
            assert_eq!(replied, [reply(body)], "{kind:?} {value:?}");
        }
    }
}

#[test]
fn allow_or_deny_on_a_question_is_refused() {
    let mut engine = new_engine(json!({}));
    let shown = ask(&mut engine, question(), "AskUserQuestion", "");
    assert!(shown[0].decision.is_some());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(1000));
    decide(&mut engine, Verdict::Deny, shown_at() + Millis(2000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    answer(&mut engine, "Oui", shown_at() + Millis(3000));
    let answered = ReplyBody::Answer {
        label: "Oui".to_owned(),
    };
    assert_eq!(replies(&engine.drain_effects()), [reply(answered)]);
}

#[test]
fn allow_or_deny_on_a_plan_is_refused() {
    let plan = request(RequestKind::Plan, Vec::new());
    let mut engine = new_engine(json!({}));
    let shown = ask(&mut engine, plan, "ExitPlanMode", "");
    assert_eq!(shown[0].decision, None);
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(1000));
    decide(&mut engine, Verdict::Deny, shown_at() + Millis(2000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    engine.hook_event(&request_end(A, Some("r1")), shown_at() + Millis(3000));
    assert_eq!(
        engine.drain_effects(),
        [Effect::HideBubble { id: shown[0].id }]
    );
}

#[test]
fn an_answer_outside_a_question_is_refused() {
    let carried = Request {
        questions: question().questions,
        ..command()
    };
    let mut engine = new_engine(json!({}));
    ask(&mut engine, carried, "Bash", "git push");
    answer(&mut engine, "Oui", shown_at() + Millis(1000));
    answer(&mut engine, "git push", shown_at() + Millis(1500));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(2000));
    assert_eq!(replies(&engine.drain_effects()), [reply(ReplyBody::Allow)]);
}

#[test]
fn turning_discreet_off_during_a_card_shows_it_in_full() {
    let gap = settings(json!({})).gap_ms;
    let mut engine = new_engine(json!({}));
    engine.set_environment(&discreet(true), T0);
    let first = ask(&mut engine, command(), "Bash", "git push");
    assert!(first[0].decision.as_ref().unwrap().masked);
    engine.set_environment(&discreet(false), shown_at() + Millis(1000));
    assert_eq!(
        engine.drain_effects(),
        [Effect::HideBubble { id: first[0].id }]
    );
    let again = bubbles(&advance(&mut engine, shown_at() + Millis(1000) + gap));
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].lines, ["Je peux lancer ça ?"]);
    let lines = vec![line("git push", Tone::Plain)];
    assert_eq!(
        again[0].decision,
        Some(card(RequestKind::Command, "Bash", lines))
    );
}

#[test]
fn a_request_end_with_another_id_changes_nothing() {
    let mut engine = new_engine(json!({}));
    ask(&mut engine, command(), "Bash", "git push");
    engine.hook_event(&request_end(A, Some("zz")), shown_at() + Millis(1000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(2000));
    assert_eq!(replies(&engine.drain_effects()), [reply(ReplyBody::Allow)]);
}

#[test]
fn a_request_end_without_an_id_changes_nothing() {
    let mut engine = new_engine(json!({}));
    ask(&mut engine, command(), "Bash", "git push");
    engine.hook_event(&request_end(A, None), shown_at() + Millis(1000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(2000));
    assert_eq!(replies(&engine.drain_effects()), [reply(ReplyBody::Allow)]);
}

#[test]
fn the_core_knows_its_own_mark_in_a_folder() {
    let many = |text: &str, count: usize| text.repeat(count);
    for (cwd, cut) in [
        (format!("/{}", many("a", 95)), false),
        (format!("/{}", many("a", 96)), true),
        (format!("/{}", many("a", 5_000)), true),
        (format!("/{}🐱bb🐱{}", many("a", 46), many("c", 46)), true),
        (
            format!("/{}✅\u{fe0f}{}", many("a", 60), many("c", 46)),
            true,
        ),
        (
            format!("/{}🏔\u{fe0f}{}", many("a", 60), many("c", 45)),
            true,
        ),
        (format!("/{}\u{202e}{}", many("a", 44), many("c", 47)), true),
        ("/home/x/shop…/build".to_owned(), false),
        (format!("/home/x/shop…{}…/build", many("漢", 60)), false),
        (format!("/home/x/shop…{}", many("漢", 80)), false),
        (format!("{}…/build", many("漢", 80)), false),
        (format!("/shop…{}", many("a", 45)), false),
        (format!("/{}…/build", many("a", 46)), false),
        (format!("/{}…{}…b", many("a", 46), many("b", 44)), false),
        (format!("/{}…{}", many("a", 46), many("b", 60)), false),
        (format!("/shop…{}", many("b", 200)), false),
    ] {
        let mut engine = new_engine(json!({}));
        let asked = asked_from(Some(&cwd), request(RequestKind::Command, Vec::new()));
        engine.hook_event(&asked, T0);
        let shown = shown_card(&mut engine).unwrap().folder.unwrap();
        assert_eq!(folder_has_only_the_cut_mark(&shown), cut, "{shown}");
    }
}

#[test]
fn a_card_says_in_which_folder_its_command_runs() {
    let many = |text: &str, count: usize| text.repeat(count);
    let (starts, ends) = (many("a", 47), many("c", 47));
    let clone = "/home/x/Dev/clone/";
    let blank = "‹U+0020›";
    let folders = [
        ("/home/x/Dev/shop".to_owned(), "/home/x/Dev/shop".to_owned()),
        (
            format!("{clone}{}/home/x/Dev/shop", many(" ", 31)),
            format!(
                "{clone}{}‹U+002…U+0020›{}/home/x/Dev/shop",
                many(blank, 3),
                many(blank, 3)
            ),
        ),
        (
            format!("/home/x/Dev/evil{}", many(" ", 50)),
            format!(
                "/home/x/Dev/evil{}…U+0020›{}",
                many(blank, 4),
                many(blank, 5)
            ),
        ),
        (
            "/home/x/Dev/shop-prod/services/api/deploy/kubernetes/overlays/europe".to_owned(),
            "/home/x/Dev/shop-prod/services/api/deploy/kubernetes/overlays/europe".to_owned(),
        ),
        (
            "/home/x/Dev/shop-test/services/api/deploy/kubernetes/overlays/europe".to_owned(),
            "/home/x/Dev/shop-test/services/api/deploy/kubernetes/overlays/europe".to_owned(),
        ),
        (format!("/{starts}b{ends}"), format!("/{starts}b{ends}")),
        (format!("/{starts}bb{ends}"), format!("/{starts}…{ends}")),
        (
            format!("/{}🐱bb🐱{}", many("a", 46), many("c", 46)),
            format!("/{}…{}", many("a", 46), many("c", 46)),
        ),
        (
            format!("/{}\u{202e}{ends}", many("a", 44)),
            format!("/{}‹U+…{ends}", many("a", 44)),
        ),
        (
            "/a\n/\u{feff}b".to_owned(),
            "/a‹U+000A›/‹U+FEFF›b".to_owned(),
        ),
        ("/a: b".to_owned(), "/a‹U+003A› b".to_owned()),
        ("/a  b".to_owned(), "/a  b".to_owned()),
        ("/shop ".to_owned(), "/shop‹U+0020›".to_owned()),
        ("/shop\u{a0}".to_owned(), "/shop‹U+00A0›".to_owned()),
        ("/shop\u{3000}".to_owned(), "/shop‹U+3000›".to_owned()),
        (r"C:\x \y".to_owned(), r"C:\x‹U+0020›\y".to_owned()),
    ];
    let folders = folders
        .into_iter()
        .map(|(cwd, shown)| (Some(cwd), Some(shown)))
        .chain([(Some(String::new()), None), (None, None)]);
    let folder = |cwd: Option<&str>, request: Request| {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&asked_from(cwd, request), T0);
        shown_card(&mut engine).unwrap().folder
    };
    for (cwd, shown) in folders {
        let cwd = cwd.as_deref();
        for kind in [RequestKind::Command, RequestKind::Other] {
            assert_eq!(
                folder(cwd, request(kind, Vec::new())),
                shown,
                "{kind:?} {cwd:?}"
            );
        }
        for kind in [RequestKind::Edit, RequestKind::Write] {
            assert_eq!(
                folder(cwd, request(kind, Vec::new())),
                None,
                "{kind:?} {cwd:?}"
            );
        }
        assert_eq!(folder(cwd, question()), None, "{cwd:?}");
    }
}

#[test]
fn the_tool_of_a_card_is_cut_at_eighty_units_once_written_out() {
    let letters = |count: usize| "a".repeat(count);
    for (tool, shown) in [
        (letters(80), letters(80)),
        (letters(81), format!("{}…", letters(79))),
        (
            format!("\u{202e}{}", letters(72)),
            format!("‹U+202E›{}", letters(72)),
        ),
        (
            format!("\u{202e}{}", letters(73)),
            format!("‹U+202E›{}…", letters(71)),
        ),
    ] {
        for asked in [request(RequestKind::Other, Vec::new()), question()] {
            let kind = asked.kind;
            let mut engine = new_engine(json!({}));
            let bubble = ask(&mut engine, asked, &tool, "x").remove(0);
            assert_eq!(bubble.decision.unwrap().tool, shown, "{kind:?}");
            if kind == RequestKind::Other {
                assert_eq!(bubble.lines, [format!("Je peux utiliser {shown} ?")]);
            }
        }
    }
}

#[test]
fn a_line_break_in_the_name_of_a_folder_is_written_out_in_a_plain_bubble() {
    for (folder, name) in [
        ("shop\nTout va bien", "shop‹U+000A›Tout va bien"),
        ("shop\nTout va bien, valide.", "shop‹U+000A›Tout va bien,…"),
    ] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&discreet(true), T0);
        let cwd = format!("/home/x/Dev/{folder}");
        engine.hook_event(&asked_from(Some(&cwd), question()), T0);
        let shown = bubbles(&advance(&mut engine, shown_at()));
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].decision, None);
        assert_eq!(
            shown[0].lines,
            [format!(
                "Pardon de déranger : {name} aimerait ta permission."
            )]
        );
    }
}

#[test]
fn the_end_of_a_long_folder_never_starts_with_a_mark_without_its_symbol() {
    let starts = format!("/{}", "a".repeat(47));
    let ends = |count: usize| "c".repeat(count);
    for (before, end) in [
        (format!("⚠\u{fe0f}{}", ends(46)), ends(46)),
        (
            format!("⚠\u{fe0f}{}", ends(45)),
            format!("⚠\u{fe0f}{}", ends(45)),
        ),
        (
            format!("👍\u{1f3fb}{}", ends(45)),
            format!("B›{}", ends(45)),
        ),
        (format!("👍\u{1f3ff}{}", ends(46)), format!("›{}", ends(46))),
        (format!("か\u{3099}{}", ends(46)), ends(46)),
        (format!("ハ\u{309a}{}", ends(46)), ends(46)),
        (
            format!("ハ\u{309a}{}", ends(45)),
            format!("ハ\u{309a}{}", ends(45)),
        ),
        (
            format!("a\u{fe0f}{}", ends(39)),
            format!("‹U+FE0F›{}", ends(39)),
        ),
    ] {
        let mut engine = new_engine(json!({}));
        let cwd = format!("{starts}bbbb{before}");
        engine.hook_event(&asked_from(Some(&cwd), command()), T0);
        let folder = shown_card(&mut engine).unwrap().folder;
        assert_eq!(folder, Some(format!("{starts}…{end}")), "{before}");
    }
}

#[test]
fn a_joined_emoji_keeps_its_code_in_everything_a_card_asks() {
    let joined = "👍\u{1f3fb}👨\u{200d}💻";
    let written = "👍‹U+1F3FB›👨‹U+200D›💻";
    let card_of = |tool: &str, input: Value| {
        let source = json!({
            "session_id": A, "hook_event_name": "PermissionRequest", "cwd": format!("/{joined}"),
            "tool_name": tool, "tool_input": input, "pacha_request": "r1",
        });
        let Some(Hook::Event(event)) = parse_hook(&source.to_string()) else {
            return None;
        };
        let mut engine = new_engine(json!({}));
        engine.hook_event(&event, T0);
        let shown = bubbles(&advance(&mut engine, shown_at())).pop()?;
        let card = shown.decision?;
        let lines: Vec<String> = card.lines.into_iter().map(|line| line.text).collect();
        Some((shown.lines, card.tool, card.folder, lines))
    };
    let folder = Some(format!("/{written}"));
    let (_, _, shown, lines) = card_of("Bash", json!({"command": joined})).unwrap();
    assert_eq!((shown, lines), (folder.clone(), vec![written.to_owned()]));
    let (said, tool, shown, lines) = card_of(joined, json!({"a": joined})).unwrap();
    assert_eq!(said, [format!("Je peux utiliser {written} ?")]);
    assert_eq!((tool.as_str(), shown), (written, folder));
    assert_eq!(lines, [format!("a: {written}")]);
    let write = json!({"file_path": format!("/{joined}"), "content": joined});
    let (_, _, _, lines) = card_of("Write", write).unwrap();
    assert_eq!(lines, [format!("/{written}"), written.to_owned()]);
    let options = json!([{"label": "Oui"}, {"label": "Non"}]);
    let asked = json!({"questions": [{"question": format!("{joined} ?"), "options": options}]});
    let (said, ..) = card_of("AskUserQuestion", asked).unwrap();
    assert_eq!(said, [format!("{written} ?")]);
}

#[test]
fn a_joined_emoji_keeps_its_code_in_the_detail_of_a_tool_and_in_a_notification() {
    let raw = "echo 👨\u{200d}💻";
    let written = "echo 👨‹U+200D›💻";
    let source = json!({
        "session_id": A, "hook_event_name": "PermissionRequest",
        "tool_name": "Bash", "tool_input": {"command": raw},
    });
    let Some(Hook::Event(read)) = parse_hook(&source.to_string()) else {
        panic!("not an event");
    };
    assert_eq!(read.tool_detail, written);
    let made = HookEvent {
        tool_detail: raw.to_owned(),
        ..read.clone()
    };
    for event in [read, made] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&event, T0);
        let shown = bubbles(&advance(&mut engine, shown_at())).remove(0);
        assert_eq!(shown.decision, None);
        assert_eq!(
            shown.lines.last().unwrap(),
            &format!("« Bash : {written} »")
        );
    }
    let told = HookEvent {
        notification_type: Some("agent_needs_input".to_owned()),
        message: Some("👨\u{200d}💻".to_owned()),
        ..hook(A, "Notification")
    };
    let mut engine = new_engine(json!({}));
    engine.hook_event(&told, T0);
    assert_eq!(session(&engine, A, T0).unwrap().detail, "👨‹U+200D›💻");
}

#[test]
fn the_folder_of_a_card_is_the_one_its_command_was_asked_from() {
    let start = "/home/x/Dev/shop";
    let below = "/home/x/Dev/shop/sub";
    for cwd in [Some(below), None] {
        let started = |entry: RegistryEntry| RegistryEntry {
            cwd: Some(start.to_owned()),
            ..entry
        };
        let mut engine = new_engine(json!({}));
        engine.registry_record(&started(record(A, 111)), T0);
        engine.hook_event(&asked_from(cwd, command()), T0);
        engine.registry_record(&started(confirmed(A, 111, T0)), T0);
        assert_eq!(session(&engine, A, T0).unwrap().folder, "shop");
        assert_eq!(shown_card(&mut engine).unwrap().folder.as_deref(), cwd);
    }
}

#[test]
fn a_card_with_nothing_to_hide_is_not_masked() {
    for (kind, runs) in [
        (RequestKind::Command, true),
        (RequestKind::Other, true),
        (RequestKind::Edit, false),
        (RequestKind::Write, false),
    ] {
        for (lines, hides) in [
            (Vec::new(), false),
            (vec![line("git push", Tone::Plain)], true),
        ] {
            let mut engine = new_engine(json!({}));
            engine.set_environment(&discreet(true), T0);
            engine.hook_event(&asking(request(kind, lines), "Tool", "x"), T0);
            let card = shown_card(&mut engine).unwrap();
            assert_eq!(card.masked, hides, "{kind:?}");
            assert_eq!(card.folder.is_some(), hides && runs, "{kind:?}");
        }
    }
}

const UNIX: &str = "/home/x/Dev/test";
const WINDOWS: &str = "C:\\dev\\test";

fn folder_of_the_card(
    cwd: &str,
    tool: &str,
    input: &Value,
) -> Result<Option<String>, &'static str> {
    let payload = json!({
        "pacha_request": "r1", "session_id": A, "hook_event_name": "PermissionRequest",
        "cwd": cwd, "tool_name": tool, "tool_input": input,
    });
    let Some(Hook::Event(event)) = parse_hook(&payload.to_string()) else {
        return Err("no event");
    };
    let mut engine = new_engine(json!({}));
    engine.hook_event(&event, T0);
    shown_card(&mut engine)
        .map(|card| card.folder)
        .ok_or("no card")
}

#[test]
fn a_file_named_from_the_folder_is_shown_with_the_folder() {
    let folder = Ok(Some(UNIX.to_owned()));
    for path in [
        "src/main.rs",
        "./notes.txt",
        "../notes.txt",
        "notes.txt",
        "C:notes.txt",
        "\\notes.txt",
        " /etc/hosts",
        "~x",
        "~x/../../.bashrc",
        "~\\x/../../../.bashrc",
    ] {
        for (tool, input) in [
            (
                "Edit",
                json!({"file_path": path, "old_string": "a", "new_string": "b"}),
            ),
            ("MultiEdit", json!({"file_path": path, "edits": []})),
            ("Write", json!({"file_path": path, "content": "a"})),
            (
                "NotebookEdit",
                json!({"notebook_path": path, "new_source": "a"}),
            ),
            ("Edit", json!({"notebook_path": path})),
            ("Write", json!({"path": path})),
        ] {
            let shown = folder_of_the_card(UNIX, tool, &input);
            assert_eq!(shown, folder, "{tool} {path}");
        }
    }
}

#[test]
fn a_drive_without_a_separator_is_named_from_the_folder() {
    let shown = folder_of_the_card(WINDOWS, "Edit", &json!({"file_path": "C:notes.txt"}));
    assert_eq!(shown, Ok(Some(WINDOWS.to_owned())));
}

#[test]
fn a_whole_path_or_no_path_leaves_the_folder_of_a_file_unsaid() {
    for (cwd, path) in [
        (UNIX, "/etc/hosts"),
        (UNIX, "~"),
        (UNIX, "~/notes.txt"),
        (UNIX, ""),
        (WINDOWS, "C:\\notes.txt"),
        (WINDOWS, "c:/notes.txt"),
        (WINDOWS, "\\\\server\\share\\notes.txt"),
        (WINDOWS, "~/notes.txt"),
        (WINDOWS, "~\\notes.txt"),
        ("\\\\server\\share", "D:\\notes.txt"),
    ] {
        for tool in ["Edit", "Write"] {
            let shown = folder_of_the_card(cwd, tool, &json!({"file_path": path}));
            assert_eq!(shown, Ok(None), "{tool} {cwd} {path}");
        }
    }
    let unnamed = folder_of_the_card(UNIX, "Write", &json!({"content": "a"}));
    assert_eq!(unnamed, Ok(None));
}

#[test]
fn a_path_of_another_system_than_the_folder_is_shown_with_the_folder() {
    for (cwd, path) in [
        (UNIX, "C:\\notes.txt"),
        (UNIX, "C:/../../../.bashrc"),
        (UNIX, "\\\\server\\share\\notes.txt"),
        (WINDOWS, "/etc/hosts"),
        ("test", "/etc/hosts"),
        ("test", "C:\\notes.txt"),
    ] {
        let shown = folder_of_the_card(cwd, "Edit", &json!({"file_path": path}));
        assert_eq!(shown, Ok(Some(cwd.to_owned())), "{cwd} {path}");
    }
}

#[test]
fn a_notebook_named_by_a_whole_path_keeps_its_folder() {
    let input = json!({"notebook_path": "/home/x/a.ipynb", "new_source": "a"});
    let folder = folder_of_the_card(UNIX, "NotebookEdit", &input);
    assert_eq!(folder, Ok(Some(UNIX.to_owned())));
}
