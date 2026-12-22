use super::answers::confirmed;
use super::bubbles::waiting;
use super::quota::{five_hour, rate_limit};
use super::snapshot::copy;
use super::turns::process;
use super::{
    A, B, C, T0, WEEK, advance, bash, bubbles, french, hook, idle_since, kinds, new_engine, record,
    reminders, settings, shown_at, stamp, status, stop, utc,
};
use crate::settings::phrases;
use pacha_core::engine::{Bubble, BubbleKind, Choice, ChoiceAction, Command, Engine, Mood};
use pacha_core::reader::{HookEvent, Limit, ProcState, Status};
use pacha_core::settings::Phrases;
use pacha_core::time::Millis;
use serde_json::{Map, Value, json};

const RESET: Millis = Millis(T0.0 + 3_600_000);

fn plain(kind: BubbleKind, line: &str, mood: Mood, closes_after: i64) -> Bubble {
    Bubble {
        id: 1,
        kind,
        session_id: None,
        stage: 0,
        lines: vec![line.to_owned()],
        mood,
        sticky: false,
        actions: false,
        hide_at: Some(T0 + Millis(closes_after)),
        choices: None,
        decision: None,
    }
}

fn of_a(bubble: Bubble) -> Bubble {
    Bubble {
        session_id: Some(A.to_owned()),
        ..bubble
    }
}

fn said(command: Command) -> Vec<Bubble> {
    let mut engine = new_engine(json!({}));
    engine.command(command, &[("reason", "why")], T0);
    bubbles(&advance(&mut engine, shown_at()))
}

fn read_twice(first: &Status, second: &Status) -> Vec<Bubble> {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.status_info(Some(first), &utc, T0);
    engine.status_info(Some(second), &utc, T0);
    bubbles(&advance(&mut engine, shown_at()))
}

fn context(pct: f64) -> Status {
    Status {
        context_pct: Some(pct),
        ..status(A)
    }
}

fn hours(pct: f64) -> Status {
    Status {
        five_hour: five_hour(pct, RESET),
        ..status(A)
    }
}

fn days(pct: f64) -> Status {
    Status {
        seven_day: Some(Limit {
            pct,
            resets_at: Some(stamp(WEEK)),
        }),
        ..status(A)
    }
}

fn asking(message: &str) -> HookEvent {
    HookEvent {
        notification_type: Some("agent_needs_input".to_owned()),
        message: Some(message.to_owned()),
        ..hook(A, "Notification")
    }
}

fn speaking(change: impl FnOnce(&mut Map<String, Value>), overrides: Value) -> Engine {
    let mut table = phrases();
    change(&mut table);
    Engine::new(settings(overrides), Phrases::read(&table), french().1)
}

fn choice(label: &str, action: ChoiceAction) -> Choice {
    Choice {
        label: label.to_owned(),
        action,
    }
}

#[test]
fn the_test_bubble_is_happy_and_asks_nothing() {
    let line = "Essai réussi : je t'entends bien.";
    let expected = plain(BubbleKind::Test, line, Mood::Happy, 8485);
    assert_eq!(said(Command::Test), [expected]);
}

#[test]
fn the_hello_bubble_is_calm_and_asks_nothing() {
    let line = "Bonjour ! Je garde un œil sur tes sessions.";
    let expected = plain(BubbleKind::Hello, line, Mood::Calm, 9635);
    assert_eq!(said(Command::Hello), [expected]);
}

#[test]
fn the_sick_bubble_is_sick_and_asks_nothing() {
    let line = "Je ne me sens pas très bien : je ne vois plus tes sessions.";
    let expected = plain(BubbleKind::Sick, line, Mood::Sick, 9655);
    assert_eq!(said(Command::Sick), [expected]);
}

#[test]
fn the_hookup_done_bubble_is_happy_and_asks_nothing() {
    let line = "Branché ! Tes sessions de Claude Code me diront tout.";
    let expected = plain(BubbleKind::HookupDone, line, Mood::Happy, 9385);
    assert_eq!(said(Command::HookupDone), [expected]);
}

#[test]
fn the_hookup_failed_bubble_shows_the_error_face() {
    let line = "Je n’ai pas pu me brancher : why";
    let expected = plain(BubbleKind::HookupFailed, line, Mood::Error, 8440);
    assert_eq!(said(Command::HookupFailed), [expected]);
}

#[test]
fn the_hookup_bubble_is_calm_and_offers_two_choices() {
    let line = "Me brancher sur Claude Code ?";
    let expected = Bubble {
        choices: Some(vec![
            choice("Brancher", ChoiceAction::Hookup),
            choice("Plus tard", ChoiceAction::HookupLater),
        ]),
        ..plain(BubbleKind::Hookup, line, Mood::Calm, 9005)
    };
    assert_eq!(said(Command::Hookup), [expected]);
}

#[test]
fn the_hookup_update_bubble_is_calm_and_offers_two_choices() {
    let line = "Mon branchement à Claude Code doit être mis à jour pour que tu puisses valider depuis mes bulles.";
    let expected = Bubble {
        choices: Some(vec![
            choice("Mettre à jour", ChoiceAction::Hookup),
            choice("Plus tard", ChoiceAction::HookupLater),
        ]),
        ..plain(BubbleKind::HookupUpdate, line, Mood::Calm, 12_065)
    };
    assert_eq!(said(Command::HookupUpdate), [expected]);
}

#[test]
fn without_buttons_in_the_language_the_hookup_choices_are_in_english() {
    let labels: [Vec<String>; 2] = [Command::Hookup, Command::HookupUpdate].map(|command| {
        let mut engine = speaking(|table| table["buttons"] = json!({}), json!({}));
        engine.command(command, &[], T0);
        let shown = bubbles(&advance(&mut engine, shown_at()));
        let choices = shown[0].choices.clone().unwrap();
        choices.into_iter().map(|choice| choice.label).collect()
    });
    let expected: [Vec<String>; 2] = [["Connect", "Later"], ["Update", "Later"]]
        .map(|labels| labels.map(str::to_owned).to_vec());
    assert_eq!(labels, expected);
}

#[test]
fn the_context_bubble_shows_the_context_face() {
    let line = "Le contexte de test est plein à 72 %.";
    let expected = of_a(plain(BubbleKind::Context, line, Mood::Context, 9365));
    assert_eq!(read_twice(&context(40.0), &context(72.0)), [expected]);
}

#[test]
fn the_high_context_bubble_shows_the_context_face() {
    let line = "test : contexte à 96 %. Un résumé (/compact) serait sage.";
    let expected = of_a(plain(BubbleKind::ContextHigh, line, Mood::Context, 10_265));
    assert_eq!(read_twice(&context(40.0), &context(96.0)), [expected]);
}

#[test]
fn the_five_hour_bubble_shows_the_quota_face() {
    let line = "Le quota de 5 h est à 55 %. Il revient à 09:00.";
    let expected = plain(BubbleKind::Quota5h, line, Mood::Quota, 9815);
    assert_eq!(read_twice(&hours(40.0), &hours(55.0)), [expected]);
}

#[test]
fn the_high_five_hour_bubble_shows_the_quota_face() {
    let line = "Attention, s'il te plaît : quota de 5 h à 92 %. Retour à 09:00.";
    let expected = plain(BubbleKind::Quota5hHigh, line, Mood::Quota, 10_535);
    assert_eq!(read_twice(&hours(40.0), &hours(92.0)), [expected]);
}

#[test]
fn the_seven_day_bubble_shows_the_quota_face() {
    let line = "Le quota de 7 jours est à 80 %.";
    let expected = plain(BubbleKind::Quota7d, line, Mood::Quota, 9095);
    assert_eq!(read_twice(&days(40.0), &days(80.0)), [expected]);
}

#[test]
fn the_high_seven_day_bubble_shows_the_quota_face() {
    let line = "Attention, s'il te plaît : quota de 7 jours à 92 %.";
    let expected = plain(BubbleKind::Quota7dHigh, line, Mood::Quota, 9995);
    assert_eq!(read_twice(&days(40.0), &days(92.0)), [expected]);
}

#[test]
fn the_quota_back_bubble_is_happy() {
    let mut engine = new_engine(json!({}));
    let used_up = Status {
        five_hour: five_hour(92.0, T0 + Millis(60_000)),
        ..status(A)
    };
    engine.status_info(Some(&used_up), &utc, T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_000)));
    let line = "Le quota de 5 h est revenu. Tu peux relancer.";
    let expected = plain(BubbleKind::QuotaBack, line, Mood::Happy, 69_025);
    assert_eq!(shown, [expected]);
}

#[test]
fn a_suspended_bubble_is_calm_and_asks_nothing() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 101), T0);
    engine.process_info(101, Some(&process(ProcState::Stopped, "1000")), T0);
    let line = "test est suspendue. Tape « fg » dans son terminal pour la réveiller.";
    let expected = of_a(plain(BubbleKind::Suspended, line, Mood::Calm, 10_760));
    assert_eq!(bubbles(&advance(&mut engine, shown_at())), [expected]);
}

#[test]
fn a_forgotten_bubble_is_calm_and_asks_nothing() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    let line = "test n'a rien fait depuis 1 min. Elle garde de la mémoire.";
    let expected = of_a(plain(BubbleKind::Forgotten, line, Mood::Calm, 70_310));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_700)));
    assert_eq!(shown, [expected]);
}

#[test]
fn a_bubble_of_several_forgotten_sessions_names_none_of_them() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    engine.registry_record(&idle_since(B, 102, T0), T0);
    let line = "2 sessions n'ont rien fait depuis plus de 1 min. Elles gardent de la mémoire.";
    let expected = plain(BubbleKind::ForgottenMany, line, Mood::Calm, 71_165);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_700)));
    assert_eq!(shown, [expected]);
}

#[test]
fn an_end_of_turn_with_one_background_task_says_so_and_can_be_marked_seen() {
    let mut engine = new_engine(json!({}));
    let event = HookEvent {
        background_tasks: 1,
        ..stop(A, "Done.")
    };
    engine.hook_event(&event, T0);
    let line = "test a fini son tour. 1 tâche(s) de fond tournent encore.";
    let expected = Bubble {
        lines: vec![line.to_owned(), "« Done. »".to_owned()],
        actions: true,
        ..of_a(plain(BubbleKind::Done, line, Mood::Happy, 10_715))
    };
    assert_eq!(bubbles(&advance(&mut engine, shown_at())), [expected]);
}

#[test]
fn two_ends_of_turn_share_a_happy_bubble_that_belongs_to_no_session() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    engine.hook_event(&stop(B, "Done."), T0);
    let line = "2 sessions ont fini : test, test.";
    let expected = plain(BubbleKind::DoneMany, line, Mood::Happy, 9185);
    assert_eq!(bubbles(&advance(&mut engine, shown_at())), [expected]);
}

#[test]
fn three_ends_of_turn_are_named_in_full() {
    let mut engine = new_engine(json!({}));
    for id in [A, B, C] {
        engine.hook_event(&stop(id, "Done."), T0);
    }
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].lines, ["3 sessions ont fini : test, test, test."]);
}

#[test]
fn a_save_that_repeats_a_notice_names_its_session_last() {
    let mut first = new_engine(json!({}));
    for (id, folder) in [(A, "alpha"), (B, "beta")] {
        let event = HookEvent {
            cwd: Some(format!("/home/x/Dev/{folder}")),
            ..stop(id, "Done.")
        };
        first.hook_event(&event, T0);
    }
    let mut saved = copy(&first);
    let repeated = saved["notices"][0].clone();
    saved["notices"].as_array_mut().unwrap().push(repeated);
    let mut engine = new_engine(json!({}));
    engine.restore(&saved, T0 + Millis(100));
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].lines, ["2 sessions ont fini : beta, alpha."]);
}

#[test]
fn an_end_of_turn_shares_its_bubble_with_no_other_kind_of_notice() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(B, 102), T0 - Millis(100));
    engine.hook_event(&stop(B, "Done."), T0);
    advance(&mut engine, shown_at());
    let at = T0 + Millis(1000);
    engine.hook_event(&stop(A, "Done."), at);
    engine.process_info(102, Some(&process(ProcState::Stopped, "1000")), at);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(12_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Done]);
    assert_eq!(shown[0].session_id.as_deref(), Some(A));
}

#[test]
fn a_failure_reminded_keeps_the_error_face_and_closes_by_its_length() {
    let mut engine = new_engine(reminders());
    engine.hook_event(&rate_limit(A), T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(600_700)));
    let line = "Petit rappel, avec mes excuses : test est toujours à l'arrêt (quota atteint).";
    let expected = Bubble {
        id: 2,
        stage: 1,
        actions: true,
        ..of_a(plain(BubbleKind::Failed, line, Mood::Error, 611_165))
    };
    assert_eq!(shown[1], expected);
}

#[test]
fn a_reminder_no_longer_planned_uses_the_words_of_the_stages_left() {
    let delays =
        |delays: Value| json!({"remind": {"permission": delays, "question": [], "failed": []}});
    let mut engine = new_engine(delays(json!([1000, 2000, 3000])));
    engine.registry_record(&confirmed(A, 101, T0), T0);
    advance(&mut engine, T0 + Millis(72_000));
    engine.configure(Some(settings(delays(json!([])))), None, None);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(72_305)));
    assert_eq!(shown[0].stage, 2);
    assert_eq!(shown[0].lines, ["Excuse-moi, test attend ton feu vert."]);
}

#[test]
fn a_stage_without_words_borrows_those_of_the_stage_before_and_their_turn() {
    let without = |table: &mut Map<String, Value>| {
        for tone in ["polite", "sober"] {
            table[tone].as_object_mut().unwrap().remove("question.1");
        }
    };
    let mut engine = speaking(without, reminders());
    engine.registry_record(&waiting(A, 101, T0), T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(300_700)));
    assert_eq!(
        shown[1].lines,
        ["S'il te plaît : test te demande quelque chose."]
    );
}

#[test]
fn a_kind_without_any_words_shows_its_own_name() {
    let without = |table: &mut Map<String, Value>| {
        for tone in ["polite", "sober"] {
            table[tone]
                .as_object_mut()
                .unwrap()
                .retain(|key, _| !key.starts_with("question"));
        }
    };
    let mut engine = speaking(without, json!({}));
    engine.registry_record(&waiting(A, 101, T0), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].lines, ["question.0"]);
}

#[test]
fn a_quoted_sentence_loses_its_double_spaces() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Line   two"), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].lines[1], "« Line two »");
}

#[test]
fn a_blank_message_is_not_quoted() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&asking(" \n "), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].lines, ["test a une petite question pour toi."]);
}

#[test]
fn a_detail_of_ninety_characters_is_quoted_whole_and_one_more_is_cut() {
    let quoted = [90, 91].map(|length| {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&bash(A, &"x".repeat(length - 7)), T0);
        let shown = bubbles(&advance(&mut engine, shown_at()));
        shown[0].lines[1].clone()
    });
    assert_eq!(quoted[0], format!("« Bash : {} »", "x".repeat(83)));
    assert_eq!(quoted[1], format!("« Bash : {}… »", "x".repeat(82)));
}
