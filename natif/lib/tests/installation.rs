//! Le branchement sur Claude Code : scripts d'événement et barre d'état dans ses
//! réglages. On y touche avec des pincettes : sauvegarde, ordre des clés gardé, rien
//! d'écrit si quelque chose cloche. Tout se joue dans un dossier personnel d'essai.
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use pacha_lib::setup::{EVENTS, Setup, Wiring, hookup, install, is_ours, packaged, place_program, remove_program, uninstall, wiring, write_back};
use serde_json::{Value, json};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        let folder = std::env::temp_dir().join(format!("pacha-install-{}-{}", std::process::id(), SERIAL.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(folder.join(".claude")).unwrap();
        Home(folder)
    }

    fn setup(&self) -> Setup {
        Setup {
            exe: PathBuf::from("/opt/chat meme/pacha"),
            settings: self.0.join(".claude/settings.json"),
            config: self.0.join(".config/pacha"),
            windows: false,
        }
    }

    fn write(&self, content: &str) {
        std::fs::write(self.0.join(".claude/settings.json"), content).unwrap();
    }

    fn read(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.0.join(".claude/settings.json")).unwrap()).unwrap()
    }

    fn backups(&self, label: &str) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(self.0.join(".claude"))
            .unwrap()
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.file_name().unwrap().to_string_lossy().starts_with(&format!("settings.json.{label}-")))
            .collect();
        found.sort();
        found
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const EXISTING: &str = r#"{
  "model": "opus",
  "statusLine": {
    "type": "command",
    "command": "'/usr/bin/node' '/home/j/.claude/hud.mjs'; printf '\\n'",
    "refreshInterval": 30
  },
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "notify-send fini"
          }
        ]
      }
    ],
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "echo outil"
          }
        ]
      }
    ]
  },
  "env": {
    "ÉTÉ": "été"
  }
}
"#;

fn ours(settings: &Value, event: &str) -> usize {
    settings["hooks"][event]
        .as_array()
        .map(|groups| groups.iter().flat_map(|group| group["hooks"].as_array().cloned().unwrap_or_default()).filter(is_ours).count())
        .unwrap_or(0)
}

#[test]
fn l_installation_ajoute_les_scripts_sans_rien_perdre() {
    let home = Home::new();
    home.write(EXISTING);
    let report = install(&home.setup(), false).expect("installation");
    assert!(report.iter().any(|line| line.contains("sauvegarde")), "{report:?}");

    let settings = home.read();
    for event in EVENTS {
        assert_eq!(ours(&settings, event), 1, "un script pour {event}");
    }
    // Ce qui était là reste là.
    assert_eq!(settings["hooks"]["Stop"][0]["hooks"][0]["command"], "notify-send fini");
    assert_eq!(settings["hooks"]["PreToolUse"][0]["matcher"], "Bash");
    assert_eq!(ours(&settings, "PreToolUse"), 0, "rien d'ajouté hors de nos événements");
    assert_eq!(settings["model"], "opus");
    assert_eq!(settings["env"]["ÉTÉ"], "été");

    // Le script lancé est le programme lui-même, en tâche de fond.
    let hook = &settings["hooks"]["SessionStart"][0]["hooks"][0];
    assert_eq!(hook["type"], "command");
    assert_eq!(hook["async"], true);
    assert!(hook.to_string().contains("/opt/chat meme/pacha"), "{hook}");

    // L'ordre des clés de Jonas est gardé, et les accents ne sont pas échappés.
    let text = std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap();
    let position = |key: &str| text.find(&format!("\"{key}\"")).unwrap_or_else(|| panic!("clé {key}"));
    assert!(position("model") < position("statusLine") && position("statusLine") < position("hooks") && position("hooks") < position("env"));
    assert!(text.contains("\"ÉTÉ\": \"été\"") && text.ends_with("}\n"));
}

#[test]
fn la_barre_d_etat_est_enveloppee_et_l_originale_gardee() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let settings = home.read();
    let command = settings["statusLine"]["command"].as_str().unwrap();
    assert!(command.contains("pacha") && command.contains("statusline"), "{command}");
    assert_eq!(settings["statusLine"]["refreshInterval"], 30, "le reste de la barre d'état est gardé");
    let original = std::fs::read_to_string(home.0.join(".config/pacha/statusline-original")).unwrap();
    assert_eq!(original, "'/usr/bin/node' '/home/j/.claude/hud.mjs'; printf '\\n'");
}

#[test]
fn une_sauvegarde_identique_aux_reglages_d_avant_est_gardee() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let backups = home.backups("avant-pacha");
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), EXISTING);
}

#[test]
fn reinstaller_ne_double_rien_et_n_ecrase_aucune_sauvegarde() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let first = std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap();
    let report = install(&home.setup(), false).unwrap();
    assert!(report.iter().any(|line| line.contains("déjà enveloppée")), "{report:?}");
    let settings = home.read();
    for event in EVENTS {
        assert_eq!(ours(&settings, event), 1, "{event}");
    }
    assert_eq!(std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(), first, "même résultat");
    assert_eq!(home.backups("avant-pacha").len(), 2, "deux sauvegardes distinctes");
    let original = std::fs::read_to_string(home.0.join(".config/pacha/statusline-original")).unwrap();
    assert!(original.contains("hud.mjs"), "la commande d'origine n'est pas remplacée par l'enveloppe");
}

#[test]
fn les_scripts_de_l_extension_gnome_sont_remplaces_pas_doubles() {
    let home = Home::new();
    home.write(r#"{"hooks": {"Stop": [{"hooks": [
        {"type": "command", "command": "'/home/j/.local/share/chat-meme/hooks/event.sh'", "async": true},
        {"type": "command", "command": "autre"}]}]},
        "statusLine": {"type": "command", "command": "'/home/j/.local/share/chat-meme/hooks/statusline.sh'"}}"#);
    std::fs::create_dir_all(home.0.join(".config/pacha")).unwrap();
    std::fs::write(home.0.join(".config/pacha/statusline-original"), "ma-barre").unwrap();
    install(&home.setup(), false).unwrap();
    let settings = home.read();
    assert_eq!(ours(&settings, "Stop"), 1);
    assert!(!settings.to_string().contains("event.sh"), "l'ancien script est retiré : {settings}");
    assert!(settings.to_string().contains("\"autre\""));
    assert!(!settings["statusLine"]["command"].as_str().unwrap().contains("statusline.sh"));
    assert_eq!(std::fs::read_to_string(home.0.join(".config/pacha/statusline-original")).unwrap(), "ma-barre");
}

#[test]
fn les_scripts_sous_l_ancien_nom_sont_remplaces_pas_doubles() {
    // Avant le 01/12/2026, le programme s'appelait chat-meme.
    let home = Home::new();
    home.write(r#"{"hooks": {"Stop": [{"hooks": [
        {"type": "command", "command": "'/usr/bin/chat-meme' hook", "async": true},
        {"type": "command", "command": "autre"}]}]},
        "statusLine": {"type": "command", "command": "'/usr/bin/chat-meme' statusline"}}"#);
    std::fs::create_dir_all(home.0.join(".config/pacha")).unwrap();
    std::fs::write(home.0.join(".config/pacha/statusline-original"), "ma-barre").unwrap();
    install(&home.setup(), false).unwrap();
    let settings = home.read();
    assert_eq!(ours(&settings, "Stop"), 1);
    assert!(!settings.to_string().contains("chat-meme"), "{settings}");
    assert!(settings.to_string().contains("\"autre\""));
    assert_eq!(settings["statusLine"]["command"], "'/opt/chat meme/pacha' statusline");
}

#[test]
fn la_barre_d_origine_se_retrouve_dans_une_sauvegarde_faite_sous_l_ancien_nom() {
    let home = Home::new();
    home.write(r#"{"statusLine": {"type": "command", "command": "'/usr/bin/chat-meme' statusline"}}"#);
    std::fs::write(home.0.join(".claude/settings.json.avant-chat-meme-20261130-090000"), r#"{"statusLine": {"type": "command", "command": "echo ancienne"}}"#).unwrap();
    std::fs::write(home.0.join(".claude/settings.json.avant-chat-meme-20261130-100000"), r#"{"statusLine": {"type": "command", "command": "echo la-derniere"}}"#).unwrap();
    install(&home.setup(), false).unwrap();
    assert_eq!(std::fs::read_to_string(home.0.join(".config/pacha/statusline-original")).unwrap(), "echo la-derniere");
}

#[test]
fn la_desinstallation_retire_aussi_les_scripts_de_l_ancien_nom() {
    let home = Home::new();
    home.write(r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "'/usr/bin/chat-meme' hook", "async": true}]}],
        "PreToolUse": [{"hooks": [{"type": "command", "command": "autre"}]}]}}"#);
    uninstall(&home.setup()).unwrap();
    let settings = home.read();
    assert!(!settings.to_string().contains("chat-meme"), "{settings}");
    assert!(settings.to_string().contains("\"autre\""));
}

#[test]
fn un_fichier_vide_ou_absent_recoit_juste_les_scripts() {
    let home = Home::new();
    home.write("");
    install(&home.setup(), false).unwrap();
    assert_eq!(ours(&home.read(), "Stop"), 1);
    assert_eq!(home.read().get("statusLine"), None, "pas de barre d'état inventée");

    let home = Home::new();
    let report = install(&home.setup(), false).unwrap();
    assert_eq!(ours(&home.read(), "SessionEnd"), 1, "{report:?}");
    assert!(home.backups("avant-pacha").is_empty(), "rien à sauvegarder");
}

#[test]
fn sans_dossier_de_claude_code_rien_n_est_cree() {
    let home = Home::new();
    std::fs::remove_dir_all(home.0.join(".claude")).unwrap();
    let report = install(&home.setup(), false).unwrap();
    assert!(report.iter().any(|line| line.contains("introuvable")), "{report:?}");
    assert!(!home.0.join(".claude").exists());
}

#[test]
fn des_reglages_illisibles_ne_sont_pas_touches() {
    for broken in ["[1, 2]", "{\"hooks\": ", "\"texte\""] {
        let home = Home::new();
        home.write(broken);
        let error = install(&home.setup(), false).unwrap_err();
        assert!(!error.is_empty());
        assert_eq!(std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(), broken);
        assert!(home.backups("avant-pacha").is_empty());
        assert!(!home.0.join(".config/pacha/statusline-original").exists());
    }
}

#[test]
fn un_fichier_a_marque_d_ordre_d_octets_se_lit() {
    let home = Home::new();
    home.write("\u{feff}{\"model\": \"opus\"}");
    install(&home.setup(), false).unwrap();
    assert_eq!(home.read()["model"], "opus");
    assert_eq!(ours(&home.read(), "Stop"), 1);
}

#[test]
fn ce_qui_a_une_forme_inattendue_est_garde_tel_quel() {
    let home = Home::new();
    home.write(r#"{"hooks": {"Stop": ["bizarre", {"hooks": "pas une liste"}, {"hooks": [{"type": "command", "command": "x"}]}]}, "statusLine": "texte"}"#);
    let report = install(&home.setup(), false).unwrap();
    let settings = home.read();
    assert_eq!(settings["hooks"]["Stop"][0], "bizarre");
    assert_eq!(settings["hooks"]["Stop"][1]["hooks"], "pas une liste");
    assert_eq!(ours(&settings, "Stop"), 1);
    assert_eq!(settings["statusLine"], "texte", "une barre d'état d'une forme inconnue n'est pas touchée");
    assert!(report.iter().any(|line| line.contains("ni quota ni contexte")), "{report:?}");
}

#[test]
fn une_simulation_ne_change_rien() {
    let home = Home::new();
    home.write(EXISTING);
    let report = install(&home.setup(), true).unwrap();
    assert!(!report.is_empty());
    assert_eq!(std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(), EXISTING);
    assert!(home.backups("avant-pacha").is_empty());
    assert!(!home.0.join(".config/pacha").exists());
}

#[cfg(unix)]
#[test]
fn les_droits_et_le_lien_symbolique_sont_gardes() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let real = home.0.join("ailleurs.json");
    std::fs::write(&real, EXISTING).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, home.0.join(".claude/settings.json")).unwrap();
    install(&home.setup(), false).unwrap();
    assert!(home.0.join(".claude/settings.json").symlink_metadata().unwrap().file_type().is_symlink(), "le lien reste un lien");
    assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&real).unwrap()).unwrap();
    assert_eq!(ours(&written, "Stop"), 1);
}

#[test]
fn si_les_reglages_changent_pendant_l_operation_rien_n_est_ecrit() {
    let home = Home::new();
    home.write(EXISTING);
    let path = home.0.join(".claude/settings.json");
    let error = write_back(&path, "ce que j'avais lu", &json!({"a": 1})).unwrap_err();
    assert!(error.contains("changé"), "{error}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), EXISTING);
}

#[test]
fn sous_windows_le_script_est_lance_sans_shell() {
    let home = Home::new();
    home.write("{}");
    let mut setup = home.setup();
    setup.windows = true;
    setup.exe = PathBuf::from(r"C:\Users\Jean Dupont\AppData\Local\pacha\pacha.exe");
    install(&setup, false).unwrap();
    let hook = &home.read()["hooks"]["Stop"][0]["hooks"][0];
    assert_eq!(hook["command"], r"C:\Users\Jean Dupont\AppData\Local\pacha\pacha.exe");
    assert_eq!(hook["args"], json!(["hook"]));
    assert!(is_ours(hook));
}

#[test]
fn la_desinstallation_remet_tout_comme_avant() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let report = uninstall(&home.setup()).expect("désinstallation");
    assert!(report.iter().any(|line| line.contains("commande d'origine remise")), "{report:?}");
    let settings = home.read();
    assert_eq!(settings, serde_json::from_str::<Value>(EXISTING).unwrap(), "les réglages sont ceux d'avant");
    assert!(!home.0.join(".config/pacha/statusline-original").exists());
    assert_eq!(home.backups("avant-retrait-pacha").len(), 1);
    // Une seconde fois : plus rien à retirer, rien n'est réécrit.
    let again = uninstall(&home.setup()).unwrap();
    assert!(again.iter().any(|line| line.contains("rien à retirer")), "{again:?}");
    assert_eq!(home.backups("avant-retrait-pacha").len(), 1);
}

#[test]
fn desinstaller_sans_commande_d_origine_la_reprend_dans_une_sauvegarde() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    std::fs::remove_file(home.0.join(".config/pacha/statusline-original")).unwrap();
    uninstall(&home.setup()).unwrap();
    assert!(home.read()["statusLine"]["command"].as_str().unwrap().contains("hud.mjs"));
}

#[test]
fn desinstaller_ne_laisse_pas_de_liste_vide() {
    let home = Home::new();
    home.write("{}");
    install(&home.setup(), false).unwrap();
    uninstall(&home.setup()).unwrap();
    let settings = home.read();
    assert!(settings["hooks"].as_object().is_none_or(|hooks| hooks.is_empty()), "{settings}");
}

#[test]
fn la_commande_d_origine_perdue_est_reprise_dans_la_sauvegarde_la_plus_recente() {
    let home = Home::new();
    let claude = home.0.join(".claude");
    // Deux installations successives ont sauvegardé deux barres d'état différentes ;
    // la plus récente sauvegarde date d'une réinstallation, barre déjà enveloppée.
    std::fs::write(claude.join("settings.json.avant-pacha-20261101-000000"), r#"{"statusLine": {"type": "command", "command": "barre-A"}}"#).unwrap();
    std::fs::write(claude.join("settings.json.avant-pacha-20261120-000000"), r#"{"statusLine": {"type": "command", "command": "barre-B"}}"#).unwrap();
    std::fs::write(claude.join("settings.json.avant-pacha-20261124-000000"), r#"{"statusLine": {"type": "command", "command": "'/x/pacha' statusline"}}"#).unwrap();
    home.write(r#"{"statusLine": {"type": "command", "command": "'/opt/chat meme/pacha' statusline"}}"#);
    uninstall(&home.setup()).unwrap();
    assert_eq!(home.read()["statusLine"]["command"], "barre-B", "la dernière barre d'état de Jonas, pas la première");
}

#[test]
fn des_scripts_d_une_forme_inattendue_font_renoncer_sans_rien_ecraser() {
    for odd in [
        r#"{"hooks": ["pas", "un", "objet"]}"#,
        r#"{"hooks": {"Stop": {"hooks": [{"type": "command", "command": "à garder"}]}}}"#,
        r#"{"hooks": "texte"}"#,
    ] {
        let home = Home::new();
        home.write(odd);
        let error = install(&home.setup(), false).unwrap_err();
        assert!(error.contains("inattendu"), "{error}");
        assert_eq!(std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(), odd, "rien n'est écrasé");
        assert!(home.backups("avant-pacha").is_empty());
    }
}

#[cfg(unix)]
#[test]
fn le_fichier_provisoire_n_est_jamais_plus_lisible_que_les_reglages() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    home.write(EXISTING);
    let path = home.0.join(".claude/settings.json");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    // Un provisoire resté d'un essai interrompu, lisible par tous : il ne doit ni gêner ni donner ses droits.
    let leftover = home.0.join(".claude/settings.json.pacha-tmp");
    std::fs::write(&leftover, "vieux").unwrap();
    std::fs::set_permissions(&leftover, std::fs::Permissions::from_mode(0o644)).unwrap();
    install(&home.setup(), false).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(!leftover.exists(), "aucun fichier provisoire ne reste");
}

// ── le programme lui-même, rangé à l'endroit où les réglages de Claude Code renvoient ──

#[test]
fn le_programme_est_copie_a_sa_place_et_remplace_l_ancien() {
    for windows in [false, true] {
        let home = Home::new();
        let fresh = home.0.join("telechargements").join("pacha");
        std::fs::create_dir_all(fresh.parent().unwrap()).unwrap();
        std::fs::write(&fresh, "version 2").unwrap();
        let target = home.0.join("programmes").join("pacha").join("pacha.exe");

        let lines = place_program(&fresh, &target, windows).expect("première copie");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 2");
        assert!(lines[0].contains("pacha.exe"), "{lines:?}");

        // Une mise à jour : l'ancien programme est remplacé, aucun provisoire ne traîne.
        std::fs::write(&fresh, "version 3").unwrap();
        place_program(&fresh, &target, windows).expect("mise à jour");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 3");
        let left: Vec<String> = std::fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != "pacha.exe")
            .collect();
        if windows {
            // Sous Windows un programme en marche ne se remplace pas : il est écarté (on peut
            // le renommer), et retiré à la mise à jour suivante ou à la désinstallation.
            assert_eq!(left, ["pacha.ancien.exe"], "windows : {left:?}");
            assert_eq!(std::fs::read_to_string(target.with_file_name("pacha.ancien.exe")).unwrap(), "version 2");
        } else {
            assert!(left.is_empty(), "{left:?}");
        }

        // Lancé depuis sa place : rien à copier.
        let lines = place_program(&target, &target, windows).expect("déjà en place");
        assert!(lines[0].contains("déjà en place"), "{lines:?}");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 3");
    }
}

#[cfg(unix)]
#[test]
fn le_programme_copie_reste_executable() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let fresh = home.0.join("pacha");
    std::fs::write(&fresh, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let target = home.0.join("share").join("pacha").join("pacha");
    place_program(&fresh, &target, false).unwrap();
    assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o111, 0o111);
}

#[test]
fn une_copie_impossible_ne_laisse_rien_derriere_elle() {
    let home = Home::new();
    let target = home.0.join("programmes").join("pacha");
    let error = place_program(&home.0.join("absent"), &target, false).unwrap_err();
    assert!(error.contains("absent"), "{error}");
    assert!(!target.exists());
    assert_eq!(std::fs::read_dir(target.parent().unwrap()).map(|entries| entries.count()).unwrap_or(0), 0, "pas de provisoire");
}

#[test]
fn le_programme_se_retire_avec_ce_qu_il_a_ecarte() {
    let home = Home::new();
    let target = home.0.join("programmes").join("pacha.exe");
    assert_eq!(remove_program(&target), Ok(false), "rien à retirer");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "x").unwrap();
    std::fs::write(target.with_file_name("pacha.ancien.exe"), "x").unwrap();
    assert_eq!(remove_program(&target), Ok(true));
    assert!(!target.exists());
    assert!(!target.with_file_name("pacha.ancien.exe").exists(), "l'ancien programme écarté part avec");
}

#[test]
fn un_programme_impossible_a_retirer_est_dit() {
    // Un dossier à la place du programme : le retrait échoue, et le dit (sous Windows,
    // c'est ce qui arrive tant que le chat tourne).
    let home = Home::new();
    let target = home.0.join("programmes").join("pacha.exe");
    std::fs::create_dir_all(target.join("dedans")).unwrap();
    let error = remove_program(&target).unwrap_err();
    assert!(error.contains("pacha.exe"), "{error}");
    assert!(target.exists());
}

// ───────────────────────────── la bulle « Brancher » ─────────────────────────────

#[test]
fn l_etat_du_branchement_se_lit() {
    let home = Home::new();
    let settings = home.0.join(".claude/settings.json");
    assert_eq!(wiring(&settings), Wiring::Unhooked, "pas de réglages : pas branché");
    home.write("{cassé");
    assert_eq!(wiring(&settings), Wiring::Unhooked, "illisibles : pas branché (« Brancher » dira pourquoi)");
    home.write("{}");
    install(&home.setup(), false).unwrap();
    assert_eq!(wiring(&settings), Wiring::Hooked);
    let empty = std::env::temp_dir().join(format!("pacha-sans-claude-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(wiring(&empty.join(".claude/settings.json")), Wiring::Absent, "pas de Claude Code");
}

#[test]
fn le_programme_du_paquet_est_reconnu() {
    // Le paquet n'existe que sous Linux : ailleurs, aucun chemin ne vient de lui.
    assert_eq!(packaged(std::path::Path::new("/usr/bin/pacha")), cfg!(unix));
    assert!(!packaged(std::path::Path::new("/home/x/.local/share/pacha/pacha")));
    assert!(!packaged(std::path::Path::new("/tmp/pacha")));
}

#[test]
#[cfg(unix)]
fn brancher_depuis_le_paquet_ne_copie_rien() {
    let home = Home::new();
    home.write("{}");
    let installed = home.0.join(".local/share/pacha/pacha");
    let settings = home.0.join(".claude/settings.json");
    hookup(std::path::Path::new("/usr/bin/pacha"), &installed, &settings, &home.0.join(".config/pacha")).expect("branché");
    assert!(!installed.exists(), "le programme du paquet sert tel quel");
    let text = std::fs::read_to_string(&settings).unwrap();
    assert!(text.contains("'/usr/bin/pacha' hook"), "{text}");
    assert_eq!(wiring(&settings), Wiring::Hooked);
}

#[test]
fn brancher_hors_paquet_copie_le_programme() {
    let home = Home::new();
    home.write("{}");
    let current = home.0.join("telechargements/pacha");
    std::fs::create_dir_all(current.parent().unwrap()).unwrap();
    std::fs::write(&current, b"programme").unwrap();
    let installed = home.0.join(".local/share/pacha/pacha");
    let settings = home.0.join(".claude/settings.json");
    hookup(&current, &installed, &settings, &home.0.join(".config/pacha")).expect("branché");
    assert_eq!(std::fs::read(&installed).unwrap(), b"programme");
    // Le script nomme la copie, quelle que soit sa forme (entre apostrophes, ou sans shell sous Windows).
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    let command = written["hooks"]["Stop"][0]["hooks"][0]["command"].as_str().unwrap();
    assert!(command.contains(&*installed.to_string_lossy()), "{command}");
    assert_eq!(wiring(&settings), Wiring::Hooked);
}

#[test]
fn brancher_avec_des_reglages_illisibles_ne_touche_a_rien() {
    let home = Home::new();
    home.write("{cassé");
    let current = home.0.join("telechargements/pacha");
    std::fs::create_dir_all(current.parent().unwrap()).unwrap();
    std::fs::write(&current, b"programme").unwrap();
    let installed = home.0.join(".local/share/pacha/pacha");
    let settings = home.0.join(".claude/settings.json");
    let error = hookup(&current, &installed, &settings, &home.0.join(".config/pacha")).unwrap_err();
    assert!(!error.is_empty());
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{cassé", "rien n'est écrit");
    assert!(!installed.exists(), "ni le programme copié");
    assert!(home.backups("avant-pacha").is_empty());
}

#[test]
fn brancher_sans_claude_code_le_dit() {
    let empty = std::env::temp_dir().join(format!("pacha-brancher-sans-claude-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let error = hookup(std::path::Path::new("/usr/bin/pacha"), &empty.join("x"), &empty.join(".claude/settings.json"), &empty.join("config")).unwrap_err();
    let created = empty.join(".claude").exists();
    let _ = std::fs::remove_dir_all(&empty);
    assert!(error.contains("Claude Code"), "{error}");
    assert!(!created, "aucun dossier créé");
}
