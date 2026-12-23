use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use pacha_core::ids::SessionId;
use pacha_desk::files::write_text;
use pacha_desk::paths::Paths;
use pacha_desk::startup::hidden;
use serde_json::Value;

const SESSIONS_SEEN: &str = "PACHA_STATUSLINE";
const MAX_SEEN: usize = 2;

fn session_of(input: &str) -> Option<String> {
    let status = serde_json::from_str::<Value>(input).ok()?;
    let id = status.get("session_id")?.as_str()?;
    SessionId::from(id).names_a_file().then(|| id.to_string())
}

fn sessions_seen(outer: &str) -> Option<Vec<&str>> {
    let ids: Vec<&str> = outer.split_terminator(' ').collect();
    let ours = |id: &&str| SessionId::from(*id).names_a_file();
    (ids.len() <= MAX_SEEN && ids.iter().all(ours)).then_some(ids)
}

fn passed_on(outer: Option<&str>, session: Option<&str>) -> Option<String> {
    let outer = outer.and_then(sessions_seen);
    let again = outer.as_ref().is_some_and(|seen| {
        seen.len() >= MAX_SEEN || session.is_none_or(|session| seen.contains(&session))
    });
    let seen = outer.into_iter().flatten().chain(session);
    (!again).then(|| seen.collect::<Vec<_>>().join(" "))
}

fn keep_status(paths: &Paths, id: &str, input: &str) {
    if paths.refused().is_none() && (paths.volatile || paths.running()) {
        let file = paths.runtime.join("status").join(format!("{id}.json"));
        let _ = write_text(&file.to_string_lossy(), input);
    }
}

pub(crate) fn statusline(paths: &Paths) -> i32 {
    let mut input = String::new();
    let _ = std::io::stdin().take(1_048_576).read_to_string(&mut input);
    let session = session_of(&input);
    let outer = std::env::var(SESSIONS_SEEN).ok();
    let Some(seen) = passed_on(outer.as_deref(), session.as_deref()) else {
        return 0;
    };
    if let Some(id) = &session {
        keep_status(paths, id, &input);
    }
    let Ok(original) = std::fs::read_to_string(paths.config.join("statusline-original")) else {
        return 0;
    };
    let shell = if cfg!(windows) {
        ("powershell", "-Command")
    } else if Path::new("/bin/bash").exists() {
        ("/bin/bash", "-c")
    } else {
        ("/bin/sh", "-c")
    };
    let Ok(mut child) = hidden(Command::new(shell.0).arg(shell.1).arg(&original))
        .env(SESSIONS_SEEN, seen)
        .stdin(Stdio::piped())
        .spawn()
    else {
        return 0;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_script_starts_once_for_a_session_and_for_two_at_most() {
        let (a, b, c) = (Some("aaaaaaaa"), Some("bbbbbbbb"), Some("cccccccc"));
        let both = Some("aaaaaaaa bbbbbbbb");
        for (outer, session, seen) in [
            (None, a, a),
            (a, a, None),
            (a, None, None),
            (a, b, both),
            (Some(""), None, None),
            (Some(""), b, b),
            (None, None, Some("")),
            (both, a, None),
            (both, c, None),
            (both, None, None),
            (Some("1"), None, Some("")),
            (Some("  "), None, Some("")),
        ] {
            let said = passed_on(outer, session);
            assert_eq!(said.as_deref(), seen, "{outer:?} {session:?}");
        }
    }

    fn calls(outer: Option<&str>, mut script: impl FnMut(&str) -> Vec<String>) -> usize {
        let mut waiting = vec![(outer.map(str::to_string), "00000000".to_string())];
        let mut calls = 0;
        while let Some((outer, session)) = waiting.pop() {
            calls += 1;
            assert!(calls < 100, "no end");
            let known = Some(session.as_str()).filter(|session| !session.is_empty());
            if let Some(seen) = passed_on(outer.as_deref(), known) {
                let back = script(&session).into_iter();
                waiting.extend(back.map(|session| (Some(seen.clone()), session)));
            }
        }
        calls
    }

    #[test]
    fn a_script_that_calls_back_ends_whatever_the_outer_variable() {
        let saved = |count: usize| (0..count).map(|n| format!("{n:08}")).collect::<Vec<_>>();
        let (long, three) = ("x".repeat(200_000), saved(3).join(" "));
        for outer in [
            None,
            Some(""),
            Some(" \t \n "),
            Some("  00000000  00000001  "),
            Some("1"),
            Some("two words"),
            Some("00000000 $(\u{e9}\u{fffd})"),
            Some(&three),
            Some(&long),
        ] {
            let said = outer.map(|text| text.chars().take(30).collect::<String>());
            let mut fresh = 0;
            let new = |_: &str| {
                fresh += 1;
                vec![format!("{fresh:08}")]
            };
            let turn = |session: &str| vec![saved(2)[usize::from(session == "00000000")].clone()];
            assert_eq!(calls(outer, |same| vec![same.into()]), 2, "same, {said:?}");
            assert_eq!(calls(outer, |_| vec![String::new()]), 2, "none, {said:?}");
            assert_eq!(calls(outer, new), 3, "new, {said:?}");
            assert_eq!(calls(outer, turn), 3, "in turn, {said:?}");
            assert_eq!(calls(outer, |_| saved(3)), 10, "3 saved, {said:?}");
            assert_eq!(calls(outer, |_| saved(5)), 26, "5 saved, {said:?}");
        }
    }

    #[test]
    fn only_an_identifier_that_names_a_file_is_a_session() {
        let id = "aaaaaaaa-0000-4000-8000-000000000001";
        let session = |id: Value| session_of(&json!({"session_id": id}).to_string());
        assert_eq!(session(json!(id)).as_deref(), Some(id));
        for id in [json!("../../escape"), json!(5), json!(null)] {
            assert_eq!(session(id.clone()), None, "{id}");
        }
        assert_eq!(session_of(""), None);
    }
}
