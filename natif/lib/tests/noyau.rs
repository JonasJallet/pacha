//! Le noyau partagé (core/, écrit en JavaScript) doit passer ses propres essais dans
//! l'interpréteur embarqué, comme il les passe déjà sous gjs et sous node : ce sont
//! les mêmes fichiers d'essais (tests/core), lus ici sur le disque.
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use pacha_lib::brain::{Modules, describe};
use rquickjs::prelude::Func;
use rquickjs::{CatchResultExt, Context, Function, Runtime};

/// Joue un fichier d'essais ; rend le code de sortie (aucun si les essais ne sont pas
/// allés au bout), ce qui a été affiché, et les erreurs de suites de promesses.
fn play(root: &Path, file: &str) -> (Option<i32>, Vec<String>, Vec<String>) {
    let runtime = Runtime::new().expect("interpréteur");
    runtime.set_max_stack_size(1024 * 1024);
    // QuickJS ne sait pas réimporter un module qui dépend d'un module à « await » de
    // premier niveau : il reçoit sa propre variante de env.js, qui n'en a pas.
    let modules = Modules::disk(root).with_alias("tests/core/env.js", "tests/core/env.embedded.js");
    runtime.set_loader(modules.clone(), modules);
    let context = Context::full(&runtime).expect("contexte");
    let output = Rc::new(RefCell::new(Vec::<String>::new()));
    let code = Rc::new(Cell::new(None::<i32>));

    context.with(|ctx| {
        let globals = ctx.globals();
        let base = root.to_path_buf();
        let read = move |path: String| -> String {
            std::fs::read_to_string(base.join(&path)).unwrap_or_else(|error| panic!("{path} : {error}"))
        };
        globals.set("__readText", Func::from(read)).unwrap();
        let base = root.to_path_buf();
        let list = move |path: String| -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(base.join(&path))
                .unwrap_or_else(|error| panic!("{path} : {error}"))
                .filter_map(|entry| entry.ok().map(|entry| entry.file_name().to_string_lossy().into_owned()))
                .collect();
            names.sort();
            names
        };
        globals.set("__list", Func::from(list)).unwrap();
        let lines = output.clone();
        globals.set("__out", Func::from(move |line: String| lines.borrow_mut().push(line))).unwrap();
        let exit = code.clone();
        globals.set("__exit", Func::from(move |value: i32| exit.set(Some(value)))).unwrap();
        globals.set("__file", file).unwrap();
        // Un échec de chargement doit se voir : il sort avec le code 2 et sa raison.
        ctx.eval::<(), _>(
            r#"
            globalThis.__chatMemeTestHost = {
                engine: 'QuickJS embarqué', args: [__file],
                readText: __readText, list: __list, out: __out, exit: __exit,
                queue: [],
                defer(callback) { this.queue.push(callback); },
            };
            globalThis.__runDeferred = () => {
                const next = __chatMemeTestHost.queue.shift();
                if (!next)
                    return false;
                next();
                return true;
            };
            import('tests/core/run.js').catch(error => {
                __out(`ÉCHEC du lancement : ${error}\n${error?.stack ?? ''}`);
                __exit(2);
            });
            "#,
        )
        .catch(&ctx)
        .map_err(describe)
        .expect("lancement des essais");
    });

    // La boucle d'événements : d'abord les suites de promesses, puis un rappel différé.
    let mut job_errors = Vec::new();
    for _ in 0..1_000_000 {
        loop {
            match runtime.execute_pending_job() {
                Ok(true) => {}
                Ok(false) => break,
                Err(job) => job_errors.push(job.0.with(|ctx| {
                    let raised = ctx.catch();
                    match raised.as_exception() {
                        Some(exception) => {
                            format!("{} {}", exception.message().unwrap_or_default(), exception.stack().unwrap_or_default())
                        }
                        None => format!("{raised:?}"),
                    }
                })),
            }
        }
        if code.get().is_some() {
            break;
        }
        let ran: bool = context.with(|ctx| {
            let run: Function = ctx.globals().get("__runDeferred").unwrap();
            run.call(()).catch(&ctx).map_err(describe).expect("rappel différé")
        });
        if !ran && !runtime.is_job_pending() {
            break;
        }
    }
    let lines = output.borrow().clone();
    (code.get(), lines, job_errors)
}

#[test]
fn le_noyau_passe_tous_ses_essais_dans_l_interpreteur_embarque() {
    // Pas `canonicalize` : sous Windows il rend un chemin « \\?\ » où les « / » des noms de
    // modules (« tests/core/run.js ») ne sont plus des séparateurs, et rien ne se lit.
    let root = std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("racine du projet");
    let mut files: Vec<String> = std::fs::read_dir(root.join("tests/core"))
        .expect("dossier des essais")
        .filter_map(|entry| entry.ok().map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .filter(|name| name.ends_with(".test.js"))
        .collect();
    files.sort();
    assert!(files.len() >= 10, "fichiers d'essais trouvés : {files:?}");

    let mut total = 0;
    let mut failures = Vec::new();
    for file in &files {
        let started = std::time::Instant::now();
        let (code, lines, job_errors) = play(&root, file);
        let summary = lines.last().cloned().unwrap_or_default();
        println!("{file} : {summary} ({:.1} s)", started.elapsed().as_secs_f64());
        let passed: usize = summary.split('/').next().and_then(|count| count.trim().parse().ok()).unwrap_or(0);
        total += passed;
        if code != Some(0) || !job_errors.is_empty() || !summary.contains("tests réussis (QuickJS embarqué)") {
            failures.push(format!("{file} : code {code:?}\n{}\n{}", lines.join("\n"), job_errors.join("\n")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert!(total >= 267, "seulement {total} essais joués");
    println!("{total} essais du noyau réussis dans l'interpréteur embarqué");
}
