use x11rb::connection::Connection;
use x11rb::properties::WmHints;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask};

use super::Shaper;

const ADD: u32 = 1;
const APPLICATION: u32 = 1;

pub(super) struct Panel {
    window: u32,
    types: bool,
}

impl Shaper {
    pub(super) fn welcome(&mut self, window: u32) {
        let asked = self.connection.get_window_attributes(window).ok();
        let found = asked.and_then(|asked| asked.reply().ok());
        if found.is_none_or(|found| found.override_redirect) {
            return;
        }
        self.show_on_every_workspace(window);
        self.panel = Some(Panel {
            window,
            types: true,
        });
        self.let_the_panel_type(false);
    }

    pub(crate) fn let_the_panel_type(&mut self, types: bool) {
        let Some(window) = self
            .panel
            .as_ref()
            .filter(|panel| panel.types != types)
            .map(|panel| panel.window)
        else {
            return;
        };
        if self.take_the_keyboard(window, types).is_some() {
            self.panel = Some(Panel { window, types });
        }
    }

    fn take_the_keyboard(&self, window: u32, takes: bool) -> Option<()> {
        let known = WmHints::get(&self.connection, window).ok()?.reply().ok()?;
        let hints = WmHints {
            input: Some(takes),
            ..known.unwrap_or_default()
        };
        hints.set(&self.connection, window).ok()?.check().ok()
    }

    fn show_on_every_workspace(&self, window: u32) -> Option<()> {
        let root = self.connection.setup().roots.first()?.root;
        let atom = |name: &[u8]| {
            let asked = self.connection.intern_atom(false, name).ok()?;
            Some(asked.reply().ok()?.atom)
        };
        let state = atom(b"_NET_WM_STATE")?;
        let sticky = atom(b"_NET_WM_STATE_STICKY")?;
        let event = ClientMessageEvent::new(32, window, state, [ADD, sticky, 0, APPLICATION, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let sent = self.connection.send_event(false, root, mask, event).ok()?;
        sent.check().ok()
    }
}
