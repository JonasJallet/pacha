use super::texts::{pending, personal_language, record, status, title, title_path, user_settings};
use pacha_core::host::{Hookup, Wiring};
use pacha_core::memory::{Memory, Operation};
use pacha_core::reader::{ProcStat, ProcState};
use pacha_core::time::Millis;
use pacha_oracle::Draw;
use pacha_oracle::desk::{default_world, paths};
use serde_json::{Map, Value, json};

pub(super) const SECOND: i64 = 1000;
pub(super) const MINUTE: i64 = 60 * SECOND;
pub(super) const HOUR: i64 = 60 * MINUTE;
pub(super) const DAY: i64 = 24 * HOUR;

#[derive(Debug, Clone, Copy)]
pub(super) struct Session {
    pub(super) id: &'static str,
    pub(super) pid: u64,
    pub(super) cwd: Option<&'static str>,
    pub(super) title: &'static str,
}

pub(super) const SESSIONS: [Session; 4] = [
    Session {
        id: "a1b2c3d4-1111-4aaa-8000-00000000000a",
        pid: 7,
        cwd: Some("/home/x/Dev/shop"),
        title: "Title shop one",
    },
    Session {
        id: "b2c3d4e5-2222-4bbb-8000-00000000000b",
        pid: 4242,
        cwd: Some("/home/x/Dev/shop"),
        title: "Title shop two",
    },
    Session {
        id: "c3d4e5f6-3333-4ccc-8000-00000000000c",
        pid: 1_234_567,
        cwd: Some("/srv/notes"),
        title: "Title notes",
    },
    Session {
        id: "d4e5f6a7-4444-4ddd-8000-00000000000d",
        pid: 101,
        cwd: None,
        title: "Title nowhere",
    },
];

pub(super) const ODD_SESSION: &str = "zz-not-a-session";

pub(super) const STATES: [&str; 6] = ["busy", "permission", "question", "done", "idle", "failed"];

pub(super) const FAULTS: [(Operation, &str); 31] = [
    (Operation::ReadTail, "/home/.claude/projects"),
    (Operation::ReadTail, "/home/.claude/projects"),
    (Operation::ReadTail, "/home/.claude/projects"),
    (Operation::ReadBounded, "/run/pacha/events"),
    (Operation::Remove, "/run/pacha/events"),
    (Operation::WriteText, "/run/pacha/state.json"),
    (Operation::WriteText, "/run/pacha/health.json"),
    (Operation::WriteText, "/config/pacha/prefs.json"),
    (Operation::WriteText, "/state/pacha/names.json"),
    (Operation::ReadBounded, "/home/.claude/sessions"),
    (Operation::ReadTail, "/home/.claude/projects"),
    (Operation::ReadBounded, "/run/pacha/status"),
    (Operation::Remove, "/run/pacha/status"),
    (Operation::ProcessInfo, ""),
    (Operation::Reply, "/run/pacha/requests"),
    (Operation::Kind, "/config/pacha/stop"),
    (Operation::ReadBounded, "/config/pacha/settings.json"),
    (Operation::ReadBounded, "/app/data/languages/fr.json"),
    (Operation::ReadBounded, "/config/pacha/language-"),
    (Operation::Remove, "/state/pacha/starting"),
    (Operation::WriteText, "/state/pacha/starting"),
    (Operation::Kind, "/run/pacha/overflow"),
    (Operation::EnsureFolder, "/run/pacha/status"),
    (Operation::ReadBounded, "/run/pacha/state.json"),
    (Operation::ReadBounded, "/config/pacha/prefs.json"),
    (Operation::ReadBounded, "/state/pacha/starting"),
    (Operation::ReadBounded, "/state/pacha/names.json"),
    (Operation::ReadBounded, "/app/data/settings.json"),
    (Operation::Watch, "/config/pacha"),
    (Operation::List, "/run/pacha/events"),
    (Operation::List, "/home/.claude/sessions"),
];

pub(super) const DURABLE: [(Operation, &str); 2] = [
    (Operation::WriteText, "/run/pacha"),
    (Operation::Remove, "/run/pacha"),
];

pub(super) fn ago(now: Millis, ms: u32) -> Millis {
    now - Millis(i64::from(ms))
}

fn whole(at: Millis) -> Value {
    json!(at.0)
}

fn stamp(at: Millis, fractional: bool) -> Value {
    if fractional {
        json!(at.to_f64() + 0.5)
    } else {
        json!(at.0)
    }
}

pub(super) fn some_session(draw: &mut Draw) -> Session {
    *draw.pick(&SESSIONS)
}

fn prefs(draw: &mut Draw) -> String {
    if draw.chance(5) {
        return "{\"sound\":".to_owned();
    }
    let mut fields = Map::new();
    let choices: [(&str, u32, &[Value]); 11] = [
        ("sound", 40, &[json!(true), json!(false)]),
        (
            "volume",
            30,
            &[json!(0), json!(50), json!(100), json!(101), json!(33.5)],
        ),
        (
            "coat",
            30,
            &[json!("tabby"), json!("black"), json!("Tabby")],
        ),
        (
            "pattern",
            20,
            &[json!("stripes"), json!(""), json!("socks")],
        ),
        (
            "closeMs",
            30,
            &[json!(5000), json!(60000), Value::Null, json!(7000)],
        ),
        (
            "language",
            40,
            &[
                json!("auto"),
                json!("fr"),
                json!("en"),
                json!("ja"),
                json!("de"),
            ],
        ),
        ("discreet", 25, &[json!(true), json!(false), json!("yes")]),
        ("quiet", 25, &[json!(true), json!(false)]),
        (
            "home",
            30,
            &[
                json!(0.25),
                json!({"screen": "HDMI-1", "fraction": 0.5}),
                json!({"screen": null, "fraction": 1}),
                json!({"fraction": 2}),
                json!("far"),
            ],
        ),
        ("hookupAsked", 40, &[json!(true), json!(false)]),
        ("theme", 10, &[json!("dark")]),
    ];
    for (key, chance, values) in choices {
        if draw.chance(chance) {
            fields.insert(key.to_owned(), draw.pick(values).clone());
        }
    }
    Value::Object(fields).to_string()
}

pub(super) fn names(draw: &mut Draw, now: Millis) -> String {
    if draw.chance(5) {
        return "{\"version\": 1, \"names\": ".to_owned();
    }
    let version = if draw.chance(30) { 2 } else { 1 };
    let mut names = Map::new();
    for _ in 0..=draw.below(3) {
        let session = some_session(draw);
        let recent = ago(now, draw.below(20) * u32::try_from(HOUR).unwrap_or(0));
        let (id, entry) = match draw.below(12) {
            0..=4 => (
                session.id,
                json!({"name": *draw.pick(&["minou", "🐱 chat", "  Félix  "]), "seenAt": recent.0}),
            ),
            5 | 6 => (
                session.id,
                json!({"name": "minou", "seenAt": recent.to_f64() + 0.25}),
            ),
            7 => (
                session.id,
                json!({"name": "vieux", "seenAt": (now - Millis(31 * DAY)).0}),
            ),
            8 => (
                session.id,
                json!({"name": "tab\u{7}cat", "seenAt": recent.0}),
            ),
            9 => (session.id, json!({"name": "   ", "seenAt": recent.0})),
            10 => (session.id, json!("minou")),
            _ => (ODD_SESSION, json!({"name": "odd", "seenAt": recent.0})),
        };
        names.insert(id.to_owned(), entry);
    }
    json!({"version": version, "names": names}).to_string()
}

fn snapshot(draw: &mut Draw, now: Millis) -> String {
    let mut sessions = Vec::new();
    let mut notices = Vec::new();
    for session in SESSIONS {
        if !draw.chance(45) {
            continue;
        }
        let state = *draw.pick(&STATES);
        let pid = if draw.chance(60) {
            json!(session.pid)
        } else {
            Value::Null
        };
        let last = match draw.below(3) {
            0 => whole(ago(now, draw.below(600_000))),
            1 => whole(now - Millis(3 * HOUR)),
            _ => Value::Null,
        };
        let since = whole(ago(now, 60_000 + draw.below(7_000_000)));
        let context = draw.pick(&[Value::Null, json!(42), json!(88.5)]).clone();
        sessions.push(json!({
            "id": session.id, "pid": pid, "procStart": "1000", "cwd": session.cwd,
            "derivedName": "shop-1", "givenName": null, "title": null, "aiTitle": null,
            "tracked": draw.chance(70), "state": state, "since": since, "seen": draw.chance(30),
            "uncertain": false, "waitConfirmed": draw.chance(30), "detail": "", "background": 0,
            "suspended": false, "forgottenAnnounced": false, "contextPct": context,
            "contextStep": 0, "cost": null, "shown": 0, "lastEventAt": last, "request": null,
        }));
        if matches!(state, "permission" | "question" | "failed" | "done") && draw.chance(50) {
            let due = if draw.chance(50) {
                ago(now, 2000)
            } else {
                now + Millis(500)
            };
            notices.push(json!({
                "key": format!("attn:{}", session.id), "kind": state, "dueAt": whole(due),
                "createdAt": whole(ago(now, 5000)), "sessionId": session.id, "stage": 0,
            }));
        }
    }
    let quota = if draw.chance(30) {
        json!({"fiveHour": {"pct": 42, "resetsAt": (now + Millis(2 * HOUR)).0, "at": ago(now, 600_000).0, "step": 0}, "sevenDay": null})
    } else {
        json!({"fiveHour": null, "sevenDay": null})
    };
    json!({
        "version": 1, "sessions": sessions, "notices": notices, "quota": quota,
        "quotaBackAt": null, "quotaBackWanted": false, "quotaBackDoneFor": null,
        "lastForgottenAt": null, "attentionPeak": 0,
    })
    .to_string()
}

pub(super) fn some_process(draw: &mut Draw) -> Option<ProcStat> {
    let (state, start) = match draw.below(10) {
        0..=3 => (ProcState::Running, ""),
        4 | 5 => (ProcState::Stopped, ""),
        6 | 7 => (ProcState::Missing, ""),
        8 => (ProcState::Running, "2000"),
        _ => return None,
    };
    Some(ProcStat {
        state,
        start_time: start.to_owned(),
        ppid: Some(1.0),
    })
}

pub(super) fn some_wiring(draw: &mut Draw) -> Result<Wiring, String> {
    draw.pick(&[
        Ok(Wiring::Hooked),
        Ok(Wiring::Hooked),
        Ok(Wiring::Outdated),
        Ok(Wiring::Unhooked),
        Ok(Wiring::Unhooked),
        Ok(Wiring::Absent),
        Err("setup unreadable".to_owned()),
    ])
    .clone()
}

pub(super) fn some_hookup(draw: &mut Draw) -> Result<Hookup, String> {
    match draw.below(4) {
        0 | 1 => Ok(Hookup {
            ok: true,
            message: "hooked up".to_owned(),
        }),
        2 => Ok(Hookup {
            ok: false,
            message: "settings are read-only".to_owned(),
        }),
        _ => Err("cannot write the settings".to_owned()),
    }
}

fn data(draw: &mut Draw, world: &mut Memory) {
    let data = paths().data;
    if draw.chance(4) {
        let broken = *draw.pick(&["[]", "not json", "null", "\"settings\""]);
        world.put(&format!("{data}/settings.json"), broken);
    } else if draw.chance(3) {
        let broken = *draw.pick(&["{}", "nope", "{\"phrases\": 3}"]);
        world.put(&format!("{data}/languages/fr.json"), broken);
    }
}

fn registry(draw: &mut Draw, world: &mut Memory, now: Millis) {
    let registry = paths().registry;
    if draw.chance(15) {
        world.rmdir(&registry);
        return;
    }
    for session in SESSIONS {
        if !draw.chance(55) {
            continue;
        }
        let text = record(draw, &session, now);
        world.put(&format!("{registry}/{}.json", session.pid), &text);
        if let Some(path) = title_path(&session).filter(|_| draw.chance(70)) {
            world.put(&path, &title(&session));
        }
    }
    if draw.chance(20) {
        world.put(&format!("{registry}/x.json"), "{}");
    }
    if draw.chance(10) {
        world.put(&format!("{registry}/55.json"), "{broken");
    }
}

fn runtime(draw: &mut Draw, world: &mut Memory, now: Millis) {
    let p = paths();
    world.mkdir(&p.runtime);
    if draw.chance(20) {
        world.put(&p.overflow, "");
    }
    for (name, text, mtime) in pending(draw, now, "p") {
        world.put_at(&format!("{}/{name}", p.events), &text, mtime);
    }
    if draw.chance(45) {
        world.put(&p.snapshot, &snapshot(draw, now));
    }
    for session in SESSIONS {
        if draw.chance(40) {
            let text = status(draw, session.id);
            world.put(&format!("{}/{}.json", p.status, session.id), &text);
        }
    }
}

fn configuration(draw: &mut Draw, world: &mut Memory, now: Millis) {
    let p = paths();
    if draw.chance(55) {
        world.put(&p.prefs, &prefs(draw));
    }
    if draw.chance(35) {
        world.put(&p.user_settings, &user_settings(draw));
    }
    if draw.chance(20) {
        let code = *draw.pick(&["fr", "en", "ja"]);
        let text = personal_language(draw);
        world.put(&format!("{}/language-{code}.json", p.config), &text);
    }
    if draw.chance(6) {
        world.put(&p.stop, "");
    }
    if draw.chance(25) {
        let at = stamp(ago(now, draw.below(600_000)), draw.chance(40));
        world.put(&p.marker, &at.to_string());
    }
    if draw.chance(50) {
        world.put(&p.names, &names(draw, now));
    }
}

fn host(draw: &mut Draw, world: &mut Memory) {
    let locale = draw
        .pick(&[
            Some("fr_FR.UTF-8"),
            Some("en_US.UTF-8"),
            Some("ja_JP.UTF-8"),
            Some("de_DE.UTF-8"),
            Some("C"),
            None,
        ])
        .map(str::to_owned);
    world.set_locale(locale);
    let language = draw
        .pick(&[Some("fr"), Some("en"), Some("ja"), Some("de"), None])
        .map(str::to_owned);
    world.set_default_language(language);
    world.set_wiring(some_wiring(draw));
    world.set_hookup(some_hookup(draw));
    for session in SESSIONS {
        if draw.chance(30) {
            world.set_process(session.pid, some_process(draw));
        }
    }
    if draw.chance(12) {
        let (operation, prefix) = *draw.pick(&FAULTS);
        world.fail(operation, prefix);
    }
}

pub(super) fn world(draw: &mut Draw, now: Millis) -> Memory {
    let mut world = default_world(now);
    data(draw, &mut world);
    if !draw.chance(30) {
        runtime(draw, &mut world, now);
    }
    registry(draw, &mut world, now);
    configuration(draw, &mut world, now);
    host(draw, &mut world);
    world
}

pub(super) fn simple_world(draw: &mut Draw, now: Millis) -> Memory {
    let p = paths();
    let mut world = default_world(now);
    world.mkdir(&p.runtime);
    if draw.chance(45) {
        let settle = *draw.pick(&[5, 10, 15, 1200]);
        world.put(&p.user_settings, &json!({"settleMs": settle}).to_string());
    }
    for session in SESSIONS {
        if draw.chance(50) {
            let text = record(draw, &session, now);
            world.put(&format!("{}/{}.json", p.registry, session.pid), &text);
            if let Some(path) = title_path(&session) {
                world.put(&path, &title(&session));
            }
        }
    }
    let wiring = draw
        .pick(&[
            Ok(Wiring::Hooked),
            Ok(Wiring::Hooked),
            Ok(Wiring::Unhooked),
            Ok(Wiring::Outdated),
        ])
        .clone();
    world.set_wiring(wiring);
    world
}
