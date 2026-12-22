#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a failed step fails the test"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use pacha_desk::setup::{Setup, is_ours};
use serde_json::Value;

static SERIAL: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct Home(pub(crate) PathBuf);

impl Home {
    pub(crate) fn new() -> Home {
        let folder = std::env::temp_dir().join(format!(
            "pacha-install-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(folder.join(".claude")).unwrap();
        Home(folder)
    }

    pub(crate) fn setup(&self) -> Setup {
        Setup {
            exe: PathBuf::from("/opt/my tools/pacha"),
            settings: self.0.join(".claude/settings.json"),
            config: self.0.join(".config/pacha"),
            windows: false,
        }
    }

    pub(crate) fn write(&self, content: &str) {
        std::fs::write(self.0.join(".claude/settings.json"), content).unwrap();
    }

    pub(crate) fn read(&self) -> Value {
        serde_json::from_str(
            &std::fs::read_to_string(self.0.join(".claude/settings.json")).unwrap(),
        )
        .unwrap()
    }

    pub(crate) fn backups(&self, label: &str) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(self.0.join(".claude"))
            .unwrap()
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(&format!("settings.json.{label}-"))
            })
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

pub(crate) const EXISTING: &str = r#"{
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
            "command": "notify-send done"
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
            "command": "echo tool"
          }
        ]
      }
    ]
  },
  "env": {
    "RÉSUMÉ": "résumé"
  }
}
"#;

pub(crate) fn ours(settings: &Value, event: &str) -> usize {
    settings["hooks"][event].as_array().map_or(0, |groups| {
        groups
            .iter()
            .flat_map(|group| group["hooks"].as_array().cloned().unwrap_or_default())
            .filter(is_ours)
            .count()
    })
}
