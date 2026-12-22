pub mod brain;
pub mod desk;
pub mod quickjs;

use crate::quickjs::{Modules, describe};
use pacha_core::js;
use rquickjs::{CatchResultExt, Context, Function, Module, Runtime};
use serde_json::{Value, json};

const SETUP: &str = r"
import * as text from './core/text.js';
import * as settings from './core/settings.js';
import * as reader from './core/reader.js';
import * as engine from './core/engine.js';
import * as director from './core/director.js';
import * as yarn from './core/yarn.js';

globalThis.text = text;
globalThis.settings = settings;
globalThis.reader = reader;
globalThis.engine = engine;
globalThis.director = director;
globalThis.yarn = yarn;

const SPECIAL = {'$NaN': NaN, '$Infinity': Infinity, '$-Infinity': -Infinity};
globalThis.__revive = value => {
    if (typeof value === 'string' && Object.prototype.hasOwnProperty.call(SPECIAL, value))
        return SPECIAL[value];
    if (Array.isArray(value))
        return value.map(globalThis.__revive);
    if (value !== null && typeof value === 'object')
        return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, globalThis.__revive(item)]));
    return value;
};

const tidy = (key, value) => {
    if (typeof value === 'string')
        return text.wellFormed(value);
    if (value === null || typeof value !== 'object' || Array.isArray(value))
        return value;
    if (Object.keys(value).every(name => text.wellFormed(name) === name))
        return value;
    return Object.fromEntries(Object.entries(value).map(([name, item]) => [text.wellFormed(name), item]));
};

globalThis.__oracle = (path, args) => {
    let owner = globalThis;
    let target = globalThis;
    for (const name of path.split('.')) {
        owner = target;
        target = target[name];
    }
    const answer = JSON.stringify(Reflect.apply(target, owner, JSON.parse(args)), tidy);
    return answer === undefined ? 'null' : answer;
};
";

pub const POOL: &[&str] = &[
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L",
    "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4",
    "5", "6", "7", "8", "9", ".", "!", "?", "…", "*", "_", "`", "#", ">", "-", "+", "(", ")", "[",
    "]", "«", "»", "\"", "'", ":", ";", ",", "{", "}", "/", "\\", " ", "\t", "\n", "\r", "\u{a0}",
    "\u{85}", "\u{2028}", "\u{3000}", "\u{feff}", "é", "ß", "猫", "ー", "？", "🐱", "👍🏽",
    "e\u{301}", "\u{1}", "\u{1b}", "\u{7f}", "\u{9f}", "\u{202e}", "\u{2066}",
];

const KEYS: &[&str] = &[
    "a",
    "b",
    "name",
    "",
    " ",
    "__proto__",
    "constructor",
    "-1",
    "1.5",
    "01",
    "é",
    "猫",
];

const CONTROLS: &[char] = &[
    '\u{0}', '\u{8}', '\u{b}', '\u{c}', '\u{1f}', '\u{1}', '\u{7f}',
];

const SEED_VARIABLE: &str = "PACHA_ORACLE_SEED";

const CASES_VARIABLE: &str = "PACHA_ORACLE_CASES";

const CASE_VARIABLE: &str = "PACHA_ORACLE_CASE";

pub struct Js {
    context: Context,
}

impl Js {
    #[expect(
        clippy::panic,
        reason = "the oracle has nothing to compare without its interpreter"
    )]
    pub fn new() -> Js {
        match Js::start() {
            Ok(js) => js,
            Err(message) => panic!("the JavaScript core does not start: {message}"),
        }
    }

    fn start() -> Result<Js, String> {
        let runtime = Runtime::new().map_err(|error| error.to_string())?;
        runtime.set_memory_limit(48 * 1024 * 1024);
        runtime.set_max_stack_size(512 * 1024);
        runtime.set_loader(Modules::embedded(), Modules::embedded());
        let context = Context::full(&runtime).map_err(|error| error.to_string())?;
        context.with(|ctx| {
            Module::evaluate(ctx.clone(), "oracle.js", SETUP)
                .and_then(|promise| promise.finish::<()>())
                .catch(&ctx)
                .map_err(describe)
        })?;
        Ok(Js { context })
    }

    pub fn call(&self, path: &str, args: &[Value]) -> Result<Value, String> {
        let args = serde_json::to_string(args).map_err(|error| error.to_string())?;
        let answer = self.context.with(|ctx| -> Result<String, String> {
            let oracle: Function = ctx
                .globals()
                .get("__oracle")
                .catch(&ctx)
                .map_err(describe)?;
            oracle.call((path, args)).catch(&ctx).map_err(describe)
        })?;
        serde_json::from_str(&answer)
            .map_err(|error| format!("unreadable answer {answer}: {error}"))
    }

    pub fn eval(&self, code: &str) -> Result<Value, String> {
        self.call("eval", &[Value::from(code)])
    }

    pub fn install_clock(&self) -> Result<(), String> {
        self.context.with(|ctx| brain::install_clock(&ctx))
    }
}

impl Default for Js {
    fn default() -> Js {
        Js::new()
    }
}

#[derive(Debug, Clone)]
pub struct Draw {
    state: u32,
}

impl Draw {
    pub fn new(seed: u32) -> Draw {
        Draw { state: seed }
    }

    #[expect(
        clippy::should_implement_trait,
        reason = "the stream never ends, so a plain number reads better than an Option"
    )]
    pub fn next(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 0x3d));
        t ^ (t >> 14)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        let scaled = (u64::from(self.next()) * u64::from(n)) >> 32;
        u32::try_from(scaled).unwrap_or(0)
    }

    pub fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }

    #[expect(
        clippy::expect_used,
        reason = "drawing from an empty list is a mistake in the calling test"
    )]
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let count = u32::try_from(items.len()).unwrap_or(u32::MAX);
        let index = usize::try_from(self.below(count)).unwrap_or(0);
        items.get(index).expect("a list to draw from")
    }

    pub fn text(&mut self, longest: usize) -> String {
        let length = self.below(u32::try_from(longest).unwrap_or(u32::MAX).saturating_add(1));
        let odd = self.below(4) + 1;
        let mut out = String::new();
        for _ in 0..length {
            if self.below(4) < odd {
                out.push_str(self.pick(POOL));
            } else if self.chance(20) {
                out.push(' ');
            } else {
                out.push(char::from(b'a' + u8::try_from(self.below(26)).unwrap_or(0)));
            }
        }
        out
    }

    pub fn number(&mut self) -> f64 {
        let magnitude = match self.below(8) {
            0 => f64::from(self.below(1_000_001)),
            1 => f64::from(self.below(1_000_000)) + 0.5,
            2 => self.fraction() * self.power(0, 6),
            3 => f64::from(self.below(100_000)) / 100.0,
            4 => 0.0,
            5 => *self.pick(&[
                9_007_199_254_740_991.0,
                9_007_199_254_740_992.0,
                9_007_199_254_740_994.0,
                4_503_599_627_370_495.5,
                0.499_999_999_999_999_94,
                f64::from_bits(1e21_f64.to_bits() - 1),
                1e21,
                1e22,
                1e-7,
                1e-6,
                1e-8,
                0.1 + 0.2,
            ]),
            6 => {
                let large = self.fraction() * self.power(15, 22);
                if self.chance(50) {
                    large.round()
                } else {
                    large
                }
            }
            _ => self.fraction() * self.power(-8, -1),
        };
        if self.chance(50) {
            -magnitude
        } else {
            magnitude
        }
    }

    fn fraction(&mut self) -> f64 {
        let high = f64::from(self.next());
        let low = f64::from(self.next());
        (high + low / 4_294_967_296.0) / 4_294_967_296.0
    }

    fn power(&mut self, lowest: i32, highest: i32) -> f64 {
        let span = u32::try_from(highest - lowest + 1).unwrap_or(1);
        let step = i32::try_from(self.below(span)).unwrap_or(0);
        10_f64.powi(lowest + step)
    }
}

#[expect(
    clippy::float_cmp,
    reason = "numbers are the same when their values are equal, as with === in JavaScript"
)]
pub fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => match (left.as_f64(), right.as_f64()) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        },
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(a, b)| same(a, b))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(name, a)| right.get(name).is_some_and(|b| same(a, b)))
        }
        _ => left == right,
    }
}

pub fn kinds_agree(javascript: &Value, rust: &Value) -> bool {
    match (javascript, rust) {
        (Value::Number(javascript), Value::Number(rust)) => {
            (javascript.is_i64() || javascript.is_u64()) == (rust.is_i64() || rust.is_u64())
        }
        (Value::Array(javascript), Value::Array(rust)) => {
            javascript.len() == rust.len()
                && javascript
                    .iter()
                    .zip(rust)
                    .all(|(javascript, rust)| kinds_agree(javascript, rust))
        }
        (Value::Object(javascript), Value::Object(rust)) => {
            javascript.len() == rust.len()
                && javascript.iter().all(|(name, javascript)| {
                    rust.get(name)
                        .is_some_and(|rust| kinds_agree(javascript, rust))
                })
        }
        _ => true,
    }
}

pub fn difference(javascript: &Value, rust: &Value) -> Option<String> {
    first_difference("$", Some(javascript), Some(rust))
}

fn first_difference(
    path: &str,
    javascript: Option<&Value>,
    rust: Option<&Value>,
) -> Option<String> {
    if let (Some(javascript), Some(rust)) = (javascript, rust)
        && same(javascript, rust)
        && kinds_agree(javascript, rust)
    {
        return None;
    }
    let inner = match (javascript, rust) {
        (Some(Value::Array(left)), Some(Value::Array(right))) => (0..left.len().max(right.len()))
            .find_map(|index| {
                first_difference(
                    &format!("{path}[{index}]"),
                    left.get(index),
                    right.get(index),
                )
            }),
        (Some(Value::Object(left)), Some(Value::Object(right))) => left
            .keys()
            .chain(right.keys().filter(|name| !left.contains_key(*name)))
            .find_map(|name| {
                first_difference(&format!("{path}.{name}"), left.get(name), right.get(name))
            }),
        _ => None,
    };
    inner.or_else(|| {
        Some(format!(
            "{path}\n  JavaScript: {}\n  Rust: {}",
            shown(javascript),
            shown(rust)
        ))
    })
}

fn shown(value: Option<&Value>) -> String {
    value.map_or_else(|| "absent".to_owned(), Value::to_string)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub seed: u32,
    pub cases: usize,
    pub case: Option<usize>,
}

impl Run {
    #[expect(
        clippy::similar_names,
        reason = "each text is named after the field it replaces, and the fields are cases and case"
    )]
    pub fn read(
        seed: u32,
        cases: usize,
        seed_text: Option<&str>,
        cases_text: Option<&str>,
        case_text: Option<&str>,
    ) -> Result<Run, String> {
        Ok(Run {
            seed: replaced(seed, seed_text, SEED_VARIABLE)?,
            cases: replaced(cases, cases_text, CASES_VARIABLE)?,
            case: case_text
                .map(|text| parsed(text, CASE_VARIABLE))
                .transpose()?,
        })
    }

    #[expect(
        clippy::panic,
        reason = "a run asked for with an unreadable value must stop rather than run other cases"
    )]
    pub fn from_environment(seed: u32, cases: usize) -> Run {
        match Run::read(
            seed,
            cases,
            environment(SEED_VARIABLE).as_deref(),
            environment(CASES_VARIABLE).as_deref(),
            environment(CASE_VARIABLE).as_deref(),
        ) {
            Ok(run) => run,
            Err(message) => panic!("{message}"),
        }
    }

    pub fn indexes(self) -> std::ops::Range<usize> {
        match self.case {
            Some(index) => index..index.saturating_add(1),
            None => 0..self.cases,
        }
    }

    pub fn covers(self, seed: u32, cases: usize) -> bool {
        self.seed == seed && self.case.is_none() && self.cases >= cases
    }
}

fn replaced<T>(value: T, text: Option<&str>, name: &str) -> Result<T, String>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    text.map_or(Ok(value), |text| parsed(text, name))
}

fn parsed<T>(text: &str, name: &str) -> Result<T, String>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    text.parse()
        .map_err(|error| format!("{name} does not read as a number ({text:?}): {error}"))
}

fn environment(name: &str) -> Option<String> {
    std::env::var_os(name).map(|text| text.to_string_lossy().into_owned())
}

pub fn case_seed(seed: u32, index: usize) -> u32 {
    let index = u32::try_from(index).unwrap_or(u32::MAX);
    Draw::new(seed ^ index.wrapping_mul(0x9e37_79b9)).next()
}

pub fn replay_hint(name: &str, run: Run, index: usize) -> String {
    format!(
        "{SEED_VARIABLE}={} {CASE_VARIABLE}={index} tools/cargo-capped.sh test -p pacha-oracle --locked -- {name}",
        run.seed
    )
}

pub fn guarded<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).map_err(|payload| {
        payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic without a message".to_owned())
    })
}

#[expect(
    clippy::panic,
    reason = "a disagreement or a panic ends the run with what it takes to replay its case"
)]
pub fn agree_run(
    name: &str,
    run: Run,
    strict: bool,
    mut case: impl FnMut(&mut Draw) -> (Value, Value, Value),
) {
    for index in run.indexes() {
        let mut draw = Draw::new(case_seed(run.seed, index));
        let hint = || replay_hint(name, run, index);
        let (input, javascript, rust) = match guarded(|| case(&mut draw)) {
            Ok(answers) => answers,
            Err(message) => panic!(
                "{name}: case {index} of seed {seed} panicked: {message}\n  replay: {hint}",
                seed = run.seed,
                hint = hint(),
            ),
        };
        let differs = if strict {
            difference(&javascript, &rust)
                .map(|path| ("whole ", format!("\n  first difference: {path}")))
        } else {
            (!same(&javascript, &rust)).then(|| ("", String::new()))
        };
        if let Some((whole, first)) = differs {
            panic!(
                "{name}: the JavaScript and Rust answers differ on case {index} of seed {seed}\n  input: {input}\n  {whole}JavaScript: {javascript}\n  {whole}Rust: {rust}{first}\n  replay: {hint}",
                seed = run.seed,
                hint = hint(),
            );
        }
    }
}

pub fn agree(
    name: &str,
    seed: u32,
    cases: usize,
    case: impl FnMut(&mut Draw) -> (Value, Value, Value),
) -> bool {
    let run = Run::from_environment(seed, cases);
    agree_run(name, run, false, case);
    run.covers(seed, cases)
}

pub fn agree_strictly(
    name: &str,
    seed: u32,
    cases: usize,
    case: impl FnMut(&mut Draw) -> (Value, Value, Value),
) -> bool {
    let run = Run::from_environment(seed, cases);
    agree_run(name, run, true, case);
    run.covers(seed, cases)
}

pub fn revivable(x: f64) -> Value {
    if x.is_nan() {
        json!("$NaN")
    } else if x.is_infinite() && x > 0.0 {
        json!("$Infinity")
    } else if x.is_infinite() {
        json!("$-Infinity")
    } else {
        json!(x)
    }
}

fn with_controls(draw: &mut Draw) -> String {
    let mut text = draw.text(4);
    for _ in 0..=draw.below(3) {
        text.push(*draw.pick(CONTROLS));
        text.push_str(&draw.text(2));
    }
    text
}

pub fn any_key(draw: &mut Draw) -> String {
    let key = if draw.chance(50) {
        (*draw.pick(KEYS)).to_owned()
    } else if draw.chance(15) {
        with_controls(draw)
    } else {
        draw.text(8)
    };
    let index_like = !key.is_empty()
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'));
    if index_like { format!("k{key}") } else { key }
}

pub fn any_value(draw: &mut Draw, depth: u32) -> Value {
    match draw.below(if depth == 0 { 4 } else { 8 }) {
        0 => match draw.below(3) {
            0 => Value::Null,
            1 => Value::Bool(true),
            _ => Value::Bool(false),
        },
        1 => {
            let x = draw.number();
            if draw.chance(50) {
                js::number(x)
            } else {
                json!(x)
            }
        }
        2 | 3 if draw.chance(15) => Value::String(with_controls(draw)),
        2 | 3 => Value::String(draw.text(12)),
        4 | 5 => Value::Array(
            (0..draw.below(5))
                .map(|_| any_value(draw, depth - 1))
                .collect(),
        ),
        _ => Value::Object(
            (0..draw.below(5))
                .map(|_| (any_key(draw), any_value(draw, depth - 1)))
                .collect(),
        ),
    }
}
