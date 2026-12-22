use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::paths::XDG;
use crate::setup;

const WINDOWS_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[derive(Debug, Clone)]
pub struct Startup {
    pub home: PathBuf,
    pub config_home: Option<PathBuf>,
    pub data_home: Option<PathBuf>,
    pub system: Vec<PathBuf>,
}

impl Startup {
    pub fn from_env() -> Startup {
        Startup::read(
            std::env::home_dir().unwrap_or_else(|| PathBuf::from(".")),
            |name| std::env::var_os(name),
        )
    }

    pub fn read(home: PathBuf, variable: impl Fn(&str) -> Option<OsString>) -> Startup {
        let declared = |name: &str| {
            variable(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let folder = |name: &str| declared(name).filter(|path| path.has_root());
        Startup {
            home,
            config_home: folder("XDG_CONFIG_HOME"),
            data_home: folder("XDG_DATA_HOME"),
            system: declared("XDG_CONFIG_DIRS")
                .map(|list| {
                    std::env::split_paths(&list)
                        .filter(|path| path.has_root())
                        .collect::<Vec<_>>()
                })
                .filter(|folders| !folders.is_empty())
                .unwrap_or_else(|| vec![PathBuf::from("/etc/xdg")]),
        }
    }

    pub fn system_entry(&self) -> Option<PathBuf> {
        if cfg!(any(windows, target_os = "macos")) {
            return None;
        }
        self.system
            .iter()
            .map(|folder| folder.join("autostart").join("pacha.desktop"))
            .find(|entry| entry.is_file())
    }

    pub fn installed_exe(&self) -> PathBuf {
        if cfg!(windows) {
            let base = std::env::var_os("LOCALAPPDATA")
                .map_or_else(|| self.home.join("AppData").join("Local"), PathBuf::from);
            base.join("pacha").join("pacha.exe")
        } else {
            let base = self.data_home.clone().filter(|_| XDG);
            base.unwrap_or_else(|| self.home.join(".local").join("share"))
                .join("pacha")
                .join("pacha")
        }
    }

    pub fn target(&self) -> PathBuf {
        let installed = self.installed_exe();
        if installed.is_file() {
            return installed;
        }
        setup::current().unwrap_or(installed)
    }

    pub fn file(&self) -> Option<PathBuf> {
        if cfg!(windows) {
            None
        } else if cfg!(target_os = "macos") {
            Some(
                self.home
                    .join("Library")
                    .join("LaunchAgents")
                    .join("local.pacha.plist"),
            )
        } else {
            let base = self
                .config_home
                .clone()
                .unwrap_or_else(|| self.home.join(".config"));
            Some(base.join("autostart").join("pacha.desktop"))
        }
    }

    pub fn enabled(&self) -> bool {
        match self.file() {
            Some(file) => match std::fs::read_to_string(file) {
                Ok(text) => {
                    let off = text.lines().any(|line| {
                        matches!(
                            line.trim(),
                            "Hidden=true" | "X-GNOME-Autostart-enabled=false"
                        )
                    });
                    !off && (text.contains("Exec=\"")
                        || text.contains("<key>ProgramArguments</key>"))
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

    pub fn set(&self, exe: &Path, enable: bool) -> Result<String, String> {
        let Some(file) = self.file() else {
            let mut command = Command::new("reg");
            if enable {
                command.args([
                    "add",
                    WINDOWS_KEY,
                    "/v",
                    "Pacha",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &format!("\"{}\"", exe.display()),
                    "/f",
                ]);
            } else {
                command.args(["delete", WINDOWS_KEY, "/v", "Pacha", "/f"]);
            }
            let status = hidden(&mut command)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|error| error.to_string())?;
            return match (enable, status.success()) {
                (true, true) => Ok("starts at login".into()),
                (true, false) => Err("the registry refused the startup entry".into()),
                (false, _) => Ok("does not start at login".into()),
            };
        };
        let package = self.system_entry().is_some();
        if package && !enable {
            return write(
                &file,
                "[Desktop Entry]\nType=Application\nName=Pacha\nHidden=true\n\
                 X-GNOME-Autostart-enabled=false\n",
            )
            .map(|()| "does not start at login".into());
        }
        if !enable || package {
            return match std::fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("{}: {error}", file.display()))
                }
                _ if enable => Ok("starts at login".into()),
                _ => Ok("does not start at login".into()),
            };
        }
        let content = if cfg!(target_os = "macos") {
            let path = exe
                .display()
                .to_string()
                .replace('&', "&amp;")
                .replace('<', "&lt;");
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
                 \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                 <plist version=\"1.0\">\n<dict>\n  \
                 <key>Label</key><string>local.pacha</string>\n  \
                 <key>ProgramArguments</key><array><string>{path}</string></array>\n  \
                 <key>RunAtLoad</key><true/>\n</dict>\n</plist>\n"
            )
        } else {
            let mut path = String::new();
            for character in exe.display().to_string().chars() {
                if matches!(character, '"' | '`' | '$' | '\\') {
                    path.push('\\');
                }
                if character == '%' {
                    path.push('%');
                }
                path.push(character);
            }
            format!(
                "[Desktop Entry]\nType=Application\nName=Pacha\n\
                 Comment=The cat that watches over your Claude Code sessions\n\
                 Exec=\"{path}\"\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
            )
        };
        write(&file, &content)?;
        Ok(format!("starts at login ({})", file.display()))
    }
}

fn write(file: &Path, content: &str) -> Result<(), String> {
    let folder = file.parent().ok_or("folder not found")?;
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    std::fs::write(file, content).map_err(|error| format!("{}: {error}", file.display()))
}
