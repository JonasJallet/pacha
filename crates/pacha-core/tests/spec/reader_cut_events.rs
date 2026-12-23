use super::reader::{event_of, owned};
use super::reader_fields::letters;
use pacha_core::reader::{HookEvent, last_ai_title, parse_hook};

fn cut(fields: &str) -> HookEvent {
    event_of(&format!(
        r#"{{"session_id":"s1",{fields},"last_assistant_message":"A long"#
    ))
}

#[test]
fn a_cut_event_keeps_eight_fields_and_leaves_the_others_blank() {
    let source = concat!(
        r#"{"pacha_request":"r1","session_id":"s1","hook_event_name":"Stop","cwd":"/a","#,
        r#""session_title":"T","notification_type":"n","error":"e","source":"x","reason":"x","#,
        r#""message":"x","tool_name":"x","error_details":"x","tool_input":{"command":"x"},"#,
        r#""background_tasks":[{}],"last_assistant_message":"x"#
    );
    assert_eq!(
        event_of(source),
        HookEvent {
            event: "Stop".to_owned(),
            cwd: owned("/a"),
            title: owned("T"),
            notification_type: owned("n"),
            tool: owned("x"),
            error: owned("e"),
            partial: true,
            request_id: Some("r1".into()),
            ..crate::engine::hook("s1", "")
        }
    );
}

#[test]
fn a_field_of_a_cut_event_longer_than_its_limit_is_left_out() {
    let kept = |name: &str, count: usize| {
        let field = format!(r#""{name}":"{}""#, letters(count));
        let event = if name == "pacha_request" {
            event_of(&format!(r#"{{{field},"session_id":"s1","x":""#))
        } else {
            cut(&field)
        };
        let texts = [
            Some(event.event).filter(|name| !name.is_empty()),
            event.cwd,
            event.title,
            event.notification_type,
            event.error,
            event.request_id.map(|id| id.to_string()),
        ];
        texts.into_iter().flatten().collect::<Vec<_>>()
    };
    for (name, most) in [
        ("hook_event_name", 60),
        ("cwd", 1000),
        ("session_title", 200),
        ("notification_type", 60),
        ("error", 60),
        ("pacha_request", 64),
    ] {
        assert_eq!(kept(name, most), [letters(most)], "{name}");
        assert_eq!(kept(name, most + 1), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn a_cut_event_keeps_the_name_of_its_tool() {
    let tool = |count: usize| cut(&format!(r#""tool_name":"{}""#, letters(count))).tool;
    assert_eq!(tool(80), Some(letters(80)));
    assert_eq!(tool(81), None);
}

#[test]
fn only_the_tag_at_the_head_of_a_cut_event_is_read() {
    let head = r#"{"pacha_request":"r1","session_id":"s1","x":""#;
    assert_eq!(event_of(head).request_id, Some("r1".into()));
    let inside = r#"{"session_id":"s1","tool_input":{"pacha_request":"r1"},"x":""#;
    assert_eq!(event_of(inside).request_id, None);
}

#[test]
fn a_cut_event_whose_session_id_is_longer_than_eighty_units_is_nothing() {
    let source = |count: usize| format!(r#"{{"session_id":"{}","cwd":"/a"#, letters(count));
    assert_eq!(event_of(&source(80)).session_id, letters(80).as_str());
    assert_eq!(parse_hook(&source(81)), None);
}

#[test]
fn a_cut_event_needs_a_colon_and_a_quoted_session_id() {
    for source in [
        r#"{"session_id" "s1","x":""#,
        r#"{"session_id":12,"cwd":"/a","x":""#,
    ] {
        assert_eq!(parse_hook(source), None, "{source}");
    }
}

#[test]
fn the_spaces_of_a_cut_event_are_those_of_javascript() {
    let source = "{\"session_id\"\u{a0}:\u{3000}\"s1\",\"x\":\"";
    assert_eq!(event_of(source).session_id, "s1");
    for source in [
        "{\"session_id\"\u{85}:\"s1\",\"x\":\"",
        "{\"session_id\":\u{85}\"s1\",\"x\":\"",
    ] {
        assert_eq!(parse_hook(source), None, "{source:?}");
    }
}

#[test]
fn a_cut_event_keeps_the_first_of_two_session_ids() {
    let source = r#"{"session_id":"first","session_id":"second","x":""#;
    assert_eq!(event_of(source).session_id, "first");
}

#[test]
fn the_escapes_of_a_cut_event_are_decoded_or_shown_as_they_are() {
    for (raw, shown) in [
        (r"", Some("")),
        (r"/caf\u00e9", Some("/café")),
        (r#"/a\"b"#, Some(r#"/a"b"#)),
        (r"C:\dev", Some(r"C:\dev")),
        ("/a\\\tb", Some("/a\\\tb")),
        ("/a\\\nb", None),
        ("/a\\\rb", None),
        ("/a\\\u{2028}b", None),
        ("/a\\\u{2029}b", None),
    ] {
        assert_eq!(
            cut(&format!(r#""cwd":"{raw}""#)).cwd.as_deref(),
            shown,
            "{raw}"
        );
    }
}

#[test]
fn an_escape_counts_as_one_unit_in_a_cut_event() {
    let error = |count: usize| cut(&format!(r#""error":"{}""#, r#"\""#.repeat(count))).error;
    assert_eq!(error(60), Some("\"".repeat(60)));
    assert_eq!(error(61), None);
}

#[test]
fn an_empty_title_does_not_replace_the_one_before_it() {
    let text = r#"{"aiTitle":"Kept"}{"aiTitle":""}"#;
    assert_eq!(last_ai_title(text), owned("Kept"));
}

#[test]
fn a_title_of_one_letter_is_read() {
    assert_eq!(last_ai_title(r#"{"aiTitle":"A"}"#), owned("A"));
}

#[test]
fn the_quote_that_ends_a_title_does_not_start_the_next_one() {
    let text = r#"{"aiTitle":"x"aiTitle":"y"}"#;
    assert_eq!(last_ai_title(text), owned("x"));
}
