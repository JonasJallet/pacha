use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::{self, ConnectionExt as _, NotifyMask};
use x11rb::rust_connection::RustConnection;

use super::stray::bring_back;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Monitor {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

#[derive(Debug, Clone)]
struct Crtc {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub output: Option<(u32, String)>,
}

fn lit(crtcs: Vec<Crtc>, primary: u32) -> Vec<Monitor> {
    let mut monitors: Vec<Monitor> = crtcs
        .into_iter()
        .filter(|crtc| crtc.width > 0 && crtc.height > 0)
        .filter_map(|crtc| {
            let (output, name) = crtc.output?;
            Some(Monitor {
                name,
                x: i32::from(crtc.x),
                y: i32::from(crtc.y),
                width: u32::from(crtc.width),
                height: u32::from(crtc.height),
                primary: output == primary,
            })
        })
        .collect();
    if !monitors.iter().any(|monitor| monitor.primary)
        && let Some(first) = monitors.first_mut()
    {
        first.primary = true;
    }
    monitors
}

pub(crate) struct Monitors {
    connection: RustConnection,
    root: u32,
    changed: Arc<AtomicBool>,
    moved: Arc<AtomicBool>,
}

impl Monitors {
    pub(crate) fn new(wake: impl Fn() + Send + 'static) -> Option<Monitors> {
        let (connection, root) = open()?;
        let (watch, watch_root) = open()?;
        watch
            .randr_select_input(
                watch_root,
                NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE | NotifyMask::OUTPUT_CHANGE,
            )
            .ok()?;
        watch.flush().ok()?;
        let changed = Arc::new(AtomicBool::new(false));
        let moved = Arc::new(AtomicBool::new(false));
        let (flag, stray) = (changed.clone(), moved.clone());
        std::thread::Builder::new()
            .name("screens".into())
            .spawn(move || {
                while watch.wait_for_event().is_ok() {
                    let lit = read(&watch, watch_root).unwrap_or_default();
                    if bring_back(&watch, watch_root, &lit) {
                        stray.store(true, Ordering::Release);
                    }
                    flag.store(true, Ordering::Release);
                    wake();
                }
            })
            .ok()?;
        Some(Monitors {
            connection,
            root,
            changed,
            moved,
        })
    }

    pub(crate) fn changed(&self) -> bool {
        self.changed.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn moved_a_window(&self) -> bool {
        self.moved.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn read(&self) -> Option<Vec<Monitor>> {
        read(&self.connection, self.root)
    }
}

fn read(connection: &RustConnection, root: u32) -> Option<Vec<Monitor>> {
    let resources = connection
        .randr_get_screen_resources_current(root)
        .ok()?
        .reply()
        .ok()?;
    let primary = connection
        .randr_get_output_primary(root)
        .ok()?
        .reply()
        .ok()?
        .output;
    let cookies: Vec<_> = resources
        .crtcs
        .iter()
        .filter_map(|&crtc| {
            connection
                .randr_get_crtc_info(crtc, resources.config_timestamp)
                .ok()
        })
        .collect();
    let mut crtcs = Vec::with_capacity(cookies.len());
    for cookie in cookies {
        let info = cookie.reply().ok()?;
        let output = match info.outputs.first() {
            Some(&output) => connection
                .randr_get_output_info(output, resources.config_timestamp)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply| (output, String::from_utf8_lossy(&reply.name).into_owned())),
            None => None,
        };
        crtcs.push(Crtc {
            x: info.x,
            y: info.y,
            width: info.width,
            height: info.height,
            output,
        });
    }
    Some(lit(crtcs, primary))
}

fn open() -> Option<(RustConnection, u32)> {
    let (connection, number) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(number)?.root;
    connection
        .extension_information(randr::X11_EXTENSION_NAME)
        .ok()??;
    let version = connection.randr_query_version(1, 5).ok()?.reply().ok()?;
    (version.major_version > 1 || version.minor_version >= 3).then_some((connection, root))
}

#[cfg(test)]
mod tests {
    use super::{Crtc, Monitor, lit};

    fn crtc(x: i16, width: u16, output: Option<(u32, &str)>) -> Crtc {
        Crtc {
            x,
            y: 0,
            width,
            height: if width == 0 { 0 } else { 1080 },
            output: output.map(|(id, name)| (id, name.to_string())),
        }
    }

    fn monitor(name: &str, x: i32, primary: bool) -> Monitor {
        Monitor {
            name: name.into(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            primary,
        }
    }

    #[test]
    fn a_screen_turned_off_is_not_counted() {
        let crtcs = vec![
            crtc(0, 1920, Some((61, "HDMI-1"))),
            crtc(0, 0, None),
            crtc(1920, 1920, Some((63, "DP-1"))),
        ];
        assert_eq!(
            lit(crtcs, 63),
            vec![monitor("HDMI-1", 0, false), monitor("DP-1", 1920, true)]
        );
    }

    #[test]
    fn a_crtc_without_output_is_not_a_screen() {
        assert_eq!(
            lit(
                vec![crtc(0, 1920, None), crtc(1920, 1920, Some((63, "eDP-1")))],
                63
            ),
            vec![monitor("eDP-1", 1920, true)]
        );
    }

    #[test]
    fn without_a_primary_output_the_first_one_is() {
        let crtcs = vec![
            crtc(0, 1920, Some((65, "eDP-1"))),
            crtc(1920, 1920, Some((61, "HDMI-1"))),
        ];
        assert_eq!(
            lit(crtcs, 63),
            vec![monitor("eDP-1", 0, true), monitor("HDMI-1", 1920, false)]
        );
    }
}
