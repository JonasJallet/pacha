//! Le bureau du chat sur de vrais dossiers : fichiers, alarmes, dossiers surveillés,
//! puis le chat entier (cerveau + bureau) qui lit un événement de session sur disque.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pacha_lib::brain::Host;
use pacha_lib::cat::Cat;
use pacha_lib::desk::{Change, Desk, Paths, now, retrying, write_text};
use serde_json::{Value, json};

static SERIAL: AtomicUsize = AtomicUsize::new(0);
/// Les essais qui posent des surveillances passent un par un : l'un d'eux compte celles
/// que ce programme a ouvertes.
static WATCHING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn alone() -> std::sync::MutexGuard<'static, ()> {
    WATCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Un dossier de travail neuf, effacé à la fin de l'essai.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        let folder = std::env::temp_dir().join(format!(
            "pacha-essai-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        Scratch(folder)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn quiet_desk() -> Desk {
    let mut desk = Desk::new(|| {});
    desk.verbose = false;
    desk
}

/// Attend qu'un changement de ce genre arrive pour ce fichier, au plus cinq secondes.
fn wait_for(desk: &mut Desk, name: &str, kind: &str) -> Vec<Change> {
    let started = Instant::now();
    let mut seen = Vec::new();
    while started.elapsed() < Duration::from_secs(5) {
        let clock = desk.clock();
        seen.extend(desk.changes(clock));
        if seen.iter().any(|change| change.name == name && change.kind == kind) {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("pas de changement « {kind} » pour {name} ; vus : {seen:?}");
}

#[test]
fn sous_linux_les_dossiers_sont_ceux_de_l_extension() {
    let variables = |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some("/run/user/1000".to_string()),
        "XDG_CONFIG_HOME" => Some("/home/j/.cfg".to_string()),
        _ => None,
    };
    let paths = Paths::locate(Path::new("/home/j"), variables, true);
    assert_eq!(paths.runtime, Path::new("/run/user/1000/pacha"));
    assert_eq!(paths.config, Path::new("/home/j/.cfg/pacha"));
    assert_eq!(paths.state, Path::new("/home/j/.local/state/pacha"));
    assert_eq!(paths.registry, Path::new("/home/j/.claude/sessions"));
    assert!(paths.volatile, "le dossier d'exécution du système est vidé à la fermeture de session");
}

#[test]
fn hors_de_linux_les_variables_xdg_ne_comptent_pas() {
    // Un terminal peut les définir, pas le programme lancé à l'ouverture de session : le
    // chat et son script d'événement doivent pourtant tomber sur les mêmes dossiers.
    let variables = |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some("/tmp/run".to_string()),
        "XDG_CONFIG_HOME" => Some("/Users/j/.cfg".to_string()),
        "XDG_STATE_HOME" => Some("/Users/j/.etat".to_string()),
        "CLAUDE_CONFIG_DIR" => Some("/Users/j/.claude-pro".to_string()),
        _ => None,
    };
    let home = Path::new("/Users/j");
    let paths = Paths::locate(home, variables, false);
    assert_eq!(paths.runtime, home.join(".cache").join("pacha"));
    assert_eq!(paths.config, home.join(".config").join("pacha"));
    assert_eq!(paths.state, home.join(".local").join("state").join("pacha"));
    assert_eq!(paths.registry, Path::new("/Users/j/.claude-pro").join("sessions"), "le dossier de Claude Code, lui, est suivi partout");
    assert!(!paths.volatile, "ce dossier-là survit à la session");
}

#[test]
fn sans_dossier_d_execution_tout_tient_sous_le_dossier_personnel() {
    let paths = Paths::locate(Path::new("/Users/j"), |name| (name == "CLAUDE_CONFIG_DIR").then(|| "/Users/j/.claude-pro".to_string()), true);
    assert_eq!(paths.runtime, Path::new("/Users/j/.cache/pacha"));
    assert_eq!(paths.config, Path::new("/Users/j/.config/pacha"));
    assert_eq!(paths.registry, Path::new("/Users/j/.claude-pro/sessions"));
    assert!(!paths.volatile);
    // Une variable vide ne compte pas.
    let empty = Paths::locate(Path::new("/Users/j"), |_| Some(String::new()), true);
    assert_eq!(empty.config, Path::new("/Users/j/.config/pacha"));
    assert!(!empty.volatile);
}

#[test]
fn le_dossier_de_claude_code_retenu_a_l_installation_est_retrouve_sans_la_variable() {
    let scratch = Scratch::new();
    let home = scratch.0.join("maison");
    let nothing = |_: &str| None;
    let custom = |name: &str| (name == "CLAUDE_CONFIG_DIR").then(|| "/ailleurs/.claude-pro".to_string());
    assert_eq!(Paths::from_env(&home, nothing).registry, home.join(".claude").join("sessions"), "rien de retenu : le dossier habituel");

    // À l'installation, la variable est là (terminal de Jonas) : on la retient.
    let installing = Paths::locate(&home, custom, false);
    installing.remember_claude(Some(Path::new("/ailleurs/.claude-pro"))).expect("retenu");
    // Le chat lancé à l'ouverture de session ne la voit pas : il la retrouve.
    assert_eq!(Paths::from_env(&home, nothing).registry, Path::new("/ailleurs/.claude-pro").join("sessions"));
    assert_eq!(Paths::from_env(&home, nothing).claude(), Path::new("/ailleurs/.claude-pro"));
    // La variable, quand elle est là, l'emporte sur ce qui est retenu.
    let other = |name: &str| (name == "CLAUDE_CONFIG_DIR").then(|| "/encore/autre".to_string());
    assert_eq!(Paths::from_env(&home, other).registry, Path::new("/encore/autre").join("sessions"));
    // `locate` ne lit rien : c'est l'environnement seul, celui que suit l'installation.
    assert_eq!(Paths::locate(&home, nothing, false).registry, home.join(".claude").join("sessions"));

    // Une installation sans la variable revient au dossier habituel.
    installing.remember_claude(None).expect("oublié");
    assert_eq!(Paths::from_env(&home, nothing).registry, home.join(".claude").join("sessions"));
    installing.remember_claude(None).expect("oublier deux fois n'est pas une erreur");
}

#[test]
fn un_chat_qui_tourne_se_reconnait_a_son_verrou() {
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    assert!(!paths.running(), "aucun verrou : aucun chat");
    std::fs::create_dir_all(&paths.state).unwrap();
    let lock = std::fs::File::create(paths.state.join("pacha.lock")).unwrap();
    assert!(!paths.running(), "un verrou que personne ne tient : le chat s'est arrêté");
    lock.try_lock().expect("verrou");
    assert!(paths.running(), "le verrou est tenu : le chat tourne");
    drop(lock);
    assert!(!paths.running());
}

#[test]
fn un_fichier_refuse_un_instant_est_reessaye_quand_on_le_demande() {
    // Sous Windows, un fichier qu'un autre programme tient ouvert se refuse brièvement.
    let busy = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    let mut calls = 0;
    let patient = retrying(true, || {
        calls += 1;
        if calls < 3 { Err(busy()) } else { Ok(calls) }
    });
    assert_eq!(patient.unwrap(), 3, "deux refus, puis ça passe");

    let mut calls = 0;
    let hasty = retrying(false, || -> std::io::Result<()> {
        calls += 1;
        Err(busy())
    });
    assert!(hasty.is_err());
    assert_eq!(calls, 1, "ailleurs, un refus est un refus");

    let mut calls = 0;
    let absent = retrying(true, || -> std::io::Result<()> {
        calls += 1;
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    });
    assert!(absent.is_err());
    assert_eq!(calls, 1, "un fichier absent n'est pas un fichier occupé");

    let mut calls = 0;
    let stubborn = retrying(true, || -> std::io::Result<()> {
        calls += 1;
        Err(busy())
    });
    assert!(stubborn.is_err());
    assert!((2..=10).contains(&calls), "on n'insiste pas sans fin : {calls} essais");
}

#[test]
fn le_chef_d_orchestre_recoit_tous_ses_chemins() {
    let located = Paths::locate(Path::new("/home/j"), |_| None, true);
    let paths = located.to_json();
    for key in [
        "runtime", "config", "state", "events", "status", "snapshot", "health", "overflow", "marker", "stop",
        "prefs", "userSettings", "portraits", "registry", "data",
    ] {
        assert!(paths[key].as_str().is_some_and(|path| !path.is_empty()), "chemin {key}");
    }
    // Comparés en chemins, pas en texte : sous Windows les barres ne sont pas les mêmes.
    assert_eq!(Path::new(paths["events"].as_str().unwrap()), located.runtime.join("events"));
    assert_eq!(Path::new(paths["stop"].as_str().unwrap()), located.config.join("stop"));
    assert_eq!(Path::new(paths["registry"].as_str().unwrap()), Path::new("/home/j").join(".claude").join("sessions"));
}

#[test]
fn les_fichiers_se_lisent_s_ecrivent_et_se_listent() {
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("a/b");
    let file = scratch.path("a/b/note.json");
    assert_eq!(desk.call("kind", &[json!(folder)]).unwrap(), Value::Null);
    desk.call("ensureFolder", &[json!(folder)]).unwrap();
    assert_eq!(desk.call("kind", &[json!(folder)]).unwrap(), "folder");
    assert_eq!(desk.call("readBounded", &[json!(file), json!(100)]).unwrap(), Value::Null, "absent");

    desk.call("writeText", &[json!(file), json!("héllo wörld")]).unwrap();
    assert_eq!(desk.call("kind", &[json!(file)]).unwrap(), "file");
    assert_eq!(desk.call("readBounded", &[json!(file), json!(100)]).unwrap(), "héllo wörld");
    assert_eq!(desk.call("readBounded", &[json!(file), json!(4)]).unwrap().as_str().unwrap().chars().count(), 3, "borné en octets");
    let listed = desk.call("list", &[json!(folder)]).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1, "pas de fichier provisoire oublié : {listed}");
    assert_eq!(listed[0]["name"], "note.json");
    assert!(listed[0]["mtime"].as_f64().unwrap() > now() - 60_000.0);
    assert_eq!(listed[0]["size"], 13);

    desk.call("remove", &[json!(file)]).unwrap();
    desk.call("remove", &[json!(file)]).unwrap();
    assert_eq!(desk.call("list", &[json!(folder)]).unwrap(), json!([]));
    assert_eq!(desk.call("list", &[json!(scratch.path("nulle-part"))]).unwrap(), json!([]));
    assert!(desk.call("lire-dans-les-pensees", &[]).is_err());
    assert!(desk.call("readBounded", &[]).is_err(), "argument manquant");
}

#[test]
fn les_donnees_livrees_se_lisent_dans_l_executable() {
    let mut desk = quiet_desk();
    let settings = desk.call("readBounded", &[json!("embedded:/settings.json"), json!(65536)]).unwrap();
    let parsed: Value = serde_json::from_str(settings.as_str().unwrap()).unwrap();
    assert_eq!(parsed["life"], "vif");
    let french = desk.call("readBounded", &[json!("embedded:/langues/fr.json"), json!(65536)]).unwrap();
    assert!(french.as_str().unwrap().contains("poli"));
    let japanese = desk.call("readBounded", &[json!("embedded:/langues/ja.json"), json!(65536)]).unwrap();
    assert!(japanese.as_str().unwrap().contains("日本語"));
    assert_eq!(desk.call("readBounded", &[json!("embedded:/langues/xx.json"), json!(65536)]).unwrap(), Value::Null);
    assert_eq!(desk.call("readBounded", &[json!("embedded:/secret"), json!(10)]).unwrap(), Value::Null);
}

#[test]
fn les_alarmes_sonnent_a_leur_heure_et_dans_l_ordre() {
    let mut desk = quiet_desk();
    desk.call("arm", &[json!(1), json!(60)]).unwrap();
    desk.call("arm", &[json!(2), json!(20)]).unwrap();
    desk.call("arm", &[json!(3), json!(100_000)]).unwrap();
    let clock = desk.clock();
    assert!(desk.due_alarms(clock).is_empty());
    let next = desk.next_wake().unwrap();
    assert!((next - clock - 20.0).abs() < 5.0, "prochain réveil dans 20 ms : {}", next - clock);
    assert_eq!(desk.due_alarms(clock + 80.0), [2, 1]);
    assert_eq!(desk.alarm_count(), 1);
    desk.call("disarm", &[json!(3)]).unwrap();
    assert_eq!(desk.next_wake(), None);
}

#[test]
fn l_horloge_du_bureau_avance_sans_jamais_reculer() {
    let desk = quiet_desk();
    let first = desk.clock();
    std::thread::sleep(Duration::from_millis(15));
    let second = desk.clock();
    assert!(first >= 0.0 && second - first >= 14.0 && second - first < 500.0, "{first} puis {second}");
    // Sans rapport avec l'heure du monde, que le système peut corriger à tout moment.
    assert!(second < 60_000.0 && now() > 1_600_000_000_000.0);
}

#[test]
fn un_fichier_ecrit_dans_un_dossier_surveille_est_signale() {
    let _alone = alone();
    let scratch = Scratch::new();
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = woken.clone();
    let mut desk = Desk::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    desk.verbose = false;
    let folder = scratch.path("events");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk.call("watch", &[json!(folder)]).unwrap().as_u64().unwrap() as u32;
    assert!(watch > 0);

    // Écriture directe, comme le script d'événement.
    std::fs::write(scratch.0.join("events/1.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "1.json", "written");
    assert!(seen.iter().all(|change| change.watch == watch));
    assert!(woken.load(Ordering::SeqCst) > 0, "la fenêtre est réveillée");

    // Écriture à côté puis renommage : signalée une fois le fichier complet.
    write_text(&scratch.path("events/2.json"), "{\"a\":1}").unwrap();
    wait_for(&mut desk, "2.json", "written");

    std::fs::remove_file(scratch.0.join("events/1.json")).unwrap();
    wait_for(&mut desk, "1.json", "deleted");

    desk.call("unwatch", &[json!(watch)]).unwrap();
    assert_eq!(desk.watch_count(), 0);
    std::fs::write(scratch.0.join("events/3.json"), "{}").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let clock = desk.clock();
    assert!(desk.changes(clock).is_empty(), "plus rien après l'arrêt de la surveillance");
}

#[test]
fn un_dossier_surveille_qui_disparait_est_signale_et_oublie() {
    let _alone = alone();
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("portraits");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk.call("watch", &[json!(folder)]).unwrap().as_u64().unwrap() as u32;
    std::fs::remove_dir(&folder).unwrap();
    let started = Instant::now();
    let mut seen = Vec::new();
    while started.elapsed() < Duration::from_secs(2) && !seen.iter().any(|change: &Change| change.kind == "gone") {
        let clock = desk.clock();
        seen.extend(desk.changes(clock));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(seen.contains(&Change { watch, name: String::new(), kind: "gone" }), "{seen:?}");
    assert_eq!(desk.watch_count(), 0);
}

#[test]
fn surveiller_un_dossier_absent_est_une_erreur_dite() {
    let _alone = alone();
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let error = desk.call("watch", &[json!(scratch.path("absent"))]).unwrap_err();
    assert!(error.contains("surveillance impossible") && error.contains("absent"), "{error}");
    assert_eq!(desk.watch_count(), 0);
}

/// Nombre de surveillances du système (inotify) ouvertes par ce programme pour ce dossier d'essai.
#[cfg(target_os = "linux")]
fn inotify_instances() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .flatten()
        .filter(|entry| std::fs::read_link(entry.path()).is_ok_and(|target| target.to_string_lossy().contains("inotify")))
        .count()
}

#[cfg(target_os = "linux")]
#[test]
fn tous_les_dossiers_partagent_une_seule_surveillance_du_systeme() {
    let _alone = alone();
    let scratch = Scratch::new();
    let before = inotify_instances();
    let mut desk = quiet_desk();
    let mut ids = Vec::new();
    for name in ["events", "registre", "config"] {
        std::fs::create_dir_all(scratch.0.join(name)).unwrap();
        ids.push(desk.call("watch", &[json!(scratch.path(name))]).unwrap().as_u64().unwrap() as u32);
    }
    assert_eq!(inotify_instances(), before + 1, "une seule pour trois dossiers");
    std::fs::write(scratch.0.join("registre/9.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "9.json", "written");
    assert!(seen.iter().all(|change| change.watch == ids[1]), "le changement va au bon dossier : {seen:?}");
    std::fs::write(scratch.0.join("config/settings.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "settings.json", "written");
    assert!(seen.iter().all(|change| change.watch == ids[2]), "{seen:?}");
    for id in ids {
        desk.call("unwatch", &[json!(id)]).unwrap();
    }
    assert_eq!(desk.watch_count(), 0);
    assert_eq!(inotify_instances(), before, "plus rien à surveiller : la surveillance est rendue au système");
}

#[test]
fn si_le_systeme_refuse_de_surveiller_le_chat_interroge_le_dossier() {
    let _alone = alone();
    let scratch = Scratch::new();
    #[cfg(target_os = "linux")]
    let before = inotify_instances();
    let mut desk = quiet_desk();
    desk.force_polling = true;
    let folder = scratch.path("events");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk.call("watch", &[json!(folder)]).unwrap().as_u64().unwrap() as u32;
    assert!(watch > 0);
    #[cfg(target_os = "linux")]
    assert_eq!(inotify_instances(), before, "c'est bien le repli : aucune surveillance du système n'est prise");
    let started = Instant::now();
    std::fs::write(scratch.0.join("events/1.json"), "{}").unwrap();
    // Sans signal de fermeture, le fichier est déclaré écrit après un court calme.
    let seen = wait_for(&mut desk, "1.json", "written");
    assert!(seen.iter().any(|change| change.kind == "changed"), "{seen:?}");
    println!("repli : fichier vu en {:.2} s", started.elapsed().as_secs_f64());
    desk.call("unwatch", &[json!(watch)]).unwrap();
    assert_eq!(desk.watch_count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn l_etat_d_un_processus_se_lit() {
    let mut desk = quiet_desk();
    let own = desk.call("processInfo", &[json!(std::process::id())]).unwrap();
    assert_eq!(own["state"], "running");
    assert!(own["startTime"].as_str().is_some_and(|start| start.parse::<u64>().is_ok()), "{own}");
    assert!(own["ppid"].as_u64().unwrap() > 0);
    let nobody = desk.call("processInfo", &[json!(4_000_000_000u64)]).unwrap();
    assert_eq!(nobody["state"], "missing");
}

/// Hors de Linux (macOS, BSD) il n'y a pas de /proc : l'état se demande à `ps`. La même
/// lecture est essayée ici avec le `ps` de la machine.
#[cfg(unix)]
#[test]
fn l_etat_d_un_processus_se_demande_aussi_a_ps() {
    use pacha_lib::desk::process_info_by_ps;
    let own = process_info_by_ps(std::process::id() as u64);
    assert_eq!(own["state"], "running", "{own}");
    assert!(own["ppid"].as_u64().is_some_and(|parent| parent > 0), "{own}");
    assert_eq!(own["startTime"], Value::Null, "pas d'heure de départ comparable à celle du registre");
    assert_eq!(process_info_by_ps(4_000_000)["state"], "missing");

    // Un processus suspendu (Ctrl+Z) est dit arrêté.
    let mut child = std::process::Command::new("sleep").arg("30").spawn().expect("sleep");
    let pid = child.id().to_string();
    let signal = |name: &str| std::process::Command::new("kill").args([name, &pid]).status().expect("kill").success();
    assert!(signal("-STOP"));
    let started = Instant::now();
    let mut state = process_info_by_ps(child.id() as u64);
    while state["state"] != "stopped" && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(20));
        state = process_info_by_ps(child.id() as u64);
    }
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(state["state"], "stopped", "{state}");
    assert_eq!(process_info_by_ps(child.id() as u64)["state"], "missing", "terminé et recueilli : disparu");
}

fn layout(scratch: &Scratch) -> Paths {
    Paths {
        runtime: scratch.0.join("run"),
        config: scratch.0.join("config"),
        state: scratch.0.join("state"),
        registry: scratch.0.join("claude/sessions"),
        volatile: true,
    }
}

/// Fait vivre le chat jusqu'à ce que `done` soit vrai, au plus `limit`.
fn live(cat: &Cat, limit: Duration, mut done: impl FnMut(&[(String, Value)], &[Value]) -> bool) -> (Vec<(String, Value)>, Vec<Value>) {
    let started = Instant::now();
    let (mut views, mut commands) = (Vec::new(), Vec::new());
    while started.elapsed() < limit {
        cat.pump().expect("pompe");
        views.extend(cat.take_views());
        commands.extend(cat.take_commands());
        if done(&views, &commands) {
            return (views, commands);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("délai dépassé ; vues : {:?}", views.iter().map(|(method, _)| method.as_str()).collect::<Vec<_>>());
}

#[test]
fn le_chat_entier_lit_un_evenement_sur_disque_et_l_annonce() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    // Pas un premier démarrage, et des délais courts écrits dans les réglages de Jonas.
    std::fs::create_dir_all(paths.runtime.join("events")).unwrap();
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(paths.config.join("settings.json"), r#"{"settleMs": 60, "gapMs": 60, "life": "fige"}"#).unwrap();

    let cat = Cat::new(|| {}).expect("chat");
    cat.desk().borrow_mut().verbose = false;
    cat.start(&paths, "essai").expect("démarrage");
    let (views, commands) = live(&cat, Duration::from_secs(3), |views, _| views.iter().any(|(method, _)| method == "update"));
    assert_eq!(views[0].0, "create");
    assert_eq!(views[0].1["settings"]["settleMs"], 60, "les réglages de Jonas sont lus");
    assert_eq!(commands[0], json!({"type": "pose", "name": "loaf", "seconds": 0, "ease": "inout"}));
    // Vie figée : seuls restent les réveils uniques du démarrage (témoin à retirer, état à sauvegarder).
    assert!(cat.desk().borrow().alarm_count() <= 2, "{} alarmes au repos", cat.desk().borrow().alarm_count());

    let event = json!({
        "session_id": "aaaaaaaa-0000-4000-8000-000000000001", "cwd": "/home/demo/Dev/jeu",
        "hook_event_name": "Stop", "last_assistant_message": "Le shader compile.",
    });
    write_text(&paths.runtime.join("events/77.json").to_string_lossy(), &event.to_string()).unwrap();
    let (views, commands) = live(&cat, Duration::from_secs(3), |views, _| views.iter().any(|(method, _)| method == "showBubble"));
    let bubble = &views.iter().find(|(method, _)| method == "showBubble").unwrap().1;
    assert_eq!(bubble["kind"], "done");
    assert!(bubble["lines"].to_string().contains("Le shader compile"), "{bubble}");
    assert!(commands.iter().any(|command| command["name"] == "happy"), "il se lève, content : {commands:?}");
    assert!(!paths.runtime.join("events/77.json").exists(), "l'événement lu est retiré du disque");

    let probe = cat.probe().unwrap();
    assert_eq!(probe["errors"], 0, "{probe}");
    cat.stop().expect("arrêt");
    assert!(cat.stopped());
    assert!(paths.runtime.join("state.json").exists(), "l'état est sauvegardé");
    assert_eq!(cat.desk().borrow().watch_count(), 0);
    assert_eq!(cat.desk().borrow().alarm_count(), 0);
}

#[test]
fn le_fichier_stop_empeche_le_chat_de_demarrer() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(paths.config.join("stop"), "").unwrap();
    let cat = Cat::new(|| {}).expect("chat");
    cat.desk().borrow_mut().verbose = false;
    cat.start(&paths, "essai").expect("démarrage");
    let started = Instant::now();
    while !cat.stopped() && started.elapsed() < Duration::from_secs(2) {
        cat.pump().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(cat.stopped(), "le chat s'arrête de lui-même");
    assert!(cat.take_views().iter().all(|(method, _)| method != "create"), "aucune vue n'est créée");
}
