//! Les écrans, sous X11, lus à RandR par le chat lui-même, et un guet qui le réveille quand
//! ils changent.
//!
//! winit garde sa liste d'écrans en mémoire et ne la relit qu'à un seul des événements de
//! RandR (le changement de taille de l'écran X) : un écran désactivé y restait, et le chat
//! restait assis dessus, invisible (Jonas, 01/12/2026 : « je ne vois plus le chat alors que
//! l'application est lancée, suite à la désactivation du second écran »). Et un chat au
//! repos ne dessine rien : sans réveil, il ne l'aurait pas remarqué non plus.
//!
//! Les écrans sont comptés comme winit les compte (un par CRTC allumé, au nom de sa première
//! sortie) : les places retenues gardent leurs noms.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::{self, ConnectionExt as _, NotifyMask};
use x11rb::rust_connection::RustConnection;

/// Un écran allumé : le nom de sa sortie, sa place et sa taille en pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

/// Un CRTC tel que RandR le décrit, avec sa première sortie (numéro et nom), s'il en a une.
#[derive(Debug, Clone)]
pub struct Crtc {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub output: Option<(u32, String)>,
}

/// Les écrans allumés : un par CRTC qui a une taille et une sortie. Le principal est celui
/// dont la sortie est la sortie principale ; à défaut, le premier.
pub fn lit(crtcs: Vec<Crtc>, primary: u32) -> Vec<Monitor> {
    let mut monitors: Vec<Monitor> = crtcs
        .into_iter()
        .filter(|crtc| crtc.width > 0 && crtc.height > 0)
        .filter_map(|crtc| {
            let (output, name) = crtc.output?;
            Some(Monitor { name, x: crtc.x as i32, y: crtc.y as i32, width: crtc.width as u32, height: crtc.height as u32, primary: output == primary })
        })
        .collect();
    if !monitors.iter().any(|monitor| monitor.primary)
        && let Some(first) = monitors.first_mut()
    {
        first.primary = true;
    }
    monitors
}

/// La lecture des écrans, et le guet qui dit quand les relire.
pub struct Monitors {
    connection: RustConnection,
    root: u32,
    changed: Arc<AtomicBool>,
}

impl Monitors {
    /// Deux liaisons au serveur X : l'une pour lire les écrans ; l'autre, dans un fil à part,
    /// attend les événements de RandR (un écran allumé, éteint, déplacé, une résolution) et
    /// appelle `wake`. Rien si X ou RandR manquent.
    pub fn new(wake: impl Fn() + Send + 'static) -> Option<Monitors> {
        let (connection, root) = open()?;
        let (watch, watch_root) = open()?;
        watch
            .randr_select_input(watch_root, NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE | NotifyMask::OUTPUT_CHANGE)
            .ok()?;
        watch.flush().ok()?;
        let changed = Arc::new(AtomicBool::new(false));
        let flag = changed.clone();
        std::thread::Builder::new()
            .name("écrans".into())
            .spawn(move || {
                while watch.wait_for_event().is_ok() {
                    flag.store(true, Ordering::Release);
                    wake();
                }
            })
            .ok()?;
        Some(Monitors { connection, root, changed })
    }

    /// Vrai si les écrans ont changé depuis la dernière question (une fois par changement).
    pub fn changed(&self) -> bool {
        self.changed.swap(false, Ordering::AcqRel)
    }

    /// Les écrans allumés, à cet instant. Rien si X ne répond pas.
    pub fn read(&self) -> Option<Vec<Monitor>> {
        let connection = &self.connection;
        let resources = connection.randr_get_screen_resources_current(self.root).ok()?.reply().ok()?;
        let primary = connection.randr_get_output_primary(self.root).ok()?.reply().ok()?.output;
        // Toutes les questions d'abord, puis toutes les réponses : un seul aller-retour.
        let cookies: Vec<_> = resources
            .crtcs
            .iter()
            .filter_map(|&crtc| connection.randr_get_crtc_info(crtc, resources.config_timestamp).ok())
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
            crtcs.push(Crtc { x: info.x, y: info.y, width: info.width, height: info.height, output });
        }
        Some(lit(crtcs, primary))
    }
}

/// Une liaison au serveur X, RandR 1.3 au moins (les ressources « courantes »), et sa racine.
fn open() -> Option<(RustConnection, u32)> {
    let (connection, number) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(number)?.root;
    connection.extension_information(randr::X11_EXTENSION_NAME).ok()??;
    let version = connection.randr_query_version(1, 5).ok()?.reply().ok()?;
    (version.major_version > 1 || version.minor_version >= 3).then_some((connection, root))
}

#[cfg(test)]
mod tests {
    use super::{Crtc, Monitor, lit};

    fn crtc(x: i16, width: u16, output: Option<(u32, &str)>) -> Crtc {
        Crtc { x, y: 0, width, height: if width == 0 { 0 } else { 1080 }, output: output.map(|(id, name)| (id, name.to_string())) }
    }

    fn monitor(name: &str, x: i32, primary: bool) -> Monitor {
        Monitor { name: name.into(), x, y: 0, width: 1920, height: 1080, primary }
    }

    #[test]
    fn un_ecran_eteint_n_est_pas_compte() {
        // L'écran désactivé garde son CRTC, sans taille ni sortie.
        let crtcs = vec![crtc(0, 1920, Some((61, "HDMI-1"))), crtc(0, 0, None), crtc(1920, 1920, Some((63, "DP-1")))];
        assert_eq!(lit(crtcs, 63), vec![monitor("HDMI-1", 0, false), monitor("DP-1", 1920, true)]);
    }

    #[test]
    fn un_crtc_sans_sortie_n_est_pas_un_ecran() {
        assert_eq!(lit(vec![crtc(0, 1920, None), crtc(1920, 1920, Some((63, "eDP-1")))], 63), vec![monitor("eDP-1", 1920, true)]);
    }

    #[test]
    fn sans_sortie_principale_le_premier_l_est() {
        // Le principal vient d'être désactivé : il n'y en a plus d'annoncé.
        let crtcs = vec![crtc(0, 1920, Some((65, "eDP-1"))), crtc(1920, 1920, Some((61, "HDMI-1")))];
        assert_eq!(lit(crtcs, 63), vec![monitor("eDP-1", 0, true), monitor("HDMI-1", 1920, false)]);
    }
}
