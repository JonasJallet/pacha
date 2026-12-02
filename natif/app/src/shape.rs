//! La forme d'entrée de la fenêtre du chat, sous X11 : seuls les points où le chat est
//! dessiné reçoivent la souris, le vide autour laisse passer les clics aux fenêtres de
//! dessous. (Ailleurs, la fenêtre entière reçoit la souris : zone morte connue.)
use pacha_lib::tiny_skia::Pixmap;
use x11rb::connection::Connection;
use x11rb::protocol::shape::{self, SK, SO};
use x11rb::protocol::xproto::{ClipOrdering, Rectangle};
use x11rb::rust_connection::RustConnection;

/// Hauteur des bandes qui approchent la silhouette, et marge autour, en points d'image.
const BAND: u32 = 6;
const MARGIN: i32 = 4;

pub struct Shaper {
    connection: RustConnection,
    /// La dernière forme envoyée : (x, y, largeur, hauteur) de chaque rectangle.
    last: Vec<(i16, i16, u16, u16)>,
}

impl Shaper {
    /// Ouvre sa propre liaison au serveur X ; rien si ce n'est pas possible, ou si
    /// PACHA_FORME=non le demande (au cas où un gestionnaire de fenêtres s'en accommode mal).
    pub fn new() -> Option<Shaper> {
        if std::env::var("PACHA_FORME").is_ok_and(|value| value == "non") {
            return None;
        }
        let (connection, _) = x11rb::connect(None).ok()?;
        Some(Shaper { connection, last: Vec::new() })
    }

    /// Donne à la fenêtre la forme du chat (plus des rectangles en plus, la pastille).
    pub fn apply(&mut self, window: u32, pixmap: &Pixmap, extra: &[Rectangle]) {
        let mut rectangles = silhouette(pixmap);
        rectangles.extend_from_slice(extra);
        let outline: Vec<(i16, i16, u16, u16)> = rectangles.iter().map(|r| (r.x, r.y, r.width, r.height)).collect();
        if rectangles.is_empty() || outline == self.last {
            return;
        }
        let sent = shape::rectangles(&self.connection, SO::SET, SK::INPUT, ClipOrdering::UNSORTED, window, 0, 0, &rectangles)
            .is_ok_and(|_| self.connection.flush().is_ok());
        if sent {
            self.last = outline;
        }
    }
}

impl Shaper {
    /// Les zones de travail que le gestionnaire de fenêtres annonce pour le bureau courant :
    /// d'abord une par écran (`_GTK_WORKAREAS_D<n>`, publiée par GNOME), puis celle de tous
    /// les écrans à la fois (`_NET_WORKAREA`). (x, y, largeur, hauteur) en pixels.
    pub fn work_areas(&self) -> Vec<(i32, i32, u32, u32)> {
        use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
        let Some(root) = self.connection.setup().roots.first().map(|screen| screen.root) else { return Vec::new() };
        let read = |name: &[u8], length: u32| -> Vec<u32> {
            let Some(atom) = self.connection.intern_atom(true, name).ok().and_then(|cookie| cookie.reply().ok()).map(|reply| reply.atom) else { return Vec::new() };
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
        let desktop = read(b"_NET_CURRENT_DESKTOP", 1).first().copied().unwrap_or(0);
        let quads = |values: &[u32]| -> Vec<(i32, i32, u32, u32)> {
            values.chunks_exact(4).filter(|quad| quad[2] > 0 && quad[3] > 0).map(|quad| (quad[0] as i32, quad[1] as i32, quad[2], quad[3])).collect()
        };
        let mut areas = quads(&read(format!("_GTK_WORKAREAS_D{desktop}").as_bytes(), 64));
        let global = read(b"_NET_WORKAREA", 4 * (desktop + 1));
        areas.extend(quads(global.get(4 * desktop as usize..).unwrap_or_default()).into_iter().take(1));
        areas
    }

    /// Ces rectangles de la fenêtre reçoivent la souris (x, y, largeur, hauteur en pixels) :
    /// pendant le jeu du laser, les zones utiles de tous les écrans, où le point rouge suit
    /// la souris ; le reste (barres du système, recoins sans écran) la laisse passer.
    pub fn cover(&mut self, window: u32, rects: &[(i16, i16, u16, u16)]) {
        let outline = rects.to_vec();
        if outline == self.last {
            return;
        }
        let parts: Vec<Rectangle> = rects.iter().map(|&(x, y, width, height)| Rectangle { x, y, width, height }).collect();
        let sent = shape::rectangles(&self.connection, SO::SET, SK::INPUT, ClipOrdering::UNSORTED, window, 0, 0, &parts)
            .is_ok_and(|_| self.connection.flush().is_ok());
        if sent {
            self.last = outline;
        }
    }
}

/// La silhouette en bandes horizontales : pour chaque bande, du premier au dernier point opaque.
fn silhouette(pixmap: &Pixmap) -> Vec<Rectangle> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let pixels = pixmap.pixels();
    let mut rectangles = Vec::new();
    let mut top = 0;
    while top < height {
        let bottom = (top + BAND).min(height);
        let (mut first, mut last) = (u32::MAX, 0);
        for y in top..bottom {
            let row = &pixels[(y * width) as usize..((y + 1) * width) as usize];
            if let Some(start) = row.iter().position(|pixel| pixel.alpha() > 24) {
                first = first.min(start as u32);
                let end = row.iter().rposition(|pixel| pixel.alpha() > 24).unwrap_or(start);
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
