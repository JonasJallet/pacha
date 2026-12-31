use x11rb::protocol::xproto::{AtomEnum, ConfigureWindowAux, ConnectionExt};
use x11rb::rust_connection::RustConnection;

use super::Monitor;

#[derive(Debug, Clone, Copy)]
struct Place {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

pub(super) fn bring_back(connection: &RustConnection, root: u32, monitors: &[Monitor]) -> bool {
    let mut moved = false;
    for window in ours(connection, root).unwrap_or_default() {
        let Some((x, y)) = place(connection, window).and_then(|place| nearest(place, monitors))
        else {
            continue;
        };
        let back = ConfigureWindowAux::new().x(x).y(y);
        let asked = connection.configure_window(window, &back);
        moved |= asked.is_ok_and(|asked| asked.check().is_ok());
    }
    moved
}

fn ours(connection: &RustConnection, root: u32) -> Option<Vec<u32>> {
    let asked = connection.intern_atom(true, b"_NET_WM_PID").ok()?;
    let pid = asked.reply().ok()?.atom;
    let all = connection.query_tree(root).ok()?.reply().ok()?.children;
    let is_ours = |window: &u32| {
        let asked = connection.get_property(false, *window, pid, AtomEnum::CARDINAL, 0, 1);
        let found = asked.ok().and_then(|asked| asked.reply().ok());
        found.and_then(|found| found.value32()?.next()) == Some(std::process::id())
    };
    Some(all.into_iter().filter(is_ours).collect())
}

fn place(connection: &RustConnection, window: u32) -> Option<Place> {
    let look = connection.get_window_attributes(window).ok()?;
    let place = connection.get_geometry(window).ok()?.reply().ok()?;
    look.reply().ok()?.override_redirect.then(|| Place {
        x: place.x.into(),
        y: place.y.into(),
        width: place.width.into(),
        height: place.height.into(),
    })
}

fn nearest(window: Place, monitors: &[Monitor]) -> Option<(i32, i32)> {
    let (width, height) = (window.width, window.height);
    let middle = (window.x + width / 2, window.y + height / 2);
    let is_on = |monitor: &Monitor| {
        let (right, bottom) = edges(monitor);
        (monitor.x..right).contains(&middle.0) && (monitor.y..bottom).contains(&middle.1)
    };
    if monitors.iter().any(is_on) {
        return None;
    }
    let inside = |monitor: &Monitor| {
        let (right, bottom) = edges(monitor);
        (
            window.x.min(right - width).max(monitor.x),
            window.y.min(bottom - height).max(monitor.y),
        )
    };
    monitors
        .iter()
        .map(inside)
        .min_by_key(|(x, y)| (window.x - x).abs() + (window.y - y).abs())
}

fn edges(monitor: &Monitor) -> (i32, i32) {
    (
        monitor.x + monitor.width as i32,
        monitor.y + monitor.height as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::{Monitor, Place, nearest};

    fn monitor(x: i32, width: u32, height: u32) -> Monitor {
        Monitor {
            name: format!("at {x}"),
            x,
            y: 0,
            width,
            height,
            primary: x == 0,
        }
    }

    fn cat(x: i32, y: i32) -> Place {
        Place {
            x,
            y,
            width: 222,
            height: 179,
        }
    }

    #[test]
    fn a_window_on_a_screen_stays_there() {
        let both = [monitor(0, 1280, 720), monitor(1280, 1024, 768)];
        assert_eq!(nearest(cat(2025, 589), &both), None);
        assert_eq!(nearest(cat(1169, 541), &both), None, "astride");
        assert_eq!(nearest(cat(-80, 541), &both), None, "past the edge");
    }

    #[test]
    fn a_window_whose_screen_is_gone_comes_to_the_nearest_one() {
        let first = [monitor(0, 1280, 720)];
        assert_eq!(nearest(cat(2025, 589), &first), Some((1058, 541)));
        let ends = [monitor(0, 1280, 720), monitor(2304, 1024, 768)];
        assert_eq!(nearest(cat(2025, 589), &ends), Some((2304, 589)));
    }

    #[test]
    fn a_window_larger_than_the_screen_starts_at_its_corner() {
        let wide = Place {
            x: 0,
            y: 0,
            width: 4480,
            height: 1081,
        };
        let left = [monitor(0, 1920, 1080)];
        assert_eq!(nearest(wide, &left), Some((0, 0)));
    }

    #[test]
    fn with_every_screen_off_nothing_moves() {
        assert_eq!(nearest(cat(2025, 589), &[]), None);
    }
}
