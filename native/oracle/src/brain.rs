use crate::desk::{Calls, JsDesk};
use pacha_core::brain::Output;
use pacha_core::engine::Effect;
use pacha_core::host::{Host, Level, Paths};
use pacha_core::memory::Memory;
use pacha_core::time::Millis;
use pacha_lib::brain::{Modules, describe};
use rquickjs::prelude::Func;
use rquickjs::{
    CatchResultExt, Context, Ctx, Exception, Function, Module, Object, Persistent, Runtime,
};
use serde_json::{Value, json};
use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

const HOUR: i64 = 3_600_000;

const CLOCK: &str = r"
(() => {
    const clock = t => {
        const minutes = Math.floor(t / 60000) + __offset(t);
        return ((minutes % 1440) + 1440) % 1440;
    };
    Date.prototype.getHours = function () {
        return Math.floor(clock(this.getTime()) / 60);
    };
    Date.prototype.getMinutes = function () {
        return clock(this.getTime()) % 60;
    };
})();
";

const SETUP: &str = r"
import {Conductor} from './core/conductor.js';
import {Scheduler} from './core/scheduler.js';

globalThis.Conductor = Conductor;
globalThis.Scheduler = Scheduler;
globalThis.__evaluate = code => {
    const answer = JSON.stringify((0, eval)(code));
    return answer === undefined ? 'null' : answer;
};
";

pub fn utc_offset(at: Millis) -> i32 {
    if at.0.div_euclid(HOUR).rem_euclid(2) == 0 {
        330
    } else {
        -150
    }
}

pub(crate) fn install_clock(ctx: &Ctx<'_>) -> Result<(), String> {
    let offset = Func::from(|at: f64| utc_offset(Millis::from_f64(at)));
    ctx.globals()
        .set("__offset", offset)
        .map_err(|error| error.to_string())?;
    ctx.eval::<(), _>(CLOCK).catch(ctx).map_err(describe)
}

pub fn calls_of(outputs: Vec<Output>) -> Calls {
    let mut calls = Calls::default();
    for output in outputs {
        let call = match output {
            Output::Create(creation) => json!(["create", creation]),
            Output::View(board) => json!(["update", board]),
            Output::ShowBubble(bubble) => json!(["showBubble", Effect::Bubble(bubble)]),
            Output::HideBubble(id) => json!(["hideBubble", id]),
            Output::StartPlay => json!(["startPlay"]),
            Output::StartYarn => json!(["startYarn"]),
            Output::ResetHome => json!(["resetHome"]),
            Output::Settings(settings) => json!(["applySettings", settings]),
            Output::Prefs(prefs) => json!(["applyPrefs", prefs]),
            Output::Destroy => json!(["destroy"]),
            Output::Cat(command) => {
                calls.cat.push(json!(command));
                continue;
            }
            Output::Stopped => {
                calls.stopped = calls.stopped.saturating_add(1);
                continue;
            }
        };
        calls.views.push(call);
    }
    calls
}

pub struct JsBrain {
    entry: Persistent<Object<'static>>,
    context: Context,
    runtime: Runtime,
    desk: Rc<RefCell<JsDesk>>,
}

impl JsBrain {
    #[expect(
        clippy::panic,
        reason = "the oracle has nothing to compare without its interpreter"
    )]
    pub fn new(world: Memory) -> JsBrain {
        match JsBrain::open(world) {
            Ok(brain) => brain,
            Err(message) => panic!("the JavaScript brain does not start: {message}"),
        }
    }

    fn open(world: Memory) -> Result<JsBrain, String> {
        let runtime = Runtime::new().map_err(|error| format!("interpreter: {error}"))?;
        runtime.set_memory_limit(48 * 1024 * 1024);
        runtime.set_max_stack_size(512 * 1024);
        runtime.set_loader(Modules::embedded(), Modules::embedded());
        let context = Context::full(&runtime).map_err(|error| format!("interpreter: {error}"))?;
        let desk = Rc::new(RefCell::new(JsDesk::new(world)));
        let bridge = desk.clone();
        let entry = context.with(|ctx| -> Result<_, String> {
            install_clock(&ctx)?;
            let function = Func::from(
                move |ctx: Ctx<'_>, operation: String, args: String| -> rquickjs::Result<String> {
                    let args: Vec<Value> = serde_json::from_str(&args).map_err(|error| {
                        Exception::throw_message(&ctx, &format!("unreadable arguments: {error}"))
                    })?;
                    let mut desk = bridge.try_borrow_mut().map_err(|_| {
                        Exception::throw_message(
                            &ctx,
                            &format!("the program is busy ({operation})"),
                        )
                    })?;
                    match desk.call(&operation, &args) {
                        Ok(value) => Ok(value.to_string()),
                        Err(message) => Err(Exception::throw_message(&ctx, &message)),
                    }
                },
            );
            ctx.globals()
                .set("__host", function)
                .map_err(|error| error.to_string())?;
            let namespace: Object = Module::import(&ctx, "host.js")
                .and_then(|promise| promise.finish())
                .catch(&ctx)
                .map_err(describe)?;
            Module::evaluate(ctx.clone(), "oracle-brain.js", SETUP)
                .and_then(|promise| promise.finish::<()>())
                .catch(&ctx)
                .map_err(describe)?;
            Ok(Persistent::save(&ctx, namespace))
        })?;
        let brain = JsBrain {
            entry,
            context,
            runtime,
            desk,
        };
        brain.settle();
        Ok(brain)
    }

    pub fn start(&mut self, paths: &Paths, version: &str, now: Millis) -> Result<(), String> {
        let paths = serde_json::to_value(paths).map_err(|error| error.to_string())?;
        self.send("start", json!([paths, version]), now).map(|_| ())
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "the entries take their arguments as json! builds them, by value"
    )]
    pub fn send(&mut self, entry: &str, args: Value, now: Millis) -> Result<Value, String> {
        self.desk.borrow_mut().world_mut().set_time(now);
        let answer = self.context.with(|ctx| -> Result<String, String> {
            let namespace = self
                .entry
                .clone()
                .restore(&ctx)
                .map_err(|error| error.to_string())?;
            let dispatch: Function = namespace.get("dispatch").catch(&ctx).map_err(describe)?;
            dispatch
                .call::<_, String>((entry, args.to_string()))
                .catch(&ctx)
                .map_err(describe)
        });
        self.settle();
        serde_json::from_str(&answer?).map_err(|error| format!("unreadable answer: {error}"))
    }

    pub fn ring(&mut self, now: Millis) -> bool {
        let due = self.desk.borrow_mut().take_due(now.to_f64());
        let Some(id) = due else {
            return false;
        };
        if let Err(message) = self.send("fire", json!([id]), now) {
            self.report(&format!("error in an alarm: {message}"));
        }
        true
    }

    pub fn next_alarm(&self) -> Option<f64> {
        self.desk.borrow().next_alarm()
    }

    pub fn board(&self) -> Option<Value> {
        self.desk.borrow().board().cloned()
    }

    pub fn take_calls(&mut self) -> Calls {
        self.desk.borrow_mut().take_calls()
    }

    pub fn world(&self) -> Ref<'_, Memory> {
        Ref::map(self.desk.borrow(), JsDesk::world)
    }

    pub fn world_mut(&mut self) -> RefMut<'_, Memory> {
        RefMut::map(self.desk.borrow_mut(), JsDesk::world_mut)
    }

    pub fn eval(&self, code: &str) -> Result<Value, String> {
        let answer = self.context.with(|ctx| -> Result<String, String> {
            let evaluate: Function = ctx
                .globals()
                .get("__evaluate")
                .catch(&ctx)
                .map_err(describe)?;
            evaluate.call((code,)).catch(&ctx).map_err(describe)
        });
        self.settle();
        serde_json::from_str(&answer?).map_err(|error| format!("unreadable answer: {error}"))
    }

    fn settle(&self) {
        loop {
            match self.runtime.execute_pending_job() {
                Ok(true) => {}
                Ok(false) => break,
                Err(job) => {
                    let message = job.0.with(|ctx| {
                        let raised = ctx.catch();
                        match raised.as_exception() {
                            Some(exception) => {
                                format!(
                                    "{}\n{}",
                                    exception.message().unwrap_or_default(),
                                    exception.stack().unwrap_or_default()
                                )
                            }
                            None => format!("{raised:?}"),
                        }
                    });
                    self.report(&format!("error in a promise job: {message}"));
                }
            }
        }
    }

    fn report(&self, text: &str) {
        if let Ok(mut desk) = self.desk.try_borrow_mut() {
            desk.world_mut().log(Level::Error, text);
        }
    }
}
