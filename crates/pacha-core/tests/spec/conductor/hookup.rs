use super::{
    A, PATHS, act, advance, boot, bubbles, deliver, hook, kinds, last_board, last_prefs, outputs,
    running,
};
use pacha_core::brain::{Action, Output};
use pacha_core::conductor::ViewPrefs;
use pacha_core::engine::{Bubble, ChoiceAction, Verdict};
use pacha_core::host::{ChangeKind, Hookup, HostError, Level, Wiring};
use pacha_core::memory::Memory;
use serde_json::json;

pub(super) fn unhooked(world: &mut Memory) {
    world.set_wiring(Ok(Wiring::Unhooked));
}

fn outdated(world: &mut Memory) {
    world.set_wiring(Ok(Wiring::Outdated));
}

fn choices(bubble: &Bubble) -> (Vec<&str>, Vec<ChoiceAction>) {
    let choices = bubble.choices.as_deref().unwrap_or_default();
    (
        choices.iter().map(|choice| choice.label.as_str()).collect(),
        choices.iter().map(|choice| choice.action).collect(),
    )
}

#[test]
fn not_hooked_up_yet_it_offers_to_hook_up() {
    let mut brain = boot(unhooked);
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), ["hookup"]);
    let bubble = bubbles(&seen)[0];
    assert_eq!(bubble.lines[0], "Me brancher sur Claude Code ?");
    assert_eq!(
        choices(bubble),
        (
            vec!["Brancher", "Plus tard"],
            vec![ChoiceAction::Hookup, ChoiceAction::HookupLater]
        )
    );
    assert_eq!(
        last_prefs(&seen).hooked,
        Some(false),
        "the settings page knows it too"
    );
    assert_eq!(
        brain.host().hookups().len(),
        0,
        "nothing is done without an answer"
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn later_is_kept_the_question_does_not_come_back() {
    let mut first = boot(unhooked);
    advance(&mut first, 2000);
    act(&mut first, Action::HookupLater);
    assert_eq!(
        first.host().json(&PATHS.prefs).expect("prefs.json")["hookupAsked"],
        json!(true)
    );
    assert_eq!(first.host().hookups().len(), 0);
    first.stop(first.host().time());

    let mut second = boot(|world| {
        unhooked(world);
        world.put(&PATHS.prefs, r#"{"hookupAsked":true}"#);
    });
    advance(&mut second, 5000);
    let seen = outputs(&mut second);
    assert_eq!(kinds(&seen), Vec::<&str>::new());
    assert_eq!(
        last_prefs(&seen).hooked,
        Some(false),
        "the settings button stays"
    );
    second.stop(second.host().time());
}

#[test]
fn connect_hooks_up_then_says_so() {
    let mut brain = boot(unhooked);
    advance(&mut brain, 2000);
    outputs(&mut brain);
    act(&mut brain, Action::Hookup);
    let mut seen = outputs(&mut brain);
    let visible: Vec<&Output> = seen
        .iter()
        .filter(|output| !matches!(output, Output::Cat(_)))
        .collect();
    assert!(
        matches!(
            visible.as_slice(),
            [
                Output::View(_),
                Output::Prefs(ViewPrefs {
                    hooked: Some(true),
                    ..
                }),
                Output::HideBubble(1),
                Output::View(_),
            ]
        ),
        "{visible:?}"
    );
    advance(&mut brain, 2000);
    seen.extend(outputs(&mut brain));
    assert_eq!(brain.host().hookups().len(), 1);
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["hookupAsked"],
        json!(true)
    );
    assert_eq!(
        bubbles(&seen).last().expect("a bubble").kind.name(),
        "hookupDone"
    );
    assert_eq!(last_prefs(&seen).hooked, Some(true));
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn a_refused_hookup_says_why() {
    let reason = "unexpected settings (\"hooks\" does not have the shape Claude Code expects): nothing was changed.";
    let mut brain = boot(|world| {
        unhooked(world);
        world.set_hookup(Ok(Hookup {
            ok: false,
            message: reason.to_owned(),
        }));
    });
    advance(&mut brain, 2000);
    act(&mut brain, Action::Hookup);
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    let said = bubbles(&seen).last().copied().expect("a bubble");
    assert_eq!(said.kind.name(), "hookupFailed");
    assert!(said.lines[0].contains(reason), "{}", said.lines[0]);
    assert_eq!(last_prefs(&seen).hooked, Some(false));
    brain.stop(brain.host().time());
}

#[test]
fn the_reason_of_a_refused_hookup_is_cut_at_two_hundred_units_once_written_out() {
    let letters = |count: usize| "a".repeat(count);
    let hidden = |count: usize| "\u{202e}".repeat(count);
    let written = |count: usize| "‹U+202E›".repeat(count);
    for (message, reason) in [
        (letters(200), letters(200)),
        (letters(201), format!("{}…", letters(199))),
        (
            format!("{}{}", letters(24), hidden(22)),
            format!("{}{}", letters(24), written(22)),
        ),
        (
            format!("{}{}", letters(25), hidden(22)),
            format!("{}{}‹U+202…", letters(25), written(21)),
        ),
        ("a\u{feff}b\n  c".to_owned(), "a‹U+FEFF›b c".to_owned()),
    ] {
        let mut brain = boot(|world| {
            unhooked(world);
            world.set_hookup(Ok(Hookup { ok: false, message }));
        });
        advance(&mut brain, 2000);
        act(&mut brain, Action::Hookup);
        advance(&mut brain, 2000);
        let seen = outputs(&mut brain);
        let said = bubbles(&seen).last().copied().expect("a bubble");
        assert_eq!(
            said.lines[0],
            format!("Je n’ai pas pu me brancher : {reason}")
        );
        brain.stop(brain.host().time());
    }
}

#[test]
fn already_hooked_up_or_without_claude_code_no_question() {
    for (status, hooked) in [(Wiring::Hooked, Some(true)), (Wiring::Absent, None)] {
        let mut brain = boot(|world| world.set_wiring(Ok(status)));
        advance(&mut brain, 5000);
        let seen = outputs(&mut brain);
        assert_eq!(kinds(&seen), Vec::<&str>::new(), "{status:?}");
        assert_eq!(last_prefs(&seen).hooked, hooked, "{status:?}");
        brain.stop(brain.host().time());
    }
}

#[test]
fn an_unreadable_hookup_status_does_not_stop_the_cat() {
    let mut brain =
        boot(|world| world.set_wiring(Err(HostError("unreadable settings".to_owned()))));
    advance(&mut brain, 3000);
    let seen = outputs(&mut brain);
    let (alive, errors, last_error) = running(&brain);
    assert!(alive, "it keeps running");
    assert_eq!(kinds(&seen), Vec::<&str>::new(), "no question");
    assert_eq!(errors, 1, "the error is counted");
    assert_eq!(last_error.as_deref(), Some("unreadable settings"));
    assert_eq!(
        brain.host().logs(),
        [(
            Level::Warn,
            "[pacha] error 1: unreadable settings".to_owned()
        )]
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_reply_effect_goes_to_the_platform() {
    let mut brain = boot(|_| {});
    brain.host_mut().put(
        &format!("{}/1.json", PATHS.events),
        &hook(
            A,
            "PermissionRequest",
            json!({"tool_name": "Bash", "tool_input": {"command": "git push"}, "pacha_request": "r1-1"}),
        ),
    );
    brain
        .host_mut()
        .emit(&PATHS.events, "1.json", ChangeKind::Written);
    deliver(&mut brain);
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    let bubble = bubbles(&seen).last().copied().expect("a bubble");
    assert_eq!(
        bubble.decision.as_ref().expect("a decision").request_id,
        "r1-1"
    );
    act(
        &mut brain,
        Action::Decide {
            request_id: "r1-1".into(),
            value: Verdict::Allow,
        },
    );
    let requests = format!("{}/requests/", PATHS.runtime);
    let replies: Vec<(String, String)> = brain
        .host()
        .files()
        .into_iter()
        .filter(|(path, _)| path.starts_with(&requests))
        .collect();
    assert_eq!(
        replies,
        [(
            format!("{requests}r1-1.json"),
            r#"{"decision":"allow"}"#.to_owned()
        )]
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn an_outdated_wiring_is_offered_at_every_start_even_after_later() {
    let mut first = boot(outdated);
    advance(&mut first, 2000);
    let seen = outputs(&mut first);
    assert_eq!(kinds(&seen), ["hookupUpdate"]);
    let bubble = bubbles(&seen)[0];
    assert_eq!(
        bubble.lines[0],
        "Mon branchement à Claude Code doit être mis à jour pour que tu puisses valider depuis mes bulles."
    );
    assert_eq!(
        choices(bubble),
        (
            vec!["Mettre à jour", "Plus tard"],
            vec![ChoiceAction::Hookup, ChoiceAction::HookupLater]
        )
    );
    act(&mut first, Action::HookupLater);
    first.stop(first.host().time());

    let mut second = boot(|world| {
        outdated(world);
        world.put(&PATHS.prefs, r#"{"hookupAsked":true}"#);
    });
    advance(&mut second, 2000);
    assert_eq!(
        kinds(&outputs(&mut second)),
        ["hookupUpdate"],
        "asked again at the next start"
    );
    second.stop(second.host().time());
}

#[test]
fn an_outdated_wiring_shows_in_the_settings() {
    let mut brain = boot(outdated);
    advance(&mut brain, 2000);
    let mut seen = outputs(&mut brain);
    assert_eq!(last_prefs(&seen).hooked, Some(true));
    assert!(last_prefs(&seen).outdated);
    act(&mut brain, Action::Hookup);
    advance(&mut brain, 2000);
    seen.extend(outputs(&mut brain));
    assert_eq!(brain.host().hookups().len(), 1);
    assert!(
        !last_prefs(&seen).outdated,
        "up to date once hooked up again"
    );
    brain.stop(brain.host().time());
}

#[test]
fn discreet_from_the_settings_is_saved_and_shown() {
    let mut brain = boot(|_| {});
    let mut seen = outputs(&mut brain);
    assert!(!last_prefs(&seen).discreet);
    act(&mut brain, Action::Discreet { value: true });
    seen.extend(outputs(&mut brain));
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["discreet"],
        json!(true)
    );
    assert!(last_prefs(&seen).discreet);
    assert!(last_board(&seen).expect("a view").view.discreet);
    brain.stop(brain.host().time());
}
