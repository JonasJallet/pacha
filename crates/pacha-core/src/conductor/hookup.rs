use super::Conductor;
use super::later::{ASK_HOOKUP_ERROR, ASK_HOOKUP_RESULT, HOOKUP_RESULT, Step};
use super::registry::claude_folder;
use crate::brain::Stage;
use crate::engine::Command;
use crate::host::{Hookup, Host, Wiring};
use crate::text::{one_line, truncate, visible};
use crate::time::Millis;
use serde_json::Value;

const REASON_MAX: usize = 200;
const ASKED: &str = "hookupAsked";

fn hooked(wiring: Wiring) -> Option<bool> {
    match wiring {
        Wiring::Hooked | Wiring::Outdated => Some(true),
        Wiring::Unhooked => Some(false),
        Wiring::Absent => None,
    }
}

impl<H: Host> Conductor<H> {
    fn claude_settings(&self) -> String {
        format!("{}/settings.json", claude_folder(&self.paths.registry))
    }

    pub(super) fn ask_hookup(&mut self) {
        if !self.host.has_setup() {
            return;
        }
        let settings = self.claude_settings();
        match self.host.setup_status(&settings) {
            Ok(wiring) => self.later.push(ASK_HOOKUP_RESULT, Step::Wiring(wiring)),
            Err(error) => self.later.push(ASK_HOOKUP_ERROR, Step::Failed(error)),
        }
    }

    pub(super) fn wiring_read(&mut self, stage: &mut Stage, wiring: Wiring, now: Millis) {
        if !self.alive {
            return;
        }
        self.hooked = hooked(wiring);
        self.outdated = wiring == Wiring::Outdated;
        stage.apply_prefs(self.view_prefs());
        if self.safe {
            return;
        }
        let asked = self.prefs.get(ASKED) == Some(&Value::Bool(true));
        let command = match wiring {
            Wiring::Outdated => Some(Command::HookupUpdate),
            Wiring::Unhooked if !asked => Some(Command::Hookup),
            Wiring::Hooked | Wiring::Unhooked | Wiring::Absent => None,
        };
        if let Some(command) = command
            && let Some(engine) = self.engine.as_mut()
        {
            engine.command(command, &[], now);
            self.pump(stage, now);
        }
    }

    pub(super) fn hookup(&mut self, now: Millis) {
        if !self.host.has_setup() || self.hooking {
            return;
        }
        self.hooking = true;
        self.set_preference(ASKED, Value::Bool(true), now);
        let settings = self.claude_settings();
        let result = self
            .host
            .hookup(&settings, &self.paths.config)
            .unwrap_or_else(|error| Hookup {
                ok: false,
                message: error.0,
            });
        self.later.push(HOOKUP_RESULT, Step::Hookup(result));
    }

    pub(super) fn hookup_answered(&mut self, stage: &mut Stage, result: &Hookup, now: Millis) {
        self.hooking = false;
        if !self.alive {
            return;
        }
        let reason = truncate(&one_line(&visible(&result.message)), REASON_MAX);
        let command = if result.ok {
            Command::HookupDone
        } else {
            Command::HookupFailed
        };
        if let Some(engine) = self.engine.as_mut() {
            engine.command(command, &[("reason", &reason)], now);
        }
        if result.ok {
            self.hooked = Some(true);
            self.outdated = false;
            stage.apply_prefs(self.view_prefs());
        }
        self.pump(stage, now);
    }

    pub(super) fn hookup_later(&mut self, now: Millis) {
        self.set_preference(ASKED, Value::Bool(true), now);
        if let Some(engine) = self.engine.as_mut() {
            engine.command(Command::HookupLater, &[], now);
        }
    }
}
