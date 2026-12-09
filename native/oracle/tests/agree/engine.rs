use crate::settings::{defaults, format, phrases};
use crate::steps::{
    Damage, Library, Move, Plan, Step, Tables, World, draw_moves, draw_wider_moves, draw_world,
    read_format,
};
use pacha_core::engine::{Action, BubbleClose, Engine, Entry};
use pacha_core::settings::{Phrases, Settings};
use pacha_core::text::{Format, one_line};
use pacha_core::time::Millis;
use pacha_oracle::{Draw, Js, Run, case_seed, difference, guarded, replay_hint};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const SEED: u32 = 111;

const WORLD_SEED: u32 = 121;

const SEQUENCES: usize = 50;

const MOVES: usize = 150;

const WAKEUPS: usize = 300;

const RECENT: usize = 10;

const UNTIMED: u32 = 25;

const T0: Millis = Millis(1_800_000_000_000);

const AGREE: &str = "the_engines_agree_on_random_event_sequences";

const WORLDS: &str = "the_engines_agree_on_random_worlds";

const DIFFER: &str = "the_engine_comparison_sees_a_difference";

const FLOORS: &[(&str, u64)] = &[
    ("bubble done", 109),
    ("bubble question", 181),
    ("bubble failed", 105),
    ("bubble permission", 136),
    ("bubble forgotten", 83),
    ("bubble forgottenMany", 6),
    ("bubble suspended", 13),
    ("bubble test", 3),
    ("bubble hello", 9),
    ("bubble sick", 8),
    ("bubble quota5h", 8),
    ("bubble quota5hHigh", 3),
    ("bubble quota7d", 1),
    ("bubble quota7dHigh", 1),
    ("bubble context", 5),
    ("bubble contextHigh", 1),
    ("bubble quotaBack", 22),
    ("bubble hookup", 7),
    ("bubble hookupUpdate", 8),
    ("bubble hookupDone", 8),
    ("bubble hookupFailed", 7),
    ("bubble removals", 727),
    ("cross restores", 137),
    ("replays", 137),
    ("stale quota lines", 8408),
    ("silenced quota returns", 10),
    ("quota resets filled later", 4),
    ("quota returns during a replay", 9),
];

const WORLD_FLOORS: &[(&str, u64)] = &[
    ("bubble permission", 401),
    ("bubble question", 436),
    ("bubble failed", 163),
    ("bubble done", 85),
    ("bubble doneMany", 67),
    ("bubble forgotten", 121),
    ("bubble forgottenMany", 29),
    ("bubble suspended", 6),
    ("bubble decided", 53),
    ("bubble hookup", 10),
    ("bubble hookupUpdate", 14),
    ("bubble hookupDone", 10),
    ("bubble hookupFailed", 10),
    ("bubble test", 39),
    ("bubble hello", 11),
    ("bubble sick", 11),
    ("bubble quota5h", 10),
    ("bubble quota5hHigh", 10),
    ("bubble quota7d", 2),
    ("bubble quota7dHigh", 11),
    ("bubble quotaBack", 26),
    ("bubble context", 10),
    ("bubble contextHigh", 7),
    ("reply gone", 249),
    ("reply allow", 18),
    ("reply deny", 23),
    ("reply answer", 11),
    ("effect readStatus", 1244),
    ("effect checkProcess", 2252),
    ("effect forget", 686),
    ("effect bubble", 1549),
    ("effect hideBubble", 1440),
    ("effect reply", 303),
    ("journal state", 3534),
    ("journal skipped", 43),
    ("journal muted", 621),
    ("journal bubble", 1549),
    ("journal seen", 45),
    ("bubble mood calm", 216),
    ("bubble mood happy", 258),
    ("bubble mood error", 173),
    ("bubble mood waiting", 548),
    ("bubble mood insisting", 135),
    ("bubble mood shouting", 154),
    ("bubble mood sick", 11),
    ("bubble mood quota", 34),
    ("bubble mood context", 17),
    ("view mood calm", 2468),
    ("view mood happy", 1124),
    ("view mood error", 847),
    ("view mood waiting", 5573),
    ("view mood insisting", 742),
    ("view mood shouting", 1635),
    ("view mood sick", 3785),
    ("hovered bubbles", 90),
    ("never bubbles", 182),
    ("configures", 34),
    ("cross restores", 131),
    ("damaged restores", 170),
    ("phrase fallbacks", 97),
    ("bubble removals", 1440),
    ("replays", 390),
    ("stale quota lines", 8079),
    ("silenced quota returns", 13),
    ("doneMany over three names", 29),
    ("wakeups", 3391),
    ("quota time unknown", 13),
    ("hovered under auto", 44),
    ("closed bubbles", 27),
    ("blank titles", 33),
    ("repeated titles", 21),
    ("empty buttons", 12),
    ("decision cards question", 17),
    ("decision cards command", 28),
    ("decision cards edit", 25),
    ("decision cards write", 27),
    ("decision cards other", 58),
    ("discreet during a card", 30),
    ("decide on a question or plan", 30),
    ("answer on a non-question", 25),
    ("request end on target", 21),
    ("request end with a wrong id", 7),
    ("request end without an id", 10),
    ("forgotten held by the gap", 19),
    ("reminder bubbles", 374),
    ("journal skipped with a kind", 32),
    ("quota resets filled later", 5),
    ("quota returns during a replay", 15),
    ("busy panels with agents", 2139),
];

const DRIVER: &str = r"
(() => {
    const {Engine} = globalThis.engine;
    const offset = t => (Math.floor(t / 3600000) % 2 === 0 ? 330 : -150);
    const clock = t => {
        const minutes = Math.floor(t / 60000) + offset(t);
        return ((minutes % 1440) + 1440) % 1440;
    };
    Date.prototype.getHours = function () {
        return Math.floor(clock(this.getTime()) / 60);
    };
    Date.prototype.getMinutes = function () {
        return clock(this.getTime()) % 60;
    };
    const environment = change => (change.closeMs === 'auto' ? {...change, closeMs: undefined} : change);
    let kept = null;
    let engine = null;
    const observe = at => ({
        effects: engine.drainEffects(),
        deadline: engine.nextDeadline(),
        bubbleShown: engine.bubbleShown,
        stats: engine.stats(),
        view: engine.view(at),
        snapshot: engine.snapshot(),
        journal: engine.journal().slice(-10),
    });
    globalThis.__drive = {
        start(settings, phrases, format) {
            kept = {settings, phrases, format};
            engine = new Engine({settings, phrases, format});
        },
        step(op) {
            switch (op.op) {
            case 'hook':
                engine.hookEvent(op.event, op.at);
                break;
            case 'record':
                engine.registryRecord(op.record, op.at);
                break;
            case 'gone':
                engine.registryGone(op.pid, op.at);
                break;
            case 'sync':
                engine.registrySync(op.pids, op.at);
                break;
            case 'process':
                engine.processInfo(op.pid, op.info, op.at);
                break;
            case 'status':
                engine.statusInfo(op.info, op.at);
                break;
            case 'act':
                engine.action(op.action, op.at);
                break;
            case 'command':
                engine.command(op.name, op.at, op.vars);
                break;
            case 'environment':
                engine.setEnvironment(environment(op.change), op.at);
                break;
            case 'refresh':
                engine.requestRefresh(op.at);
                break;
            case 'beginReplay':
                engine.beginReplay();
                break;
            case 'endReplay':
                engine.endReplay(op.at);
                break;
            case 'tick':
                engine.tick(op.at);
                break;
            case 'nickname':
                engine.setNickname(op.sessionId, op.name);
                break;
            case 'title':
                engine.sessionTitle(op.sessionId, op.title, op.at);
                break;
            case 'configure':
                engine.configure({settings: op.settings, phrases: op.phrases, format: op.format});
                kept = {
                    settings: op.settings || kept.settings,
                    phrases: op.phrases || kept.phrases,
                    format: op.format || kept.format,
                };
                break;
            case 'restore':
                engine = new Engine({...kept});
                engine.restore(op.snapshot, op.at);
                break;
            default:
                throw new Error(`unknown step ${op.op}`);
            }
            return observe(op.at);
        },
        journal() {
            return engine.journal();
        },
    };
})();
";

#[derive(Clone, Copy)]
struct Place {
    name: &'static str,
    run: Run,
    sequence: usize,
    round: usize,
}

impl Place {
    fn whereabouts(self) -> String {
        format!(
            "sequence {} of seed {}, move {}",
            self.sequence, self.run.seed, self.round
        )
    }

    #[expect(
        clippy::panic,
        reason = "a disagreement ends the run with what it takes to replay it"
    )]
    fn differ(self, step: &Value, path: &str) -> ! {
        panic!(
            "the engines differ in {}\n  step: {step}\n  first difference: {path}\n  replay: {}",
            self.whereabouts(),
            replay_hint(self.name, self.run, self.sequence)
        )
    }

    #[expect(
        clippy::panic,
        reason = "an exception in the JavaScript engine ends the run with what it takes to replay it"
    )]
    fn threw(self, step: &Value, message: &str) -> ! {
        panic!(
            "the JavaScript engine threw in {}: {message}\n  step: {step}\n  replay: {}",
            self.whereabouts(),
            replay_hint(self.name, self.run, self.sequence)
        )
    }

    #[expect(
        clippy::panic,
        reason = "a panic in the Rust engine ends the run with what it takes to replay it"
    )]
    fn panicked(self, step: &Value, message: &str) -> ! {
        panic!(
            "the Rust engine panicked in {}: {message}\n  step: {step}\n  replay: {}",
            self.whereabouts(),
            replay_hint(self.name, self.run, self.sequence)
        )
    }

    #[expect(
        clippy::panic,
        reason = "an engine that keeps asking to wake up ends the run with what it takes to replay it"
    )]
    fn stuck(self, step: &Value, target: Millis) -> ! {
        panic!(
            "the engines woke up more than {WAKEUPS} times before {} in {}\n  step: {step}\n  replay: {}",
            target.0,
            self.whereabouts(),
            replay_hint(self.name, self.run, self.sequence)
        )
    }
}

struct Scene<'a> {
    at: Millis,
    stepped: bool,
    phrases: &'a Phrases,
    settings: &'a Settings,
    entries: &'a [Entry],
    keys: &'a [String],
}

#[derive(Default)]
struct Tally {
    counts: BTreeMap<String, u64>,
    fixed_close: bool,
    card: bool,
    replaying: bool,
}

impl Tally {
    fn add(&mut self, name: &str) {
        let count = self.counts.entry(name.to_owned()).or_default();
        *count = count.saturating_add(1);
    }

    fn count(&self, name: &str) -> u64 {
        self.counts.get(name).copied().unwrap_or(0)
    }

    fn merge(&mut self, other: Tally) {
        for (name, count) in other.counts {
            let total = self.counts.entry(name).or_default();
            *total = total.saturating_add(count);
        }
    }

    fn before(&mut self, step: &Step, before: &Value) {
        let shown = before.get("bubbleShown") == Some(&Value::Bool(true));
        match step {
            Step::Act(Action::BubbleHover { on: true }) if shown => {
                self.add("hovered bubbles");
                if !self.fixed_close {
                    self.add("hovered under auto");
                }
            }
            Step::Act(Action::BubbleClosed) if shown => self.add("closed bubbles"),
            Step::Act(Action::Decide { request_id, .. }) => {
                if held(before, request_id).is_some_and(|kind| kind == "question" || kind == "plan")
                {
                    self.add("decide on a question or plan");
                }
            }
            Step::Act(Action::Answer { request_id, .. }) => {
                if held(before, request_id).is_some_and(|kind| kind != "question") {
                    self.add("answer on a non-question");
                }
            }
            Step::Hook(event) if event.event == "RequestEnd" => {
                let holding = session(before, &event.session_id)
                    .and_then(|session| session.pointer("/request/id"))
                    .and_then(Value::as_str);
                match (holding, event.request_id.as_deref()) {
                    (Some(_), None) => self.add("request end without an id"),
                    (Some(held), Some(ended)) if held != ended => {
                        self.add("request end with a wrong id");
                    }
                    (Some(_), Some(_)) => self.add("request end on target"),
                    _ => {}
                }
            }
            Step::Title(id, title) => {
                let clean = one_line(title);
                let known = session(before, id)
                    .and_then(|session| session.get("aiTitle"))
                    .and_then(Value::as_str);
                if clean.is_empty() {
                    self.add("blank titles");
                } else if known == Some(clean.as_str()) {
                    self.add("repeated titles");
                }
            }
            Step::Environment(change) => {
                let discreet = before.pointer("/view/discreet").and_then(Value::as_bool);
                if self.card
                    && change
                        .discreet
                        .is_some_and(|wanted| Some(wanted) != discreet)
                {
                    self.add("discreet during a card");
                }
                if let Some(close) = change.close {
                    self.fixed_close = close != BubbleClose::Auto;
                }
            }
            Step::Configure(..) => self.add("configures"),
            Step::BeginReplay => self.replaying = true,
            Step::EndReplay => self.replaying = false,
            _ => {}
        }
    }

    fn observe(&mut self, before: &Value, after: &Value, scene: &Scene) {
        let mut card = None;
        let effects = after.get("effects").and_then(Value::as_array);
        for effect in effects.into_iter().flatten() {
            let kind = effect.get("type").and_then(Value::as_str).unwrap_or("");
            self.add(&format!("effect {kind}"));
            match kind {
                "bubble" => {
                    self.bubble(effect, before, scene);
                    card = Some(effect.get("decision").is_some_and(|card| !card.is_null()));
                }
                "hideBubble" => self.add("bubble removals"),
                "reply" => {
                    let body = effect.pointer("/body/decision").and_then(Value::as_str);
                    self.add(&format!("reply {}", body.unwrap_or("")));
                }
                _ => {}
            }
        }
        if after.get("bubbleShown") != Some(&Value::Bool(true)) {
            self.card = false;
        } else if let Some(card) = card {
            self.card = card;
        }
        let mood = after.pointer("/view/mood").and_then(Value::as_str);
        self.add(&format!("view mood {}", mood.unwrap_or("")));
        for line in ["fiveHour", "sevenDay"] {
            if after.pointer(&format!("/view/quota/{line}/stale")) == Some(&Value::Bool(true)) {
                self.add("stale quota lines");
            }
            if unknown_time(before, after, line) {
                self.add("quota time unknown");
            }
        }
        if scene.stepped && filled_reset(before, after) {
            self.add("quota resets filled later");
        }
        let back = "/snapshot/quotaBackDoneFor";
        let returned = before.pointer(back) != after.pointer(back);
        if returned && week_spent(after, scene.at) {
            self.add("silenced quota returns");
        }
        if returned && self.replaying {
            self.add("quota returns during a replay");
        }
        if busy_with_agents(after) {
            self.add("busy panels with agents");
        }
        for entry in scene.entries {
            self.entry(entry);
        }
    }

    fn bubble(&mut self, effect: &Value, before: &Value, scene: &Scene) {
        let kind = effect.get("kind").and_then(Value::as_str).unwrap_or("");
        self.add(&format!("bubble {kind}"));
        if kind == "doneMany" && done_notices(before) >= 4 {
            self.add("doneMany over three names");
        }
        let mood = effect.get("mood").and_then(Value::as_str).unwrap_or("");
        self.add(&format!("bubble mood {mood}"));
        if effect.get("hideAt").is_some_and(Value::is_null) {
            self.add("never bubbles");
        }
        if effect.get("stage").and_then(Value::as_u64).unwrap_or(0) >= 1 {
            self.add("reminder bubbles");
        }
        let first = effect.pointer("/lines/0").and_then(Value::as_str);
        if first.is_some_and(|line| scene.keys.iter().any(|key| key == line)) {
            self.add("phrase fallbacks");
        }
        if let Some(card) = effect.pointer("/decision/kind").and_then(Value::as_str) {
            self.add(&format!("decision cards {card}"));
        }
        let buttons: &[&str] = match kind {
            "hookup" => &["hookup", "later"],
            "hookupUpdate" => &["update", "later"],
            _ => &[],
        };
        if buttons
            .iter()
            .any(|button| scene.phrases.button(button) == Some(""))
        {
            self.add("empty buttons");
        }
        let last = before
            .pointer("/snapshot/lastForgottenAt")
            .and_then(Value::as_i64);
        let gap = scene.settings.forgotten_gap_ms;
        if (kind == "forgotten" || kind == "forgottenMany")
            && gap > Millis(0)
            && last.is_some_and(|last| Millis(last) + gap == scene.at)
        {
            self.add("forgotten held by the gap");
        }
    }

    fn entry(&mut self, entry: &Entry) {
        let what = match entry {
            Entry::State { .. } => "state",
            Entry::Skipped { kind, .. } => {
                if kind.is_some() {
                    self.add("journal skipped with a kind");
                }
                "skipped"
            }
            Entry::Muted { .. } => "muted",
            Entry::Bubble { .. } => "bubble",
            Entry::Seen { .. } => "seen",
        };
        self.add(&format!("journal {what}"));
    }

    #[expect(
        clippy::print_stderr,
        reason = "the counts of the run are read in its output"
    )]
    fn report(&self, name: &str) {
        for (count_name, count) in &self.counts {
            eprintln!("{name}: {count_name}: {count}");
        }
    }

    fn check(&self, floors: &[(&str, u64)]) {
        let missed: Vec<String> = floors
            .iter()
            .filter(|&&(name, floor)| self.count(name) < floor)
            .map(|&(name, floor)| format!("{name} {} < {floor}", self.count(name)))
            .collect();
        assert!(
            missed.is_empty(),
            "the run fell below its floors: {}",
            missed.join(", ")
        );
    }
}

fn sessions(observation: &Value) -> impl Iterator<Item = &Value> {
    observation
        .pointer("/snapshot/sessions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn session<'a>(observation: &'a Value, id: &str) -> Option<&'a Value> {
    sessions(observation).find(|session| session.get("id").and_then(Value::as_str) == Some(id))
}

fn held<'a>(observation: &'a Value, request_id: &str) -> Option<&'a str> {
    sessions(observation)
        .filter_map(|session| session.get("request"))
        .find(|request| request.get("id").and_then(Value::as_str) == Some(request_id))
        .and_then(|request| request.get("kind"))
        .and_then(Value::as_str)
}

fn done_notices(observation: &Value) -> usize {
    observation
        .pointer("/snapshot/notices")
        .and_then(Value::as_array)
        .map_or(0, |notices| {
            notices
                .iter()
                .filter(|notice| notice.get("kind").and_then(Value::as_str) == Some("done"))
                .count()
        })
}

fn unknown_time(before: &Value, after: &Value, line: &str) -> bool {
    let path = format!("/snapshot/quota/{line}");
    let (Some(old), Some(new)) = (before.pointer(&path), after.pointer(&path)) else {
        return false;
    };
    let step = |reading: &Value| reading.get("step").and_then(Value::as_f64);
    let raised = match (step(old), step(new)) {
        (Some(old), Some(new)) => new > old,
        _ => false,
    };
    raised
        && old.get("resetsAt").is_some_and(Value::is_null)
        && new.get("resetsAt").is_some_and(Value::is_null)
}

fn filled_reset(before: &Value, after: &Value) -> bool {
    let path = "/snapshot/quota/fiveHour/resetsAt";
    before.pointer(path).is_some_and(Value::is_null)
        && after.pointer(path).is_some_and(Value::is_number)
}

fn busy_with_agents(observation: &Value) -> bool {
    observation
        .pointer("/view/sessions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|line| {
            line.get("state").and_then(Value::as_str) == Some("busy")
                && line
                    .get("background")
                    .and_then(Value::as_u64)
                    .is_some_and(|agents| agents > 0)
        })
}

fn week_spent(observation: &Value, at: Millis) -> bool {
    let week = observation.pointer("/snapshot/quota/sevenDay");
    let pct = week
        .and_then(|week| week.get("pct"))
        .and_then(Value::as_f64);
    let resets_at = week
        .and_then(|week| week.get("resetsAt"))
        .and_then(Value::as_i64);
    pct.is_some_and(|pct| pct >= 100.0) && resets_at.is_some_and(|resets_at| resets_at > at.0)
}

struct Duel {
    place: Place,
    js: Js,
    settings: Settings,
    phrases: Phrases,
    format: Format,
    engine: Engine,
    javascript: Value,
    rust: Value,
    tally: Tally,
    keys: Vec<String>,
    journal_seen: usize,
    journal_last: Option<Entry>,
}

impl Duel {
    #[expect(
        clippy::expect_used,
        reason = "settings merged from the shipped table that do not read are a mistake in the test"
    )]
    fn start(place: Place, tables: Tables, keys: Vec<String>) -> Duel {
        let js = Js::new();
        if let Err(message) = js.eval(DRIVER) {
            place.threw(&json!({"op": "driver"}), &message);
        }
        let settings = Settings::read(&tables.settings).expect("the drawn settings to read");
        let phrases = Phrases::read(&tables.phrases);
        let format = read_format(&tables.format);
        let values = [
            Value::Object(tables.settings),
            Value::Object(tables.phrases),
            Value::Object(tables.format),
        ];
        if let Err(message) = js.call("__drive.start", &values) {
            place.threw(&json!({"op": "start"}), &message);
        }
        let engine = Engine::new(settings.clone(), phrases.clone(), format.clone());
        Duel {
            place,
            js,
            settings,
            phrases,
            format,
            engine,
            javascript: Value::Null,
            rust: Value::Null,
            tally: Tally::default(),
            keys,
            journal_seen: 0,
            journal_last: None,
        }
    }

    fn call(&mut self, at: Millis, step: &Step) {
        let op = step.javascript(at);
        let brief =
            matches!(step, Step::Configure(..)).then(|| json!({"op": "configure", "at": at}));
        let shown = brief.as_ref().unwrap_or(&op);
        let javascript = self.step(&op, shown);
        self.tally.before(step, &self.rust);
        let place = self.place;
        let rust = guarded(|| {
            step.apply(&mut self.engine, at);
            if let Step::Configure(settings, phrases, format) = step {
                self.keep(settings.as_ref(), phrases.as_ref(), format.as_ref());
            }
            self.observe(at)
        })
        .unwrap_or_else(|message| place.panicked(shown, &message));
        if matches!(step, Step::BeginReplay) {
            self.tally.add("replays");
        }
        let entries = self.fresh();
        self.settle(shown, javascript, rust, at, &entries, true);
    }

    fn keep(
        &mut self,
        settings: Option<&Map<String, Value>>,
        phrases: Option<&Map<String, Value>>,
        format: Option<&Map<String, Value>>,
    ) {
        if let Some(settings) = settings.and_then(Settings::read) {
            self.settings = settings;
        }
        if let Some(phrases) = phrases {
            self.phrases = Phrases::read(phrases);
        }
        if let Some(format) = format {
            self.format = read_format(format);
        }
    }

    fn step(&self, op: &Value, shown: &Value) -> Value {
        let place = self.place;
        self.js
            .call("__drive.step", std::slice::from_ref(op))
            .unwrap_or_else(|message| place.threw(shown, &message))
    }

    fn observe(&mut self, at: Millis) -> Value {
        let effects = self.engine.drain_effects();
        let journal = self.engine.journal();
        let recent = journal
            .get(journal.len().saturating_sub(RECENT)..)
            .unwrap_or_default();
        json!({
            "effects": effects,
            "deadline": self.engine.next_deadline(),
            "bubbleShown": self.engine.bubble_shown(),
            "stats": self.engine.stats(),
            "view": self.engine.view(at),
            "snapshot": self.engine.snapshot(),
            "journal": recent,
        })
    }

    fn fresh(&mut self) -> Vec<Entry> {
        let journal = self.engine.journal();
        let start = if journal.len() > self.journal_seen {
            self.journal_seen
        } else {
            self.journal_last.as_ref().map_or(0, |last| {
                journal
                    .iter()
                    .rposition(|entry| entry == last)
                    .map_or(0, |index| index + 1)
            })
        };
        let fresh = journal.get(start..).unwrap_or_default().to_vec();
        self.journal_seen = journal.len();
        self.journal_last = journal.last().cloned();
        fresh
    }

    fn settle(
        &mut self,
        shown: &Value,
        javascript: Value,
        rust: Value,
        at: Millis,
        entries: &[Entry],
        stepped: bool,
    ) {
        if let Some(path) = difference(&javascript, &rust) {
            self.place.differ(shown, &path);
        }
        let scene = Scene {
            at,
            stepped,
            phrases: &self.phrases,
            settings: &self.settings,
            entries,
            keys: &self.keys,
        };
        self.tally.observe(&self.rust, &rust, &scene);
        self.javascript = javascript;
        self.rust = rust;
    }

    fn advance(&mut self, from: Millis, target: Millis) {
        let mut at = from;
        let mut wakeups = 0;
        while let Some(next) = self.engine.next_deadline().filter(|next| *next <= target) {
            if wakeups == WAKEUPS {
                self.place.stuck(&json!({"op": "tick", "at": next}), target);
            }
            at = at.max(next);
            self.call(at, &Step::Tick);
            self.tally.add("wakeups");
            wakeups += 1;
        }
        self.call(target, &Step::Tick);
    }

    fn fresh_engine(&mut self) {
        self.engine = Engine::new(
            self.settings.clone(),
            self.phrases.clone(),
            self.format.clone(),
        );
        self.journal_seen = 0;
        self.journal_last = None;
        self.tally.fixed_close = false;
        self.tally.replaying = false;
    }

    fn restore(&mut self, at: Millis) {
        self.journals();
        let shown = json!({"op": "restore", "at": at});
        let ours = self.rust.get("snapshot").cloned().unwrap_or_default();
        let theirs = self.javascript.get("snapshot").cloned().unwrap_or_default();
        let op = json!({"op": "restore", "at": at, "snapshot": ours});
        let javascript = self.step(&op, &shown);
        let place = self.place;
        let rust = guarded(|| {
            self.fresh_engine();
            self.engine.restore(&theirs, at);
            self.observe(at)
        })
        .unwrap_or_else(|message| place.panicked(&shown, &message));
        self.tally.add("cross restores");
        self.settle(&shown, javascript, rust, at, &[], false);
    }

    fn damaged(&mut self, at: Millis, damages: &[Damage]) {
        self.journals();
        let shown = json!({"op": "restore", "at": at, "damages": format!("{damages:?}")});
        let mut copy = self.javascript.get("snapshot").cloned().unwrap_or_default();
        for damage in damages {
            damage.apply(&mut copy);
        }
        let op = json!({"op": "restore", "at": at, "snapshot": copy});
        let javascript = self.step(&op, &shown);
        let place = self.place;
        let rust = guarded(|| {
            self.fresh_engine();
            if let Some(copy) = op.get("snapshot") {
                self.engine.restore(copy, at);
            }
            self.observe(at)
        })
        .unwrap_or_else(|message| place.panicked(&shown, &message));
        self.tally.add("damaged restores");
        self.settle(&shown, javascript, rust, at, &[], false);
    }

    fn journals(&self) {
        let shown = json!({"op": "journal"});
        let place = self.place;
        let javascript = self
            .js
            .call("__drive.journal", &[])
            .unwrap_or_else(|message| place.threw(&shown, &message));
        let rust = json!(self.engine.journal());
        if let Some(path) = difference(&javascript, &rust) {
            place.differ(&shown, &path);
        }
    }
}

fn shipped() -> Tables {
    Tables {
        settings: defaults(),
        phrases: phrases(),
        format: format(),
    }
}

fn start_world() -> World {
    World {
        at: T0,
        quiet: false,
        discreet: false,
        sick: false,
        close: BubbleClose::Auto,
    }
}

fn play(
    mut duel: Duel,
    draw: &mut Draw,
    mut pick_moves: impl FnMut(&mut Draw, &World) -> (Millis, Vec<Move>),
) -> Tally {
    let mut world = start_world();
    duel.call(T0, &Step::Tick);
    for round in 0..MOVES {
        duel.place.round = round;
        let (target, moves) = pick_moves(draw, &world);
        duel.advance(world.at, target);
        world.at = target;
        for chosen in moves {
            match chosen {
                Move::Call(at, step) => {
                    duel.call(at, &step);
                    world.follow(&step);
                    world.at = world.at.max(at);
                }
                Move::Restore(at) => {
                    duel.restore(at);
                    world.at = at;
                }
                Move::Damaged(at, damages) => {
                    duel.damaged(at, &damages);
                    world.at = at;
                }
            }
        }
    }
    duel.place.round = MOVES;
    let forgotten = duel.settings.forgotten_ms;
    duel.advance(world.at, world.at + forgotten + forgotten);
    duel.journals();
    duel.tally
}

fn some_hook(draw: &mut Draw, world: &World) -> Step {
    loop {
        let (_, moves) = draw_moves(draw, world);
        for chosen in moves {
            if let Move::Call(_, step @ Step::Hook(_)) = chosen {
                return step;
            }
        }
    }
}

fn finish(tally: &Tally, name: &str, run: Run, seed: u32, floors: &[(&str, u64)]) {
    tally.report(name);
    if run.covers(seed, SEQUENCES) {
        tally.check(floors);
    }
}

#[test]
fn the_engines_agree_on_random_event_sequences() {
    let run = Run::from_environment(SEED, SEQUENCES);
    let library = Library::shipped();
    let mut tally = Tally::default();
    for sequence in run.indexes() {
        let place = Place {
            name: AGREE,
            run,
            sequence,
            round: 0,
        };
        let mut draw = Draw::new(case_seed(run.seed, sequence));
        let duel = Duel::start(place, shipped(), library.keys().to_vec());
        tally.merge(play(duel, &mut draw, draw_moves));
    }
    finish(&tally, AGREE, run, SEED, FLOORS);
}

#[test]
fn the_engines_agree_on_random_worlds() {
    let run = Run::from_environment(WORLD_SEED, SEQUENCES);
    let library = Library::shipped();
    let mut tally = Tally::default();
    for sequence in run.indexes() {
        let place = Place {
            name: WORLDS,
            run,
            sequence,
            round: 0,
        };
        let mut draw = Draw::new(case_seed(run.seed, sequence));
        let tables = draw_world(&mut draw, &library);
        let plan = Plan {
            library: &library,
            untimed: draw.chance(UNTIMED),
        };
        let duel = Duel::start(place, tables, library.keys().to_vec());
        tally.merge(play(duel, &mut draw, |draw, world| {
            draw_wider_moves(draw, world, &plan)
        }));
    }
    finish(&tally, WORLDS, run, WORLD_SEED, WORLD_FLOORS);
}

#[test]
#[should_panic(expected = "the engines differ")]
fn the_engine_comparison_sees_a_difference() {
    let run = Run {
        seed: SEED,
        cases: 1,
        case: None,
    };
    let mut duel = Duel::start(
        Place {
            name: DIFFER,
            run,
            sequence: 0,
            round: 0,
        },
        shipped(),
        Vec::new(),
    );
    duel.call(T0, &Step::Tick);
    let extra = some_hook(&mut Draw::new(run.seed), &start_world());
    extra.apply(&mut duel.engine, T0);
    duel.call(T0 + Millis(1), &Step::Tick);
}
