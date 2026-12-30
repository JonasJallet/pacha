use super::reader::{event_of, owned};
use super::reader_fields::letters;
use pacha_core::reader::{HookEvent, last_ai_title, parse_hook};

fn cut(fields: &str) -> HookEvent {
    event_of(&format!(
        r#"{{"session_id":"s1",{fields},"last_assistant_message":"A long"#
    ))
}

const LIMITS: [(&str, usize); 7] = [
    ("hook_event_name", 60),
    ("cwd", 1000),
    ("session_title", 200),
    ("notification_type", 60),
    ("tool_name", 80),
    ("error", 60),
    ("pacha_request", 64),
];

fn said(event: HookEvent) -> Vec<String> {
    let texts = [
        Some(event.event).filter(|name| !name.is_empty()),
        event.cwd,
        event.title,
        event.notification_type,
        event.tool,
        event.error,
        event.request_id.map(|id| id.to_string()),
    ];
    texts.into_iter().flatten().collect()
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
        said(event)
    };
    for (name, most) in LIMITS {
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
fn a_cut_event_still_says_that_an_agent_asks() {
    let agent = |field: &str| cut(field).from_agent;
    assert!(agent(r#""agent_id":"a1b2""#));
    for none in [
        r#""agent_id":"""#,
        r#""agent_id":5"#,
        r#""tool_input":{"agent_id":"a1b2"}"#,
        r#""tool_name":"Bash""#,
    ] {
        assert!(!agent(none), "{none}");
    }
}

#[test]
fn only_the_tag_at_the_head_of_a_cut_event_is_read() {
    let head = r#"{"pacha_request":"r1","session_id":"s1","x":""#;
    assert_eq!(event_of(head).request_id, Some("r1".into()));
    let inside = r#"{"session_id":"s1","tool_input":{"pacha_request":"r1"},"x":""#;
    assert_eq!(event_of(inside).request_id, None);
    let later = r#"{"session_id":"s1","pacha_request":"r1","x":""#;
    assert_eq!(event_of(later).request_id, None);
}

#[test]
fn a_cut_event_never_takes_a_field_from_inside_another_one() {
    let nothing = Vec::<String>::new();
    for (name, most) in LIMITS {
        let long = format!(r#""{name}":"{}","#, letters(most + 1));
        let number = format!(r#""{name}":5,"#);
        for own in ["", &long, &number] {
            for inside in [
                format!(r#"{{"{name}":"nested"}}"#),
                format!(r#"{{"a":[1,{{"b":{{}},"{name}":"nested"}}]}}"#),
                format!(r#"["{name}",{{"{name}":"nested"}}]"#),
            ] {
                let source = format!(r#"{{{own}"session_id":"s1","tool_input":{inside},"x":""#);
                assert_eq!(said(event_of(&source)), nothing, "{source}");
            }
        }
    }
    for (name, most) in LIMITS {
        let long = letters(most + 1);
        for own in [format!(r#""{long}""#), "5".to_owned()] {
            let source = format!(r#"{{"{name}":{own},"{name}":"b","session_id":"s1","x":""#);
            assert_eq!(said(event_of(&source)), nothing, "{source}");
        }
    }
    for own in ["", r#""session_id":5,"#] {
        let source = format!(r#"{{{own}"tool_input":{{"session_id":"nested"}},"x":""#);
        assert_eq!(parse_hook(&source), None, "{source}");
    }
}

#[test]
fn a_field_of_a_cut_event_is_read_after_one_that_holds_the_same_name() {
    let source = concat!(
        r#"{"tool_input":{"session_id":"n","cwd":"/n","tool_name":"n","list":[{"error":"n"}]},"#,
        r#""session_id":"s1","cwd":"/a","tool_name":"Bash","error":"e","x":""#
    );
    let event = event_of(source);
    assert_eq!(event.session_id, "s1");
    assert_eq!(said(event), ["/a", "Bash", "e"]);
    let value = r#"{"session_id":"s1","session_title":"cwd","cwd":"/a","x":""#;
    assert_eq!(said(event_of(value)), ["/a", "cwd"]);
}

#[test]
fn the_fields_of_a_cut_event_may_be_set_apart_by_spaces() {
    let source = concat!(
        "\n { \"pacha_request\" : \"r1\" ,\n  \"session_id\" : \"s1\" ,\n  \"list\" : [ \"a\" ] ,\n",
        "  \"cwd\" : \"/a\" ,\n  \"x\" : \""
    );
    assert_eq!(said(event_of(source)), ["/a", "r1"]);
}

#[test]
fn the_text_of_a_string_is_never_read_as_the_fields_of_a_cut_event() {
    let fake = r#"\\\"}]}},\"cwd\":\"/fake\",\"error\":\"fake\",\"x\":{[\""#;
    for (text, after) in [
        (format!(r#"{{"command":"{fake}"}},"#), true),
        (format!(r#""{fake}","#), true),
        (r#"{"command":"\\"},"#.to_owned(), true),
        (r#"{"command":"}{][,:"},"#.to_owned(), true),
        (format!(r#"{{"command":"{fake}"#), false),
        (format!(r#"{{"command":"{fake}\"#), false),
    ] {
        let end = if after {
            r#""tool_name":"Bash","x":""#
        } else {
            ""
        };
        let source = format!(r#"{{"session_id":"s1","tool_input":{text}{end}"#);
        let wanted: &[&str] = if after { &["Bash"] } else { &[] };
        assert_eq!(said(event_of(&source)), wanted, "{source}");
    }
}

#[test]
fn a_field_cut_in_the_middle_is_left_out_and_a_whole_one_is_kept() {
    let end_with = |end: &str| {
        let source = format!(r#"{{"session_id":"s1","tool_name":"Bash",{end}"#);
        said(event_of(&source))
    };
    for end in [
        r#""cwd":"/a"#,
        r#""cwd":"/a\"#,
        r#""cwd":"/a\""#,
        r#""cwd":"#,
        r#""cwd""#,
        r#""cw"#,
    ] {
        assert_eq!(end_with(end), ["Bash"], "{end}");
    }
    assert_eq!(end_with(r#""cwd":"/a""#), ["/a", "Bash"]);
}

#[test]
fn nothing_is_read_past_a_broken_string_or_the_end_of_an_event() {
    for source in [
        r#"{"session_id":"s1","x":"a"b","cwd":"/fake","y":""#,
        r#"{"session_id":"s1","x":"a,"cwd":"/fake","y":""#,
        r#"{"session_id":"s1","cwd":"/a"b/c","y":""#,
        r#"{"session_id":"s1"},"cwd":"/fake","y":""#,
        r#"{"session_id":"s1"}{"cwd":"/fake","y":""#,
        r#"{"session_id":"s1","x":{}}},"cwd":"/fake","y":""#,
    ] {
        assert_eq!(said(event_of(source)), Vec::<String>::new(), "{source}");
    }
    for source in [
        r#"["session_id","session_id":"s1","x":""#,
        r#""session_id":"s1","x":""#,
        r#"[{"session_id":"s1","x":""#,
    ] {
        assert_eq!(parse_hook(source), None, "{source}");
    }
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
fn the_spaces_of_a_cut_event_are_those_of_a_whole_one() {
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
