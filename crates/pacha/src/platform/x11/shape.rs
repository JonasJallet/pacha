use pacha_puppet::tiny_skia::Pixmap;
use x11rb::connection::Connection;
use x11rb::protocol::shape::{self, SK, SO};
use x11rb::protocol::xproto::{ClipOrdering, Rectangle};
use x11rb::rust_connection::RustConnection;

use super::panel::Panel;

const BAND: u32 = 6;
const MARGIN: i32 = 4;

pub(crate) struct Shaper {
    pub(super) connection: RustConnection,
    pub(super) panel: Option<Panel>,
    last: Option<Sent>,
    dressed: Vec<u32>,
}

struct Sent {
    size: (u32, u32),
    outline: Vec<(i16, i16, u16, u16)>,
}

fn stale(last: Option<&Sent>, size: (u32, u32), outline: &[(i16, i16, u16, u16)]) -> bool {
    last.is_none_or(|sent| sent.size != size || sent.outline != outline)
}

impl Shaper {
    pub(crate) fn new() -> Option<Shaper> {
        if std::env::var("PACHA_SHAPE").is_ok_and(|value| value == "off") {
            return None;
        }
        let (connection, _) = x11rb::connect(None).ok()?;
        Some(Shaper {
            connection,
            panel: None,
            last: None,
            dressed: Vec::new(),
        })
    }

    pub(crate) fn apply(
        &mut self,
        window: u32,
        size: (u32, u32),
        pixmap: &Pixmap,
        extra: &[Rectangle],
    ) {
        let mut rectangles = silhouette(pixmap);
        rectangles.extend_from_slice(extra);
        let outline: Vec<(i16, i16, u16, u16)> = rectangles
            .iter()
            .map(|r| (r.x, r.y, r.width, r.height))
            .collect();
        if rectangles.is_empty() || !stale(self.last.as_ref(), size, &outline) {
            return;
        }
        let sent = shape::rectangles(
            &self.connection,
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &rectangles,
        )
        .is_ok_and(|_| self.connection.flush().is_ok());
        if sent {
            self.last = Some(Sent { size, outline });
        }
    }
}

impl Shaper {
    pub(crate) fn dress_new_windows(&mut self) -> Vec<u32> {
        use x11rb::protocol::xproto::{AtomEnum, ChangeWindowAttributesAux, ConnectionExt};
        let Some(root) = self
            .connection
            .setup()
            .roots
            .first()
            .map(|screen| screen.root)
        else {
            return Vec::new();
        };
        let Some(tree) = self
            .connection
            .query_tree(root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            return Vec::new();
        };
        let Some(pid_atom) = self
            .connection
            .intern_atom(true, b"_NET_WM_PID")
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.atom)
        else {
            return Vec::new();
        };
        self.dressed.retain(|id| tree.children.contains(id));
        let pid = std::process::id();
        let asked: Vec<_> = tree
            .children
            .iter()
            .filter(|id| !self.dressed.contains(id))
            .map(|&id| {
                (
                    id,
                    self.connection
                        .get_property(false, id, pid_atom, AtomEnum::CARDINAL, 0, 1),
                )
            })
            .collect();
        let ours: Vec<u32> = asked
            .into_iter()
            .filter_map(|(id, cookie)| {
                let reply = cookie.ok()?.reply().ok()?;
                (reply.value32()?.next()? == pid).then_some(id)
            })
            .collect();
        let mut done = Vec::new();
        for id in ours {
            self.welcome(id);
            let depth = self
                .connection
                .get_geometry(id)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|geometry| geometry.depth);
            if depth == Some(32)
                && let Ok(cookie) = self.connection.change_window_attributes(
                    id,
                    &ChangeWindowAttributesAux::new().background_pixel(0),
                )
            {
                cookie.ignore_error();
                done.push(id);
            }
            self.dressed.push(id);
        }
        if !done.is_empty() {
            let _ = self.connection.flush();
        }
        done
    }

    pub(crate) fn keep_in_front(&self, windows: &[u32], of: u32) {
        use x11rb::protocol::xproto::{AtomEnum, PropMode};
        use x11rb::wrapper::ConnectionExt;
        for &window in windows.iter().filter(|window| **window != of) {
            let (property, kind) = (AtomEnum::WM_TRANSIENT_FOR, AtomEnum::WINDOW);
            let mode = PropMode::REPLACE;
            let asked = self
                .connection
                .change_property32(mode, window, property, kind, &[of]);
            if let Ok(asked) = asked {
                asked.ignore_error();
            }
        }
        let _ = self.connection.flush();
    }

    pub(crate) fn work_areas(&self) -> Vec<(i32, i32, u32, u32)> {
        use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
        let Some(root) = self
            .connection
            .setup()
            .roots
            .first()
            .map(|screen| screen.root)
        else {
            return Vec::new();
        };
        let read = |name: &[u8], length: u32| -> Vec<u32> {
            let Some(atom) = self
                .connection
                .intern_atom(true, name)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply| reply.atom)
            else {
                return Vec::new();
            };
            if atom == 0 {
                return Vec::new();
            }
            self.connection
                .get_property(false, root, atom, AtomEnum::CARDINAL, 0, length)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .and_then(|reply| reply.value32().map(Iterator::collect))
                .unwrap_or_default()
        };
        let desktop = read(b"_NET_CURRENT_DESKTOP", 1)
            .first()
            .copied()
            .unwrap_or(0);
        let quads = |values: &[u32]| -> Vec<(i32, i32, u32, u32)> {
            values
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|quad| quad[2] > 0 && quad[3] > 0)
                .map(|quad| (quad[0] as i32, quad[1] as i32, quad[2], quad[3]))
                .collect()
        };
        let mut areas = quads(&read(format!("_GTK_WORKAREAS_D{desktop}").as_bytes(), 64));
        let global = read(b"_NET_WORKAREA", 4 * (desktop + 1));
        areas.extend(
            quads(global.get(4 * desktop as usize..).unwrap_or_default())
                .into_iter()
                .take(1),
        );
        areas
    }

    pub(crate) fn cover(&mut self, window: u32, size: (u32, u32), rects: &[(i16, i16, u16, u16)]) {
        if !stale(self.last.as_ref(), size, rects) {
            return;
        }
        let parts: Vec<Rectangle> = rects
            .iter()
            .map(|&(x, y, width, height)| Rectangle {
                x,
                y,
                width,
                height,
            })
            .collect();
        let sent = shape::rectangles(
            &self.connection,
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &parts,
        )
        .is_ok_and(|_| self.connection.flush().is_ok());
        if sent {
            self.last = Some(Sent {
                size,
                outline: rects.to_vec(),
            });
        }
    }
}

fn silhouette(pixmap: &Pixmap) -> Vec<Rectangle> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let pixels = pixmap.pixels();
    let mut rectangles = Vec::new();
    let mut top = 0;
    while top < height {
        let bottom = (top + BAND).min(height);
        let (mut first, mut last) = (u32::MAX, 0);
        for y in top..bottom {
            let Some(row) = pixels.get((y * width) as usize..((y + 1) * width) as usize) else {
                continue;
            };
            if let Some(start) = row.iter().position(|pixel| pixel.alpha() > 24) {
                first = first.min(start as u32);
                let end = row
                    .iter()
                    .rposition(|pixel| pixel.alpha() > 24)
                    .unwrap_or(start);
                last = last.max(end as u32);
            }
        }
        if first != u32::MAX {
            let x = (first as i32 - MARGIN).max(0);
            let right = (last as i32 + 1 + MARGIN).min(width as i32);
            rectangles.push(Rectangle {
                x: x as i16,
                y: (top as i32 - MARGIN).max(0) as i16,
                width: (right - x) as u16,
                height: ((bottom - top) as i32 + 2 * MARGIN) as u16,
            });
        }
        top = bottom;
    }
    rectangles
}

#[cfg(test)]
mod tests {
    use super::{Sent, stale};

    #[test]
    fn the_shape_is_sent_again_when_the_window_changes_size() {
        let cat = vec![(10, 20, 100, 6)];
        let last = Sent {
            size: (167, 173),
            outline: cat.clone(),
        };
        assert!(stale(None, (167, 173), &cat), "never sent");
        assert!(
            !stale(Some(&last), (167, 173), &cat),
            "the same, at the same size"
        );
        assert!(
            stale(Some(&last), (167, 173), &[(10, 20, 100, 8)]),
            "another shape"
        );
        let strip = vec![(0, 0, 1920, 1168)];
        let sent_small = Sent {
            size: (167, 173),
            outline: strip.clone(),
        };
        assert!(stale(Some(&sent_small), (1920, 1168), &strip));
    }
}
