//! Le cerveau du chat : le moteur de décision et le chef d'orchestre sont écrits en
//! JavaScript (dossier `core/` du projet, partagé avec l'extension GNOME). Ils
//! tournent ici dans QuickJS, un petit interpréteur embarqué dans l'exécutable.
//!
//! La frontière tient en deux fonctions : le cerveau demande tout au programme par
//! `Host::call(opération, arguments)`, et le programme lui parle par `Brain::send(nom,
//! arguments)`. Dans les deux sens, les valeurs sont du JSON.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::prelude::Func;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Object, Persistent, Runtime};
use serde_json::Value;

/// Ce que le programme fait pour le cerveau.
///
/// Opérations : `now`, `log`, `kind`, `ensureFolder`, `readBounded`, `readTail`, `writeText`,
/// `remove`, `list`, `arm`, `disarm`, `watch`, `unwatch`, `processInfo`, `quiet`,
/// `history`, `historyClear`, `goTo`, `view` (l'état et les bulles), `cat` (les poses
/// et mouvements décidés par le metteur en scène), `stopped` (voir `natif/lib/js/host.js`).
/// Une opération ne doit jamais rappeler le cerveau : elle note, il sera rappelé après.
pub trait Host {
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String>;
}

/// Les modules JavaScript livrés dans l'exécutable.
const EMBEDDED: &[(&str, &str)] = &[
    ("host.js", include_str!("../js/host.js")),
    ("core/conductor.js", include_str!("../../../core/conductor.js")),
    ("core/director.js", include_str!("../../../core/director.js")),
    ("core/engine.js", include_str!("../../../core/engine.js")),
    ("core/reader.js", include_str!("../../../core/reader.js")),
    ("core/scheduler.js", include_str!("../../../core/scheduler.js")),
    ("core/settings.js", include_str!("../../../core/settings.js")),
    ("core/text.js", include_str!("../../../core/text.js")),
];

/// D'où viennent les modules : de l'exécutable, ou d'un dossier (les essais y lisent
/// le projet tel qu'il est sur disque).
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
        Modules { root: Some(root.into()), aliases: Vec::new() }
    }

    /// Fait charger `file` chaque fois que le module `name` est demandé.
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
        let file = self.aliases.iter().find(|(known, _)| known == name).map_or(name, |(_, file)| file.as_str());
        let source = match &self.root {
            Some(root) => std::fs::read_to_string(root.join(file)).ok(),
            None => EMBEDDED.iter().find(|(known, _)| *known == name).map(|(_, source)| source.to_string()),
        };
        let source = source.ok_or_else(|| rquickjs::Error::new_loading(name))?;
        let module = Module::declare(ctx.clone(), name, source)?;
        module.meta()?.set("url", name)?;
        Ok(module)
    }
}

/// Nom complet d'un module importé par `base` : « ./x » et « ../x » partent du dossier
/// de `base`, tout autre nom est pris tel quel.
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

/// Message et pile d'une erreur JavaScript.
pub fn describe(error: CaughtError<'_>) -> String {
    match error {
        CaughtError::Exception(exception) => {
            let stack = exception.stack().unwrap_or_default();
            format!("{}\n{}", exception.message().unwrap_or_default(), stack).trim_end().to_string()
        }
        CaughtError::Value(value) => format!("valeur levée : {value:?}"),
        CaughtError::Error(error) => error.to_string(),
    }
}

pub struct Brain {
    // L'ordre compte : ce qui vit dans l'interpréteur est libéré avant lui.
    entry: Persistent<Object<'static>>,
    context: Context,
    runtime: Runtime,
    host: Rc<RefCell<dyn Host>>,
}

impl Brain {
    /// Prépare l'interpréteur et charge le cerveau. Rien ne démarre avant `send("start", …)`.
    pub fn new(host: Rc<RefCell<dyn Host>>) -> Result<Brain, String> {
        let runtime = Runtime::new().map_err(|error| format!("interpréteur : {error}"))?;
        runtime.set_memory_limit(48 * 1024 * 1024);
        runtime.set_max_stack_size(512 * 1024);
        runtime.set_loader(Modules::embedded(), Modules::embedded());
        let context = Context::full(&runtime).map_err(|error| format!("interpréteur : {error}"))?;
        let bridge = host.clone();
        let entry = context.with(|ctx| -> Result<_, String> {
            let function = Func::from(move |ctx: Ctx<'_>, operation: String, args: String| -> rquickjs::Result<String> {
                let args: Vec<Value> = serde_json::from_str(&args)
                    .map_err(|error| Exception::throw_message(&ctx, &format!("arguments illisibles : {error}")))?;
                let mut host = bridge
                    .try_borrow_mut()
                    .map_err(|_| Exception::throw_message(&ctx, &format!("le programme est occupé ({operation})")))?;
                match host.call(&operation, &args) {
                    Ok(value) => Ok(value.to_string()),
                    Err(message) => Err(Exception::throw_message(&ctx, &message)),
                }
            });
            ctx.globals().set("__host", function).map_err(|error| error.to_string())?;
            let namespace: Object = Module::import(&ctx, "host.js")
                .and_then(|promise| promise.finish())
                .catch(&ctx)
                .map_err(describe)?;
            Ok(Persistent::save(&ctx, namespace))
        })?;
        let brain = Brain { entry, context, runtime, host };
        brain.settle();
        Ok(brain)
    }

    /// Appelle une entrée du cerveau (`start`, `stop`, `fire`, `watchEvent`, `action`,
    /// `probe`) avec ses arguments, puis laisse finir tout ce que cela a déclenché.
    pub fn send(&self, name: &str, args: Value) -> Result<Value, String> {
        let answer = self.context.with(|ctx| -> Result<String, String> {
            let namespace = self.entry.clone().restore(&ctx).map_err(|error| error.to_string())?;
            let dispatch: Function = namespace.get("dispatch").catch(&ctx).map_err(describe)?;
            dispatch.call::<_, String>((name, args.to_string())).catch(&ctx).map_err(describe)
        });
        self.settle();
        serde_json::from_str(&answer?).map_err(|error| format!("réponse illisible : {error}"))
    }

    /// Fait tourner les suites de promesses jusqu'à ce qu'il n'en reste plus.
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
                                format!("{}\n{}", exception.message().unwrap_or_default(), exception.stack().unwrap_or_default())
                            }
                            None => format!("{raised:?}"),
                        }
                    });
                    self.report(&format!("erreur dans une suite de promesse : {message}"));
                }
            }
        }
    }

    fn report(&self, text: &str) {
        if let Ok(mut host) = self.host.try_borrow_mut() {
            let _ = host.call("log", &[Value::from("error"), Value::from(text)]);
        }
    }

    /// Mémoire utilisée par l'interpréteur, en octets.
    pub fn memory(&self) -> i64 {
        self.runtime.memory_usage().memory_used_size
    }
}
