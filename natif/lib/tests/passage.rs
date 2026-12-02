//! Le passage de l'ancien nom (`chat-meme`) à Pacha : réglages repris une fois, ancien chat
//! arrêté, Claude Code rebranché sur le programme actuel, choix du démarrage gardé. Tout se
//! joue dans un dossier personnel d'essai.
//!
//! Sous Linux seulement : l'ancien nom n'a existé qu'en paquet .deb, et ces essais lisent
//! les entrées de démarrage de l'ouverture de session (`.desktop`), comme ceux de demarrage.rs.
#![cfg(all(unix, not(target_os = "macos")))]
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pacha_lib::desk::{OLD_LOCK, OLD_NAME, Paths};
use pacha_lib::passage::{carry, rewire, stop_old};
use pacha_lib::setup::EVENTS;
use pacha_lib::startup::Startup;
use serde_json::{Value, json};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        let folder = std::env::temp_dir().join(format!("pacha-passage-{}-{}", std::process::id(), SERIAL.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(folder.join(".claude")).unwrap();
        Home(folder)
    }

    fn old(&self) -> Paths {
        Paths::locate_named(&self.0, |_| None, true, OLD_NAME)
    }

    fn new_paths(&self) -> Paths {
        Paths::locate(&self.0, |_| None, true)
    }

    /// `package` : l'entrée de démarrage que pose le paquet de Pacha est là.
    fn startup(&self, package: bool) -> Startup {
        let system = self.0.join("xdg-systeme");
        if package {
            std::fs::create_dir_all(system.join("autostart")).unwrap();
            std::fs::write(system.join("autostart/pacha.desktop"), "[Desktop Entry]\nExec=/usr/bin/pacha\n").unwrap();
        }
        Startup { home: self.0.clone(), config_home: None, data_home: None, system: vec![system] }
    }

    fn put(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn text(&self, relative: &str) -> Option<String> {
        std::fs::read_to_string(self.0.join(relative)).ok()
    }

    fn settings(&self) -> PathBuf {
        self.0.join(".claude/settings.json")
    }

    fn backups(&self) -> usize {
        std::fs::read_dir(self.0.join(".claude")).unwrap().filter(|entry| entry.as_ref().unwrap().file_name().to_string_lossy().contains(".avant-")).count()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const TARGET: &str = "/usr/bin/pacha";

#[test]
fn les_reglages_de_l_ancien_nom_sont_repris() {
    let home = Home::new();
    home.put(".config/chat-meme/prefs.json", r#"{"home":{"screen":"DP-1","fraction":0.5}}"#);
    home.put(".config/chat-meme/statusline-original", "echo ma-barre");
    home.put(".config/chat-meme/portraits/a.png", "image");
    let done = carry(&home.old().config, &home.new_paths().config, &home.startup(true), Path::new(TARGET)).unwrap();
    assert!(!done.is_empty(), "il y avait à reprendre");
    assert_eq!(home.text(".config/pacha/prefs.json").as_deref(), Some(r#"{"home":{"screen":"DP-1","fraction":0.5}}"#));
    assert_eq!(home.text(".config/pacha/statusline-original").as_deref(), Some("echo ma-barre"));
    assert_eq!(home.text(".config/pacha/portraits/a.png").as_deref(), Some("image"));
    assert!(home.0.join(".config/chat-meme/prefs.json").is_file(), "l'ancien dossier reste tel quel");
}

#[test]
fn la_reprise_n_a_lieu_qu_une_fois() {
    let home = Home::new();
    home.put(".config/chat-meme/prefs.json", "{}");
    carry(&home.old().config, &home.new_paths().config, &home.startup(true), Path::new(TARGET)).unwrap();
    home.put(".config/pacha/prefs.json", r#"{"quiet":true}"#);
    home.put(".config/chat-meme/prefs.json", r#"{"quiet":false}"#);
    let again = carry(&home.old().config, &home.new_paths().config, &home.startup(true), Path::new(TARGET)).unwrap();
    assert!(again.is_empty());
    assert_eq!(home.text(".config/pacha/prefs.json").as_deref(), Some(r#"{"quiet":true}"#), "les réglages de Pacha l'emportent");
}

#[test]
fn sans_rien_sous_l_ancien_nom_rien_n_est_cree() {
    let home = Home::new();
    let done = carry(&home.old().config, &home.new_paths().config, &home.startup(true), Path::new(TARGET)).unwrap();
    assert!(done.is_empty());
    assert!(!home.0.join(".config/pacha").exists());
}

#[test]
fn un_demarrage_coupe_sous_l_ancien_nom_reste_coupe() {
    let home = Home::new();
    home.put(".config/chat-meme/prefs.json", "{}");
    home.put(".config/autostart/chat-meme.desktop", "[Desktop Entry]\nType=Application\nName=Pacha\nHidden=true\nX-GNOME-Autostart-enabled=false\n");
    let startup = home.startup(true);
    carry(&home.old().config, &home.new_paths().config, &startup, Path::new(TARGET)).unwrap();
    assert!(!startup.enabled(), "le paquet de Pacha ne le relance pas");
    assert!(home.0.join(".config/autostart/chat-meme.desktop").is_file(), "l'ancienne entrée masque encore celle de l'ancien paquet");
    // Réactivé ensuite par Jonas : un nouveau lancement ne le recoupe pas.
    startup.set(Path::new(TARGET), true).unwrap();
    carry(&home.old().config, &home.new_paths().config, &startup, Path::new(TARGET)).unwrap();
    assert!(startup.enabled());
}

#[test]
fn un_demarrage_personnel_passe_au_nouveau_programme() {
    let home = Home::new();
    home.put(".config/autostart/chat-meme.desktop", "[Desktop Entry]\nType=Application\nName=Pacha\nExec=\"/home/j/.local/share/chat-meme/chat-meme\"\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n");
    let startup = home.startup(false);
    let target = home.0.join(".local/share/pacha/pacha");
    let done = carry(&home.old().config, &home.new_paths().config, &startup, &target).unwrap();
    assert!(!done.is_empty());
    assert!(!home.0.join(".config/autostart/chat-meme.desktop").exists(), "elle lancerait l'ancien programme");
    let entry = home.text(".config/autostart/pacha.desktop").unwrap();
    assert!(entry.contains(&format!("Exec=\"{}\"", target.display())), "{entry}");
    assert!(startup.enabled());
}

#[test]
fn l_ancien_chat_encore_en_marche_est_arrete() {
    let home = Home::new();
    let old = home.old();
    assert!(!stop_old(&old), "rien ne tourne");
    assert!(!old.config.join("stop").exists());
    std::fs::create_dir_all(&old.state).unwrap();
    let lock = std::fs::File::create(old.state.join(OLD_LOCK)).unwrap();
    lock.lock().unwrap();
    assert!(stop_old(&old));
    assert!(old.config.join("stop").is_file(), "il s'arrête de lui-même quand ce fichier apparaît");
}

fn wired(program: &str) -> Value {
    let mut hooks = serde_json::Map::new();
    for event in EVENTS {
        hooks.insert(event.into(), json!([{"hooks": [{"type": "command", "command": format!("'{program}' hook"), "async": true}]}]));
    }
    hooks.insert("PreToolUse".into(), json!([{"matcher": "Bash", "hooks": [{"type": "command", "command": "mon-script.sh"}]}]));
    json!({"model": "opus", "hooks": hooks, "statusLine": {"type": "command", "command": format!("'{program}' statusline")}})
}

#[test]
fn claude_code_est_rebranche_sur_le_programme_actuel() {
    let home = Home::new();
    std::fs::write(home.settings(), serde_json::to_string_pretty(&wired("/usr/bin/chat-meme")).unwrap()).unwrap();
    home.put(".config/pacha/statusline-original", "echo ma-barre");
    let installed = home.0.join(".local/share/pacha/pacha");
    let config = home.new_paths().config;
    assert!(rewire(Path::new(TARGET), &installed, &home.settings(), &config).unwrap());
    let text = std::fs::read_to_string(home.settings()).unwrap();
    assert!(!text.contains("chat-meme"), "{text}");
    let settings: Value = serde_json::from_str(&text).unwrap();
    for event in EVENTS {
        let commands: Vec<&str> = settings["hooks"][event].as_array().unwrap().iter().flat_map(|group| group["hooks"].as_array().unwrap()).filter_map(|hook| hook["command"].as_str()).collect();
        assert_eq!(commands, ["'/usr/bin/pacha' hook"], "{event}");
    }
    assert_eq!(settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "mon-script.sh", "les scripts de Jonas restent");
    assert_eq!(settings["statusLine"]["command"], "'/usr/bin/pacha' statusline");
    assert_eq!(settings["model"], "opus");
    assert!(!installed.exists(), "le programme du paquet sert tel quel, sans copie");
    assert_eq!(home.backups(), 1, "une sauvegarde avant d'y toucher");
}

#[test]
fn deja_branche_sur_pacha_rien_ne_change() {
    let home = Home::new();
    let text = serde_json::to_string_pretty(&wired(TARGET)).unwrap();
    std::fs::write(home.settings(), &text).unwrap();
    let config = home.new_paths().config;
    assert!(!rewire(Path::new(TARGET), &home.0.join("x"), &home.settings(), &config).unwrap());
    assert_eq!(std::fs::read_to_string(home.settings()).unwrap(), text);
    assert_eq!(home.backups(), 0);
}

#[test]
fn jamais_branche_rien_n_est_ajoute() {
    let home = Home::new();
    let text = r#"{"model": "opus"}"#;
    std::fs::write(home.settings(), text).unwrap();
    let config = home.new_paths().config;
    assert!(!rewire(Path::new(TARGET), &home.0.join("x"), &home.settings(), &config).unwrap());
    assert_eq!(std::fs::read_to_string(home.settings()).unwrap(), text);
}
