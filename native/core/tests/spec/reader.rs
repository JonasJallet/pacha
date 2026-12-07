use pacha_core::reader::{
    Limit, ProcStat, ProcState, RegistryEntry, last_ai_title, parse_proc_stat, parse_registry,
    parse_status,
};
use serde_json::json;

const SESSION: &str = "3980c3b7-8b21-4be9-b8ca-0be6ced79e75";

#[expect(
    clippy::unnecessary_wraps,
    reason = "the helper stands for an expected optional field"
)]
fn owned(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn parse_registry_reads_the_useful_fields_and_nothing_else() {
    let record = parse_registry(
        &json!({
            "pid": 11533, "sessionId": SESSION, "cwd": "/home/x/Dev/test", "name": "test-71",
            "nameSource": "derived", "status": "waiting", "waitingFor": "dialog open",
            "statusUpdatedAt": 1_795_432_512_549_u64, "procStart": "9655", "kind": "interactive",
            "messagingSocketPath": "/run/user/1000/secret.sock",
        })
        .to_string(),
    );
    assert_eq!(
        record,
        Some(RegistryEntry {
            pid: 11533,
            session_id: SESSION.to_owned(),
            cwd: owned("/home/x/Dev/test"),
            name: owned("test-71"),
            name_source: owned("derived"),
            status: owned("waiting"),
            waiting_for: owned("dialog open"),
            status_updated_at: Some(1_795_432_512_549.0),
            proc_start: owned("9655"),
            kind: owned("interactive"),
        })
    );
}

#[test]
fn parse_registry_returns_null_without_a_process_id_or_without_a_session() {
    assert_eq!(
        parse_registry(&json!({"sessionId": SESSION}).to_string()),
        None
    );
    assert_eq!(parse_registry(&json!({"pid": 12}).to_string()), None);
    assert_eq!(parse_registry("{"), None);
}

#[test]
fn parse_status_reads_the_context_quota_name_and_cost() {
    let info = parse_status(
        &json!({
            "session_id": SESSION, "session_name": "Invoice migration",
            "context_window": {"used_percentage": 43.2, "context_window_size": 200_000},
            "rate_limits": {
                "five_hour": {"used_percentage": 20, "resets_at": 1_795_542_600_u64},
                "seven_day": {"used_percentage": 56, "resets_at": 1_795_557_600_u64},
            },
            "cost": {"total_cost_usd": 1.25},
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(info.session_id, SESSION);
    assert_eq!(info.session_name, owned("Invoice migration"));
    assert_eq!(info.context_pct, Some(43.2));
    assert_eq!(
        info.five_hour,
        Some(Limit {
            pct: 20.0,
            resets_at: Some(1_795_542_600_000.0)
        })
    );
    assert_eq!(
        info.seven_day,
        Some(Limit {
            pct: 56.0,
            resets_at: Some(1_795_557_600_000.0)
        })
    );
    assert_eq!(info.cost, Some(1.25));
}

#[test]
fn parse_status_tolerates_missing_quota_and_context() {
    let info = parse_status(&json!({"session_id": SESSION}).to_string()).unwrap();
    assert_eq!(info.context_pct, None);
    assert_eq!(info.five_hour, None);
    assert_eq!(info.seven_day, None);
}

fn stat_fields() -> Vec<String> {
    (0..49).map(|i| (i + 4).to_string()).collect()
}

#[test]
fn parse_proc_stat_tells_a_suspended_process_from_a_running_one() {
    let mut fields = stat_fields();
    fields[18] = "9655".to_owned();
    let line = |state: &str| format!("11533 (claude) {state} {}", fields.join(" "));
    assert_eq!(
        parse_proc_stat(&line("T")),
        Some(ProcStat {
            state: ProcState::Stopped,
            start_time: "9655".to_owned(),
            ppid: Some(4.0)
        })
    );
    assert_eq!(
        parse_proc_stat(&line("S")).map(|stat| stat.state),
        Some(ProcState::Running)
    );
    assert_eq!(
        parse_proc_stat(&line("Z")).map(|stat| stat.state),
        Some(ProcState::Missing)
    );
}

#[test]
fn parse_proc_stat_copes_with_a_program_name_containing_parentheses() {
    let mut fields = vec!["1".to_owned(); 49];
    fields[18] = "777".to_owned();
    let line = format!("42 (my (odd) name) R {}", fields.join(" "));
    assert_eq!(
        parse_proc_stat(&line).map(|stat| stat.start_time),
        owned("777")
    );
}

#[test]
fn parse_proc_stat_returns_null_for_unreadable_content() {
    assert_eq!(parse_proc_stat(""), None);
}

#[test]
fn a_process_id_must_be_a_whole_number_above_zero() {
    for pid in [json!(0), json!(-4), json!(1.5), json!("12"), json!(null)] {
        let source = json!({"pid": pid, "sessionId": SESSION}).to_string();
        assert_eq!(parse_registry(&source), None, "{pid}");
    }
    let source = r#"{"pid": 1e3, "sessionId": "s"}"#;
    assert_eq!(parse_registry(source).map(|entry| entry.pid), Some(1000));
}

#[test]
fn an_array_reads_as_an_object_without_fields() {
    assert_eq!(parse_registry("[1, 2]"), None);
    assert_eq!(parse_status("[]"), None);
    assert_eq!(parse_status("  "), None);
    assert_eq!(parse_registry("null"), None);
}

#[test]
fn a_process_start_of_any_type_is_written_as_text_and_cut_at_forty_units() {
    let entry = |value: serde_json::Value| {
        parse_registry(&json!({"pid": 3, "sessionId": "s", "procStart": value}).to_string())
            .and_then(|entry| entry.proc_start)
    };
    assert_eq!(entry(json!(12.50)), owned("12.5"));
    assert_eq!(entry(json!([1, null, "a"])), owned("1,,a"));
    assert_eq!(entry(json!(true)), owned("true"));
    assert_eq!(entry(json!(null)), None);
    assert_eq!(
        entry(json!(format!("{}😀", "a".repeat(39)))),
        owned(&format!("{}\u{fffd}", "a".repeat(39)))
    );
}

#[test]
fn a_status_limit_without_a_percentage_is_left_out() {
    let info = parse_status(
        &json!({"session_id": "s", "rate_limits": {"five_hour": {"resets_at": 5}, "seven_day": {"used_percentage": 3}}}).to_string(),
    )
    .unwrap();
    assert_eq!(info.five_hour, None);
    assert_eq!(
        info.seven_day,
        Some(Limit {
            pct: 3.0,
            resets_at: None
        })
    );
}

#[test]
fn last_ai_title_keeps_the_last_title_on_one_line() {
    let text = "{\"aiTitle\":\"first\"}\n{\"aiTitle\" : \"Second\\n  title\"}\n";
    assert_eq!(last_ai_title(text), owned("Second title"));
    assert_eq!(last_ai_title("nothing here"), None);
    assert_eq!(last_ai_title("{\"aiTitle\":\"\"}"), None);
    assert_eq!(last_ai_title("{\"aiTitle\":\"\\u0020\"}"), None);
    assert_eq!(last_ai_title("{\"aiTitle\":\"bad\\q\"}"), None);
}

#[test]
fn last_ai_title_counts_an_emoji_as_two_units_up_to_four_hundred() {
    let long = |count: usize| format!("{{\"aiTitle\":\"{}\"}}", "a".repeat(count));
    assert_eq!(last_ai_title(&long(400)), Some("a".repeat(400)));
    assert_eq!(last_ai_title(&long(401)), None);
    let pairs = |count: usize| format!("{{\"aiTitle\":\"{}\"}}", "😀".repeat(count));
    assert_eq!(last_ai_title(&pairs(200)), Some("😀".repeat(200)));
    assert_eq!(last_ai_title(&pairs(201)), None);
    let straddle = |count: usize| format!("{{\"aiTitle\":\"{}😀\"}}", "a".repeat(count));
    assert_eq!(last_ai_title(&straddle(399)), None);
    assert_eq!(
        last_ai_title(&straddle(398)),
        Some(format!("{}😀", "a".repeat(398)))
    );
}
