use super::constants;
use pacha_core::host::Wiring;
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::time::Millis;
use pacha_oracle::brain::JsBrain;
use pacha_oracle::desk::{VERSION, default_world, paths};
use serde_json::json;

const A: &str = "a1b2c3d4-0000-4000-8000-000000000001";

const HARNESS: &str = r"
globalThis.__hops = (() => {
    let tick = 0;
    let log = [];
    let atBoot = false;
    let round = false;
    let watched = null;
    const note = label => log.push([label, tick]);
    const spin = () => {
        tick = 0;
        let k = 0;
        const step = () => {
            k += 1;
            tick = k;
            if (k < 300)
                Promise.resolve().then(step);
        };
        Promise.resolve().then(step);
    };
    const wrap = (owner, method, label) => {
        const original = owner[method];
        owner[method] = function (...args) {
            note(label(args));
            return original.apply(this, args);
        };
    };
    const leaf = path => String(path).split('/').pop();
    const ENGINE = ['processInfo', 'statusInfo', 'hookEvent', 'registryRecord', 'registryGone', 'registrySync',
        'sessionTitle', 'configure', 'command', 'requestRefresh', 'endReplay'];
    const engine = target => {
        for (const method of ENGINE)
            wrap(target, method, args => (method === 'command' ? `engine.command:${args[0]}` : `engine.${method}`));
    };
    const view = target => {
        for (const method of ['update', 'showBubble', 'hideBubble', 'applySettings', 'applyPrefs', 'destroy'])
            wrap(target, method, () => `view.${method}`);
    };
    const instrument = c => {
        for (const method of ['kind', 'ensureFolder', 'readBounded', 'readTail', 'writeText', 'remove', 'list'])
            wrap(c._files, method, args => `${method}:${leaf(args[0])}`);
        const platform = c._platform;
        wrap(platform, 'processInfo', () => 'processInfo');
        wrap(platform.requests, 'reply', () => 'reply');
        wrap(platform.setup, 'status', () => 'setupStatus');
        wrap(platform.setup, 'hookup', () => 'hookup');
        for (const method of ['log', 'warn', 'error'])
            wrap(platform, method, args => `${method}:${String(args[0]).split('\n')[0]}`);
        const create = platform.createView;
        platform.createView = function (...args) {
            note('createView');
            const created = create.apply(this, args);
            engine(c._engine);
            view(created);
            return created;
        };
        for (const method of ['_onError', '_enqueue', '_scanRegistry', 'pump', 'stop'])
            wrap(c, method, () => method);
        let chain = c._chain;
        Object.defineProperty(c, '_chain', {
            configurable: true,
            get() {
                note('chain');
                return chain;
            },
            set(value) {
                chain = value;
            },
        });
        if (c._engine) {
            engine(c._engine);
            view(c._view);
        }
    };
    const start = Conductor.prototype.start;
    Conductor.prototype.start = function (...args) {
        globalThis.__conductor = this;
        if (atBoot) {
            instrument(this);
            watched = this;
            log = [];
            spin();
        }
        return start.apply(this, args);
    };
    const run = Scheduler.prototype._run;
    Scheduler.prototype._run = function (...args) {
        const time = this._clock.now();
        const pausing = [...this._tasks].some(([key, task]) => key.startsWith('pause:') && task.time <= time);
        if (round && pausing) {
            round = false;
            log = [];
            spin();
            note('round');
        }
        return run.apply(this, args);
    };
    return {
        atBoot() {
            atBoot = true;
        },
        act(code) {
            const c = globalThis.__conductor;
            if (watched !== c) {
                instrument(c);
                watched = c;
            }
            log = [];
            spin();
            note('sync-start');
            (0, eval)(code)(c);
            note('sync-end');
        },
        round() {
            round = true;
        },
        log: () => log,
    };
})();
";

const CHECK: &str = "c => c._apply({type: 'checkProcess', pid: 101})";
const REPLY: &str = "c => c._apply({type: 'reply', requestId: 'r1', body: {decision: 'allow'}})";
const STATUS: &str = "c => c._readStatus('a1b2c3d4-0000-4000-8000-000000000001')";
const ENQUEUE_ONE: &str = "c => c._enqueue('/run/pacha/events/1.json', null)";
const ENQUEUE_TWO: &str = "c => { c._enqueue('/run/pacha/events/1.json', null); c._enqueue('/run/pacha/events/2.json', null); }";
const FLUSH_ONE: &str =
    "c => { c._registryPending.add('101.json'); c._flushRegistry().catch(e => c._onError(e)); }";
const FLUSH_TWO: &str = "c => { for (const n of ['101.json', '102.json']) c._registryPending.add(n); c._flushRegistry().catch(e => c._onError(e)); }";
const FLUSH_THREE: &str = "c => { for (const n of ['101.json', '102.json', '103.json']) c._registryPending.add(n); c._flushRegistry().catch(e => c._onError(e)); }";
const RELOAD: &str = "c => { c._reloadConfig().catch(e => c._onError(e)); }";
const SWITCH: &str = "c => c._act({type: 'language', value: 'en'})";
const ASK: &str = "c => { c._askHookup(); }";

const BOOT_ROW: [(&str, usize, i64); 13] = [
    ("readBounded:1.json", 0, 2),
    ("remove:1.json", 0, 3),
    ("_onError", 0, 4),
    ("readBounded:2.json", 0, 6),
    ("remove:2.json", 0, 7),
    ("_onError", 1, 8),
    ("list:sessions", 0, 11),
    ("readBounded:101.json", 0, 12),
    ("readTail:a1b2c3d4-0000-4000-8000-000000000001.jsonl", 0, 13),
    ("setupStatus", 0, 17),
    ("processInfo", 0, 18),
    ("view.applyPrefs", 0, 18),
    ("engine.processInfo", 0, 21),
];

struct Hops(Vec<(String, i64)>);

impl Hops {
    #[expect(
        clippy::unwrap_used,
        reason = "a harness log that does not read is a mistake in the test"
    )]
    fn read(brain: &JsBrain) -> Hops {
        Hops(serde_json::from_value(brain.eval("__hops.log()").unwrap()).unwrap())
    }

    #[expect(
        clippy::panic,
        reason = "a missing measurement ends the test with the log it searched"
    )]
    fn nth(&self, label: &str, index: usize) -> i64 {
        let seen: Vec<i64> = self
            .0
            .iter()
            .filter(|(name, _)| name == label)
            .map(|(_, hop)| *hop)
            .collect();
        *seen
            .get(index)
            .unwrap_or_else(|| panic!("no {label} number {index} in {:?}", self.0))
    }

    fn at(&self, label: &str) -> i64 {
        self.nth(label, 0)
    }

    #[expect(
        clippy::panic,
        reason = "a missing measurement ends the test with the log it searched"
    )]
    fn last(&self, label: &str) -> i64 {
        self.0
            .iter()
            .rev()
            .find(|(name, _)| name == label)
            .unwrap_or_else(|| panic!("no {label} in {:?}", self.0))
            .1
    }

    #[expect(
        clippy::panic,
        reason = "a missing measurement ends the test with the log it searched"
    )]
    fn starting(&self, prefix: &str) -> i64 {
        self.0
            .iter()
            .find(|(name, _)| name.starts_with(prefix))
            .unwrap_or_else(|| panic!("nothing starts with {prefix} in {:?}", self.0))
            .1
    }
}

fn file(folder: &str, name: &str) -> String {
    format!("{folder}/{name}")
}

fn event() -> String {
    json!({"hook_event_name": "UserPromptSubmit", "session_id": A, "cwd": "/home/x/Dev/shop", "prompt": "x"}).to_string()
}

fn record(pid: u64, cwd: bool) -> String {
    let mut record = json!({"pid": pid, "sessionId": A, "name": format!("shop-{pid}"), "status": "busy", "statusUpdatedAt": T0.0});
    if let Some(fields) = record.as_object_mut().filter(|_| cwd) {
        fields.insert("cwd".to_owned(), json!("/home/x/Dev/shop"));
    }
    record.to_string()
}

#[expect(
    clippy::unwrap_used,
    reason = "a JavaScript brain that fails to run the harness is a mistake in the test"
)]
fn hop_world(prepare: impl FnOnce(&mut Memory)) -> JsBrain {
    let mut world = default_world(T0);
    world.mkdir(&paths().runtime);
    world.set_wiring(Ok(Wiring::Unhooked));
    prepare(&mut world);
    let brain = JsBrain::new(world);
    brain.eval(HARNESS).unwrap();
    brain
}

#[expect(
    clippy::unwrap_used,
    reason = "a JavaScript brain that fails to run the harness is a mistake in the test"
)]
fn at_boot(prepare: impl FnOnce(&mut Memory)) -> Hops {
    let mut brain = hop_world(prepare);
    brain.eval("__hops.atBoot()").unwrap();
    brain.start(&paths(), VERSION, T0).unwrap();
    Hops::read(&brain)
}

#[expect(
    clippy::unwrap_used,
    reason = "a JavaScript brain that fails to run the harness is a mistake in the test"
)]
fn running(
    prepare: impl FnOnce(&mut Memory),
    later: impl FnOnce(&mut Memory),
    act: &str,
) -> JsBrain {
    let mut brain = hop_world(prepare);
    brain.start(&paths(), VERSION, T0).unwrap();
    later(&mut brain.world_mut());
    brain.eval(&format!("__hops.act({})", json!(act))).unwrap();
    brain
}

fn after(prepare: impl FnOnce(&mut Memory), act: &str) -> Hops {
    Hops::read(&running(prepare, |_| {}, act))
}

fn later(later: impl FnOnce(&mut Memory), act: &str) -> Hops {
    Hops::read(&running(|_| {}, later, act))
}

fn running_hops(found: &mut Vec<(&'static str, i64)>) {
    let p = paths();
    let check = after(|_| {}, CHECK);
    found.push(("CHECK_PROCESS_CALL", check.at("processInfo")));
    found.push(("CHECK_PROCESS_RESULT", check.at("engine.processInfo")));
    let failed = after(|world| world.fail(Operation::ProcessInfo, ""), CHECK);
    found.push(("CHECK_PROCESS_ERROR", failed.at("_onError")));
    found.push(("REPLY_CALL", after(|_| {}, REPLY).at("reply")));
    found.push((
        "REPLY_ERROR",
        after(|world| world.fail(Operation::Reply, ""), REPLY).at("_onError"),
    ));
    let prefs = after(
        |world| world.fail(Operation::WriteText, &p.prefs),
        "c => c._setPreference('sound', false)",
    );
    found.push(("UNAWAITED_ERROR", prefs.at("_onError")));
    let forget = after(
        |world| world.fail(Operation::Remove, &p.status),
        &format!("c => c._apply({{type: 'forget', sessionId: '{A}'}})"),
    );
    found.push(("UNAWAITED_ERROR", forget.at("_onError")));
    let names = after(
        |world| world.fail(Operation::WriteText, &p.names),
        &format!("c => c._touchNames(['{A}'], true)"),
    );
    found.push(("UNAWAITED_ERROR", names.at("_onError")));
    let save = after(
        |world| world.fail(Operation::WriteText, &p.snapshot),
        "c => c._scheduler._tasks.get('save').callback()",
    );
    found.push(("UNAWAITED_ERROR", save.at("_onError")));
    let status = after(
        |world| {
            world.put(
                &file(&p.status, &format!("{A}.json")),
                &json!({"session_id": A}).to_string(),
            );
        },
        STATUS,
    );
    found.push(("STATUS_RESULT", status.at("engine.statusInfo")));
    found.push((
        "STATUS_ERROR",
        after(
            |world| world.fail(Operation::ReadBounded, &p.status),
            STATUS,
        )
        .at("_onError"),
    ));
    let two = after(
        |world| {
            world.put(&file(&p.events, "1.json"), &event());
            world.put(&file(&p.events, "2.json"), &event());
        },
        ENQUEUE_TWO,
    );
    found.push(("CONSUME_READ", two.at("readBounded:1.json")));
    found.push(("CONSUME_NEXT_READ", two.at("readBounded:2.json")));
    let removed = after(
        |world| {
            world.put(&file(&p.events, "1.json"), &event());
            world.fail(Operation::Remove, &p.events);
        },
        ENQUEUE_ONE,
    );
    found.push(("CONSUME_PLAY", removed.at("engine.hookEvent")));
    found.push(("CONSUME_REMOVE_ERROR", removed.at("_onError")));
    let unread = after(
        |world| {
            world.put(&file(&p.events, "1.json"), &event());
            world.fail(Operation::ReadBounded, &p.events);
        },
        ENQUEUE_ONE,
    );
    found.push(("CONSUME_READ_ERROR", unread.at("_onError")));
    found.push((
        "QUEUED_FIRST",
        after(|_| {}, "c => c.stop()").at("remove:starting"),
    ));
    let marker = after(
        |_| {},
        "c => { c._scheduler._tasks.get('marker').callback(); c.stop(); }",
    );
    found.push(("QUEUED_FIRST", marker.nth("remove:starting", 0)));
    found.push(("QUEUED_SECOND", marker.nth("remove:starting", 1)));
}

#[expect(
    clippy::unwrap_used,
    reason = "a JavaScript brain that fails to run the harness is a mistake in the test"
)]
fn registry_hops(found: &mut Vec<(&'static str, i64)>) {
    let p = paths();
    let flushed = after(
        |world| {
            world.put(&file(&p.registry, "101.json"), &record(101, true));
            world.put(&file(&p.registry, "102.json"), &record(102, true));
        },
        FLUSH_TWO,
    );
    found.push(("FLUSH_RECORD", flushed.nth("engine.registryRecord", 0)));
    found.push(("FLUSH_SECOND_READ", flushed.at("readBounded:102.json")));
    found.push((
        "FLUSH_SECOND_RECORD",
        flushed.nth("engine.registryRecord", 1),
    ));
    found.push(("FLUSH_PUMP", flushed.at("pump")));
    found.push(("FLUSH_PROCESS_CALL", flushed.at("processInfo")));
    found.push(("FLUSH_PROCESS_RESULT", flushed.at("engine.processInfo")));
    found.push((
        "RECORD_RESUME",
        flushed.nth("engine.registryRecord", 0) - flushed.at("readBounded:101.json"),
    ));
    let gone = after(
        |world| world.fail(Operation::ReadBounded, &file(&p.registry, "102.json")),
        FLUSH_TWO,
    );
    found.push(("FLUSH_GONE", gone.at("engine.registryGone")));
    found.push(("FLUSH_ERROR", gone.at("_onError")));
    found.push((
        "FLUSH_READ_ERROR",
        gone.at("_onError") - gone.at("readBounded:102.json"),
    ));
    let three = later(
        |world| {
            for pid in [101, 102, 103] {
                world.put(
                    &file(&p.registry, &format!("{pid}.json")),
                    &record(pid, false),
                );
            }
            world.fail(Operation::ReadBounded, &file(&p.registry, "102.json"));
        },
        FLUSH_THREE,
    );
    found.push((
        "FLUSH_NEXT_READ_WITHOUT_TITLE",
        three.at("readBounded:102.json"),
    ));
    found.push((
        "AFTER_RECORD",
        three.at("readBounded:102.json") - three.at("engine.registryRecord"),
    ));
    let one = later(
        |world| world.put(&file(&p.registry, "101.json"), &record(101, false)),
        FLUSH_ONE,
    );
    found.push(("FLUSH_NEXT_READ_WITHOUT_TITLE", one.at("pump")));
    let untitled = later(
        |world| {
            world.put(&file(&p.registry, "101.json"), &record(101, true));
            world.fail(Operation::ReadTail, "");
        },
        FLUSH_ONE,
    );
    let warned = untitled.starting("warn:[pacha] unreadable session title");
    found.push(("FLUSH_TITLE_WARNING", warned));
    found.push((
        "TITLE_RESUME",
        warned - untitled.at("engine.registryRecord"),
    ));
    let both = later(
        |world| {
            world.put(&file(&p.registry, "101.json"), &record(101, true));
            world.put(&file(&p.registry, "102.json"), &record(102, true));
            world.fail(Operation::ReadTail, "");
        },
        FLUSH_TWO,
    );
    found.push((
        "AFTER_TITLE",
        both.at("readBounded:102.json") - both.starting("warn:[pacha] unreadable session title"),
    ));
    let mut retried = running(
        |_| {},
        |world| world.put(&file(&p.events, "1.json"), &partial()),
        ENQUEUE_ONE,
    );
    retried.eval("__hops.round()").unwrap();
    for _ in 0..20 {
        if !retried.ring(T0 + Millis(150)) {
            break;
        }
    }
    let round = Hops::read(&retried);
    assert_eq!(round.at("round"), 0);
    found.push(("RETRY_READ", round.at("readBounded:1.json")));
    found.push(("RETRY_PLAY", round.at("engine.hookEvent")));
}

fn partial() -> String {
    format!(
        "{{\"hook_event_name\": \"UserPromptSubmit\", \"session_id\": \"{A}\", \"cwd\": \"/x\", \"prompt\": \"abc"
    )
}

fn configuration_hops(found: &mut Vec<(&'static str, i64)>) {
    let p = paths();
    let reload = after(|_| {}, RELOAD);
    found.push(("RELOAD_READS", reload.at("readBounded:settings.json")));
    found.push(("RELOAD_APPLY", reload.at("engine.configure")));
    let settings = later(
        |world| world.fail(Operation::ReadBounded, &p.user_settings),
        RELOAD,
    );
    found.push(("RELOAD_SETTINGS_ERROR", settings.at("_onError")));
    let shipped = later(
        |world| world.fail(Operation::ReadBounded, &file(&p.data, "languages/fr.json")),
        RELOAD,
    );
    found.push(("RELOAD_LANGUAGE_ERROR", shipped.at("_onError")));
    let personal = later(
        |world| world.fail(Operation::ReadBounded, &file(&p.config, "language-fr.json")),
        RELOAD,
    );
    found.push(("RELOAD_LANGUAGE_ERROR", personal.at("_onError")));
    found.push((
        "RELOAD_KIND_ERROR",
        later(|world| world.fail(Operation::Kind, &p.stop), RELOAD).at("_onError"),
    ));
    found.push((
        "RELOAD_STOP",
        later(|world| world.put(&p.stop, ""), RELOAD).at("stop"),
    ));
    found.push((
        "SWITCH_LANGUAGE_APPLY",
        after(|_| {}, SWITCH).at("engine.configure"),
    ));
    let switched = later(
        |world| world.fail(Operation::ReadBounded, &file(&p.data, "languages/en.json")),
        SWITCH,
    );
    found.push(("SWITCH_LANGUAGE_ERROR", switched.at("_onError")));
    found.push((
        "HOOKUP_RESULT",
        after(|_| {}, "c => c._act({type: 'hookup'})").at("engine.command:hookupDone"),
    ));
    found.push((
        "ASK_HOOKUP_RESULT",
        after(|_| {}, ASK).at("view.applyPrefs"),
    ));
    let refused = later(|world| world.set_wiring(Err("nope".to_owned())), ASK);
    found.push(("ASK_HOOKUP_ERROR", refused.at("_onError")));
}

fn boot_hops(found: &mut Vec<(&'static str, i64)>) {
    let p = paths();
    let empty = at_boot(|_| {});
    let view = empty.at("createView");
    found.push(("QUEUED_FIRST", empty.at("writeText:starting") - view));
    found.push(("BOOT_REGISTRY_SCAN", empty.at("list:sessions") - view));
    found.push((
        "BOOT_REGISTRY_LISTED",
        empty.at("engine.registrySync") - view,
    ));
    found.push(("BOOT_REGISTRY_DONE", empty.last("chain") - view));
    found.push(("BOOT_END", empty.at("engine.endReplay") - view));
    let alone = at_boot(|world| world.rmdir(&p.registry));
    found.push((
        "BOOT_END_WITHOUT_REGISTRY",
        alone.at("engine.endReplay") - alone.at("createView"),
    ));
    let blind = at_boot(|world| world.fail(Operation::Watch, &p.events));
    found.push((
        "BOOT_FATAL_SYNC",
        blind.starting("error:") - blind.at("createView"),
    ));
    let unlisted = at_boot(|world| world.fail(Operation::List, &p.events));
    found.push((
        "BOOT_FATAL_AWAITED",
        unlisted.starting("error:") - unlisted.at("createView"),
    ));
    let unscanned = at_boot(|world| world.fail(Operation::List, &p.registry));
    found.push((
        "BOOT_FATAL_AWAITED",
        unscanned.starting("error:") - unscanned.at("list:sessions"),
    ));
    let unread = at_boot(|world| {
        world.put(&file(&p.registry, "101.json"), &record(101, true));
        world.fail(Operation::ReadBounded, &file(&p.registry, "101.json"));
    });
    found.push((
        "BOOT_FATAL_AWAITED",
        unread.starting("error:") - unread.at("readBounded:101.json"),
    ));
    let backlog = at_boot(|world| world.put_at(&file(&p.events, "1.json"), &event(), Millis(1)));
    found.push((
        "BOOT_BACKLOG_LISTED",
        backlog.at("_enqueue") - backlog.at("createView"),
    ));
    found.push((
        "BOOT_SCAN_AFTER_BACKLOG",
        backlog.at("list:sessions") - backlog.at("engine.hookEvent"),
    ));
    let titled = at_boot(|world| world.put(&file(&p.registry, "101.json"), &record(101, true)));
    let listed = titled.at("list:sessions");
    found.push((
        "SCAN_FIRST_READ",
        titled.at("readBounded:101.json") - listed,
    ));
    found.push(("SCAN_RECORD", titled.at("engine.registryRecord") - listed));
    found.push((
        "SCAN_AFTER_TITLE",
        titled.at("engine.registrySync") - listed,
    ));
    let bare = at_boot(|world| world.put(&file(&p.registry, "101.json"), &record(101, false)));
    found.push((
        "SCAN_AFTER_RECORD",
        bare.at("engine.registrySync") - bare.at("list:sessions"),
    ));
    let untitled = at_boot(|world| {
        world.put(&file(&p.registry, "101.json"), &record(101, true));
        world.fail(Operation::ReadTail, "");
    });
    let warned = untitled.starting("warn:[pacha] unreadable session title");
    found.push(("SCAN_TITLE_WARNING", warned - untitled.at("list:sessions")));
}

fn boot_row_differences() -> Vec<String> {
    let p = paths();
    let row = at_boot(|world| {
        world.put_at(&file(&p.events, "1.json"), &event(), Millis(1));
        world.put_at(&file(&p.events, "2.json"), &event(), Millis(2));
        world.put(&file(&p.registry, "101.json"), &record(101, true));
        world.fail(Operation::Remove, &p.events);
        world.fail(Operation::WriteText, &p.names);
    });
    let view = row.at("createView");
    BOOT_ROW
        .iter()
        .filter(|(label, index, hops)| row.nth(label, *index) - view != *hops)
        .map(|(label, index, hops)| {
            format!(
                "boot row {label} ({index}): plan +{hops}, QuickJS +{}",
                row.nth(label, *index) - view
            )
        })
        .collect()
}

pub(super) fn differences() -> Vec<String> {
    let mut wrong = Vec::new();
    let constants = constants::read(&mut wrong);
    let mut found = Vec::new();
    running_hops(&mut found);
    registry_hops(&mut found);
    configuration_hops(&mut found);
    boot_hops(&mut found);
    wrong.extend(constants.iter().filter_map(|(name, value)| {
        let seen: Vec<i64> = found
            .iter()
            .filter(|(other, _)| other == name)
            .map(|(_, hop)| *hop)
            .collect();
        (seen.is_empty() || seen.iter().any(|hop| hop != value))
            .then(|| format!("{name}: later.rs {value}, QuickJS {seen:?}"))
    }));
    wrong.extend(
        found
            .iter()
            .filter(|(name, _)| !constants.iter().any(|(other, _)| other == name))
            .map(|(name, hop)| format!("{name}: measured {hop}, not in later.rs")),
    );
    wrong.extend(boot_row_differences());
    wrong
}
