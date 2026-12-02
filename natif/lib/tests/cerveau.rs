//! Le cerveau embarqué, de bout en bout : un faux programme lui tient lieu de disque,
//! d'horloge et de vue ; on vérifie ce qu'il décide de montrer.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pacha_lib::brain::{Brain, Host, join};
use serde_json::{Value, json};

#[derive(Default)]
struct Fake {
    now: f64,
    files: BTreeMap<String, (String, f64)>,
    folders: BTreeSet<String>,
    alarms: BTreeMap<u32, f64>,
    watches: BTreeMap<u32, String>,
    views: Vec<(String, Value)>,
    cat: Vec<Value>,
    logs: Vec<String>,
    stopped: usize,
    /// Vrai : aucune surveillance de dossier n'est possible (limite du système atteinte).
    deaf: bool,
    /// Le branchement sur Claude Code : son état (vide : « hooked »), et les demandes reçues.
    wiring: &'static str,
    hookups: Vec<Vec<Value>>,
}

fn text(args: &[Value], index: usize) -> String {
    args.get(index).and_then(Value::as_str).unwrap_or_default().to_string()
}

impl Host for Fake {
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        Ok(match operation {
            "now" => json!(self.now),
            "log" => {
                self.logs.push(format!("{} : {}", text(args, 0), text(args, 1)));
                Value::Null
            }
            "kind" => {
                let path = text(args, 0);
                if self.folders.contains(&path) {
                    json!("folder")
                } else if self.files.contains_key(&path) {
                    json!("file")
                } else {
                    Value::Null
                }
            }
            "ensureFolder" => {
                let path = text(args, 0);
                let mut built = String::new();
                for part in path.split('/').filter(|part| !part.is_empty()) {
                    built = format!("{built}/{part}");
                    self.folders.insert(built.clone());
                }
                Value::Null
            }
            "readBounded" => match self.files.get(&text(args, 0)) {
                Some((content, _)) => json!(content),
                None => Value::Null,
            },
            "readTail" => match self.files.get(&text(args, 0)) {
                Some((content, _)) => {
                    let max = args[1].as_u64().unwrap_or(0) as usize;
                    json!(content[content.len().saturating_sub(max)..])
                }
                None => Value::Null,
            },
            "writeText" => {
                self.files.insert(text(args, 0), (text(args, 1), self.now));
                Value::Null
            }
            "remove" => {
                self.files.remove(&text(args, 0));
                Value::Null
            }
            "list" => {
                let prefix = format!("{}/", text(args, 0));
                let entries: Vec<Value> = self
                    .files
                    .iter()
                    .filter_map(|(path, (_, mtime))| {
                        let name = path.strip_prefix(&prefix)?;
                        (!name.contains('/')).then(|| json!({"name": name, "mtime": mtime}))
                    })
                    .collect();
                json!(entries)
            }
            "arm" => {
                let id = args[0].as_u64().unwrap() as u32;
                self.alarms.insert(id, self.now + args[1].as_f64().unwrap());
                Value::Null
            }
            "disarm" => {
                self.alarms.remove(&(args[0].as_u64().unwrap() as u32));
                Value::Null
            }
            "watch" if self.deaf => json!(0),
            "watch" => {
                let id = self.watches.keys().max().copied().unwrap_or(0) + 1;
                self.watches.insert(id, text(args, 0));
                json!(id)
            }
            "unwatch" => {
                self.watches.remove(&(args[0].as_u64().unwrap() as u32));
                Value::Null
            }
            "processInfo" => Value::Null,
            "setupStatus" => json!(if self.wiring.is_empty() { "hooked" } else { self.wiring }),
            "hookup" => {
                self.hookups.push(args.to_vec());
                self.wiring = "hooked";
                json!({"ok": true, "message": "branché sur Claude Code"})
            }
            "quiet" => json!(false),
            "history" | "historyClear" | "goTo" => Value::Null,
            "stopped" => {
                self.stopped += 1;
                Value::Null
            }
            "view" => {
                self.views.push((text(args, 0), args.get(1).cloned().unwrap_or(Value::Null)));
                Value::Null
            }
            "cat" => {
                self.cat.extend(args[0].as_array().cloned().unwrap_or_default());
                Value::Null
            }
            "locale" => json!("fr_FR.UTF-8"),
            "defaultLanguage" => Value::Null,
            other => return Err(format!("opération inconnue : {other}")),
        })
    }
}

const SESSION: &str = "aaaaaaaa-0000-4000-8000-000000000001";

fn paths() -> Value {
    json!({
        "runtime": "/run/chat", "config": "/cfg", "state": "/etat",
        "events": "/run/chat/events", "status": "/run/chat/status",
        "snapshot": "/run/chat/state.json", "health": "/run/chat/health.json",
        "overflow": "/run/chat/overflow", "marker": "/etat/starting", "stop": "/cfg/stop",
        "prefs": "/cfg/prefs.json", "userSettings": "/cfg/settings.json",
        "portraits": "/cfg/portraits",
        "registry": "/claude/sessions", "data": "/data",
    })
}

fn fresh() -> (Rc<RefCell<Fake>>, Brain) {
    let mut fake = Fake { now: 1_700_000_000_000.0, ..Fake::default() };
    fake.files.insert("/data/settings.json".into(), (include_str!("../../../data/settings.json").into(), 0.0));
    fake.files.insert("/data/langues/fr.json".into(), (include_str!("../../../data/langues/fr.json").into(), 0.0));
    fake.folders.insert("/data".into());
    let fake = Rc::new(RefCell::new(fake));
    let brain = Brain::new(fake.clone()).expect("cerveau");
    (fake, brain)
}

/// Fait passer le temps : chaque alarme due sonne à son heure.
fn advance(fake: &Rc<RefCell<Fake>>, brain: &Brain, by: f64) {
    let target = fake.borrow().now + by;
    loop {
        let due = {
            let fake = fake.borrow();
            fake.alarms.iter().filter(|(_, at)| **at <= target).min_by(|a, b| a.1.total_cmp(b.1)).map(|(id, at)| (*id, *at))
        };
        let Some((id, at)) = due else { break };
        {
            let mut fake = fake.borrow_mut();
            fake.now = fake.now.max(at);
            fake.alarms.remove(&id);
        }
        brain.send("fire", json!([id])).expect("alarme");
    }
    fake.borrow_mut().now = target;
}

fn bubbles(fake: &Rc<RefCell<Fake>>) -> Vec<Value> {
    fake.borrow().views.iter().filter(|(method, _)| method == "showBubble").map(|(_, payload)| payload.clone()).collect()
}

#[test]
fn les_noms_de_modules_se_resolvent_comme_des_chemins() {
    assert_eq!(join("host.js", "./core/conductor.js"), "core/conductor.js");
    assert_eq!(join("core/conductor.js", "./engine.js"), "core/engine.js");
    assert_eq!(join("tests/core/run.js", "../../core/text.js"), "core/text.js");
    assert_eq!(join("tests/core/run.js", "gi://GLib"), "gi://GLib");
}

#[test]
fn au_premier_demarrage_le_chat_se_presente() {
    let (fake, brain) = fresh();
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    {
        let fake = fake.borrow();
        assert_eq!(fake.views.first().map(|(method, _)| method.as_str()), Some("create"), "{:?}", fake.logs);
        assert!(fake.folders.contains("/run/chat/events") && fake.folders.contains("/cfg"));
        assert!(fake.watches.values().any(|folder| folder == "/run/chat/events"));
    }
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    assert_eq!(shown.len(), 1, "une seule bulle : {shown:?}");
    assert_eq!(shown[0]["kind"], "hello");
    assert!(shown[0]["lines"][0].as_str().is_some_and(|line| !line.is_empty()));
    let probe = brain.send("probe", json!([])).expect("diagnostic");
    assert_eq!(probe["alive"], true);
    assert_eq!(probe["errors"], 0, "{:?}", fake.borrow().logs);
}

#[test]
fn une_fin_de_tour_devient_une_bulle_puis_une_session_a_voir() {
    let (fake, brain) = fresh();
    // Second démarrage : le dossier d'exécution existe déjà, pas de présentation.
    fake.borrow_mut().folders.insert("/run/chat".into());
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 12_000.0);
    assert!(bubbles(&fake).is_empty(), "rien à dire au démarrage : {:?}", bubbles(&fake));

    let event = json!({
        "session_id": SESSION, "cwd": "/home/demo/Dev/jeu", "hook_event_name": "Stop",
        "last_assistant_message": "J'ai corrigé le shader.\n\nTout compile.",
    });
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files.insert("/run/chat/events/42.json".into(), (event.to_string(), now));
        *fake.watches.iter().find(|(_, folder)| *folder == "/run/chat/events").expect("surveillance des événements").0
    };
    brain.send("watchEvent", json!([watch, "42.json", "written"])).expect("événement");
    assert!(!fake.borrow().files.contains_key("/run/chat/events/42.json"), "l'événement lu est retiré");
    advance(&fake, &brain, 2000.0);

    let shown = bubbles(&fake);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0]["kind"], "done");
    assert_eq!(shown[0]["mood"], "content");
    assert!(shown[0]["lines"].to_string().contains("Tout compile"), "{}", shown[0]["lines"]);
    let fake_ref = fake.borrow();
    let state = fake_ref.views.iter().rev().find(|(method, _)| method == "update").map(|(_, payload)| payload).expect("un état");
    assert_eq!(state["sessions"][0]["state"], "done");
    assert_eq!(state["sessions"][0]["folder"], "jeu");
    assert_eq!(state["badge"]["count"], 1);
    assert_eq!(state["mood"], "content");
}

#[test]
fn un_geste_de_jonas_remonte_jusqu_au_moteur() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/chat".into());
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 12_000.0);
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/jeu", "hook_event_name": "Stop", "last_assistant_message": "Fini."});
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files.insert("/run/chat/events/7.json".into(), (event.to_string(), now));
        *fake.watches.iter().find(|(_, folder)| *folder == "/run/chat/events").unwrap().0
    };
    brain.send("watchEvent", json!([watch, "7.json", "written"])).unwrap();
    advance(&fake, &brain, 2000.0);
    brain.send("action", json!([{"type": "seenAll"}])).expect("geste");
    let fake_ref = fake.borrow();
    let state = fake_ref.views.iter().rev().find(|(method, _)| method == "update").map(|(_, payload)| payload).unwrap();
    assert_eq!(state["badge"], Value::Null, "tout est vu : {}", state["badge"]);
    assert_eq!(state["pose"], "hidden");
}

#[test]
fn a_l_arret_le_chat_range_tout() {
    let (fake, brain) = fresh();
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 1500.0);
    brain.send("stop", json!([])).expect("arrêt");
    let fake = fake.borrow();
    assert_eq!(fake.views.last().map(|(method, _)| method.as_str()), Some("destroy"));
    assert!(fake.alarms.is_empty(), "alarmes restantes : {:?}", fake.alarms);
    assert!(fake.watches.is_empty(), "surveillances restantes : {:?}", fake.watches);
    assert_eq!(fake.stopped, 1);
    assert!(fake.files.contains_key("/run/chat/state.json"), "l'état est sauvegardé à l'arrêt");
}

#[test]
fn une_entree_inconnue_est_une_erreur_et_non_un_plantage() {
    let (_fake, brain) = fresh();
    let error = brain.send("danser", json!([])).unwrap_err();
    assert!(error.contains("danser"), "{error}");
    assert!(brain.memory() > 0);
}

fn cat(fake: &Rc<RefCell<Fake>>, kind: &str) -> Vec<String> {
    fake.borrow().cat.iter().filter(|command| command["type"] == kind).map(|command| command["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn le_chat_dort_puis_se_leve_pour_annoncer_une_bonne_nouvelle() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/chat".into());
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 12_000.0);
    assert_eq!(cat(&fake, "pose"), ["loaf"], "sans session, il dort");
    assert!(cat(&fake, "play").contains(&"snooze".to_string()), "il respire : {:?}", cat(&fake, "play"));

    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/jeu", "hook_event_name": "Stop", "last_assistant_message": "Fini."});
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files.insert("/run/chat/events/9.json".into(), (event.to_string(), now));
        *fake.watches.iter().find(|(_, folder)| *folder == "/run/chat/events").unwrap().0
    };
    brain.send("watchEvent", json!([watch, "9.json", "written"])).unwrap();
    advance(&fake, &brain, 4000.0);
    let poses = cat(&fake, "pose");
    assert!(poses.ends_with(&["happy".to_string(), "sit".to_string()]), "il saute de joie puis s'assoit : {poses:?}");
    assert!(cat(&fake, "play").contains(&"hop".to_string()));
}

#[test]
fn une_caresse_le_fait_ronronner() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/chat".into());
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 500.0);
    brain.send("gesture", json!(["pet"])).expect("caresse");
    assert!(cat(&fake, "play").contains(&"purr".to_string()), "{:?}", fake.borrow().cat);
    advance(&fake, &brain, 3000.0);
    assert!(cat(&fake, "stop").contains(&"purr".to_string()));
}

#[test]
fn une_bulle_fermee_par_jonas_fait_baisser_la_patte() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/chat".into());
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 500.0);
    let watch = *fake.borrow().watches.iter().find(|(_, folder)| *folder == "/run/chat/events").unwrap().0;
    for (name, event) in [
        ("1.json", json!({"session_id": SESSION, "cwd": "/home/demo/Dev/boutique", "hook_event_name": "UserPromptSubmit", "prompt": "x"})),
        ("2.json", json!({"session_id": SESSION, "cwd": "/home/demo/Dev/boutique", "hook_event_name": "PermissionRequest",
                          "tool_name": "Bash", "tool_input": {"command": "npm run build"}})),
    ] {
        {
            let mut fake = fake.borrow_mut();
            let now = fake.now;
            fake.files.insert(format!("/run/chat/events/{name}"), (event.to_string(), now));
        }
        brain.send("watchEvent", json!([watch, name, "written"])).unwrap();
        advance(&fake, &brain, 300.0);
    }
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    assert_eq!(shown.last().expect("une bulle")["kind"], "permission", "{shown:?}");
    assert_eq!(cat(&fake, "pose").last().map(String::as_str), Some("wave"), "patte levée : {:?}", cat(&fake, "pose"));

    let id = shown.last().unwrap()["id"].clone();
    fake.borrow_mut().cat.clear();
    brain.send("action", json!([{"type": "bubbleClosed", "id": id}])).expect("fermeture");
    assert_eq!(cat(&fake, "pose"), ["alert"], "la bulle fermée, il baisse la patte mais reste en alerte");
    advance(&fake, &brain, 20_000.0);
    assert!(!cat(&fake, "play").contains(&"waving".to_string()), "il n'appelle plus : {:?}", cat(&fake, "play"));
}

#[test]
fn un_chat_qui_ne_peut_rien_surveiller_ne_fait_pas_semblant_de_marcher() {
    let (fake, brain) = fresh();
    fake.borrow_mut().deaf = true;
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 1500.0);
    let probe = brain.send("probe", json!([])).unwrap();
    assert_eq!(probe["alive"], false, "il s'arrête au lieu de rester sourd : {probe}");
    assert!(fake.borrow().logs.iter().any(|line| line.contains("surveill")), "et il dit pourquoi : {:?}", fake.borrow().logs);
}

/// Dépose un événement dans le dossier surveillé et le signale, comme le fait `pacha hook`.
fn drop_event(fake: &Rc<RefCell<Fake>>, brain: &Brain, name: &str, content: &str) {
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files.insert(format!("/run/chat/events/{name}"), (content.to_string(), now));
        *fake.watches.iter().find(|(_, folder)| *folder == "/run/chat/events").expect("surveillance des événements").0
    };
    brain.send("watchEvent", json!([watch, name, "written"])).expect("événement");
}

fn started() -> (Rc<RefCell<Fake>>, Brain) {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/chat".into());
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 500.0);
    (fake, brain)
}

// ── défauts trouvés à la relecture du 25/11 ────────────────────────────────

#[test]
fn une_commande_coupee_au_milieu_d_un_emoji_est_quand_meme_montree() {
    let (fake, brain) = started();
    // 400 unités au plus sont gardées : la coupe tombe au milieu de l'émoji.
    let command = format!("echo {}😀 et la suite", "a".repeat(394));
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/boutique", "hook_event_name": "PermissionRequest",
                       "tool_name": "Bash", "tool_input": {"command": command}});
    drop_event(&fake, &brain, "1.json", &event.to_string());
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    assert_eq!(shown.last().expect("une bulle")["kind"], "permission", "{shown:?} {:?}", fake.borrow().logs);
    assert_eq!(brain.send("probe", json!([])).unwrap()["errors"], 0, "{:?}", fake.borrow().logs);
}

#[test]
fn un_texte_mal_forme_venu_d_ailleurs_ne_coupe_pas_la_parole_au_chat() {
    let (fake, brain) = started();
    // Une moitié d'émoji isolée, telle qu'un JSON peut l'écrire : JavaScript l'accepte,
    // le programme non. Elle doit être remplacée avant de lui être passée.
    let event = format!(
        r#"{{"session_id":"{SESSION}","cwd":"/home/demo/Dev/boutique","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{{"command":"echo \ud83d fin"}}}}"#
    );
    drop_event(&fake, &brain, "1.json", &event);
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    let last = shown.last().expect("une bulle");
    assert_eq!(last["kind"], "permission", "{shown:?} {:?}", fake.borrow().logs);
    assert!(last["lines"].to_string().contains("echo \u{FFFD} fin"), "{}", last["lines"]);
    assert_eq!(brain.send("probe", json!([])).unwrap()["errors"], 0, "{:?}", fake.borrow().logs);
}

#[test]
fn la_caresse_demandee_en_ligne_de_commande_vaut_une_vraie_caresse() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    drop_event(&fake, &brain, "1.json", r#"{"chat_meme":"pet"}"#);
    assert!(cat(&fake, "play").contains(&"purr".to_string()), "il ronronne : {:?}", fake.borrow().cat);
    advance(&fake, &brain, 1500.0);
    assert!(bubbles(&fake).is_empty(), "pas de mot doux après une caresse : {:?}", bubbles(&fake));
}

#[test]
fn en_mode_sans_echec_le_chat_prend_ses_poses_sans_un_mouvement() {
    let (fake, brain) = fresh();
    {
        let mut fake = fake.borrow_mut();
        fake.folders.insert("/run/chat".into());
        fake.folders.insert("/etat".into());
        // Le témoin du démarrage précédent est resté : ce démarrage-là a mal fini.
        fake.files.insert("/etat/starting".into(), ("1".into(), 0.0));
    }
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    assert_eq!(brain.send("probe", json!([])).unwrap()["safe"], true);
    advance(&fake, &brain, 60_000.0);
    assert_eq!(cat(&fake, "pose"), ["loaf"]);
    assert!(cat(&fake, "play").is_empty(), "aucun mouvement : {:?}", cat(&fake, "play"));
}

// ── le jeu du laser ─────────────────────────────────────────────────────────

fn moves(fake: &Rc<RefCell<Fake>>) -> Vec<Value> {
    fake.borrow().cat.iter().filter(|command| command["type"] == "move").cloned().collect()
}

#[test]
fn une_partie_de_laser_se_joue_et_finit_sans_un_mot() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    // La vue donne le terrain : où se tient le chat, ses limites, l'échelle du dessin.
    brain.send("play", json!([true, {"x": 1000, "min": 100, "max": 1200, "scale": 0.5}])).expect("début du jeu");
    assert_eq!(cat(&fake, "pose").last().map(String::as_str), Some("stand"), "il se met debout");

    brain.send("pointer", json!([700])).expect("point rouge");
    let first = moves(&fake);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first[0]["x"], 750, "il court s'arrêter à portée de patte du point");
    assert!(cat(&fake, "play").contains(&"run".to_string()));

    advance(&fake, &brain, 6000.0);
    assert!(cat(&fake, "play").contains(&"pounce".to_string()), "il bondit : {:?}", cat(&fake, "play"));
    let leaps: Vec<Value> = fake.borrow().cat.iter().filter(|command| command["type"] == "leap").cloned().collect();
    assert_eq!(leaps.last().expect("un bond")["x"], 700, "sur le point");

    brain.send("play", json!([false])).expect("fin du jeu");
    let played: Vec<Value> = fake.borrow().cat.iter().filter(|command| command["type"] == "played").cloned().collect();
    assert_eq!(played.len(), 1, "{played:?}");
    assert_eq!(played[0]["catches"], 1);
    assert_eq!(played[0]["x"], 700);
    advance(&fake, &brain, 1500.0);
    assert!(bubbles(&fake).is_empty(), "pas de score : {:?}", bubbles(&fake));
}

#[test]
fn une_partie_sans_prise_finit_sans_un_mot() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    brain.send("play", json!([true, {"x": 1000, "min": 100, "max": 1200, "scale": 0.5}])).unwrap();
    // Personne ne bouge le point : la partie s'arrête d'elle-même.
    advance(&fake, &brain, 40_000.0);
    assert_eq!(fake.borrow().cat.iter().filter(|command| command["type"] == "played").count(), 1);
    assert!(bubbles(&fake).is_empty(), "{:?}", bubbles(&fake));
    // Hors partie, le point rouge n'a aucun effet.
    fake.borrow_mut().cat.clear();
    brain.send("pointer", json!([300])).unwrap();
    assert!(moves(&fake).is_empty());
}

#[test]
fn la_commande_jouer_demande_a_la_vue_de_commencer() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    drop_event(&fake, &brain, "1.json", r#"{"chat_meme":"play"}"#);
    assert!(fake.borrow().views.iter().any(|(method, _)| method == "startPlay"), "{:?}", fake.borrow().views.iter().map(|(method, _)| method.clone()).collect::<Vec<_>>());
}

// ── réglages, pelages et sons (27/11) ──────────────────────────────────────

#[test]
fn les_choix_arrivent_a_la_vue_native() {
    let (fake, brain) = started();
    {
        let fake = fake.borrow();
        let created = fake.views.iter().find(|(method, _)| method == "create").map(|(_, payload)| payload).expect("vue créée");
        assert_eq!(
            created["prefs"],
            json!({"coat": null, "pattern": null, "sound": true, "volume": 50, "closeMs": 10000, "language": "en", "hooked": null,
                   "languageShown": "en", "languageSystem": "fr"})
        );
    }
    brain.send("action", json!([{"type": "volume", "value": 30}])).expect("geste");
    let fake = fake.borrow();
    let sent = fake.views.iter().rev().find(|(method, _)| method == "applyPrefs").map(|(_, payload)| payload).expect("applyPrefs");
    assert_eq!(sent["volume"], 30);
}

#[test]
fn une_caresse_fait_ronronner_a_voix_haute() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    brain.send("gesture", json!(["pet"])).expect("caresse");
    let fake = fake.borrow();
    assert!(fake.cat.iter().any(|command| command["type"] == "sound" && command["name"] == "ronron"), "{:?}", fake.cat);
}

// ── laser sur tout l'écran (28/11) ─────────────────────────────────────────

const HIGH_FIELD: &str = r#"{"x": 1000, "min": 100, "max": 1200, "top": 600, "left": 0, "right": 1300, "scale": 0.5}"#;

#[test]
fn un_point_haut_a_portee_fait_sauter_haut() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    let field: Value = serde_json::from_str(HIGH_FIELD).unwrap();
    brain.send("play", json!([true, field])).expect("début du jeu");
    brain.send("pointer", json!([600, 250])).expect("point haut");
    advance(&fake, &brain, 9000.0);
    let leaps: Vec<Value> = fake.borrow().cat.iter().filter(|command| command["type"] == "leap").cloned().collect();
    assert!(leaps.iter().any(|leap| (leap["peak"].as_f64().unwrap_or(0.0) - 250.0).abs() <= 10.0), "{leaps:?}");
}

#[test]
fn un_point_haut_pres_du_bord_fait_grimper() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    let field: Value = serde_json::from_str(HIGH_FIELD).unwrap();
    brain.send("play", json!([true, field])).expect("début du jeu");
    brain.send("pointer", json!([1270, 500])).expect("point haut près du bord");
    advance(&fake, &brain, 9000.0);
    let cat = fake.borrow().cat.clone();
    assert!(cat.iter().any(|command| command["type"] == "wall" && command["side"] == "right"), "{cat:?}");
    assert!(cat.iter().any(|command| command["type"] == "climb"), "{cat:?}");
}

// ── noms de session (30/11) ──────────────────────────────────────────────

#[test]
fn le_titre_vient_de_la_fin_du_journal() {
    let (fake, brain) = fresh();
    {
        let mut fake = fake.borrow_mut();
        fake.folders.insert("/run/chat".into());
        fake.folders.insert("/claude/sessions".into());
        let now = fake.now;
        let record = json!({"pid": 4242, "sessionId": SESSION, "cwd": "/home/demo/Dev/private", "name": "private-79",
            "nameSource": "derived", "status": "idle", "statusUpdatedAt": now, "procStart": "1", "kind": "interactive"});
        fake.files.insert("/claude/sessions/4242.json".into(), (record.to_string(), now));
        let journal = format!("{{\"type\":\"user\"}}\n{{\"type\":\"ai-title\",\"aiTitle\":\"Refonte des factures\",\"sessionId\":\"{SESSION}\"}}\n");
        fake.files.insert(format!("/claude/projects/-home-demo-Dev-private/{SESSION}.jsonl"), (journal, now));
    }
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 3000.0);
    let fake = fake.borrow();
    let state = fake.views.iter().rev().find(|(method, _)| method == "update").map(|(_, payload)| payload).expect("état");
    let names: Vec<&str> = state["sessions"].as_array().unwrap().iter().filter_map(|line| line["name"].as_str()).collect();
    assert_eq!(names, ["Refonte des factures"], "{state}");
}

#[test]
fn la_question_du_branchement_passe_par_l_hote() {
    let (fake, brain) = fresh();
    {
        let mut fake = fake.borrow_mut();
        fake.folders.insert("/run/chat".into());
        fake.wiring = "unhooked";
    }
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 3000.0);
    {
        let fake = fake.borrow();
        let bubble = fake.views.iter().find(|(method, data)| method == "showBubble" && data["kind"] == "hookup").map(|(_, data)| data).expect("la question");
        assert_eq!(bubble["choices"][0]["label"], "Brancher", "{bubble}");
        assert_eq!(bubble["choices"][0]["action"]["type"], "hookup");
    }
    brain.send("action", json!([{"type": "hookup"}])).expect("geste");
    advance(&fake, &brain, 3000.0);
    let fake = fake.borrow();
    assert_eq!(fake.hookups, [vec![json!("/claude/settings.json"), json!("/cfg")]], "les réglages de Claude Code et ceux du chat");
    assert!(fake.views.iter().any(|(method, data)| method == "showBubble" && data["kind"] == "hookupDone"));
    let prefs = fake.views.iter().rev().find(|(method, _)| method == "applyPrefs").map(|(_, data)| data).expect("préférences");
    assert_eq!(prefs["hooked"], true, "{prefs}");
}

#[test]
fn un_transport_passe_par_le_cerveau() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/chat".into());
    brain.send("start", json!([paths(), "essai"])).expect("démarrage");
    advance(&fake, &brain, 500.0);
    brain.send("carry", json!([true])).expect("attrapé");
    assert!(cat(&fake, "pose").contains(&"held".to_string()), "{:?}", fake.borrow().cat);
    assert!(cat(&fake, "play").contains(&"dangle".to_string()));
    brain.send("carry", json!([false])).expect("lâché");
    advance(&fake, &brain, 600.0);
    let poses = cat(&fake, "pose");
    let held = poses.iter().position(|pose| pose == "held").unwrap();
    assert_eq!(poses[held + 1..], ["crouch".to_string(), "sit".to_string()], "{poses:?}");
}
