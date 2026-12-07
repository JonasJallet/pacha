use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::prelude::Func;
use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Object, Persistent,
    Runtime,
};
use serde_json::Value;

pub trait Host {
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String>;
}

const EMBEDDED: &[(&str, &str)] = &[
    ("host.js", include_str!("../js/host.js")),
    (
        "core/conductor.js",
        include_str!("../../../core/conductor.js"),
    ),
    (
        "core/director.js",
        include_str!("../../../core/director.js"),
    ),
    ("core/engine.js", include_str!("../../../core/engine.js")),
    ("core/reader.js", include_str!("../../../core/reader.js")),
    (
        "core/scheduler.js",
        include_str!("../../../core/scheduler.js"),
    ),
    (
        "core/settings.js",
        include_str!("../../../core/settings.js"),
    ),
    ("core/text.js", include_str!("../../../core/text.js")),
    ("core/yarn.js", include_str!("../../../core/yarn.js")),
];

#[derive(Debug, Clone, Default)]
pub struct Modules {
    root: Option<PathBuf>,
    aliases: Vec<(String, String)>,
}

impl Modules {
    pub fn embedded() -> Modules {
        Modules::default()
    }

    pub fn disk(root: impl Into<PathBuf>) -> Modules {
        Modules {
            root: Some(root.into()),
            aliases: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_alias(mut self, name: &str, file: &str) -> Modules {
        self.aliases.push((name.to_string(), file.to_string()));
        self
    }
}

impl Resolver for Modules {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        Ok(join(base, name))
    }
}

impl Loader for Modules {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js>> {
        let file = self
            .aliases
            .iter()
            .find(|(known, _)| known == name)
            .map_or(name, |(_, file)| file.as_str());
        let source = match &self.root {
            Some(root) => std::fs::read_to_string(root.join(file)).ok(),
            None => EMBEDDED
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, source)| source.to_string()),
        };
        let source = source.ok_or_else(|| rquickjs::Error::new_loading(name))?;
        let module = Module::declare(ctx.clone(), name, source)?;
        module.meta()?.set("url", name)?;
        Ok(module)
    }
}

pub fn join(base: &str, name: &str) -> String {
    if !name.starts_with('.') {
        return name.to_string();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for segment in name.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

pub fn describe(error: CaughtError<'_>) -> String {
    match error {
        CaughtError::Exception(exception) => {
            let stack = exception.stack().unwrap_or_default();
            format!("{}\n{}", exception.message().unwrap_or_default(), stack)
                .trim_end()
                .to_string()
        }
        CaughtError::Value(value) => format!("thrown value: {value:?}"),
        CaughtError::Error(error) => error.to_string(),
    }
}

pub struct Brain {
    entry: Persistent<Object<'static>>,
    context: Context,
    runtime: Runtime,
    host: Rc<RefCell<dyn Host>>,
}

impl Brain {
    pub fn new(host: Rc<RefCell<dyn Host>>) -> Result<Brain, String> {
        let runtime = Runtime::new().map_err(|error| format!("interpreter: {error}"))?;
        runtime.set_memory_limit(48 * 1024 * 1024);
        runtime.set_max_stack_size(512 * 1024);
        runtime.set_loader(Modules::embedded(), Modules::embedded());
        let context = Context::full(&runtime).map_err(|error| format!("interpreter: {error}"))?;
        let bridge = host.clone();
        let entry = context.with(|ctx| -> Result<_, String> {
            let function = Func::from(
                move |ctx: Ctx<'_>, operation: String, args: String| -> rquickjs::Result<String> {
                    let args: Vec<Value> = serde_json::from_str(&args).map_err(|error| {
                        Exception::throw_message(&ctx, &format!("unreadable arguments: {error}"))
                    })?;
                    let mut host = bridge.try_borrow_mut().map_err(|_| {
                        Exception::throw_message(
                            &ctx,
                            &format!("the program is busy ({operation})"),
                        )
                    })?;
                    match host.call(&operation, &args) {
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
            Ok(Persistent::save(&ctx, namespace))
        })?;
        let brain = Brain {
            entry,
            context,
            runtime,
            host,
        };
        brain.settle();
        Ok(brain)
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "the bridge to the JavaScript core goes when the core moves to Rust"
    )]
    pub fn send(&self, name: &str, args: Value) -> Result<Value, String> {
        let answer = self.context.with(|ctx| -> Result<String, String> {
            let namespace = self
                .entry
                .clone()
                .restore(&ctx)
                .map_err(|error| error.to_string())?;
            let dispatch: Function = namespace.get("dispatch").catch(&ctx).map_err(describe)?;
            dispatch
                .call::<_, String>((name, args.to_string()))
                .catch(&ctx)
                .map_err(describe)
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
        if let Ok(mut host) = self.host.try_borrow_mut() {
            let _ = host.call("log", &[Value::from("error"), Value::from(text)]);
        }
    }

    pub fn memory(&self) -> i64 {
        self.runtime.memory_usage().memory_used_size
    }
}
