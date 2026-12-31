use std::path::Path;

use serde_json::json;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK};
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux,
    EventMask, MapState, PropMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::bus::{Bus, Place};
use crate::rect::{Point, Rect};

const CLASS: &[u8] = b"\0pacha\0";
const BALL: i32 = 110;
const TOOLKIT: u32 = 1;
const ADD: u32 = 1;
const REMOVE: u32 = 0;

const SCREENSHOT: Place = Place {
    name: "org.gnome.Shell.Screenshot",
    path: "/org/gnome/Shell/Screenshot",
    interface: "org.gnome.Shell.Screenshot",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pane {
    pub(crate) window: Window,
    pub(crate) place: Rect,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown {
    pub(crate) cat: Option<Pane>,
    pub(crate) panel: Option<Pane>,
    pub(crate) ball: Option<Pane>,
    pub(crate) ball_in_front: bool,
}

pub(crate) struct Desktop {
    x: RustConnection,
    root: Window,
}

impl Desktop {
    pub(crate) fn open(display: &str) -> Desktop {
        let (x, screen) = RustConnection::connect(Some(display)).expect("the X display");
        let root = x.setup().roots[screen].root;
        Desktop { x, root }
    }

    fn atom(&self, name: &str) -> u32 {
        let asked = self.x.intern_atom(false, name.as_bytes()).unwrap();
        asked.reply().unwrap().atom
    }

    fn numbers(&self, window: Window, name: &str) -> Vec<u32> {
        let name = self.atom(name);
        let asked = self
            .x
            .get_property(false, window, name, AtomEnum::ANY, 0, 1024);
        let found = asked.unwrap().reply().ok();
        found
            .and_then(|found| Some(found.value32()?.collect()))
            .unwrap_or_default()
    }

    fn is_ours(&self, window: Window) -> bool {
        let class = AtomEnum::WM_CLASS;
        let asked = self
            .x
            .get_property(false, window, class, AtomEnum::ANY, 0, 64);
        let found = asked.unwrap().reply();
        found.is_ok_and(|found| found.value.ends_with(CLASS))
    }

    pub(crate) fn place(&self, window: Window) -> Option<Rect> {
        let size = self.x.get_geometry(window).unwrap();
        let corner = self.x.translate_coordinates(window, self.root, 0, 0);
        let state = self.x.get_window_attributes(window).unwrap().reply().ok()?;
        let (size, corner) = (size.reply().ok()?, corner.unwrap().reply().ok()?);
        (state.map_state == MapState::VIEWABLE).then(|| Rect {
            x: corner.dst_x.into(),
            y: corner.dst_y.into(),
            width: size.width.into(),
            height: size.height.into(),
        })
    }

    fn managed(&self) -> Vec<Window> {
        self.numbers(self.root, "_NET_CLIENT_LIST")
    }

    pub(crate) fn is_managed(&self, window: Window) -> bool {
        self.managed().contains(&window)
    }

    pub(crate) fn stacking(&self) -> Vec<Window> {
        let managed = self.managed();
        let asked = self.x.query_tree(self.root).unwrap();
        let all = asked.reply().unwrap().children.into_iter();
        all.filter(|window| managed.contains(window) || self.is_ours(*window))
            .collect()
    }

    pub(crate) fn panes(&self) -> Vec<Pane> {
        let ours = self.stacking().into_iter();
        ours.filter(|window| self.is_ours(*window))
            .filter_map(|window| {
                let place = self.place(window)?;
                Some(Pane { window, place })
            })
            .collect()
    }

    pub(crate) fn shown(&self) -> Shown {
        let all = self.panes();
        let is_ball = |pane: &&Pane| pane.place.width <= BALL;
        let ball = all.iter().rposition(|pane| is_ball(&pane));
        let others = || all.iter().filter(|pane| !is_ball(pane));
        let cat = others().max_by_key(|pane| pane.place.bottom());
        let bubble = others().find(|pane| Some(*pane) != cat);
        let rank = |wanted| all.iter().position(|pane| Some(pane) == wanted);
        Shown {
            ball_in_front: ball.is_none() || ball > rank(cat),
            cat: cat.copied(),
            panel: bubble.copied(),
            ball: ball.map(|ball| all[ball]),
        }
    }

    pub(crate) fn cat(&self) -> Option<Pane> {
        self.shown().cat
    }

    pub(crate) fn panel(&self) -> Option<Pane> {
        self.shown().panel
    }

    pub(crate) fn ball(&self) -> Option<Pane> {
        self.shown().ball
    }

    pub(crate) fn screens(&self) -> Vec<Rect> {
        let asked = self.x.randr_get_monitors(self.root, true).unwrap();
        let mut screens: Vec<Rect> = asked
            .reply()
            .unwrap()
            .monitors
            .iter()
            .map(|screen| Rect {
                x: screen.x.into(),
                y: screen.y.into(),
                width: screen.width.into(),
                height: screen.height.into(),
            })
            .collect();
        screens.sort_by_key(|screen| screen.x);
        screens
    }

    pub(crate) fn work_area(&self) -> Rect {
        let area = self.numbers(self.root, "_NET_WORKAREA");
        Rect {
            x: area[0] as i32,
            y: area[1] as i32,
            width: area[2] as i32,
            height: area[3] as i32,
        }
    }

    pub(crate) fn has(&self, window: Window, property: &str, value: &str) -> bool {
        let value = self.atom(value);
        self.numbers(window, property).contains(&value)
    }

    pub(crate) fn has_keyboard(&self, window: Window) -> bool {
        self.numbers(self.root, "_NET_ACTIVE_WINDOW") == [window]
    }

    pub(crate) fn receiver(&self, (x, y): Point) -> Option<Window> {
        let mut windows = self.stacking().into_iter().rev();
        windows.find(|window| {
            let Some(place) = self.place(*window) else {
                return false;
            };
            let asked = self.x.shape_get_rectangles(*window, SK::INPUT).unwrap();
            let Ok(shape) = asked.reply() else {
                return false;
            };
            shape.rectangles.iter().any(|part| {
                let part = Rect {
                    x: place.x + i32::from(part.x),
                    y: place.y + i32::from(part.y),
                    width: part.width.into(),
                    height: part.height.into(),
                };
                part.holds((x, y))
            })
        })
    }

    pub(crate) fn open_window(&self, title: &str, place: Rect) -> Window {
        let window = self.x.generate_id().unwrap();
        let look = CreateWindowAux::new()
            .background_pixel(0x00d8_dee6)
            .event_mask(EventMask::EXPOSURE);
        self.x
            .create_window(
                0,
                window,
                self.root,
                place.x as i16,
                place.y as i16,
                place.width as u16,
                place.height as u16,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &look,
            )
            .unwrap();
        let text = AtomEnum::STRING;
        let name = AtomEnum::WM_NAME;
        self.x
            .change_property8(PropMode::REPLACE, window, name, text, title.as_bytes())
            .unwrap();
        let hints = self.atom("_MOTIF_WM_HINTS");
        self.x
            .change_property32(PropMode::REPLACE, window, hints, hints, &[2, 0, 0, 0, 0])
            .unwrap();
        self.x.map_window(window).unwrap();
        self.x.sync().unwrap();
        window
    }

    pub(crate) fn put(&self, window: Window, place: Rect) {
        let look = ConfigureWindowAux::new()
            .x(place.x)
            .y(place.y)
            .width(place.width as u32)
            .height(place.height as u32);
        self.x.configure_window(window, &look).unwrap();
        self.x.sync().unwrap();
    }

    fn ask(&self, window: Window, what: &str, data: [u32; 5]) {
        let event = ClientMessageEvent::new(32, window, self.atom(what), data);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.x.send_event(false, self.root, mask, event).unwrap();
        self.x.sync().unwrap();
    }

    pub(crate) fn activate(&self, window: Window) {
        self.ask(window, "_NET_ACTIVE_WINDOW", [TOOLKIT + 1, 0, 0, 0, 0]);
    }

    pub(crate) fn fill_the_screen(&self, window: Window, on: bool) {
        let full = self.atom("_NET_WM_STATE_FULLSCREEN");
        let way = if on { ADD } else { REMOVE };
        self.ask(window, "_NET_WM_STATE", [way, full, 0, TOOLKIT, 0]);
    }

    pub(crate) fn close(&self, window: Window) {
        self.x.destroy_window(window).unwrap();
        self.x.sync().unwrap();
    }
}

pub(crate) fn shoot(bus: &mut Bus, area: Option<Rect>, file: &Path) {
    let file = file.to_str().unwrap();
    let shot = if let Some(Rect {
        x,
        y,
        width,
        height,
    }) = area
    {
        let values = json!([x, y, width, height, false, file]);
        bus.call(SCREENSHOT, "ScreenshotArea", "iiiibs", &values)
    } else {
        let values = json!([false, false, file]);
        bus.call(SCREENSHOT, "Screenshot", "bbs", &values)
    };
    assert_eq!(shot.unwrap()[0], true, "a picture of the desktop");
}
