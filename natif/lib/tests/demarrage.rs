//! Le lancement à l'ouverture de session, dans un faux dossier personnel : il
//! s'active, se lit et se désactive sans jamais toucher au vrai.
#![cfg(all(unix, not(target_os = "macos")))]
use std::path::{Path, PathBuf};

use pacha_lib::startup::Startup;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("pacha-demarrage-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn startup(home: &Path) -> Startup {
    Startup { home: home.to_path_buf(), config_home: None, data_home: None, system: vec![] }
}

#[test]
fn rien_au_depart() {
    let home = scratch("rien");
    assert!(!startup(&home).enabled());
}

#[test]
fn s_active_se_lit_et_se_desactive() {
    let home = scratch("active");
    let startup = startup(&home);
    let exe = Path::new("/opt/chat/pacha");
    startup.set(exe, true).expect("activé");
    let file = home.join(".config/autostart/pacha.desktop");
    assert_eq!(startup.file(), Some(file.clone()));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("Exec=\"/opt/chat/pacha\""));
    assert!(text.contains("Name=Pacha\n"), "le nom de l'application : {text}");
    assert!(startup.enabled());
    startup.set(exe, false).expect("désactivé");
    assert!(!file.exists());
    assert!(!startup.enabled());
}

#[test]
fn le_dossier_de_config_declare_l_emporte() {
    let home = scratch("declare");
    let config = home.join("ailleurs");
    let startup = Startup { home: home.clone(), config_home: Some(config.clone()), data_home: None, system: vec![] };
    startup.set(Path::new("/opt/pacha"), true).unwrap();
    assert!(config.join("autostart/pacha.desktop").exists());
    assert!(!home.join(".config/autostart/pacha.desktop").exists());
    assert!(startup.enabled());
}

#[test]
fn le_chemin_est_echappe() {
    let home = scratch("echappe");
    let startup = startup(&home);
    startup.set(Path::new("/tmp/a b/$x\"c"), true).unwrap();
    let text = std::fs::read_to_string(startup.file().unwrap()).unwrap();
    assert!(text.contains(r#"Exec="/tmp/a b/\$x\"c""#), "{text}");
}

#[test]
fn cible_installee_si_presente() {
    let home = scratch("cible");
    let startup = startup(&home);
    assert_eq!(startup.installed_exe(), home.join(".local/share/pacha/pacha"));
    assert_ne!(startup.target(), startup.installed_exe(), "pas installé : le programme en cours");
    std::fs::create_dir_all(startup.installed_exe().parent().unwrap()).unwrap();
    std::fs::write(startup.installed_exe(), b"").unwrap();
    assert_eq!(startup.target(), startup.installed_exe());
}

#[test]
fn retirer_impossible_le_dit() {
    let home = scratch("impossible");
    let startup = startup(&home);
    // À la place de l'entrée, un dossier : on ne peut pas la retirer comme un fichier.
    std::fs::create_dir_all(startup.file().unwrap()).unwrap();
    let error = startup.set(Path::new("/opt/pacha"), false).unwrap_err();
    assert!(error.contains("pacha.desktop"), "{error}");
    // Déjà absente : rien à retirer, ce n'est pas une erreur.
    let empty = scratch("deja-absente");
    assert!(self::startup(&empty).set(Path::new("/opt/pacha"), false).is_ok());
}

/// Un faux paquet installé : son entrée de démarrage dans un faux `/etc/xdg`.
fn with_package(home: &Path) -> (Startup, PathBuf) {
    let system = home.join("etc-xdg");
    let entry = system.join("autostart/pacha.desktop");
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(&entry, "[Desktop Entry]\nType=Application\nName=Chat-meme\nExec=/usr/bin/pacha\n").unwrap();
    let startup = Startup { home: home.to_path_buf(), config_home: None, data_home: None, system: vec![home.join("vide"), system] };
    (startup, entry)
}

#[test]
fn l_entree_systeme_vaut_demarrage_par_defaut() {
    let home = scratch("systeme");
    let (startup, _) = with_package(&home);
    assert!(startup.enabled(), "le paquet lance le chat à l'ouverture de session");
    assert!(!startup.file().unwrap().exists(), "sans rien écrire chez soi");
}

#[test]
fn decocher_masque_l_entree_systeme_pour_soi() {
    let home = scratch("masque");
    let (startup, entry) = with_package(&home);
    startup.set(Path::new("/usr/bin/pacha"), false).expect("désactivé");
    let text = std::fs::read_to_string(startup.file().unwrap()).expect("une entrée personnelle la masque");
    assert!(text.contains("Hidden=true"), "{text}");
    assert!(!startup.enabled());
    assert!(entry.exists(), "l'entrée du paquet reste");
}

#[test]
fn recocher_retire_le_masque() {
    let home = scratch("recoche");
    let (startup, entry) = with_package(&home);
    startup.set(Path::new("/usr/bin/pacha"), false).unwrap();
    startup.set(Path::new("/usr/bin/pacha"), true).expect("réactivé");
    assert!(!startup.file().unwrap().exists(), "le masque est retiré");
    assert!(startup.enabled());
    assert!(entry.exists());
}

#[test]
fn une_entree_personnelle_desactivee_par_gnome_ne_lance_rien() {
    let home = scratch("gnome-off");
    let startup = startup(&home);
    startup.set(Path::new("/opt/pacha"), true).unwrap();
    let file = startup.file().unwrap();
    let text = std::fs::read_to_string(&file).unwrap().replace("X-GNOME-Autostart-enabled=true", "X-GNOME-Autostart-enabled=false");
    std::fs::write(&file, text).unwrap();
    assert!(!startup.enabled());
}
