//! Le lancement du chat à l'ouverture de session, à la façon de chaque système :
//! entrée de bureau (`~/.config/autostart`) sous Linux, agent (`~/Library/LaunchAgents`)
//! sous macOS, clé « Run » du registre sous Windows. Utilisé par `pacha install`
//! et par la page des réglages.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::desk::XDG;

const WINDOWS_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Sous Windows, un programme sans console qui en lance un autre lui ouvre une fenêtre
/// noire, le temps d'un éclair : on la lui refuse.
pub fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Où chercher et écrire : le dossier personnel, et les dossiers que l'environnement
/// déclare à la place des habituels (vides : non déclarés).
#[derive(Debug, Clone)]
pub struct Startup {
    pub home: PathBuf,
    pub config_home: Option<PathBuf>,
    pub data_home: Option<PathBuf>,
    /// Les dossiers de réglages du système (`XDG_CONFIG_DIRS`, `/etc/xdg` par défaut) :
    /// le paquet y pose l'entrée qui lance le chat pour tout le monde.
    pub system: Vec<PathBuf>,
}

impl Startup {
    pub fn from_env() -> Startup {
        let declared = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        Startup {
            home: std::env::home_dir().unwrap_or_else(|| PathBuf::from(".")),
            config_home: declared("XDG_CONFIG_HOME"),
            data_home: declared("XDG_DATA_HOME"),
            system: match declared("XDG_CONFIG_DIRS") {
                Some(list) => std::env::split_paths(&list).filter(|path| !path.as_os_str().is_empty()).collect(),
                None => vec![PathBuf::from("/etc/xdg")],
            },
        }
    }

    /// L'entrée de démarrage posée par le paquet, s'il y en a une (Linux seulement).
    pub fn system_entry(&self) -> Option<PathBuf> {
        if cfg!(any(windows, target_os = "macos")) {
            return None;
        }
        self.system.iter().map(|folder| folder.join("autostart").join("pacha.desktop")).find(|entry| entry.is_file())
    }

    /// Où le programme est rangé une fois installé : les réglages de Claude Code y renvoient.
    pub fn installed_exe(&self) -> PathBuf {
        if cfg!(windows) {
            let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| self.home.join("AppData").join("Local"));
            base.join("pacha").join("pacha.exe")
        } else {
            let base = self.data_home.clone().filter(|_| XDG);
            base.unwrap_or_else(|| self.home.join(".local").join("share")).join("pacha").join("pacha")
        }
    }

    /// Le programme à lancer : la copie installée si elle existe, sinon celui-ci.
    pub fn target(&self) -> PathBuf {
        let installed = self.installed_exe();
        if installed.is_file() {
            return installed;
        }
        std::env::current_exe().unwrap_or(installed)
    }

    /// Le fichier qui demande le lancement ; aucun sous Windows (registre).
    pub fn file(&self) -> Option<PathBuf> {
        if cfg!(windows) {
            None
        } else if cfg!(target_os = "macos") {
            Some(self.home.join("Library").join("LaunchAgents").join("local.pacha.plist"))
        } else {
            let base = self.config_home.clone().unwrap_or_else(|| self.home.join(".config"));
            Some(base.join("autostart").join("pacha.desktop"))
        }
    }

    /// L'entrée personnelle de démarrage sous l'ancien nom (`chat-meme.desktop`), sous
    /// Linux seulement : au passage à Pacha, le choix qu'elle porte est repris.
    pub fn old_file(&self) -> Option<PathBuf> {
        if cfg!(any(windows, target_os = "macos")) {
            return None;
        }
        let base = self.config_home.clone().unwrap_or_else(|| self.home.join(".config"));
        Some(base.join("autostart").join(format!("{}.desktop", crate::desk::OLD_NAME)))
    }

    /// Vrai si le système lancera le chat à l'ouverture de session.
    pub fn enabled(&self) -> bool {
        match self.file() {
            // Une entrée personnelle l'emporte sur celle du paquet, qui vaut en son absence.
            Some(file) => match std::fs::read_to_string(file) {
                Ok(text) => {
                    let off = text.lines().any(|line| matches!(line.trim(), "Hidden=true" | "X-GNOME-Autostart-enabled=false"));
                    !off && (text.contains("Exec=\"") || text.contains("<key>ProgramArguments</key>"))
                }
                Err(_) => self.system_entry().is_some(),
            },
            None => hidden(Command::new("reg").args(["query", WINDOWS_KEY, "/v", "Pacha"]))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success()),
        }
    }

    /// Lance (ou non) `exe` à l'ouverture de session. Rend ce qui a été fait, en une ligne.
    pub fn set(&self, exe: &Path, enable: bool) -> Result<String, String> {
        let Some(file) = self.file() else {
            let mut command = Command::new("reg");
            if enable {
                command.args(["add", WINDOWS_KEY, "/v", "Pacha", "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"]);
            } else {
                command.args(["delete", WINDOWS_KEY, "/v", "Pacha", "/f"]);
            }
            let status = hidden(&mut command).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|error| error.to_string())?;
            return match (enable, status.success()) {
                (true, true) => Ok("lancé à l'ouverture de session".into()),
                (true, false) => Err("le registre a refusé l'entrée de démarrage".into()),
                // « reg delete » échoue aussi quand l'entrée n'existait pas : c'est ce qu'on voulait.
                (false, _) => Ok("pas de lancement automatique".into()),
            };
        };
        let package = self.system_entry().is_some();
        if package && !enable {
            // Le paquet lance le chat pour tout le monde : une entrée personnelle le masque.
            return write(&file, "[Desktop Entry]\nType=Application\nName=Pacha\nHidden=true\nX-GNOME-Autostart-enabled=false\n")
                .map(|()| "pas de lancement automatique".into());
        }
        if !enable || package {
            // Sans paquet, désactiver ; avec, réactiver : dans les deux cas, plus d'entrée personnelle.
            return match std::fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("{} : {error}", file.display())),
                _ if enable => Ok("lancé à l'ouverture de session".into()),
                _ => Ok("pas de lancement automatique".into()),
            };
        }
        let content = if cfg!(target_os = "macos") {
            let path = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>local.pacha</string>\n  <key>ProgramArguments</key><array><string>{path}</string></array>\n  <key>RunAtLoad</key><true/>\n</dict>\n</plist>\n"
            )
        } else {
            // Dans une entrée de bureau, le chemin se met entre guillemets, ses caractères spéciaux protégés.
            let mut path = String::new();
            for character in exe.display().to_string().chars() {
                if matches!(character, '"' | '`' | '$' | '\\') {
                    path.push('\\');
                }
                path.push(character);
            }
            format!(
                "[Desktop Entry]\nType=Application\nName=Pacha\nComment=Le chat qui veille sur les sessions de Claude Code\nExec=\"{path}\"\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
            )
        };
        write(&file, &content)?;
        Ok(format!("lancé à l'ouverture de session ({})", file.display()))
    }
}

fn write(file: &Path, content: &str) -> Result<(), String> {
    let folder = file.parent().ok_or("dossier introuvable")?;
    std::fs::create_dir_all(folder).map_err(|error| format!("{} : {error}", folder.display()))?;
    std::fs::write(file, content).map_err(|error| format!("{} : {error}", file.display()))
}
