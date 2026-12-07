use pacha_lib::brain::{Modules, describe};
use rquickjs::{CatchResultExt, Context, Function, Module, Runtime};
use serde_json::Value;

const SETUP: &str = r"
import * as text from './core/text.js';
import * as settings from './core/settings.js';
import * as reader from './core/reader.js';

globalThis.text = text;
globalThis.settings = settings;
globalThis.reader = reader;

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

pub fn agree(
    name: &str,
    seed: u32,
    cases: usize,
    mut case: impl FnMut(&mut Draw) -> (Value, Value, Value),
) {
    let mut draw = Draw::new(seed);
    for index in 0..cases {
        let (input, javascript, rust) = case(&mut draw);
        assert!(
            same(&javascript, &rust),
            "{name}: the JavaScript and Rust answers differ on case {index} of seed {seed}\n  input: {input}\n  JavaScript: {javascript}\n  Rust: {rust}"
        );
    }
}
