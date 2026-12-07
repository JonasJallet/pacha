use super::{
    A, B, C, T0, advance, bubbles, hidden, hook, new_engine, record, reminders, settings, stamp,
};
use pacha_core::engine::{
    Action, Bubble, BubbleKind, Command, Entry, EnvironmentChange, NoticeKind,
};
use pacha_core::js;
use pacha_core::reader::{HookEvent, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

fn permission(session_id: &str) -> HookEvent {
    HookEvent {
        tool: Some("Bash".to_owned()),
        tool_detail: "npm run build".to_owned(),
        ..hook(session_id, "PermissionRequest")
    }
}

fn stop(session_id: &str, last_message: &str) -> HookEvent {
    HookEvent {
        last_message: Some(last_message.to_owned()),
        ..hook(session_id, "Stop")
    }
}

fn busy(session_id: &str, pid: u64, at: Millis) -> RegistryEntry {
    RegistryEntry {
        status: Some("busy".to_owned()),
        status_updated_at: Some(stamp(at)),
        ..record(session_id, pid)
    }
}

fn quiet(on: bool) -> EnvironmentChange {
    EnvironmentChange {
        quiet: Some(on),
        ..EnvironmentChange::default()
    }
}

#[test]
fn a_permission_produces_a_bubble_after_the_grouping_delay() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    assert_eq!(bubbles(&engine.drain_effects()).len(), 0);
    assert_eq!(engine.next_deadline(), Some(T0 + settle));
    let shown = bubbles(&advance(&mut engine, T0 + settle));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, BubbleKind::Permission);
    assert_eq!(shown[0].session_id.as_deref(), Some(A));
    assert!(shown[0].lines[0].contains("test"));
    assert_eq!(shown[0].lines[1], "« Bash : npm run build »");
    assert!(shown[0].actions);
}

#[test]
fn a_detail_that_is_too_long_is_cut_in_the_bubble() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "x".repeat(300),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    let length = js::utf16_len(&bubble.lines[1]);
    assert!(length <= 96, "length {length}");
}

#[test]
fn the_bubble_goes_away_by_itself_after_its_duration() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    assert_eq!(
        hidden(&advance(&mut engine, bubble.hide_at.unwrap())),
        [bubble.id]
    );
}

#[test]
fn the_display_duration_grows_with_the_text_and_stays_bounded() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + defaults.settle_ms))[0].clone();
    let shown_for = bubble.hide_at.unwrap() - (T0 + defaults.settle_ms);
    assert!(
        shown_for > defaults.bubble_ms && shown_for <= defaults.bubble_max_ms,
        "duration {shown_for:?}"
    );
}

#[test]
fn one_bubble_at_a_time_the_next_one_waits_for_the_first_one_to_end() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&permission(B), T0);
    let first = bubbles(&advance(&mut engine, T0 + defaults.settle_ms));
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].session_id.as_deref(), Some(A));
    let first_end = first[0].hide_at.unwrap();
    assert_eq!(
        bubbles(&advance(
            &mut engine,
            first_end + defaults.gap_ms - Millis(1)
        ))
        .len(),
        0
    );
    let second = bubbles(&advance(&mut engine, first_end + defaults.gap_ms));
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].session_id.as_deref(), Some(B));
}

#[test]
fn a_permission_interrupts_the_bubble_of_an_end_of_turn() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let done = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.hook_event(&permission(B), T0 + Millis(1000));
    let effects = advance(&mut engine, T0 + Millis(1000) + settle);
    assert_eq!(hidden(&effects), [done.id]);
    assert_eq!(bubbles(&effects)[0].kind, BubbleKind::Permission);
}

#[test]
fn several_ends_of_turn_arriving_together_give_a_single_bubble() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    engine.hook_event(&stop(B, "Done."), T0 + Millis(100));
    engine.hook_event(&stop(C, "Done."), T0 + Millis(200));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_000)));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, BubbleKind::DoneMany);
    assert!(shown[0].lines[0].starts_with("3 sessions ont fini"));
    assert_eq!(shown[0].lines.len(), 1);
}

#[test]
fn a_single_end_of_turn_quotes_the_last_sentence_of_the_session() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "I fixed it. Everything is green."), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    assert_eq!(bubble.kind, BubbleKind::Done);
    assert_eq!(bubble.lines[1], "« Everything is green. »");
}

#[test]
fn an_end_of_turn_with_background_tasks_says_so() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            background_tasks: 2,
            ..stop(A, "The build is running.")
        },
        T0,
    );
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    assert!(bubble.lines[0].contains("2 tâche(s) de fond"));
}

#[test]
fn an_end_of_turn_while_agents_still_run_in_the_background_shows_no_bubble_the_last_one_does() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            background_agents: 3,
            ..stop(A, "Three searches are running.")
        },
        T0 + Millis(60_000),
    );
    assert_eq!(
        bubbles(&advance(
            &mut engine,
            T0 + Millis(60_000) + Millis(10 * settle.0)
        )),
        Vec::<Bubble>::new()
    );
    let later = T0 + Millis(600_000);
    engine.hook_event(&stop(A, "Here is the study. It is complete."), later);
    let bubble = bubbles(&advance(&mut engine, later + settle))[0].clone();
    assert_eq!(bubble.kind, BubbleKind::Done);
    assert_eq!(bubble.lines[1], "« It is complete. »");
}

#[test]
fn a_permission_confirmed_by_the_registry_is_reminded_twice_no_more() {
    let mut engine = new_engine(reminders());
    engine.hook_event(&permission(A), T0);
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("dialog open".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(10))),
            ..record(A, 111)
        },
        T0 + Millis(10),
    );
    let shown = bubbles(&advance(&mut engine, T0 + Millis(4 * 3_600_000)));
    let stages: Vec<u32> = shown.iter().map(|bubble| bubble.stage).collect();
    assert_eq!(stages, [0, 1, 2]);
    assert!(shown[1].lines[0].contains("2 min"));
    assert!(shown[1].sticky);
    assert!(!shown[0].sticky);
}

#[test]
fn a_permission_the_registry_does_not_confirm_is_not_reminded() {
    let mut engine = new_engine(reminders());
    engine.hook_event(&permission(A), T0);
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(4 * 3_600_000))).len(),
        1
    );
}

#[test]
fn a_question_is_reminded_without_needing_a_confirmation() {
    let first_reminder = settings(reminders()).remind.question[0];
    let mut engine = new_engine(reminders());
    engine.hook_event(&stop(A, "Shall we go on?"), T0);
    let shown = bubbles(&advance(&mut engine, T0 + first_reminder + Millis(1000)));
    let steps: Vec<(BubbleKind, u32)> = shown
        .iter()
        .map(|bubble| (bubble.kind, bubble.stage))
        .collect();
    assert_eq!(
        steps,
        [(BubbleKind::Question, 0), (BubbleKind::Question, 1)]
    );
    assert!(shown[1].lines[0].contains("5 min"));
}

#[test]
fn marking_as_seen_removes_the_bubble_and_stops_the_reminders() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(reminders());
    engine.hook_event(&stop(A, "Shall we go on?"), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.action(
        &Action::Seen {
            session_id: A.to_owned(),
        },
        T0 + Millis(2000),
    );
    assert_eq!(hidden(&engine.drain_effects()), [bubble.id]);
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(4 * 3_600_000))).len(),
        0
    );
}

#[test]
fn resuming_work_removes_the_current_bubble() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.registry_record(&busy(A, 111, T0 + Millis(3000)), T0 + Millis(3000));
    assert_eq!(hidden(&engine.drain_effects()), [bubble.id]);
}

#[test]
fn closing_the_bubble_by_hand_makes_room_for_the_next_one() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&permission(B), T0);
    advance(&mut engine, T0 + defaults.settle_ms);
    engine.action(&Action::BubbleClosed, T0 + Millis(1000));
    let next = bubbles(&advance(&mut engine, T0 + Millis(1000) + defaults.gap_ms));
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].session_id.as_deref(), Some(B));
}

#[test]
fn in_quiet_mode_no_bubble_comes_out_but_the_badge_counts() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&permission(A), T0);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(30_000))).len(), 0);
    assert_eq!(engine.view(T0 + Millis(30_000)).badge.unwrap().count, 1);
    assert_eq!(engine.stats().bubbles_muted, 1);
}

#[test]
fn when_quiet_mode_ends_what_is_still_waiting_is_announced() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + Millis(60_000));
    engine.set_environment(&quiet(false), T0 + Millis(60_000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(62_000)));
    let kinds: Vec<BubbleKind> = shown.iter().map(|bubble| bubble.kind).collect();
    assert_eq!(kinds, [BubbleKind::Permission]);
}

#[test]
fn when_quiet_mode_ends_a_past_end_of_turn_is_no_longer_announced() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, T0 + Millis(60_000));
    engine.set_environment(&quiet(false), T0 + Millis(60_000));
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(120_000))).len(),
        0
    );
}

#[test]
fn in_discreet_mode_the_bubble_carries_no_word_from_the_session() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(
        &EnvironmentChange {
            discreet: Some(true),
            ..EnvironmentChange::default()
        },
        T0,
    );
    engine.registry_record(&record(A, 111), T0);
    engine.hook_event(
        &HookEvent {
            title: Some("Invoice migration".to_owned()),
            ..hook(A, "UserPromptSubmit")
        },
        T0,
    );
    engine.hook_event(&permission(A), T0 + Millis(100));
    let bubble = bubbles(&advance(&mut engine, T0 + Millis(5000)))[0].clone();
    assert_eq!(bubble.lines.len(), 1);
    assert!(bubble.lines[0].contains("test"));
    let text = bubble.lines.join(" ");
    assert!(!text.contains("Invoice") && !text.contains("npm"));
}

#[test]
fn when_nobody_is_waiting_anymore_after_a_queue_of_several_sessions_the_cat_says_nothing() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&permission(B), T0);
    advance(&mut engine, T0 + Millis(2000));
    engine.registry_record(&busy(A, 111, T0 + Millis(5000)), T0 + Millis(5000));
    engine.registry_record(&busy(B, 222, T0 + Millis(5000)), T0 + Millis(5000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_000)));
    let kinds: Vec<BubbleKind> = shown.iter().map(|bubble| bubble.kind).collect();
    assert_eq!(
        kinds,
        Vec::<BubbleKind>::new(),
        "\"Nobody is waiting for you anymore\": no need to say it"
    );
}

#[test]
fn a_single_session_that_was_waiting_does_not_trigger_a_party() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + Millis(2000));
    engine.registry_record(&busy(A, 111, T0 + Millis(5000)), T0 + Millis(5000));
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(60_000))).len(), 0);
}

#[test]
fn back_from_an_absence_no_summary_each_alert_gets_its_bubble_once_and_ends_of_turn_stay_silent() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&stop(A, "Done."), T0 - Millis(600_000));
    engine.hook_event(&permission(B), T0 - Millis(300_000));
    engine.hook_event(
        &HookEvent {
            error: Some("server_error".to_owned()),
            ..hook(C, "StopFailure")
        },
        T0 - Millis(200_000),
    );
    engine.end_replay(T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(3_600_000)));
    let steps: Vec<(BubbleKind, u32)> = shown
        .iter()
        .map(|bubble| (bubble.kind, bubble.stage))
        .collect();
    assert_eq!(
        steps,
        [(BubbleKind::Permission, 0), (BubbleKind::Failed, 0)]
    );
}

#[test]
fn back_from_an_absence_with_nothing_new_the_cat_stays_silent() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 - Millis(1000));
    engine.end_replay(T0);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(30_000))).len(), 0);
}

#[test]
fn the_test_command_produces_a_bubble_right_away() {
    let mut engine = new_engine(json!({}));
    engine.command(Command::Test, &[], T0);
    let kinds: Vec<BubbleKind> = bubbles(&engine.drain_effects())
        .iter()
        .map(|bubble| bubble.kind)
        .collect();
    assert_eq!(kinds, [BubbleKind::Test]);
}

#[test]
fn the_hello_command_produces_a_bubble() {
    let mut engine = new_engine(json!({}));
    engine.command(Command::Hello, &[], T0);
    let kinds: Vec<BubbleKind> = bubbles(&advance(&mut engine, T0 + Millis(2000)))
        .iter()
        .map(|bubble| bubble.kind)
        .collect();
    assert_eq!(kinds, [BubbleKind::Hello]);
}

#[test]
fn petting_shows_no_bubble() {
    let mut engine = new_engine(json!({}));
    for at in [
        T0,
        T0 + Millis(500),
        T0 + Millis(4000),
        T0 + Millis(9000),
        T0 + Millis(20_000),
    ] {
        engine.action(&Action::Pet, at);
    }
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(30_000))).len(), 0);
}

#[test]
fn the_end_of_a_laser_game_shows_no_bubble() {
    let mut engine = new_engine(json!({}));
    engine.tick(T0);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(5000))).len(), 0);
}

#[test]
fn petting_during_an_alert_counts_as_seen() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.action(&Action::Pet, T0 + Millis(2000));
    assert_eq!(hidden(&engine.drain_effects()), [bubble.id]);
    assert_eq!(engine.view(T0 + Millis(2000)).badge, None);
}

#[test]
fn the_journal_keeps_the_reason_for_each_bubble_without_the_words_of_the_session() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + settle);
    let journal = engine.journal();
    assert!(journal.iter().any(|entry| matches!(
        entry,
        Entry::Bubble {
            kind: BubbleKind::Permission,
            ..
        }
    )));
    assert!(
        !serde_json::to_string(journal)
            .unwrap()
            .contains("npm run build")
    );
}

#[test]
fn the_journal_stays_bounded() {
    let mut engine = new_engine(json!({}));
    for i in 0..1000 {
        let event = if i % 2 == 1 {
            "Stop"
        } else {
            "UserPromptSubmit"
        };
        engine.hook_event(
            &HookEvent {
                last_message: Some("Done.".to_owned()),
                ..hook(A, event)
            },
            T0 + Millis(i),
        );
    }
    let size = engine.journal().len();
    assert!(size <= 200, "size {size}");
}

#[test]
fn the_counters_follow_the_events_received_and_the_bubbles_shown() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + settle);
    assert_eq!(engine.stats().events, 1);
    assert_eq!(engine.stats().bubbles_shown, 1);
}

#[test]
fn a_notice_added_again_under_its_key_keeps_its_place() {
    let mut engine = new_engine(json!({}));
    let quiet = EnvironmentChange {
        quiet: Some(true),
        ..EnvironmentChange::default()
    };
    engine.set_environment(&quiet, T0);
    engine.command(Command::Hello, &[], T0);
    engine.command(Command::Hookup, &[], T0);
    engine.command(Command::Hello, &[], T0 + Millis(100));
    engine.tick(T0 + Millis(800));
    let muted: Vec<NoticeKind> = engine
        .journal()
        .iter()
        .filter_map(|entry| match entry {
            Entry::Muted { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(muted, [NoticeKind::Hello, NoticeKind::Hookup]);
}
