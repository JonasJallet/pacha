//! La scène : la fenêtre du chat, posée au bord bas de l'écran, et le petit panneau
//! (bulle ou tableau des sessions) qui s'ouvre au-dessus de lui.
//!
//! La fenêtre ne décide de rien. À chaque réveil elle fait avancer le chat (`Cat::pump`),
//! applique ce qu'il veut montrer, joue les poses demandées, et lui rapporte les gestes
//! de Jonas. Quand rien ne bouge, elle dort : aucun minuteur régulier.
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pacha_lib::anim::Player;
use pacha_lib::builtin;
use pacha_lib::cat::Cat;
use pacha_lib::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};
use pacha_lib::desk::{LOCK, Paths};
use pacha_lib::paint::{BADGE_AT, Painter, Sprites, View, assemble, gaze, locate};
use pacha_lib::skin::{Ease, Model};
use pacha_lib::sound;
use pacha_lib::startup::Startup;
use pacha_lib::flags;
use pacha_lib::texts::{Texts, languages};
use pacha_lib::tiny_skia::{Color, Pixmap};

use crate::floor::{Area, Home, Terrain, floor_at, home_after, home_area, terrain};
use eframe::egui;
use serde_json::{Value, json};

use crate::veil::{After, Veil};
use crate::voice::Voice;

// Marges autour du dessin, en unités du dessin : la place d'un saut au-dessus, de la
// queue à droite quand il se couche, du liseré sous le sol.
const TOP: f32 = 70.0;
const RIGHT: f32 = 40.0;
const BELOW: f32 = 14.0;
/// Haut des oreilles du chat assis, dans le dessin : sert à lui donner sa hauteur à l'écran.
const EARS: f32 = 30.0;

/// Milieu du chat dans son dessin : il se retourne autour, et c'est lui qui court après le point.
const MIDDLE: f32 = 200.0;
/// Contre un bord (escalade) : côté de l'image carrée du chat, place du point d'appui
/// depuis le haut de l'image et depuis le bord, hauteur de ce point au-dessus de sa place
/// (le chat tourné dépasse d'autant sous son point d'appui), en unités du dessin.
const CLING_SIDE: f32 = 420.0;
/// Attraper le chat (demande de Jonas du 01/12/2026) : un appui sur lui devient une prise
/// après ce temps (secondes) ou ce déplacement (points) ; avant, c'est un clic.
const GRIP_SECONDS: f64 = 0.3;
const GRIP_DISTANCE: f32 = 6.0;
/// Lâché, il tombe avec cette accélération (points par seconde au carré).
const GRAVITY: f64 = 2500.0;
/// Suspendu, ses pattes pendent sous la ligne du sol : son image s'allonge d'autant (unités du dessin).
const HELD_EXTRA: f32 = 130.0;

/// Vrai si un appui commencé à `pressed_at`, et qui a bougé de `moved` points, devient une prise.
fn grip_after(pressed_at: f64, now: f64, moved: f32) -> bool {
    now - pressed_at >= GRIP_SECONDS - 1e-9 || moved >= GRIP_DISTANCE
}

/// La chute du chat lâché en `from` (milieu, hauteur) jusqu'au sol `ground`, en accélérant.
/// Lâché plus bas que ce sol (un recoin sans écran), il y est posé aussitôt.
fn fall(from: (f32, f32), ground: f32, start: f64) -> Motion {
    let height = from.1 - ground;
    if height <= 0.5 {
        return Motion { from: (from.0, ground), to: (from.0, ground), peak: 0.0, start, seconds: 0.0, fall: false };
    }
    Motion { from, to: (from.0, ground), peak: 0.0, start, seconds: (2.0 * f64::from(height) / GRAVITY).sqrt(), fall: true }
}
const CLING_UP: f32 = 160.0;
const CLING_PAD: f32 = 6.0;
/// Tourné contre le mur, la tête est à 140 unités au-dessus du point d'appui et la queue
/// à 200 en dessous. La hauteur que vise le noyau est celle de ses pattes de devant, un peu
/// sous la tête : le point d'appui est 80 unités plus bas ; jamais à moins de 220 du sol,
/// pour que la queue n'y entre pas.
const CLING_HEAD: f32 = 80.0;
const CLING_LIFT: f32 = 220.0;

/// La hauteur du point d'appui du chat accroché au mur, en points au-dessus du sol, pour
/// une hauteur `y` du noyau (en points) à l'échelle `scale`.
fn cling_support(y: f32, scale: f32) -> f32 {
    (y - CLING_HEAD * scale).max(CLING_LIFT * scale)
}
/// Au plus un envoi de la place du point rouge au cerveau par dixième de seconde.
const POINTER_GAP: f64 = 0.09;

const PANEL_WIDTH: f32 = 300.0;
const TAIL: f32 = 12.0;
const LASER: egui::Color32 = egui::Color32::from_rgb(0xff, 0x2d, 0x2d);
const INK: egui::Color32 = egui::Color32::from_rgb(0x4a, 0x3a, 0x3f);
const PAPER: egui::Color32 = egui::Color32::from_rgb(0xfe, 0xfa, 0xf6);
const MUTED: egui::Color32 = egui::Color32::from_rgb(0x7d, 0x6c, 0x70);
const URGENT: egui::Color32 = egui::Color32::from_rgb(0xe0, 0x55, 0x4f);
const INFO: egui::Color32 = egui::Color32::from_rgb(0x3b, 0x82, 0xc4);
const CALM: egui::Color32 = egui::Color32::from_rgb(0x5a, 0xa8, 0x72);
/// « Quitter » : framboise sur rose pâle, à part des autres boutons sans crier.
const QUIT: egui::Color32 = egui::Color32::from_rgb(0xb4, 0x37, 0x4a);
const QUIT_FILL: egui::Color32 = egui::Color32::from_rgb(0xfb, 0xe8, 0xea);
/// La pastille « Branché sur Claude Code » : vert profond sur vert d'eau, et son voyant.
const WIRED: egui::Color32 = egui::Color32::from_rgb(0x2f, 0x7a, 0x4b);
const WIRED_FILL: egui::Color32 = egui::Color32::from_rgb(0xe4, 0xf3, 0xe8);

/// Pendant le jeu, les yeux suivent le point rouge : de combien ils peuvent glisser, de côté
/// et en hauteur (unités du dessin).
const GAZE_REACH: (f32, f32) = (11.0, 7.0);

/// Écrit une ligne sur la sortie d'erreur. Jamais `eprintln!` : il arrête le programme
/// quand cette sortie est fermée (terminal quitté après un lancement en arrière-plan).
fn note(text: &str) {
    let _ = writeln!(std::io::stderr(), "[pacha] {text}");
}

/// Ce qui règle l'allure du chat à l'écran, tiré des réglages.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// Hauteur du chat assis, en points.
    height: f32,
    margin_right: f32,
    margin_bottom: f32,
}

impl Look {
    fn from(settings: &Value) -> Look {
        let number = |key: &str, default: f32| settings.get(key).and_then(Value::as_f64).map_or(default, |value| value as f32);
        Look {
            height: number("height", 130.0).clamp(80.0, 600.0),
            margin_right: number("marginRight", 48.0).max(0.0),
            margin_bottom: number("marginBottom", 0.0).max(0.0),
        }
    }

    /// Points d'écran par unité du dessin.
    fn scale(&self, model: &Model) -> f32 {
        self.height / (model.ground - EARS)
    }

    fn window(&self, model: &Model) -> egui::Vec2 {
        let scale = self.scale(model);
        egui::vec2(((model.canvas.0 + RIGHT) * scale).round(), ((model.ground + BELOW + TOP) * scale).round())
    }
}

/// La partie utile de l'écran où le chat se tient, en points : bord gauche et largeur.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Screen {
    /// La zone utile de l'écran (l'écran moins les barres du système), en points.
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

/// Ce que les barres du système prennent sur chaque bord de l'écran, en pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Insets {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// La zone utile d'un écran (origine et taille en pixels), à l'échelle `scale`.
fn work_screen(origin: (i32, i32), area: (u32, u32), insets: Insets, scale: f64) -> Screen {
    let points = |pixels: i32| (pixels as f64 / scale) as f32;
    Screen {
        left: points(origin.0 + insets.left),
        top: points(origin.1 + insets.top),
        width: points((area.0 as i32 - insets.left - insets.right).max(1)),
        height: points((area.1 as i32 - insets.top - insets.bottom).max(1)),
    }
}

/// Un déplacement du chat pendant le jeu : de `from` à `to` (son milieu, et sa hauteur
/// au-dessus du sol, en points), en `seconds` secondes à partir de `start`, avec un saut
/// de `peak` points au-dessus du plus haut des deux bouts. La même courbe que le metteur
/// en scène (core/director.js, `_height`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Motion {
    from: (f32, f32),
    to: (f32, f32),
    peak: f32,
    start: f64,
    seconds: f64,
    /// Une chute : la hauteur baisse en accélérant (le carré du temps), sans arc.
    fall: bool,
}

impl Motion {
    fn still(at: (f32, f32)) -> Motion {
        Motion { from: at, to: at, peak: 0.0, start: 0.0, seconds: 0.0, fall: false }
    }

    fn at(&self, at: f64) -> (f32, f32) {
        if self.seconds <= 0.0 || at >= self.start + self.seconds {
            return self.to;
        }
        if at <= self.start {
            return self.from;
        }
        let t = ((at - self.start) / self.seconds) as f32;
        let x = self.from.0 + (self.to.0 - self.from.0) * t;
        if self.fall {
            return (x, self.from.1 - (self.from.1 - self.to.1) * t * t);
        }
        let lift = self.from.1.max(self.to.1) + self.peak - (self.from.1 + self.to.1) / 2.0;
        let y = self.from.1 + (self.to.1 - self.from.1) * t + if self.peak > 0.0 { 4.0 * lift * t * (1.0 - t) } else { 0.0 };
        (x, y)
    }

    fn gliding(&self, at: f64) -> bool {
        at < self.start + self.seconds
    }
}

/// Une partie de laser. La fenêtre du chat couvre tous les écrans (la boîte qui les
/// englobe) : le point rouge y suit la souris, le chat lui court après.
struct Game {
    /// Le terrain : la boîte des zones utiles, le bas le plus bas, le sol en marches.
    terrain: Terrain,
    /// Les écrans au début de la partie : s'ils changent, elle se range.
    areas: Vec<Area>,
    /// Où le chat se tenait au début de la partie (son milieu, comme `from` et `to`).
    origin: f32,
    /// Le déplacement en cours du chat : son milieu (en points depuis le bord gauche du
    /// terrain) et sa hauteur au-dessus du sol le plus bas.
    motion: Motion,
    /// Accroché à un bord pendant l'escalade : à droite (vrai) ou à gauche.
    wall: Option<bool>,
    /// Vrai : il regarde à droite.
    right: bool,
    /// Le point rouge, dans la fenêtre.
    dot: Option<egui::Pos2>,
    /// Dernier envoi de la place du point au cerveau, et ce qui reste à lui envoyer.
    sent: f64,
    unsent: Option<Option<(f32, f32)>>,
    /// La partie est finie : la fenêtre n'a pas encore repris sa taille.
    over: bool,
    /// Pas une partie, un transport : le chat est porté par la main de Jonas, à cet écart
    /// (milieu, hauteur) du pointeur ; puis il tombe, lâché.
    carried: Option<(f32, f32)>,
    falling: bool,
    /// La main qui le porte, en points d'écran : mise à jour seulement quand la souris bouge
    /// (la fenêtre qui s'agrandit sous une main immobile ne la déplace pas).
    hand: egui::Pos2,
    /// La partie a été arrêtée faute de bande de jeu ; on attend que le cerveau la range.
    abandoned: bool,
}

/// Une partie en cours dont la fenêtre, voile levé, n'est pas la bande de jeu : elle couvre
/// les écrans et prend les clics, sans point rouge ni chat qui court (Jonas, 01/12/2026 :
/// « tout est figé et pas de laser »). Elle doit s'arrêter.
fn stalled(playing: bool, wide: bool, veiled: bool) -> bool {
    playing && !wide && !veiled
}

impl Game {
    /// Vrai si une fenêtre de cette taille (en points) est la fenêtre de jeu de cette partie.
    fn fills(&self, width: f32, height: f32) -> bool {
        (width - self.terrain.width).abs() < 8.0 && (height - self.terrain.height).abs() < 8.0
    }

    fn x(&self, at: f64) -> f32 {
        self.motion.at(at).0
    }

    fn gliding(&self, at: f64) -> bool {
        self.motion.gliding(at)
    }
}

/// La bulle montrée, telle que le moteur la donne.
#[derive(Debug, Clone)]
struct Bubble {
    id: i64,
    session: Option<String>,
    lines: Vec<String>,
    actions: bool,
    urgent: bool,
    /// Les réponses à une question : libellé du bouton, et l'action rendue au cerveau.
    choices: Vec<(String, Value)>,
}

/// Les réponses d'une bulle qui pose une question ; ce qui a une forme inattendue est laissé.
fn choices(data: &Value) -> Vec<(String, Value)> {
    data["choices"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|choice| Some((choice["label"].as_str()?.to_string(), choice.get("action").filter(|action| action.is_object())?.clone())))
                .collect()
        })
        .unwrap_or_default()
}

/// Reconnaît une caresse : le pointeur qui va et vient sur le chat.
#[derive(Default)]
struct Rub {
    last_x: Option<f32>,
    direction: f32,
    turns: u32,
    travel: f32,
    since: f64,
    last_pet: f64,
}

impl Rub {
    /// Rend vrai quand le va-et-vient vaut une caresse.
    fn track(&mut self, x: Option<f32>, at: f64) -> bool {
        let Some(x) = x else {
            self.last_x = None;
            self.turns = 0;
            self.travel = 0.0;
            return false;
        };
        if at - self.since > 1.5 {
            self.since = at;
            self.turns = 0;
            self.travel = 0.0;
        }
        if let Some(last) = self.last_x {
            let step = x - last;
            if step.abs() > 0.5 {
                if self.direction != 0.0 && step.signum() != self.direction {
                    self.turns += 1;
                }
                self.direction = step.signum();
                self.travel += step.abs();
            }
        }
        self.last_x = Some(x);
        if self.turns >= 3 && self.travel >= 50.0 && at - self.last_pet > 0.4 {
            self.last_pet = at;
            self.turns = 1;
            self.travel = 0.0;
            self.since = at;
            return true;
        }
        false
    }
}

pub fn run(paths: Paths, version: &'static str, carried: &[String]) -> Result<(), String> {
    for line in carried {
        note(&format!("passage de chat-meme à Pacha : {line}"));
    }
    // À l'arrêt : inutile d'ouvrir une fenêtre pour la refermer aussitôt (à chaque
    // ouverture de session, si le chat est lancé automatiquement).
    if paths.config.join("stop").exists() {
        note("à l'arrêt : « pacha start » pour le relancer");
        return Ok(());
    }
    // Un seul chat à la fois : le verrou tient tant que le programme vit. Il est rangé
    // à côté du témoin de démarrage, pas dans le dossier d'exécution : c'est l'absence
    // de ce dossier-là qui dit au chat qu'il démarre pour la première fois.
    std::fs::create_dir_all(&paths.state).map_err(|error| format!("{} : {error}", paths.state.display()))?;
    let lock = std::fs::File::create(paths.state.join(LOCK)).map_err(|error| error.to_string())?;
    // Une commande qui regarde au même instant si le chat tourne (« pacha etat », le
    // script d'événement) tient le verrou une fraction de seconde : on insiste un peu
    // avant de conclure qu'un autre chat est là.
    let mut held = lock.try_lock().is_ok();
    for _ in 0..10 {
        if held {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
        held = lock.try_lock().is_ok();
    }
    if !held {
        return Err("le chat tourne déjà (un seul à la fois)".into());
    }
    // Le passage de l'ancien nom (voir passage.rs) : l'ancien chat encore en marche s'arrête,
    // et Claude Code est rebranché sur ce programme s'il appelait encore l'ancien.
    let old = Paths::locate_named(&std::env::home_dir().unwrap_or_default(), |name| std::env::var(name).ok(), pacha_lib::desk::XDG, pacha_lib::desk::OLD_NAME);
    if pacha_lib::passage::stop_old(&old) {
        note("passage : l'ancien chat (chat-meme) tournait encore, il est prié de s'arrêter");
    }
    if let Ok(current) = std::env::current_exe() {
        match pacha_lib::passage::rewire(&current, &Startup::from_env().installed_exe(), &paths.claude().join("settings.json"), &paths.config) {
            Ok(true) => note("passage : Claude Code rebranché sur ce programme"),
            Ok(false) => {}
            Err(error) => note(&format!("passage : rebranchement sur Claude Code impossible ({error})")),
        }
    }

    let model = Arc::new(Model::parse(builtin::RIG, builtin::MOVES)?);
    let look = Look::from(&Value::Null);
    let coats = Coats::parse(builtin::COATS)?;
    // Le lecteur d'un essai passe avant celui du système.
    let reader = sound::pick(std::env::var_os("PACHA_SOUND_PLAYER").map(std::path::PathBuf::from), sound::on_path);
    let voice = Voice::new(paths.state.join("sons"), reader);
    let options = eframe::NativeOptions {
        viewport: overlay("Pacha").with_inner_size(look.window(&model)),
        renderer: eframe::Renderer::Glow,
        event_loop_builder: Some(Box::new(|builder| {
            // Sous Linux, toujours X11 (XWayland dans une session Wayland) : c'est là
            // qu'une fenêtre peut choisir sa place et rester au-dessus des autres.
            #[cfg(all(unix, not(target_os = "macos")))]
            if std::env::var_os("DISPLAY").is_some() && std::env::var_os("PACHA_WAYLAND").is_none() {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            }
            // Sous macOS, ni icône dans le Dock ni barre de menus, et le chat ne prend pas
            // la main à l'application de Jonas en démarrant.
            #[cfg(target_os = "macos")]
            {
                use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
                builder.with_activation_policy(ActivationPolicy::Accessory);
                builder.with_default_menu(false);
                builder.with_activate_ignoring_other_apps(false);
            }
            let _ = builder;
        })),
        ..Default::default()
    };
    eframe::run_native(
        "pacha",
        options,
        Box::new(move |creation| {
            creation.egui_ctx.set_visuals(egui::Visuals::light());
            // Le japonais (interface, titres de session) : une police du système en secours.
            let japanese = crate::fonts::install(&creation.egui_ctx);
            if std::env::var_os("PACHA_TRACE").is_some() {
                note(&format!("police japonaise : {}", japanese.map_or("aucune".into(), |path| path.display().to_string())));
            }
            let waker = creation.egui_ctx.clone();
            let cat = Cat::new(move || waker.request_repaint())?;
            cat.start(&paths, version)?;
            let painter = Painter::new(builtin::ART, &model)?;
            Ok(Box::new(Stage {
                _lock: lock,
                version,
                cat,
                player: Player::new(model.clone()),
                model,
                painter,
                coats,
                prefs: Prefs::default(),
                texts: Texts::new("en"),
                flag_textures: Vec::new(),
                mascot: None,
                voice,
                page: false,
                startup: Startup::from_env(),
                startup_on: false,
                startup_note: None,
                volume_draft: None,
                noted: Vec::new(),
                panel_deadline: None,
                bubble_hover: false,
                wakes: 0,
                wakes_since: 0.0,
                drawn: (0, Duration::ZERO),
                framed: (0, Duration::ZERO),
                area_reads: 0,
                work_cache: None,
                asked: [0; 3],
                look,
                pixmap: None,
                sprites: None,
                layer_textures: Vec::new(),
                dirty: true,
                was_moving: false,
                epoch: Instant::now(),
                #[cfg(all(unix, not(target_os = "macos")))]
                shape_at: 0.0,
                rendered: None,
                drawn_at: f64::NEG_INFINITY,
                safe: false,
                placed_for: None,
                anchor: None,
                screen: None,
                screen_name: None,
                areas: Vec::new(),
                home: None,
                game: None,
                offered: None,
                play_wanted: false,
                state: Value::Null,
                bubble: None,
                menu: false,
                panel_height: 120.0,
                over: false,
                hand: false,
                rub: Rub::default(),
                badge_noted: None,
                pressed: None,
                quit: false,
                trace: std::env::var_os("PACHA_TRACE").is_some(),
                #[cfg(all(unix, not(target_os = "macos")))]
                shaper: crate::shape::Shaper::new(),
                // Seulement si la fenêtre est sous X11 (voir `event_loop_builder`).
                #[cfg(all(unix, not(target_os = "macos")))]
                monitors: {
                    let waker = creation.egui_ctx.clone();
                    (std::env::var_os("DISPLAY").is_some() && std::env::var_os("PACHA_WAYLAND").is_none())
                        .then(|| crate::monitors::Monitors::new(move || waker.request_repaint()))
                        .flatten()
                },
                #[cfg(all(unix, not(target_os = "macos")))]
                monitor_list: None,
                shaped: false,
                was_wide: false,
                veil: None,
                placed_at: None,
            }))
        }),
    )
    .map_err(|error| error.to_string())
}

/// Une fenêtre de surimpression : transparente, sans bord, au-dessus des autres, sans
/// entrée dans la barre des tâches, et qui ne prend pas la main en apparaissant.
fn overlay(title: &str) -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id("pacha")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(false)
        .with_has_shadow(false)
        .with_always_on_top()
        // Sous X11, le genre « dock » : devant les fenêtres ordinaires, jamais le
        // clavier, et derrière une fenêtre en plein écran.
        .with_window_type(egui::X11WindowType::Dock);
    // Sous Windows, « réduire toutes les fenêtres » (Win+M) n'emporte pas le chat.
    if cfg!(windows) { builder.with_minimize_button(false).with_maximize_button(false) } else { builder }
}

/// Ce que le système garde pour lui au bord droit et au bord bas de l'écran principal,
/// en pixels : la barre des tâches de Windows, le Dock de macOS. Le chat se pose contre,
/// pas derrière. Ailleurs : rien (la marge du bas se règle, `marginBottom`).
#[allow(unused_variables)]
#[allow(unused_variables)]
fn reserved(origin: (i32, i32), area: (u32, u32), scale: f64, announced: &[(i32, i32, u32, u32)]) -> Insets {
    let (right, bottom) = (origin.0 + area.0 as i32, origin.1 + area.1 as i32);
    // Une zone de travail (x, y, largeur, hauteur) n'est prise que si elle tient dans l'écran
    // où le chat se pose (elle peut être celle d'un autre écran, ou de tous à la fois).
    let inside = |(x, y, width, height): (i32, i32, i32, i32)| {
        (width > 0 && height > 0 && x >= origin.0 && y >= origin.1 && x + width <= right && y + height <= bottom)
            .then(|| Insets { left: x - origin.0, top: y - origin.1, right: right - (x + width), bottom: bottom - (y + height) })
    };
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
        let mut work = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY : l'appel remplit le rectangle qu'on lui prête, et rien d'autre.
        let known = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } != 0;
        if let Some(insets) = known.then(|| inside((work.left, work.top, work.right - work.left, work.bottom - work.top))).flatten() {
            return insets;
        }
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSScreen;
        use objc2_foundation::MainThreadMarker;
        // Le premier écran de la liste est l'écran principal, celui de la barre de menus.
        if let Some(screen) = MainThreadMarker::new().and_then(|main| NSScreen::screens(main).iter().next().map(|screen| (screen.frame(), screen.visibleFrame()))) {
            let (frame, visible) = screen;
            // Chez Apple l'origine est en bas à gauche, en points.
            let pixels = |points: f64| (points.max(0.0) * scale).round() as i32;
            return Insets {
                left: pixels(visible.origin.x - frame.origin.x),
                top: pixels((frame.origin.y + frame.size.height) - (visible.origin.y + visible.size.height)),
                right: pixels((frame.origin.x + frame.size.width) - (visible.origin.x + visible.size.width)),
                bottom: pixels(visible.origin.y - frame.origin.y),
            };
        }
    }
    // Sous X11 : la zone de travail de cet écran parmi celles qu'annonce le gestionnaire de
    // fenêtres ; sinon, celle de tous les écrans, coupée à celui-ci.
    let clipped = |(x, y, width, height): (i32, i32, i32, i32)| {
        (x < right && y < bottom && x + width > origin.0 && y + height > origin.1).then(|| Insets {
            left: (x - origin.0).max(0),
            top: (y - origin.1).max(0),
            right: (right - (x + width)).max(0),
            bottom: (bottom - (y + height)).max(0),
        })
    };
    let rect = |&(x, y, width, height): &(i32, i32, u32, u32)| (x, y, width as i32, height as i32);
    announced
        .iter()
        .find_map(|quad| inside(rect(quad)))
        .or_else(|| announced.last().and_then(|quad| clipped(rect(quad))))
        .unwrap_or_default()
}

/// Réglages de la fenêtre que seul le système sait prendre, une fois qu'elle existe.
#[allow(unused_variables)]
fn settle(window: &winit::window::Window) {
    // Sous Windows : pas de cadre d'ombre autour du vide, pas d'entrée dans la barre des tâches.
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(false);
        window.set_skip_taskbar(true);
    }
    // Sous macOS : le chat est sur tous les bureaux (Spaces), pas seulement celui où il est né.
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSView, NSWindowCollectionBehavior};
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::AppKit(handle)) = window.window_handle().map(|handle| handle.as_raw()) {
            // SAFETY : la poignée désigne la vue de cette fenêtre, vivante tant que `window`
            // l'est ; on est sur le fil principal, celui de la fenêtre.
            let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
            if let Some(native) = view.window() {
                let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary;
                // SAFETY : simple réglage d'une fenêtre existante.
                unsafe { native.setCollectionBehavior(everywhere) };
            }
        }
    }
}

struct Stage {
    _lock: std::fs::File,
    /// La version du programme, montrée en bas de la page des réglages.
    version: &'static str,
    cat: Cat,
    model: Arc<Model>,
    painter: Painter,
    player: Player,
    /// Les pelages, et le pelage, le motif et les sons choisis.
    coats: Coats,
    prefs: Prefs,
    /// Les libellés de la fenêtre, dans la langue du chat (celle que dit le cerveau).
    texts: Texts,
    /// Les drapeaux des langues pour la page des réglages, peints à la première ouverture.
    flag_textures: Vec<(&'static str, String, egui::TextureHandle)>,
    /// Le personnage de Claude Code peint pour la page (à cette densité de l'écran).
    mascot: Option<(f32, egui::TextureHandle)>,
    voice: Voice,
    /// La page des réglages est montrée à la place du tableau.
    page: bool,
    /// Le lancement à l'ouverture de session, tel que le système le dit (relu à chaque
    /// ouverture de la page), et pourquoi le changer a échoué.
    startup: Startup,
    startup_on: bool,
    startup_note: Option<String>,
    /// Le volume pendant qu'on tire le curseur, avant qu'il soit lâché.
    volume_draft: Option<u8>,
    /// Les commandes du panneau notées en dernier dans le journal de mise au point.
    noted: Vec<(String, [i32; 4])>,
    /// Quand le tableau (ou la page) se fermera de lui-même ; rien tant que la souris est
    /// dessus. Et le dernier survol d'une bulle signalé au moteur.
    panel_deadline: Option<Instant>,
    bubble_hover: bool,
    /// Journal de mise au point : réveils de la fenêtre depuis le dernier relevé, et quand.
    wakes: u32,
    wakes_since: f64,
    /// Journal de mise au point : silhouettes peintes par le processeur depuis la dernière
    /// note et leur temps ; passages dans `ui` (le chat assemblé) et leur temps.
    drawn: (u32, Duration),
    framed: (u32, Duration),
    /// Journal de mise au point : lectures des zones de travail auprès de X depuis la dernière note.
    area_reads: u32,
    /// Les zones de travail lues auprès de X, pour quels écrans et à quelle heure : relues
    /// seulement quand les écrans changent, et au plus toutes les 5 s (une barre, un dock).
    work_cache: Option<(String, f64, Vec<(i32, i32, u32, u32)>)>,
    /// Ce qui a demandé le réveil suivant : une animation, une échéance du chat à moins de
    /// 200 ms, la voix.
    asked: [u32; 3],
    look: Look,
    /// La silhouette du chat, peinte par le processeur : la forme d'entrée et « sur le
    /// chat ? ». Repeinte seulement quand elle change (fin d'un mouvement, deux fois par
    /// seconde pendant un mouvement hors jeu, taille, pelage).
    pixmap: Option<Pixmap>,
    /// Les couches du chat, peintes une fois, et leurs textures : à chaque image, la carte
    /// graphique les assemble (01/12/2026 : un chat très peu gourmand).
    sprites: Option<Sprites>,
    layer_textures: Vec<egui::TextureHandle>,
    dirty: bool,
    was_moving: bool,
    /// Départ de l'horloge des mouvements : elle ne recule jamais, même si l'heure du
    /// système est corrigée.
    epoch: Instant,
    /// Dernière fois que la forme d'entrée a été posée (horloge des mouvements).
    #[cfg(all(unix, not(target_os = "macos")))]
    shape_at: f64,
    /// Taille du dernier rendu annoncé dans le journal de mise au point.
    rendered: Option<(u32, u32)>,
    /// Heure (horloge des mouvements) du dernier dessin du chat : pendant qu'il bouge, il
    /// n'est pas redessiné plus de 30 fois par seconde, même si la souris va plus vite.
    drawn_at: f64,
    /// Mode sans échec : le chat ne joue aucune animation.
    safe: bool,
    /// Taille de la fenêtre, écrans et place voulue pour lesquels elle a été placée.
    placed_for: Option<String>,
    /// Place de la fenêtre du chat à l'écran, en points.
    anchor: Option<egui::Rect>,
    /// L'écran où elle est posée : sa zone utile et son nom.
    screen: Option<Screen>,
    screen_name: Option<String>,
    /// Les zones utiles de tous les écrans (sous Linux ; ailleurs, l'écran principal seul).
    areas: Vec<Area>,
    /// La place retenue du chat : un écran et une fraction de son sol, là où un jeu ou la
    /// main l'a laissé ; rien : dans son coin, à droite de l'écran principal.
    home: Option<Home>,
    /// La partie de laser en cours ; celle qu'on vient de proposer au cerveau ; et la
    /// demande de jouer, en attente de la prochaine image.
    game: Option<Game>,
    offered: Option<Game>,
    play_wanted: bool,
    /// Dernier état rendu par le moteur (sessions, pastille, quotas…).
    state: Value,
    bubble: Option<Bubble>,
    menu: bool,
    panel_height: f32,
    over: bool,
    /// La main du pointeur est montrée (sur le chat ou sur sa pastille).
    hand: bool,
    rub: Rub,
    /// Journal de mise au point : la dernière place notée de la pastille (nombre, centre, rayon).
    badge_noted: Option<(u64, i32, i32)>,
    /// Un appui sur le chat, pas encore relâché : quand (horloge des mouvements) et où (dans la fenêtre).
    pressed: Option<(f64, egui::Pos2)>,
    quit: bool,
    /// Journal de mise au point sur la sortie d'erreur (variable PACHA_TRACE).
    trace: bool,
    /// Sous X11 : de quoi donner à la fenêtre la forme du chat pour la souris.
    #[cfg(all(unix, not(target_os = "macos")))]
    shaper: Option<crate::shape::Shaper>,
    /// Sous X11 : les écrans lus à RandR, et le guet qui réveille le chat quand ils changent.
    #[cfg(all(unix, not(target_os = "macos")))]
    monitors: Option<crate::monitors::Monitors>,
    /// Les derniers écrans lus, et quand (horloge des mouvements) : relus à chaque changement
    /// annoncé, et au plus toutes les 5 s au cas où une annonce manquerait.
    #[cfg(all(unix, not(target_os = "macos")))]
    monitor_list: Option<(Vec<crate::monitors::Monitor>, f64)>,
    /// Faux tant que la forme d'entrée ne correspond pas à ce qui est dessiné.
    shaped: bool,
    /// La fenêtre était la bande de jeu à l'image précédente.
    was_wide: bool,
    /// Sous le voile : la fenêtre change de taille et de place, le chat n'est pas montré.
    veil: Option<Veil>,
    /// Où la fenêtre a été posée en dernier, en pixels.
    placed_at: Option<(i32, i32)>,
}

/// Fermeture automatique des fenêtres : les crans de la page, en millisecondes (rien : jamais).
const CLOSE_CHOICES: [Option<u32>; 8] = [Some(5000), Some(10000), Some(20000), Some(30000), Some(60000), Some(120000), Some(180000), None];

/// Le nom d'un cran, dans la langue du chat : « 5 s », « 1 min », « Jamais ».
fn close_label(texts: &Texts, close_ms: Option<u32>) -> String {
    match close_ms {
        Some(ms) if ms < 60000 => texts.fill("settings.seconds", &[("n", &(ms / 1000).to_string())]),
        Some(ms) => texts.fill("settings.minutes", &[("n", &(ms / 60000).to_string())]),
        None => texts.get("settings.never"),
    }
}

/// Les langues que la préférence accepte.
const LANGUAGE_VALUES: [&str; 4] = ["auto", "fr", "en", "ja"];

/// Le cran d'une durée ; une durée hors crans vaut 10 s.
fn close_index(close_ms: Option<u32>) -> usize {
    CLOSE_CHOICES.iter().position(|ms| *ms == close_ms).unwrap_or(1)
}

/// Les choix de la page des réglages, tels que le chef d'orchestre les renvoie. Un
/// pelage ou un motif inconnu, un volume hors de 0 à 100 : la valeur par défaut.
#[derive(Debug, Clone, PartialEq)]
struct Prefs {
    coat: String,
    pattern: String,
    sound: bool,
    volume: u8,
    /// Fermeture automatique des fenêtres (rien : jamais).
    close_ms: Option<u32>,
    /// Branché sur Claude Code ; rien : on ne sait pas, ou pas de Claude Code.
    hooked: Option<bool>,
    /// La langue choisie (« auto » : celle du système), celle que le chat parle, et celle
    /// que donnerait « auto ».
    language: String,
    language_shown: String,
    language_system: String,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            coat: DEFAULT_COAT.into(),
            pattern: DEFAULT_PATTERN.into(),
            sound: true,
            volume: 50,
            close_ms: Some(10000),
            hooked: None,
            language: "en".into(),
            language_shown: "en".into(),
            language_system: "en".into(),
        }
    }
}

impl Prefs {
    fn from(value: &Value, coats: &Coats) -> Prefs {
        let defaults = Prefs::default();
        let coat = value["coat"].as_str().filter(|coat| coats.label(coat).is_some());
        let pattern = value["pattern"].as_str().filter(|pattern| builtin::pattern(pattern).is_some());
        Prefs {
            coat: coat.map_or(defaults.coat, String::from),
            pattern: pattern.map_or(defaults.pattern, String::from),
            sound: value["sound"].as_bool().unwrap_or(defaults.sound),
            volume: value["volume"].as_u64().filter(|volume| *volume <= 100).map_or(defaults.volume, |volume| volume as u8),
            // `null` : jamais ; absente ou hors crans : la valeur par défaut.
            close_ms: match value.get("closeMs") {
                Some(Value::Null) => None,
                Some(ms) => ms
                    .as_u64()
                    .and_then(|ms| u32::try_from(ms).ok())
                    .filter(|ms| CLOSE_CHOICES.contains(&Some(*ms)))
                    .or(defaults.close_ms),
                None => defaults.close_ms,
            },
            hooked: value["hooked"].as_bool(),
            language: value["language"].as_str().filter(|code| LANGUAGE_VALUES.contains(code)).map_or(defaults.language, String::from),
            language_shown: value["languageShown"].as_str().filter(|code| LANGUAGE_VALUES[1..].contains(code)).map_or(defaults.language_shown, String::from),
            language_system: value["languageSystem"].as_str().filter(|code| LANGUAGE_VALUES[1..].contains(code)).map_or(defaults.language_system, String::from),
        }
    }
}

/// Ce que Jonas a fait dans le panneau.
#[derive(Default)]
struct Outcome {
    actions: Vec<Value>,
    close_menu: bool,
    quit: bool,
    height: f32,
    /// Les commandes montrées et leur place dans le panneau (pour le journal des essais).
    controls: Vec<(String, egui::Rect)>,
    /// Ouvrir la page des réglages ; revenir au tableau.
    settings: bool,
    back: bool,
    /// Lancer (ou non) le chat à l'ouverture de session.
    startup: Option<bool>,
    /// Le curseur de volume bouge ; il est lâché à cette valeur.
    volume_draft: Option<u8>,
    try_volume: Option<u8>,
    /// La souris est sur le panneau.
    hovered: bool,
}

/// Ce que montre la page des réglages.
struct PageView {
    /// Identifiant, libellé, teinte principale, teinte claire.
    coats: Vec<(String, String, [u8; 3], [u8; 3])>,
    prefs: Prefs,
    volume: u8,
    startup_on: bool,
    startup_note: Option<String>,
    version: &'static str,
    /// Les drapeaux des langues : code, nom dans la langue même, image.
    flags: Vec<(&'static str, String, egui::TextureId)>,
    /// Le personnage de Claude Code, après « Branché sur Claude Code » : image et taille en points.
    mascot: Option<(egui::TextureId, egui::Vec2)>,
}

impl Stage {
    /// L'heure des mouvements, en secondes.
    fn time(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    fn report(&self, result: Result<(), String>) {
        if let Err(error) = result {
            note(&error);
        }
    }

    fn apply_view(&mut self, method: &str, data: &Value, ctx: &egui::Context) {
        if self.trace && method != "update" {
            note(&format!("vue : {method} {}", data.to_string().chars().take(160).collect::<String>()));
        }
        match method {
            "create" | "applySettings" => {
                let settings = if method == "create" { &data["settings"] } else { data };
                if method == "create" {
                    self.safe = data["safe"].as_bool().unwrap_or(false);
                    self.home = Home::from(&data["home"]);
                    self.apply_prefs(&data["prefs"]);
                }
                let look = Look::from(settings);
                if look != self.look {
                    self.look = look;
                    self.placed_for = None;
                    self.dirty = true;
                    // En pleine partie, le terrain donné au début ne vaut plus : le jeu se
                    // range, et c'est en se rangeant que la fenêtre prend sa nouvelle taille.
                    let running = self.game.as_ref().is_some_and(|game| !game.over);
                    if running || self.offered.is_some() {
                        self.report(self.cat.play(None));
                    }
                    if !running {
                        self.resize(ctx, look.window(&self.model));
                    }
                }
            }
            "update" => {
                self.state = data.clone();
                self.dirty = true;
            }
            "showBubble" => {
                self.bubble = Some(Bubble {
                    id: data["id"].as_i64().unwrap_or(0),
                    session: data["sessionId"].as_str().map(String::from),
                    lines: data["lines"]
                        .as_array()
                        .map(|lines| lines.iter().filter_map(|line| line.as_str().map(String::from)).collect())
                        .unwrap_or_default(),
                    actions: data["actions"].as_bool().unwrap_or(false),
                    urgent: matches!(data["mood"].as_str(), Some("attend" | "insiste" | "crie" | "erreur")),
                    choices: choices(data),
                });
                self.bubble_hover = false;
                self.menu = false;
            }
            "hideBubble" => {
                if self.bubble.as_ref().is_some_and(|bubble| Some(bubble.id) == data.as_i64()) {
                    self.bubble = None;
                }
            }
            "startPlay" => {
                self.play_wanted = !self.safe;
                self.menu = false;
            }
            "resetHome" => {
                self.home = None;
                self.placed_for = None;
            }
            "applyPrefs" => self.apply_prefs(data),
            "destroy" => self.quit = true,
            _ => {}
        }
    }

    /// Les choix de la page des réglages : un autre pelage ou motif redessine le chat
    /// (rien de plus à chaque image) ; les sons suivent.
    fn apply_prefs(&mut self, value: &Value) {
        let prefs = Prefs::from(value, &self.coats);
        if prefs.coat != self.prefs.coat || prefs.pattern != self.prefs.pattern {
            let dressed = builtin::pattern(&prefs.pattern)
                .ok_or_else(|| format!("motif inconnu : {}", prefs.pattern))
                .and_then(|template| self.coats.dress(template, &prefs.coat))
                .and_then(|svg| Painter::new(&svg, &self.model));
            match dressed {
                Ok(painter) => {
                    self.painter = painter;
                    self.sprites = None;
                    self.dirty = true;
                    if self.trace {
                        note(&format!("pelage {} · motif {}", prefs.coat, prefs.pattern));
                    }
                }
                // Le chat garde son dessin d'avant.
                Err(error) => note(&format!("pelage {} · motif {} : {error}", prefs.coat, prefs.pattern)),
            }
        }
        self.voice.set(prefs.sound, prefs.volume);
        if prefs.language_shown != self.texts.code() {
            self.texts = Texts::new(&prefs.language_shown);
            self.dirty = true;
            if self.trace {
                note(&format!("langue : {}", prefs.language_shown));
            }
        }
        self.prefs = prefs;
    }

    fn apply_command(&mut self, command: &Value, at: f64, ctx: &egui::Context) {
        let name = command["name"].as_str().unwrap_or_default();
        if self.trace && matches!(command["type"].as_str(), Some("pose" | "play" | "stop")) {
            note(&format!("chat : {} {name} à {at:.1} s", command["type"].as_str().unwrap_or_default()));
        }
        match command["type"].as_str() {
            // Le cerveau accepte la partie proposée : la fenêtre se déroule en bande de jeu.
            Some("playing") => {
                if let Some(game) = self.offered.take() {
                    let size = egui::vec2(game.terrain.width, game.terrain.height);
                    self.game = Some(game);
                    self.resize(ctx, size);
                    self.menu = false;
                    if self.trace {
                        note("jeu : la partie commence");
                    }
                }
            }
            // Les déplacements : course au sol, saut, escalade le long d'un bord.
            Some(kind @ ("move" | "leap" | "climb")) => {
                let trace = self.trace;
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let from = game.motion.at(at);
                    let number = |key: &str, default: f32| command[key].as_f64().map_or(default, |value| value as f32);
                    let to = match kind {
                        "move" => (number("x", from.0), number("y", 0.0).max(0.0)),
                        "leap" => (number("x", from.0), number("y", 0.0).max(0.0)),
                        _ => (from.0, number("y", from.1).max(0.0)),
                    };
                    let peak = if kind == "leap" { number("peak", 0.0).max(0.0) } else { 0.0 };
                    let seconds = command["seconds"].as_f64().unwrap_or(0.0).max(0.0);
                    game.motion = Motion { from, to, peak, start: at, seconds, fall: false };
                    if trace {
                        let verb = match kind { "move" => "court", "leap" => "saute", _ => "grimpe" };
                        note(&format!("jeu : {verb} de ({:.0}, {:.0}) vers ({:.0}, {:.0}) en {seconds:.2} s", from.0, from.1, to.0, to.1));
                    }
                }
            }
            Some("wall") => {
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    game.wall = command["side"].as_str().map(|side| side == "right");
                    self.dirty = true;
                    if self.trace {
                        note(&format!("jeu : mur {}", command["side"]));
                    }
                }
            }
            Some("face") => {
                if let Some(game) = self.game.as_mut() {
                    game.right = command["right"].as_bool().unwrap_or(false);
                }
            }
            // La partie est finie : le chat reste où elle l'a mené, la fenêtre reprend sa taille.
            Some("played") => {
                self.offered = None;
                let size = self.look.window(&self.model);
                let scale = self.look.scale(&self.model);
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let here = game.x(at);
                    let ground = floor_at(&game.terrain.floors, here).map_or(0.0, |floor| floor.ground);
                    game.motion = Motion::still((here, ground));
                    game.wall = None;
                    game.over = true;
                    game.dot = None;
                    // Il reste là où le jeu l'a mené, et s'en souviendra ; s'il n'a pas
                    // bougé, il est toujours à sa place d'avant, et rien ne change.
                    let moved = (here - game.origin).abs() >= 1.0;
                    if self.trace {
                        note(&format!("jeu : fini, {} prise(s), chat en {here:.0}{}", command["catches"], if moved { "" } else { " (il n'a pas bougé)" }));
                    }
                    // Sa place : l'écran sous son milieu, et la fraction de son sol.
                    if let Some(home) = moved.then(|| home_after(&game.terrain, &game.areas, here, MIDDLE * scale, size.x)).flatten() {
                        self.report(self.cat.action(json!({"type": "home", "screen": home.screen, "fraction": home.fraction})));
                        self.home = Some(home);
                    }
                    self.resize(ctx, size);
                }
            }
            Some("pose") => {
                let ease = command["ease"].as_str().and_then(Ease::parse).unwrap_or(Ease::InOut);
                let seconds = if self.safe { 0.0 } else { command["seconds"].as_f64().unwrap_or(0.25) };
                self.player.set_pose(name, at, seconds, ease);
            }
            Some("play") if !self.safe => {
                self.player.play(name, at);
            }
            Some("stop") => self.player.stop(name, at),
            Some("sound") => {
                let result = if name == "ronron" {
                    self.voice.purr();
                    Ok(())
                } else {
                    self.voice.play(name)
                };
                if self.trace {
                    note(&format!("son : {name}{}", result.err().map(|error| format!(" ({error})")).unwrap_or_default()));
                }
            }
            Some("hush") => self.voice.hush(),
            _ => {}
        }
        self.dirty = true;
    }

    /// Les écrans lus à RandR, sous X11 : (nom, x, y, largeur, hauteur, principal). Relus quand
    /// le guet a vu un changement, ou au bout de 5 s ; une lecture vide (au milieu d'un
    /// changement) garde la précédente. Rien ailleurs, ou si X ne répond pas : winit les donne.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn read_monitors(&mut self, now: f64) -> Option<Vec<(String, i32, i32, u32, u32, bool)>> {
        let monitors = self.monitors.as_ref()?;
        if monitors.changed() || self.monitor_list.as_ref().is_none_or(|(_, at)| now - at > 5.0) {
            match monitors.read() {
                Some(list) if !list.is_empty() => self.monitor_list = Some((list, now)),
                _ => {
                    if let Some((_, at)) = self.monitor_list.as_mut() {
                        *at = now;
                    }
                }
            }
        }
        let (list, _) = self.monitor_list.as_ref()?;
        Some(list.iter().map(|monitor| (monitor.name.clone(), monitor.x, monitor.y, monitor.width, monitor.height, monitor.primary)).collect())
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn read_monitors(&mut self, _now: f64) -> Option<Vec<(String, i32, i32, u32, u32, bool)>> {
        None
    }

    /// Pose la fenêtre au bord bas de l'écran, à droite, et retient où elle est.
    fn place(&mut self, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else { return };
        // La taille intérieure : la fenêtre n'a pas de cadre, et winit estime celui-ci par deux
        // lectures de la géométrie qu'un changement de taille peut séparer (il l'a cru, une
        // fois, de 2136 x 595 pixels, et l'a gardé en mémoire).
        let size = window.inner_size();
        if size.width == 0 {
            return;
        }
        let scale = window.scale_factor();
        let now = self.time();
        // Tous les écrans sous Linux ; ailleurs, l'écran principal seul (conception du 01/12/2026).
        // Chacun : (nom, origine, taille, principal). Sous X11, lus à RandR par le chat lui-même
        // (voir monitors.rs : la liste de winit pouvait garder un écran désactivé).
        let monitors: Vec<(String, winit::dpi::PhysicalPosition<i32>, winit::dpi::PhysicalSize<u32>, bool)> = match self.read_monitors(now) {
            Some(list) => list
                .into_iter()
                .map(|(name, x, y, width, height, primary)| (name, winit::dpi::PhysicalPosition::new(x, y), winit::dpi::PhysicalSize::new(width, height), primary))
                .collect(),
            None => {
                let primary = window.primary_monitor().or_else(|| window.current_monitor());
                let handles: Vec<winit::monitor::MonitorHandle> =
                    if cfg!(target_os = "linux") { window.available_monitors().collect() } else { primary.clone().into_iter().collect() };
                handles
                    .iter()
                    .map(|monitor| {
                        let (origin, area) = (monitor.position(), monitor.size());
                        let name = monitor.name().filter(|name| !name.is_empty()).unwrap_or_else(|| format!("{}x{}+{}+{}", area.width, area.height, origin.x, origin.y));
                        (name, origin, area, primary.as_ref() == Some(monitor))
                    })
                    .collect()
            }
        };
        // Les zones de travail : une question à X, pas à chaque image.
        let geometry = format!("{scale} {}", monitors.iter().map(|monitor| format!("{monitor:?}")).collect::<Vec<_>>().join(";"));
        if self.work_cache.as_ref().is_none_or(|(known, at, _)| *known != geometry || now - at > 5.0) {
            #[cfg(all(unix, not(target_os = "macos")))]
            let read = self.shaper.as_ref().map(|shaper| shaper.work_areas()).unwrap_or_default();
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let read: Vec<(i32, i32, u32, u32)> = Vec::new();
            self.work_cache = Some((geometry, now, read));
            self.area_reads += 1;
        }
        let announced = self.work_cache.as_ref().map(|(_, _, areas)| areas.clone()).unwrap_or_default();
        let mut found = Vec::new();
        for (name, origin, area, primary) in monitors {
            let insets = reserved((origin.x, origin.y), (area.width, area.height), scale, &announced);
            let screen = work_screen((origin.x, origin.y), (area.width, area.height), insets, scale);
            found.push((Area { name, left: screen.left, top: screen.top, width: screen.width, height: screen.height, primary }, origin, area, insets));
        }
        let areas: Vec<Area> = found.iter().map(|(area, ..)| area.clone()).collect();
        if areas != self.areas {
            if self.trace {
                for (area, origin, size, _) in &found {
                    note(&format!("écran {} {}x{}+{}+{}{}", area.name, size.width, size.height, origin.x, origin.y, if area.primary { " (principal)" } else { "" }));
                }
            }
            self.areas = areas;
        }
        // Rien n'a changé depuis la dernière fois : ni la fenêtre, ni les écrans, ni la place voulue.
        let key = format!("{}x{} {:?} {:?} {}", size.width, size.height, self.areas, self.home, (scale * 1000.0) as i64);
        if self.placed_for.as_deref() == Some(key.as_str()) {
            return;
        }
        let Some((area, fraction)) = home_area(&self.areas, self.home.as_ref()) else { return };
        let Some((_, origin, monitor_size, insets)) = found.iter().find(|(known, ..)| known.name == area.name) else { return };
        let (origin, monitor_size, insets) = (*origin, *monitor_size, *insets);
        let usable = (monitor_size.width as i32 - insets.left - insets.right).max(1);
        let screen = work_screen((origin.x, origin.y), (monitor_size.width, monitor_size.height), insets, scale);
        self.screen_name = Some(area.name.clone());
        self.screen = Some(screen);
        // Les écrans ont changé en pleine partie (un écran débranché, une résolution, une
        // barre) : le terrain donné au début ne vaut plus, le jeu se range.
        if self.game.as_ref().is_some_and(|game| !game.over && game.areas != self.areas) {
            self.report(self.cat.play(None));
            // Porté ou tombant : il est posé tout de suite sur le sol sous lui.
            if let Some(game) = self.game.as_mut().filter(|game| game.carried.is_some() || game.falling) {
                let x = game.motion.to.0;
                let ground = floor_at(&game.terrain.floors, x).map_or(0.0, |floor| floor.ground);
                game.carried = None;
                game.falling = true;
                game.motion = Motion::still((x, ground));
            }
        }
        // Trois places : la bande de jeu, sur toute la largeur ; là où un jeu a laissé le
        // chat ; ou son coin, à droite. C'est la largeur réelle de la fenêtre qui dit si
        // elle est (encore, ou déjà) la bande d'une partie : elle ne bouge qu'une fois sa
        // taille prise.
        let strip = self.game.as_ref().filter(|game| game.fills((size.width as f64 / scale) as f32, (size.height as f64 / scale) as f32));
        let left = origin.x + insets.left;
        let (x, y) = if let Some(game) = strip {
            ((game.terrain.left as f64 * scale).round() as i32, (game.terrain.top as f64 * scale).round() as i32)
        } else {
            let x = if let Some(fraction) = fraction {
                left + (fraction as f64 * (usable - size.width as i32).max(0) as f64).round() as i32
            } else {
                left + usable - size.width as i32 - (self.look.margin_right as f64 * scale) as i32
            };
            (x, origin.y + monitor_size.height as i32 - insets.bottom - size.height as i32 - (self.look.margin_bottom as f64 * scale) as i32)
        };
        window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        self.placed_at = Some((x, y));
        settle(window);
        let scale = scale as f32;
        self.anchor = Some(egui::Rect::from_min_size(
            egui::pos2(x as f32 / scale, y as f32 / scale),
            egui::vec2(size.width as f32 / scale, size.height as f32 / scale),
        ));
        self.placed_for = Some(key);
        if self.trace {
            note(&format!("fenêtre {}x{} posée en {x},{y} (écran {} {}x{})", size.width, size.height, area.name, monitor_size.width, monitor_size.height));
        }
    }

    /// La place de l'image du chat dans la fenêtre : toute la fenêtre, sauf pendant un
    /// jeu, où la fenêtre couvre l'écran et le chat s'y déplace, saute et grimpe.
    fn cat_rect(&self, rect: egui::Rect, at: f64) -> egui::Rect {
        let (Some(game), Some(anchor)) = (&self.game, self.anchor) else { return rect };
        let scale = self.look.scale(&self.model);
        let (x, y) = game.motion.at(at);
        // Contre un bord : une image carrée, le point d'appui collé au bord, assez haut pour
        // que le chat tourné ne passe pas sous le sol.
        // Le bas le plus bas du terrain, dans la fenêtre telle qu'elle est posée à cet instant.
        let base = rect.top() + game.terrain.top + game.terrain.base - anchor.top();
        if let Some(right) = game.wall {
            let side = CLING_SIDE * scale;
            let terrain = &game.terrain;
            let wall = if right { rect.left() + terrain.left + terrain.width - anchor.left() } else { rect.left() + terrain.left - anchor.left() };
            let ground = floor_at(&terrain.floors, if right { terrain.width } else { 0.0 }).map_or(0.0, |floor| floor.ground);
            let support = egui::pos2(wall, base - ground - cling_support(y - ground, scale));
            let at_image = egui::vec2(if right { side - CLING_PAD * scale } else { CLING_PAD * scale }, CLING_UP * scale);
            return egui::Rect::from_min_size(support - at_image, egui::vec2(side, side));
        }
        let size = self.look.window(&self.model);
        // Milieu du chat à l'écran, moins le bord gauche de la fenêtre telle qu'elle est
        // posée à cet instant (plein écran, ou encore petite) : le chat ne saute pas quand
        // elle change ; et sa hauteur au-dessus du sol.
        let left = game.terrain.left + x - self.view(1.0).x(&self.model, MIDDLE) - anchor.left();
        // Suspendu, ses pattes pendent sous la ligne du sol : l'image s'allonge vers le bas.
        let extra = if game.carried.is_some() || game.falling { HELD_EXTRA * scale } else { 0.0 };
        egui::Rect::from_min_size(egui::pos2(rect.left() + left.round(), (base - size.y - y).round()), size + egui::vec2(0.0, extra.round()))
    }

    /// Propose une partie au cerveau, avec le terrain : où est le chat, jusqu'où il peut aller,
    /// et le sol de tous les écrans.
    fn offer_game(&mut self) {
        let Some(anchor) = self.anchor else { return };
        let Some(terrain) = terrain(&self.areas) else { return };
        if self.game.is_some() || self.offered.is_some() {
            return;
        }
        let scale = self.look.scale(&self.model);
        let window = self.look.window(&self.model);
        let here = anchor.left() - terrain.left + MIDDLE * scale;
        // La fenêtre du chat, une fois la partie finie, doit tenir dans le terrain où qu'il s'arrête.
        let (low, high) = (MIDDLE * scale, terrain.width - (self.model.canvas.0 - MIDDLE + RIGHT) * scale);
        // Il faut de la place pour courir : au moins la largeur d'un chat de plus.
        if high - low < window.x {
            return;
        }
        let ground = floor_at(&terrain.floors, here).map_or(0.0, |floor| floor.ground);
        // Chaque marche : la hauteur que le chat peut atteindre au-dessus d'elle (sa propre
        // taille ôtée du haut de son écran).
        let floors: Vec<Value> = terrain
            .floors
            .iter()
            .map(|floor| json!({"left": floor.left, "right": floor.right, "ground": floor.ground, "top": (floor.top - window.y).max(floor.ground)}))
            .collect();
        let top = floors.iter().filter_map(|floor| floor["top"].as_f64()).fold(0.0, f64::max);
        let field = json!({"x": here, "min": low, "max": high, "scale": scale, "top": top, "left": 0.0, "right": terrain.width, "floors": floors});
        self.offered = Some(Game {
            terrain,
            areas: self.areas.clone(),
            origin: here,
            motion: Motion::still((here, ground)),
            wall: None,
            right: false,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: None,
            falling: false,
            hand: egui::Pos2::ZERO,
            abandoned: false,
        });
        self.report(self.cat.play(Some(field)));
    }

    /// Comment le dessin se pose dans l'image du chat, à tant de points d'image par point d'écran.
    fn view(&self, density: f32) -> View {
        let scale = self.look.scale(&self.model) * density;
        // Contre un bord : tourné d'un quart de tour, tête en haut, pattes contre le mur.
        if let Some(right) = self.game.as_ref().and_then(|game| game.wall) {
            let support = (if right { CLING_SIDE - CLING_PAD } else { CLING_PAD }, CLING_UP);
            return View {
                scale,
                dx: (support.0 - MIDDLE) * scale,
                dy: (support.1 - self.model.ground) * scale,
                flip: right,
                turn: if right { -90.0 } else { 90.0 },
            };
        }
        View::framed(scale, TOP, RIGHT, self.game.as_ref().is_some_and(|game| game.right))
    }

    /// Dessine le chat dans son image et la donne à la fenêtre.
    fn render(&mut self, ctx: &egui::Context, rect: egui::Rect, at: f64) {
        let density = ctx.pixels_per_point();
        let (width, height) = ((rect.width() * density).round() as u32, (rect.height() * density).round() as u32);
        if width == 0 || height == 0 {
            return;
        }
        if self.pixmap.as_ref().is_none_or(|pixmap| pixmap.width() != width || pixmap.height() != height) {
            self.pixmap = Pixmap::new(width, height);
        }
        if self.trace && self.rendered != Some((width, height)) {
            note(&format!("rendu {width}x{height}"));
            self.rendered = Some((width, height));
        }
        let view = self.view(density);
        let Some(pixmap) = self.pixmap.as_mut() else { return };
        let started = Instant::now();
        pixmap.fill(Color::TRANSPARENT);
        self.painter.paint(&self.model, &self.player.values(at), &view, pixmap);
        self.drawn.0 += 1;
        self.drawn.1 += started.elapsed();
    }

    /// Les couches du chat, peintes une fois à deux fois l'échelle de l'écran, et données à
    /// la carte graphique : refaites quand l'échelle ou le pelage change.
    fn ensure_layers(&mut self, ctx: &egui::Context) {
        let scale = self.look.scale(&self.model) * ctx.pixels_per_point() * 2.0;
        if self.sprites.as_ref().is_some_and(|sprites| (sprites.scale - scale).abs() < 1e-4) {
            return;
        }
        let started = Instant::now();
        let sprites = self.painter.sprites(&self.model, scale);
        self.layer_textures = sprites
            .items
            .iter()
            .enumerate()
            .map(|(index, sprite)| {
                let size = [sprite.pixmap.width() as usize, sprite.pixmap.height() as usize];
                let image = egui::ColorImage::from_rgba_premultiplied(size, sprite.pixmap.data());
                ctx.load_texture(format!("chat-couche-{index}"), image, egui::TextureOptions::LINEAR)
            })
            .collect();
        if self.trace {
            note(&format!("couches du chat : {} images à {scale:.2} pixels par unité, peintes en {:.1} ms", sprites.items.len(), started.elapsed().as_secs_f64() * 1000.0));
        }
        self.sprites = Some(sprites);
    }

    /// Le chat, assemblé par la carte graphique dans `rect` : un quadrilatère par couche.
    fn paint_layers(&self, ui: &egui::Ui, rect: egui::Rect, at: f64) {
        let Some(sprites) = &self.sprites else { return };
        let view = self.view(1.0);
        let mut values = self.player.values(at);
        // Pendant le jeu, les yeux suivent le point rouge au lieu de nous regarder.
        let dot = self.game.as_ref().filter(|game| !game.over && game.carried.is_none()).and_then(|game| game.dot);
        if let (Some(dot), Some(eyes)) = (dot, self.model.part("eyes")) {
            let eye = locate(&self.model, &values, eyes, self.model.parts[eyes].pivot);
            let (dx, dy) = gaze(&self.model, &view, eye, (dot.x - rect.min.x, dot.y - rect.min.y), GAZE_REACH);
            values[eyes].x += dx;
            values[eyes].y += dy;
        }
        let painter = ui.painter();
        for quad in assemble(&self.model, &values, &view, sprites) {
            let Some(texture) = self.layer_textures.get(quad.sprite) else { continue };
            let color = egui::Color32::from_white_alpha((quad.alpha * 255.0).round() as u8);
            let mut mesh = egui::Mesh::with_texture(texture.id());
            let uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
            for ((x, y), (u, v)) in quad.corners(sprites).into_iter().zip(uvs) {
                mesh.vertices.push(egui::epaint::Vertex { pos: rect.min + egui::vec2(x, y), uv: egui::pos2(u, v), color });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            painter.add(egui::Shape::mesh(mesh));
        }
    }

    /// Sous X11, donne à la fenêtre la forme du chat : le vide autour laisse passer les clics.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn shape(&mut self, frame: &eframe::Frame, density: f32, at: f64) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let (Some(shaper), Some(pixmap), Some(window)) = (self.shaper.as_mut(), self.pixmap.as_ref(), frame.winit_window()) else { return };
        let id = match window.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Xlib(handle)) => handle.window as u32,
            Ok(RawWindowHandle::Xcb(handle)) => handle.window.get(),
            _ => return,
        };
        // La pastille est dessinée par-dessus l'image du chat : elle reçoit aussi la souris.
        let mut extra = Vec::new();
        if self.state["badge"]["count"].as_u64().is_some_and(|count| count > 0) {
            if let Some(head) = self.model.part("head") {
                let scale = self.look.scale(&self.model) * density;
                let (x, y) = locate(&self.model, &self.player.values(at), head, BADGE_AT);
                let reach = (16.0 * density * (self.look.height / 170.0)).max(12.0);
                let (cx, cy) = (x * scale, (y + TOP) * scale);
                extra.push(x11rb::protocol::xproto::Rectangle {
                    x: (cx - reach).max(0.0) as i16,
                    y: (cy - reach).max(0.0) as i16,
                    width: (2.0 * reach) as u16,
                    height: (2.0 * reach) as u16,
                });
            }
        }
        // Pendant un jeu, la souris est le point rouge : les zones utiles de tous les écrans
        // la reçoivent (pas les barres du système, ni les recoins sans écran).
        if let Some(game) = self.game.as_ref().filter(|game| !game.over) {
            let pixels = |value: f32| (value * density).round();
            let rects: Vec<(i16, i16, u16, u16)> = game
                .areas
                .iter()
                .map(|area| {
                    let (x, y) = (pixels(area.left - game.terrain.left), pixels(area.top - game.terrain.top));
                    (x as i16, y as i16, pixels(area.width) as u16, pixels(area.height) as u16)
                })
                .collect();
            shaper.cover(id, &rects);
            if self.trace {
                note(&format!("forme : les écrans, à {at:.3} s"));
            }
            return;
        }
        shaper.apply(id, pixmap, &extra);
        if self.trace {
            note(&format!("forme : la silhouette {}x{}, à {at:.3} s", pixmap.width(), pixmap.height()));
        }
    }

    /// Pendant un jeu : le point rouge suit la souris dans la bande, un clic finit la partie.
    fn play_input(&mut self, ctx: &egui::Context, response: &egui::Response, strip: egui::Rect, at: f64) {
        let hover = response.hover_pos();
        let mut send = None;
        if let Some(game) = self.game.as_mut() {
            if game.dot != hover {
                game.dot = hover;
                // En points d'écran, puis mesuré depuis le bord gauche du terrain et le bas le plus bas.
                let corner = self.anchor.map_or(strip.min, |anchor| anchor.min);
                let terrain = &game.terrain;
                game.unsent = Some(hover.map(|position| {
                    let (x, y) = (corner.x + position.x - strip.left(), corner.y + position.y - strip.top());
                    (x - terrain.left, (terrain.top + terrain.base - y).max(0.0))
                }));
            }
            if let Some(place) = game.unsent {
                // Le point sorti de la bande se dit tout de suite ; ses déplacements, au
                // plus dix fois par seconde (le dernier n'est jamais perdu).
                let wait = POINTER_GAP - (at - game.sent);
                if place.is_none() || wait <= 0.0 {
                    game.sent = at;
                    game.unsent = None;
                    send = Some(place);
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(wait));
                }
            }
        }
        if let Some(place) = send {
            self.report(self.cat.pointer(place));
        }
        // Un clic range le jeu dès l'appui : en jouant, la souris bouge, et un clic n'est pas
        // reconnu comme tel si elle a filé avant le relâchement. La fenêtre couvre toute la
        // zone de jeu : tout appui qu'elle reçoit est sur elle (egui ne la dit pas encore
        // « survolée » dans l'image de l'appui).
        let pressed = ctx.input(|input| input.pointer.any_pressed());
        if self.trace {
            let (down, up) = ctx.input(|input| (input.pointer.any_pressed(), input.pointer.any_released()));
            if down || up {
                note(&format!("jeu : bouton appuyé {down}, relâché {up}, sur la fenêtre {}, clic {}", response.hovered(), response.clicked()));
            }
        }
        if pressed || response.clicked() || response.secondary_clicked() || response.middle_clicked() {
            if self.trace {
                note("jeu : clic, la partie s'arrête");
            }
            self.report(self.cat.play(None));
        }
    }

    /// Demande une autre taille de fenêtre : le voile tombe, la taille part à la fin de cette
    /// image, et la fenêtre est posée à sa place une fois à cette taille (voir veil.rs).
    fn resize(&mut self, ctx: &egui::Context, size: egui::Vec2) {
        let at = self.time();
        let send = match self.veil.as_mut() {
            Some(veil) => veil.retarget((size.x, size.y)),
            None => {
                self.veil = Some(Veil::new((size.x, size.y), at));
                true
            }
        };
        // Elle part à la fin de cette image, qui ne montrera pas le chat.
        if send {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        ctx.request_repaint();
        if self.trace {
            note(&format!("voile : tombe pour {:.0}x{:.0} à {at:.3} s", size.x, size.y));
        }
    }

    /// Le voile, à cette image : il se lève une image après
    /// que la fenêtre est vue à la taille et à la place demandées (ou au bout du délai).
    fn lift_veil(&mut self, ctx: &egui::Context, frame: &eframe::Frame, at: f64) {
        let Some(veil) = self.veil.as_mut() else { return };
        let in_place = frame.winit_window().is_none_or(|window| {
            let scale = window.scale_factor();
            let size = window.inner_size();
            let wanted = ((veil.size.0 as f64 * scale).round() as i64, (veil.size.1 as f64 * scale).round() as i64);
            let sized = (i64::from(size.width) - wanted.0).abs() <= 1 && (i64::from(size.height) - wanted.1).abs() <= 1;
            let placed = self.placed_at.is_none_or(|placed| window.inner_position().ok().is_some_and(|position| (position.x, position.y) == placed));
            sized && placed
        });
        let after = veil.after(in_place, at);
        if after == After::Hidden {
            ctx.request_repaint();
            return;
        }
        self.veil = None;
        self.dirty = true;
        ctx.request_repaint();
        if self.trace {
            note(&format!("voile : levé à {at:.3} s{}", if after == After::Gave { ", la fenêtre n'a pas suivi à temps" } else { "" }));
        }
    }

    /// Le chat est attrapé, le pointeur en `pointer` (points d'écran) : la fenêtre couvre tous
    /// les écrans, comme pour un jeu, et il pend sous la main.
    fn start_carry(&mut self, ctx: &egui::Context, pointer: egui::Pos2) {
        let (Some(anchor), Some(terrain)) = (self.anchor, terrain(&self.areas)) else { return };
        let scale = self.look.scale(&self.model);
        let x = anchor.left() - terrain.left + MIDDLE * scale;
        let ground = floor_at(&terrain.floors, x).map_or(0.0, |floor| floor.ground);
        let held = (pointer.x - terrain.left, terrain.top + terrain.base - pointer.y);
        let size = egui::vec2(terrain.width, terrain.height);
        self.game = Some(Game {
            terrain,
            areas: self.areas.clone(),
            origin: x,
            motion: Motion::still((x, ground)),
            wall: None,
            right: false,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: Some((x - held.0, ground - held.1)),
            falling: false,
            hand: pointer,
            abandoned: false,
        });
        self.resize(ctx, size);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        self.menu = false;
        self.page = false;
        self.dirty = true;
        self.report(self.cat.carry(true));
        if self.trace {
            note(&format!("transport : porté depuis ({x:.0}, {ground:.0})"));
            note("curseur : main fermée");
        }
    }

    /// Pendant un transport : le chat suit la main ; lâché, il tombe, puis se pose.
    fn carry_input(&mut self, ctx: &egui::Context, whole: egui::Rect, at: f64) {
        let corner = self.anchor.map_or(whole.min, |anchor| anchor.min);
        let (latest, down, moved) = ctx.input(|input| {
            (input.pointer.latest_pos(), input.pointer.primary_down(), input.events.iter().any(|event| matches!(event, egui::Event::PointerMoved(_))))
        });
        let scale = self.look.scale(&self.model);
        let size = self.look.window(&self.model);
        let (low, high_margin) = (MIDDLE * scale, (self.model.canvas.0 - MIDDLE + RIGHT) * scale);
        let trace = self.trace;
        // Sous le voile, la fenêtre n'est pas encore là où `corner` la croit : la main reste
        // où elle était (le pointeur tenu ne bouge pas, ou bougera encore).
        let veiled = self.veil.is_some();
        if trace {
            let seen: Vec<String> = ctx.input(|input| input.events.iter().filter_map(|event| match event {
                egui::Event::PointerButton { pressed, button, pos, .. } => Some(format!("bouton {button:?} {} en {:.0},{:.0}", if *pressed { "appuyé" } else { "relâché" }, pos.x, pos.y)),
                egui::Event::PointerGone => Some("pointeur sorti".into()),
                _ => None,
            }).collect());
            if !seen.is_empty() {
                note(&format!("transport : {} (voile {veiled}, bouton tenu {down})", seen.join(", ")));
            }
        }
        let Some(game) = self.game.as_mut() else { return };
        if let Some(offset) = game.carried {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(position) = latest.filter(|_| moved && !veiled) {
                game.hand = corner + (position - whole.min);
            }
            let terrain = &game.terrain;
            let here = (game.hand.x - terrain.left + offset.0, terrain.top + terrain.base - game.hand.y + offset.1);
            if game.motion.to != here {
                game.motion = Motion::still(here);
                self.dirty = true;
            }
            if !down {
                // Lâché : il tombe tout droit jusqu'au sol sous lui ; sa fenêtre devra tenir
                // dans le terrain, où qu'il tombe.
                let (x, y) = game.motion.at(at);
                let x = x.clamp(low, (game.terrain.width - high_margin).max(low));
                let ground = floor_at(&game.terrain.floors, x).map_or(0.0, |floor| floor.ground);
                game.carried = None;
                game.falling = true;
                game.motion = fall((x, y.max(ground)), ground, at);
                if trace {
                    note(&format!("transport : lâché en ({x:.0}, {y:.0}), chute de {:.2} s", game.motion.seconds));
                }
            }
            return;
        }
        if !game.falling || game.motion.gliding(at) {
            return;
        }
        // Au sol : la fenêtre reprend sa taille, sur l'écran où il est tombé. Reposé là où on
        // l'a pris (une prise sans bouger), sa place retenue ne change pas.
        game.falling = false;
        game.over = true;
        let here = game.motion.to.0;
        let moved = (here - game.origin).abs() >= 1.0;
        let home = moved.then(|| home_after(&game.terrain, &game.areas, here, MIDDLE * scale, size.x)).flatten();
        self.resize(ctx, size);
        self.dirty = true;
        self.report(self.cat.carry(false));
        if trace {
            note(&format!("transport : au sol{}", home.as_ref().map(|home| format!(", écran {}", home.screen.as_deref().unwrap_or("?"))).unwrap_or_default()));
        }
        if let Some(home) = home {
            self.report(self.cat.action(json!({"type": "home", "screen": home.screen, "fraction": home.fraction})));
            self.home = Some(home);
        }
    }

    /// Vrai si ce point de la fenêtre (en points) est sur le chat, pas dans le vide autour.
    fn on_cat(&self, ctx: &egui::Context, rect: egui::Rect, position: egui::Pos2) -> bool {
        let Some(pixmap) = &self.pixmap else { return false };
        let density = ctx.pixels_per_point();
        let (x, y) = (((position.x - rect.left()) * density) as i64, ((position.y - rect.top()) * density) as i64);
        if x < 0 || y < 0 {
            return false;
        }
        pixmap.pixel(x as u32, y as u32).is_some_and(|pixel| pixel.alpha() > 24)
    }

    /// La pastille : combien de sessions attendent un regard, accrochée à la tête.
    /// La pastille, si elle est montrée : le point où elle s'accroche, l'échelle (points par
    /// unité du dessin), le nombre qu'elle porte, et si elle est urgente.
    fn badge_spot(&self, rect: egui::Rect, at: f64) -> Option<(egui::Pos2, f32, u64, bool)> {
        let badge = &self.state["badge"];
        let count = badge["count"].as_u64().filter(|count| *count > 0)?;
        let head = self.model.part("head")?;
        let view = self.view(1.0);
        let (x, y) = locate(&self.model, &self.player.values(at), head, BADGE_AT);
        let point = egui::pos2(rect.left() + view.x(&self.model, x), rect.top() + view.dy + y * view.scale);
        Some((point, view.scale, count, badge["tone"] == "urgent"))
    }

    /// Le rayon de la pastille, en points (un rond, comme avant : choix de Jonas du 01/12/2026).
    fn badge_radius(&self) -> f32 {
        (11.0 * (self.look.height / 170.0)).max(8.0)
    }

    /// Vrai si ce point de la fenêtre est sur la pastille (une petite marge autour).
    fn on_badge(&self, rect: egui::Rect, at: f64, position: egui::Pos2) -> bool {
        self.badge_spot(rect, at).is_some_and(|(center, ..)| position.distance(center) <= self.badge_radius() + 4.0)
    }

    /// La pastille : combien de sessions attendent un regard, en rouge quand l'une d'elles
    /// l'attend ; un clic dessus ouvre le tableau.
    fn badge(&mut self, ui: &egui::Ui, rect: egui::Rect, at: f64) {
        let Some((center, _, count, urgent)) = self.badge_spot(rect, at) else { return };
        let radius = self.badge_radius();
        if self.trace && self.badge_noted != Some((count, center.x as i32, center.y as i32)) {
            self.badge_noted = Some((count, center.x as i32, center.y as i32));
            note(&format!("pastille {count} en ({:.0}, {:.0}), rayon {radius:.0}", center.x, center.y));
        }
        let color = if urgent { URGENT } else { INFO };
        let painter = ui.painter();
        painter.circle(center, radius + 2.0, egui::Color32::WHITE, egui::Stroke::NONE);
        painter.circle(center, radius, color, egui::Stroke::NONE);
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            if count > 9 { "9+".to_string() } else { count.to_string() },
            egui::FontId::proportional(radius * 1.25),
            egui::Color32::WHITE,
        );
    }

    /// Le panneau au-dessus du chat : la bulle, ou le tableau des sessions.
    fn panel(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.anchor else { return };
        let scale = self.look.scale(&self.model);
        // La pointe de la bulle vise le dessus de la tête du chat assis.
        let tip = egui::pos2(anchor.left() + 185.0 * scale, anchor.top() + (TOP + EARS - 4.0) * scale);
        let left = (anchor.right() - PANEL_WIDTH).min(tip.x - 60.0).max(0.0);
        let height = self.panel_height;
        let builder = overlay("Pacha")
            .with_inner_size([PANEL_WIDTH, height])
            .with_position([left, tip.y - height]);
        let (bubble, state, menu, moved) = (self.bubble.clone(), self.state.clone(), self.menu, self.home.is_some());
        // Les drapeaux de la page, peints une fois (à deux fois la taille affichée, pour rester nets).
        if menu && self.page && self.flag_textures.is_empty() {
            for (code, name) in languages() {
                if let Some(pixmap) = flags::flag(code, 40) {
                    let image = egui::ColorImage::from_rgba_premultiplied([40, 40], pixmap.data());
                    self.flag_textures.push((code, name, ctx.load_texture(format!("drapeau-{code}"), image, egui::TextureOptions::LINEAR)));
                }
            }
        }
        // Le personnage de Claude Code, peint à la résolution de l'écran (12 points de haut).
        let ppp = ctx.pixels_per_point();
        if menu && self.page && self.mascot.as_ref().is_none_or(|(known, _)| (*known - ppp).abs() > 0.01) {
            let height = (12.0 * ppp).round().max(5.0) as u32;
            self.mascot = mascot_pixmap(height).map(|pixmap| {
                let image = egui::ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
                (ppp, ctx.load_texture("claude-code", image, egui::TextureOptions::LINEAR))
            });
        }
        let page = (menu && self.page).then(|| PageView {
            coats: self
                .coats
                .names()
                .into_iter()
                .filter_map(|id| {
                    let (main, light) = self.coats.swatch(id)?;
                    Some((id.to_string(), self.texts.get(&format!("coat.{id}")), main, light))
                })
                .collect(),
            prefs: self.prefs.clone(),
            volume: self.volume_draft.unwrap_or(self.prefs.volume),
            startup_on: self.startup_on,
            startup_note: self.startup_note.clone(),
            version: self.version,
            flags: self.flag_textures.iter().map(|(code, name, texture)| (*code, name.clone(), texture.id())).collect(),
            mascot: self.mascot.as_ref().map(|(ppp, texture)| (texture.id(), texture.size_vec2() / *ppp)),
        });
        let tail_x = tip.x - left;
        let trace = self.trace;
        let texts = &self.texts;
        let outcome = ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("pacha-panneau"), builder, |ui, _class| {
            if trace {
                let (hover, pressed, released) = ui.input(|input| (input.pointer.hover_pos(), input.pointer.any_pressed(), input.pointer.any_released()));
                if pressed || released {
                    note(&format!("panneau : pointeur {hover:?}, appui {pressed}, relâche {released}, taille {:?}", ui.max_rect().size()));
                }
            }
            let mut outcome = if let Some(page) = &page {
                settings(ui, page, tail_x, texts)
            } else if menu {
                table(ui, &state, tail_x, moved, texts)
            } else if let Some(bubble) = &bubble {
                speech(ui, bubble, tail_x, texts)
            } else {
                Outcome::default()
            };
            outcome.hovered = ui.input(|input| input.pointer.hover_pos().is_some());
            outcome
        });
        if (outcome.height - self.panel_height).abs() > 0.5 && outcome.height > 0.0 {
            self.panel_height = outcome.height;
            ctx.request_repaint();
        }
        for action in outcome.actions {
            if self.trace {
                note(&format!("geste : {action}"));
            }
            // Une bulle fermée par Jonas disparaît tout de suite : le moteur en prend
            // note mais ne la fait pas cacher lui-même.
            if action["type"] == "bubbleClosed" {
                self.bubble = None;
            }
            self.report(self.cat.action(action));
        }
        if self.trace {
            let controls: Vec<(String, [i32; 4])> = outcome
                .controls
                .iter()
                .map(|(label, rect)| (label.clone(), [rect.left(), rect.top(), rect.width(), rect.height()].map(|value| value.round() as i32)))
                .collect();
            if controls != self.noted {
                for (label, [x, y, width, height]) in &controls {
                    note(&format!("commande « {label} » {x} {y} {width} {height}"));
                }
                self.noted = controls;
            }
        }
        if outcome.settings {
            self.page = true;
            self.startup_note = None;
            self.read_startup();
        }
        if outcome.back {
            self.page = false;
        }
        if let Some(enable) = outcome.startup {
            let result = self.startup.set(&self.startup.target(), enable);
            self.read_startup();
            self.startup_note = startup_note(&self.texts, enable, self.startup_on, result);
        }
        if let Some(volume) = outcome.volume_draft {
            self.volume_draft = Some(volume);
        }
        if let Some(volume) = outcome.try_volume {
            // Le choix part au chef d'orchestre (avec les autres gestes) ; on fait entendre
            // tout de suite le nouveau volume.
            self.volume_draft = None;
            self.voice.set(self.prefs.sound, volume);
            let result = self.voice.play("mrrp");
            if self.trace {
                note(&format!("son : mrrp au volume {volume}{}", result.err().map(|error| format!(" ({error})")).unwrap_or_default()));
            }
        }
        if outcome.close_menu {
            self.menu = false;
        }
        // Fermeture automatique du tableau et de la page : le décompte part quand la souris
        // n'est pas dessus, et reprend complet à chaque sortie ; à l'échéance, ils se ferment.
        if self.menu {
            if outcome.hovered {
                self.panel_deadline = None;
            } else if self.panel_deadline.is_none() {
                self.panel_deadline = self.prefs.close_ms.map(|ms| Instant::now() + Duration::from_millis(u64::from(ms)));
            }
            if let Some(deadline) = self.panel_deadline {
                let now = Instant::now();
                if now >= deadline {
                    self.menu = false;
                    // Une image de plus, sans le panneau : c'est elle qui retire sa fenêtre.
                    ctx.request_repaint();
                    if self.trace {
                        note("panneau : fermé de lui-même");
                    }
                } else {
                    ctx.request_repaint_after(deadline - now);
                }
            }
        }
        if !self.menu {
            self.panel_deadline = None;
        }
        // Une bulle : le moteur décide de sa fin ; il apprend quand la souris y entre ou en sort.
        if !self.menu && self.bubble.is_some() && outcome.hovered != self.bubble_hover {
            self.bubble_hover = outcome.hovered;
            self.report(self.cat.action(json!({"type": "bubbleHover", "on": outcome.hovered})));
        }
        if !self.menu {
            self.page = false;
        }
        if outcome.quit {
            self.quit = true;
        }
    }

    /// Relit auprès du système si le chat est lancé à l'ouverture de session.
    fn read_startup(&mut self) {
        self.startup_on = self.startup.enabled();
        if self.trace {
            note(&format!("réglages : lancement automatique {}", if self.startup_on { "oui" } else { "non" }));
        }
    }
}

impl Stage {
    /// Une image de la fenêtre : la place, le dessin du chat, les gestes, le panneau.
    fn frame_ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.place(frame);
        let at = self.time();
        self.lift_veil(&ctx, frame, at);
        let whole = ui.max_rect();
        // Une demande de jeu attendait de savoir où est l'écran.
        if std::mem::take(&mut self.play_wanted) {
            self.offer_game();
        }
        // La fenêtre est-elle, à cet instant, la bande de jeu ? Elle le devient un peu
        // après le début d'une partie, et le reste un peu après sa fin.
        let wide = self.game.as_ref().is_some_and(|game| game.fills(whole.width(), whole.height()));
        if !wide && self.game.as_ref().is_some_and(|game| game.over) {
            self.game = None;
            self.dirty = true;
        }
        let playing = self.game.as_ref().is_some_and(|game| !game.over);
        let rect = self.cat_rect(whole, at);
        let moving = self.player.moving(at);
        // L'image du chat a toujours la taille de sa fenêtre ordinaire : si celle-ci change
        // (réglage de hauteur appliqué un instant plus tard, échelle de l'écran), on redessine.
        let density = ctx.pixels_per_point();
        let wanted = ((rect.width() * density).round() as u32, (rect.height() * density).round() as u32);
        let resized = self.pixmap.as_ref().is_none_or(|pixmap| (pixmap.width(), pixmap.height()) != wanted);
        // La silhouette (peinte par le processeur) ne sert qu'à la forme d'entrée et à « sur le
        // chat ? » : pendant un jeu ou un transport, la forme couvre déjà tous les écrans.
        let outline_due = moving && at - self.drawn_at >= 0.5;
        if self.game.is_none() && (outline_due || (self.was_moving && !moving) || self.dirty || resized) {
            self.render(&ctx, rect, at);
            self.drawn_at = at;
            self.dirty = false;
            self.shaped = false;
        }
        self.ensure_layers(&ctx);
        // La forme d'entrée suit la silhouette : une fois le mouvement fini, et deux fois par
        // seconde pendant un mouvement qui dure ; et tout de suite quand la fenêtre devient
        // (ou cesse d'être) la bande de jeu.
        #[cfg(all(unix, not(target_os = "macos")))]
        if (!moving && !self.shaped) || (moving && at - self.shape_at > 0.5) || wide != self.was_wide {
            self.shape(frame, ctx.pixels_per_point(), at);
            self.shaped = !moving;
            self.shape_at = at;
        }
        self.was_wide = wide;
        self.was_moving = moving;
        self.interact(&ctx, ui, whole, rect, at, wide, playing);
        // Le dessin vient après les gestes : une prise ou une pose qui fait tomber le voile
        // dans cette image la laisse déjà vide (voir veil.rs).
        if self.veil.is_some() {
            return;
        }
        let rect = self.cat_rect(whole, at);
        self.paint_layers(ui, rect, at);
        // Accroché au mur, tête en haut, la pastille ne tomberait plus sur sa tête.
        if self.game.as_ref().is_none_or(|game| game.wall.is_none()) {
            self.badge(ui, rect, at);
        }
        // Le point rouge, sous la souris.
        if let Some(dot) = self.game.as_ref().filter(|game| !game.over).and_then(|game| game.dot) {
            let painter = ui.painter();
            painter.circle_filled(dot, 11.0, egui::Color32::from_rgba_unmultiplied(0xff, 0x2d, 0x2d, 50));
            painter.circle_filled(dot, 5.5, LASER);
            painter.circle_filled(dot + egui::vec2(-1.6, -1.6), 1.5, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 210));
        }
    }

    /// Les gestes de cette image : la main qui porte, le point rouge, ou le survol, la
    /// caresse, les clics et la prise ; puis le panneau.
    #[allow(clippy::too_many_arguments)]
    fn interact(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, whole: egui::Rect, rect: egui::Rect, at: f64, wide: bool, playing: bool) {
        let response = ui.allocate_rect(whole, egui::Sense::click());
        if self.game.is_some() {
            // Pendant un jeu, la souris est le point rouge ; pendant un transport, la main qui
            // porte le chat : ni survol, ni caresse, ni tableau.
            self.over = false;
            let carrying = self.game.as_ref().is_some_and(|game| game.carried.is_some() || game.falling);
            if carrying {
                self.carry_input(ctx, whole, at);
            } else if playing && wide && self.veil.is_none() {
                self.play_input(ctx, &response, whole, at);
            } else if stalled(playing, wide, self.veil.is_some())
                && let Some(game) = self.game.as_mut().filter(|game| !game.abandoned)
            {
                game.abandoned = true;
                note(&format!("jeu : la fenêtre ({:.0}x{:.0}) n'est pas la bande de jeu ({:.0}x{:.0}), la partie s'arrête",
                    whole.width(), whole.height(), game.terrain.width, game.terrain.height));
                self.report(self.cat.play(None));
            }
            return;
        }

        // Les gestes : survol, caresse (va-et-vient ou molette), clic.
        let pointer = response.hover_pos().filter(|position| self.on_cat(ctx, rect, *position));
        if pointer.is_some() && !self.over {
            self.report(self.cat.gesture("hover"));
        }
        self.over = pointer.is_some();
        let scrolled = pointer.is_some() && ctx.input(|input| input.smooth_scroll_delta.length_sq() > 0.0);
        // Un appui sur le chat : relâché vite, c'est un clic ; maintenu ou déplacé, une prise.
        let (pressed_now, primary_down, latest) = ctx.input(|input| (input.pointer.primary_pressed(), input.pointer.primary_down(), input.pointer.latest_pos()));
        if pressed_now && self.over {
            self.pressed = latest.map(|position| (at, position));
        }
        if let Some((since, from)) = self.pressed {
            if !primary_down {
                self.pressed = None;
            } else if let Some(now) = latest {
                if grip_after(since, at, (now - from).length()) {
                    self.pressed = None;
                    let corner = self.anchor.map_or(whole.min, |anchor| anchor.min);
                    self.start_carry(ctx, corner + (now - whole.min));
                    return;
                }
                ctx.request_repaint_after(Duration::from_secs_f64((since + GRIP_SECONDS - at).max(0.01)));
            }
        }
        let rubbed = self.pressed.is_none() && self.rub.track(pointer.map(|position| position.x), at);
        if rubbed || (scrolled && at - self.rub.last_pet > 0.4) {
            self.rub.last_pet = at;
            self.report(self.cat.gesture("pet"));
        }
        if self.trace && (response.clicked() || response.secondary_clicked()) {
            note(&format!("clic sur la fenêtre du chat (sur le chat : {})", self.over));
        }
        // La pastille et le chat : la main du pointeur dit qu'ils se cliquent (demandes de Jonas
        // du 01/12 pour la pastille, du 02/12/2026 pour le chat) ; la pastille ouvre le tableau
        // comme le chat.
        let on_badge = response.hover_pos().is_some_and(|position| self.on_badge(rect, at, position));
        let hand = self.over || on_badge;
        if hand {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if hand != self.hand {
            self.hand = hand;
            if self.trace {
                note(if hand { "curseur : main" } else { "curseur : flèche" });
            }
        }
        if (response.clicked() || response.secondary_clicked()) && (self.over || on_badge) {
            self.menu = !self.menu;
            self.page = false;
            if self.menu {
                self.report(self.cat.action(json!({"type": "menuOpened"})));
            }
        }
        // Le clic du milieu : jouer au laser.
        if response.middle_clicked() && self.over {
            self.report(self.cat.action(json!({"type": "play"})));
        }

        // Le tableau fermé, par quelque chemin que ce soit (clic sur le chat, bulle, jeu) :
        // son échéance ne vaut plus ; la prochaine ouverture repart d'un décompte neuf.
        if !self.menu {
            self.panel_deadline = None;
        }
        if self.menu || self.bubble.is_some() {
            self.panel(ctx);
        }
    }
}

impl eframe::App for Stage {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.trace {
            // Combien de fois la fenêtre se réveille : au repos, presque jamais.
            self.wakes += 1;
            let now = self.time();
            if now - self.wakes_since >= 5.0 {
                note(&format!("réveils à {now:.1} s : {} en {:.0} s (demandés par animation {}, échéance proche {}, voix {} ; menu : {}, bulle : {} ; voix {:?})",
                    self.wakes, now - self.wakes_since, self.asked[0], self.asked[1], self.asked[2], self.menu, self.bubble.is_some(), self.voice.status()));
                let average = |total: Duration, count: u32| total.as_secs_f64() * 1000.0 / f64::from(count.max(1));
                note(&format!("dessin à {now:.1} s : {} silhouettes peintes, {:.2} ms chacune ; {} passages dans ui (chat assemblé), {:.2} ms chacun",
                    self.drawn.0, average(self.drawn.1, self.drawn.0), self.framed.0, average(self.framed.1, self.framed.0)));
                note(&format!("zones de travail lues {} fois", self.area_reads));
                self.drawn = (0, Duration::ZERO);
                self.framed = (0, Duration::ZERO);
                self.area_reads = 0;
                self.wakes = 0;
                self.asked = [0; 3];
                self.wakes_since = now;
            }
        }
        self.report(self.cat.pump());
        for (method, data) in self.cat.take_views() {
            self.apply_view(&method, &data, ctx);
        }
        let at = self.time();
        for command in self.cat.take_commands() {
            self.apply_command(&command, at, ctx);
        }
        self.player.prune(at);
        let before = self.trace.then(|| self.voice.status());
        if let Some(wait) = self.voice.tick() {
            ctx.request_repaint_after(wait);
            self.asked[2] += 1;
        }
        if let Some(before) = before
            && self.voice.status() != before
        {
            note(&format!("voix à {:.1} s : {:?} → {:?}", self.time(), before, self.voice.status()));
        }
        if self.quit || self.cat.stopped() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Prochain réveil : la prochaine image si quelque chose bouge, à la cadence qu'il lui
        // faut (une respiration endormie se contente de quelques images par seconde) ; et la
        // prochaine échéance du chat. Rien des deux : la fenêtre dort.
        let gliding = self.game.as_ref().is_some_and(|game| game.gliding(at));
        let fps = if gliding { Some(pacha_lib::anim::DEFAULT_FPS) } else { self.player.wanted_fps(at) };
        if let Some(fps) = fps {
            ctx.request_repaint_after(Duration::from_secs_f32(1.0 / fps));
            self.asked[0] += 1;
        }
        if let Some(wait) = self.cat.wait() {
            ctx.request_repaint_after(Duration::from_millis(wait.max(1.0) as u64));
            if wait < 200.0 {
                self.asked[1] += 1;
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let started = Instant::now();
        self.frame_ui(ui, frame);
        self.framed.0 += 1;
        self.framed.1 += started.elapsed();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.voice.stop_all();
        self.report(self.cat.stop());
    }
}

/// La place de la croix « Fermer », en haut à droite d'un cadre : le contenu laisse ce
/// coin libre (titre court sur la première ligne, ou première ligne raccourcie).
const CROSS: f32 = 26.0;

/// Ce que rend le cadre d'une bulle : la hauteur utilisée, et sa croix (place, cliquée).
struct Framed {
    height: f32,
    cross: egui::Rect,
    closed: bool,
}

/// Le cadre d'une bulle, avec sa pointe vers le chat et sa croix « Fermer ».
fn balloon(ui: &mut egui::Ui, tail_x: f32, content: impl FnOnce(&mut egui::Ui)) -> Framed {
    let frame = egui::Frame::new()
        .fill(PAPER)
        .stroke(egui::Stroke::new(1.5, INK))
        .corner_radius(14)
        .inner_margin(egui::Margin::symmetric(14, 11))
        .outer_margin(egui::Margin::same(2));
    let response = frame
        .show(ui, |ui| {
            ui.set_width(PANEL_WIDTH - 2.0 * 14.0 - 2.0 * 2.0 - 3.0);
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            content(ui);
        })
        .response;
    // La pointe : un triangle posé sous le cadre, sans trait à la jointure.
    let base = response.rect.bottom() - 2.0;
    let x = tail_x.clamp(response.rect.left() + 26.0, response.rect.right() - 26.0);
    let (left, right, tip) = (egui::pos2(x - 9.0, base - 1.5), egui::pos2(x + 9.0, base - 1.5), egui::pos2(x + 3.0, base + TAIL));
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(vec![left, right, tip], PAPER, egui::Stroke::NONE));
    painter.line_segment([egui::pos2(left.x, base), tip], egui::Stroke::new(1.5, INK));
    painter.line_segment([egui::pos2(right.x, base), tip], egui::Stroke::new(1.5, INK));
    // La croix, dans le coin haut droit du cadre.
    let cross = egui::Rect::from_center_size(egui::pos2(response.rect.right() - 20.0, response.rect.top() + 19.0), egui::vec2(22.0, 22.0));
    let clicked = ui.interact(cross, ui.scope_id().with("fermer"), egui::Sense::click());
    let painter = ui.painter();
    if clicked.hovered() {
        painter.circle_filled(cross.center(), 11.0, egui::Color32::from_gray(232));
    }
    let (arm, color) = (4.5, if clicked.hovered() { INK } else { MUTED });
    let center = cross.center();
    painter.line_segment([center + egui::vec2(-arm, -arm), center + egui::vec2(arm, arm)], egui::Stroke::new(1.8, color));
    painter.line_segment([center + egui::vec2(-arm, arm), center + egui::vec2(arm, -arm)], egui::Stroke::new(1.8, color));
    Framed { height: response.rect.height() + TAIL + 2.0, cross, closed: clicked.clicked() }
}

/// La bulle : ce que le chat a à dire, et de quoi lui répondre.
fn speech(ui: &mut egui::Ui, bubble: &Bubble, tail_x: f32, texts: &Texts) -> Outcome {
    let mut outcome = Outcome::default();
    let framed = balloon(ui, tail_x, |ui| {
        for (index, line) in bubble.lines.iter().enumerate() {
            if index == 0 {
                // La première ligne s'arrête avant la croix.
                let text = egui::RichText::new(line).size(15.0).color(INK);
                let width = ui.available_width() - CROSS;
                ui.allocate_ui(egui::vec2(width, 0.0), |ui| ui.add(egui::Label::new(text).wrap()));
            } else {
                ui.add(egui::Label::new(egui::RichText::new(line).size(13.0).color(MUTED)).wrap());
            }
        }
        if !bubble.choices.is_empty() {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                for (index, (label, action)) in bubble.choices.iter().enumerate() {
                    // La première réponse est celle qu'on propose ; les autres, en retrait.
                    let text = egui::RichText::new(label).size(13.0).color(if index == 0 { INK } else { MUTED });
                    let response = ui.button(text);
                    outcome.controls.push((label.clone(), response.rect));
                    if response.clicked() {
                        outcome.actions.push(action.clone());
                        outcome.actions.push(json!({"type": "bubbleClosed", "id": bubble.id}));
                    }
                }
            });
        }
        if bubble.actions {
            ui.horizontal(|ui| {
                let seen = egui::RichText::new(texts.get("bubble.seen")).size(13.0).color(if bubble.urgent { URGENT } else { INK });
                if ui.button(seen).clicked() {
                    outcome.actions.push(match &bubble.session {
                        Some(session) => json!({"type": "seen", "sessionId": session}),
                        None => json!({"type": "bubbleClosed", "id": bubble.id}),
                    });
                }
            });
        }
    });
    outcome.height = framed.height;
    outcome.controls.push((texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.actions.push(json!({"type": "bubbleClosed", "id": bubble.id}));
    }
    outcome
}

/// Le tableau : les sessions, les quotas, et ses boutons (laser, réglages, tout vu, quitter).
/// `moved` : un jeu a laissé le chat ailleurs que dans son coin.
fn table(ui: &mut egui::Ui, state: &Value, tail_x: f32, moved: bool, texts: &Texts) -> Outcome {
    let mut outcome = Outcome::default();
    let framed = balloon(ui, tail_x, |ui| {
        // Un titre court : le coin haut droit reste à la croix.
        ui.label(egui::RichText::new(texts.get("table.title")).size(12.5).color(MUTED));
        let sessions = state["sessions"].as_array().cloned().unwrap_or_default();
        if sessions.is_empty() {
            ui.label(egui::RichText::new(texts.get("table.empty")).size(14.0).color(INK));
        }
        for session in sessions.iter().take(8) {
            ui.horizontal(|ui| {
                let color = match session["state"].as_str() {
                    Some("permission" | "question" | "failed") => URGENT,
                    Some("done") => INFO,
                    Some("busy") => CALM,
                    _ => MUTED,
                };
                let dot = if session["seen"] == true { egui::Color32::from_gray(200) } else { color };
                let (spot, _) = ui.allocate_exact_size(egui::vec2(11.0, 16.0), egui::Sense::hover());
                ui.painter().circle_filled(spot.center(), 4.5, dot);
                let name = session["name"].as_str().unwrap_or("session");
                ui.add(egui::Label::new(egui::RichText::new(name).size(13.5).color(INK)).truncate());
            });
            ui.horizontal(|ui| {
                ui.add_space(21.0);
                let label = format!("{} · {}", session["label"].as_str().unwrap_or(""), session["sinceText"].as_str().unwrap_or(""));
                ui.label(egui::RichText::new(label).size(12.0).color(MUTED));
                let unseen = session["seen"] == false && matches!(session["state"].as_str(), Some("permission" | "question" | "failed" | "done"));
                if unseen && ui.small_button(texts.get("bubble.seen")).clicked() {
                    outcome.actions.push(json!({"type": "seen", "sessionId": session["id"]}));
                }
            });
        }
        if sessions.len() > 8 {
            ui.label(egui::RichText::new(texts.fill("table.more", &[("n", &(sessions.len() - 8).to_string())])).size(12.0).color(MUTED));
        }

        if let Some(line) = quota_line(texts, state["quota"]["fiveHour"]["pct"].as_f64(), state["quota"]["sevenDay"]["pct"].as_f64()) {
            ui.label(egui::RichText::new(line).size(12.0).color(MUTED));
        }
        // « Silence » et « Discret » ne sont plus dans le tableau (demande de Jonas du
        // 28/11/2026) : ils restent en commandes, `pacha silence` et `pacha discret`.
        ui.separator();
        // Les gestes d'abord ; puis « Réglages », juste avant « Quitter » (demande de Jonas
        // du 01/12/2026), qui se distingue en framboise.
        ui.horizontal(|ui| {
            if ui.button(egui::RichText::new(texts.get("table.play")).size(12.5)).clicked() {
                outcome.actions.push(json!({"type": "play"}));
                outcome.close_menu = true;
            }
            if ui.button(egui::RichText::new(texts.get("table.allSeen")).size(12.5)).clicked() {
                outcome.actions.push(json!({"type": "seenAll"}));
            }
            if moved && ui.button(egui::RichText::new(texts.get("table.home")).size(12.5)).clicked() {
                outcome.actions.push(json!({"type": "resetHome"}));
            }
        });
        ui.horizontal(|ui| {
            let label = texts.get("table.settings");
            let button = ui.button(egui::RichText::new(&label).size(12.5));
            outcome.controls.push((label, button.rect));
            if button.clicked() {
                outcome.settings = true;
            }
            let label = texts.get("table.quit");
            let button = ui.add(egui::Button::new(egui::RichText::new(&label).size(12.5).color(QUIT)).fill(QUIT_FILL));
            outcome.controls.push((label, button.rect));
            if button.clicked() {
                outcome.quit = true;
            }
        });
        if let Some(health) = state["health"].as_str() {
            ui.label(egui::RichText::new(health).size(10.5).color(MUTED));
        }
    });
    outcome.height = framed.height;
    outcome.controls.push((texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.close_menu = true;
    }
    outcome
}

/// Ce que la page dit sous la case du lancement automatique, après une demande : l'erreur
/// s'il y en a une ; sinon, si le système n'en a rien fait, que la demande n'a pas pris.
fn startup_note(texts: &Texts, wanted: bool, now: bool, result: Result<String, String>) -> Option<String> {
    match result {
        Err(error) => Some(error),
        Ok(_) if wanted != now => Some(texts.get("settings.refused")),
        Ok(_) => None,
    }
}

/// Le personnage de Claude Code, d'après le logo que Claude Code dessine dans le terminal en
/// quarts de bloc (« ▐▛███▜▌ / ▝▜█████▛▘ / ▘▘ ▝▝ ») : un caractère fait deux pixels de large
/// et deux de haut, d'où 18 × 5 ici (la dernière demi-ligne est vide). « o » : un œil (un trou
/// dans le logo, rempli de foncé pour se voir sur la pastille claire). Montré après « Branché
/// sur Claude Code » (choix de Jonas du 02/12/2026, parmi trois maquettes) ; c'est la marque
/// d'Anthropic : pour l'usage personnel de Pacha.
const CLAUDE_MASCOT: [&str; 5] = [
    "...############...",
    "...##o######o##...",
    ".################.",
    "...############...",
    "....#.#....#.#....",
];
/// L'orange de Claude.
const CLAUDE_ORANGE: egui::Color32 = egui::Color32::from_rgb(0xd9, 0x77, 0x57);

/// Le personnage de Claude Code peint en `height` pixels de haut, d'un seul tenant (ses
/// pixels sont deux fois plus hauts que larges, comme ceux d'un terminal) : une seule forme
/// lissée, sans les coutures que laissent des carrés peints un à un.
fn mascot_pixmap(height: u32) -> Option<Pixmap> {
    use pacha_lib::tiny_skia::{FillRule, Paint, PathBuilder, Rect, Transform};
    let cell_h = height as f32 / CLAUDE_MASCOT.len() as f32;
    let cell_w = cell_h / 2.0;
    let mut pixmap = Pixmap::new((cell_w * CLAUDE_MASCOT[0].len() as f32).ceil() as u32, height)?;
    // Le corps (yeux compris), puis les yeux par-dessus.
    for (marks, color) in [("#o", CLAUDE_ORANGE), ("o", INK)] {
        let mut builder = PathBuilder::new();
        for (row, line) in CLAUDE_MASCOT.iter().enumerate() {
            for (column, mark) in line.chars().enumerate() {
                if marks.contains(mark) {
                    builder.push_rect(Rect::from_xywh(column as f32 * cell_w, row as f32 * cell_h, cell_w, cell_h)?);
                }
            }
        }
        let mut paint = Paint::default();
        paint.set_color_rgba8(color.r(), color.g(), color.b(), 255);
        paint.anti_alias = true;
        pixmap.fill_path(&builder.finish()?, &paint, FillRule::Winding, Transform::identity(), None);
    }
    Some(pixmap)
}

/// Un drapeau de langue, rond comme une pastille de pelage, cerclé s'il est choisi.
fn flag_button(ui: &mut egui::Ui, texture: egui::TextureId, chosen: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    let (center, radius) = (rect.center(), 10.0);
    let painter = ui.painter();
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(texture, egui::Rect::from_center_size(center, egui::vec2(2.0 * radius, 2.0 * radius)), uv, egui::Color32::WHITE);
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, INK));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, INK));
    }
    response
}

/// Une pastille de pelage : moitié couleur principale, moitié claire ; cerclée si choisie.
fn swatch(ui: &mut egui::Ui, main: [u8; 3], light: [u8; 3], chosen: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    let color = |rgb: [u8; 3]| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let (center, radius) = (rect.center(), 10.0);
    let painter = ui.painter();
    painter.circle_filled(center, radius, color(light));
    let half: Vec<egui::Pos2> = (0..=20)
        .map(|step| {
            let angle = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * step as f32 / 20.0;
            center + egui::vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(half, color(main), egui::Stroke::NONE));
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, INK));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, INK));
    }
    response
}

/// La ligne des quotas du tableau, en français « Quota - 5 h : 8 % · 7 j : 78 % » (tiret
/// simple, demande de Jonas du 01/12/2026) ; rien sans quota connu.
fn quota_line(texts: &Texts, five_hour: Option<f64>, seven_day: Option<f64>) -> Option<String> {
    let part = |label: &str, pct: f64| texts.fill("table.quotaPart", &[("label", &texts.get(label)), ("pct", &format!("{pct:.0}"))]);
    let parts: Vec<String> = [five_hour.map(|pct| part("quota.5h", pct)), seven_day.map(|pct| part("quota.7d", pct))].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| texts.fill("table.quota", &[("parts", &parts.join(" · "))]))
}

/// La page des réglages : lancement à l'ouverture de session, pelage, motif, sons.
fn settings(ui: &mut egui::Ui, view: &PageView, tail_x: f32, texts: &Texts) -> Outcome {
    let mut outcome = Outcome::default();
    let text = |label: &str| egui::RichText::new(label).size(12.5).color(INK);
    let framed = balloon(ui, tail_x, |ui| {
        ui.label(egui::RichText::new(texts.get("settings.title")).size(14.5).strong().color(INK));
        ui.add_space(2.0);
        let mut on = view.startup_on;
        let label = texts.get("settings.startup");
        let response = ui.checkbox(&mut on, text(&label));
        outcome.controls.push((label, response.rect));
        if response.changed() {
            outcome.startup = Some(on);
        }
        if let Some(note) = &view.startup_note {
            ui.label(egui::RichText::new(note).size(10.5).color(MUTED));
        }
        // Le branchement sur Claude Code : un bouton tant qu'il n'est pas fait.
        match view.prefs.hooked {
            Some(false) => {
                let label = texts.get("settings.hookup");
                let response = ui.button(text(&label));
                outcome.controls.push((label, response.rect));
                if response.clicked() {
                    outcome.actions.push(json!({"type": "hookup"}));
                }
            }
            Some(true) => {
                // Une pastille vert d'eau, son voyant allumé : branché, sans phrase de plus.
                let pill = egui::Frame::new().fill(WIRED_FILL).corner_radius(9).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.0, WIRED_FILL.lerp_to_gamma(CALM, 0.45));
                        ui.painter().circle_filled(dot.center(), 2.6, CALM);
                        ui.label(egui::RichText::new(texts.get("settings.hooked")).size(12.0).color(WIRED));
                        if let Some((texture, size)) = view.mascot {
                            ui.image((texture, size));
                        }
                    });
                });
                outcome.controls.push((texts.get("settings.hooked"), pill.response.rect));
            }
            None => {}
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(text(&texts.get("settings.coat")));
            for (id, label, main, light) in &view.coats {
                let response = swatch(ui, *main, *light, *id == view.prefs.coat).on_hover_text(label.as_str());
                outcome.controls.push((label.clone(), response.rect));
                if response.clicked() && *id != view.prefs.coat {
                    outcome.actions.push(json!({"type": "coat", "value": id}));
                }
            }
        });
        ui.label(text(&texts.get("settings.pattern")));
        ui.horizontal_wrapped(|ui| {
            for (id, _, _) in builtin::PATTERNS {
                let label = texts.get(&format!("pattern.{id}"));
                let response = ui.selectable_label(id == view.prefs.pattern, text(&label));
                outcome.controls.push((label, response.rect));
                if response.clicked() && id != view.prefs.pattern {
                    outcome.actions.push(json!({"type": "pattern", "value": id}));
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut sound = view.prefs.sound;
            let label = texts.get("settings.sound");
            let response = ui.checkbox(&mut sound, text(&label));
            outcome.controls.push((label, response.rect));
            if response.changed() {
                outcome.actions.push(json!({"type": "sound", "value": sound}));
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new(texts.get("settings.volume")).size(12.0).color(MUTED));
            let mut volume = view.volume;
            ui.spacing_mut().slider_width = 110.0;
            let response = ui.add(egui::Slider::new(&mut volume, 0..=100).show_value(false));
            outcome.controls.push((texts.get("settings.volume"), response.rect));
            if response.changed() {
                outcome.volume_draft = Some(volume);
            }
            // Lâché (ou un simple clic sur le rail) : le choix est fait.
            if response.drag_stopped() || response.clicked() {
                outcome.try_volume = Some(volume);
                outcome.actions.push(json!({"type": "volume", "value": volume}));
            }
        });
        ui.horizontal(|ui| {
            let label = texts.get("settings.close");
            ui.label(text(&label));
            let mut index = close_index(view.prefs.close_ms);
            ui.spacing_mut().slider_width = 120.0;
            let response = ui.add(egui::Slider::new(&mut index, 0..=CLOSE_CHOICES.len() - 1).show_value(false));
            outcome.controls.push((label, response.rect));
            ui.label(egui::RichText::new(close_label(texts, CLOSE_CHOICES[index])).size(12.0).color(MUTED));
            if response.changed() {
                outcome.actions.push(json!({"type": "closeMs", "value": CLOSE_CHOICES[index]}));
            }
        });
        // La langue : un drapeau rond par langue, son nom au survol (demande de Jonas du
        // 02/12/2026 : pas d'« Automatique », et plus joli que des mots).
        ui.horizontal(|ui| {
            ui.label(text(&texts.get("settings.language")));
            for (code, name, texture) in &view.flags {
                let response = flag_button(ui, *texture, *code == view.prefs.language_shown).on_hover_text(name.as_str());
                outcome.controls.push((name.clone(), response.rect));
                if response.clicked() && *code != view.prefs.language {
                    outcome.actions.push(json!({"type": "language", "value": code}));
                }
            }
        });
        ui.add_space(2.0);
        // Une rangée de hauteur fixe : une mise en page de droite à gauche prendrait toute
        // la hauteur libre, et la bulle grandirait à chaque image.
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = texts.get("settings.back");
            let response = ui.button(text(&label));
            outcome.controls.push((label, response.rect));
            if response.clicked() {
                outcome.back = true;
            }
            // À gauche, la version : petite et pâle, comme une signature.
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let label = egui::RichText::new(format!("Pacha {}", view.version)).size(10.5).italics().color(MUTED);
                let response = ui.label(label);
                outcome.controls.push((format!("version {}", view.version), response.rect));
            });
        });
    });
    outcome.height = framed.height;
    outcome.controls.push((texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.close_menu = true;
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::{CLAUDE_MASCOT, mascot_pixmap, CLOSE_CHOICES, Insets, Motion, Prefs, choices, cling_support, close_index, close_label, fall, grip_after, quota_line, reserved, stalled, startup_note, work_screen};
    use pacha_lib::texts::Texts;
    use eframe::egui;

    #[test]
    fn une_partie_dont_la_fenetre_n_est_pas_la_bande_de_jeu_s_arrete() {
        // Jonas, 01/12/2026 : « des fois quand je lance jouer au laser ça bug tout est figé et
        // pas de laser ». La fenêtre couvre les écrans et prend les clics, sans point rouge.
        assert!(stalled(true, false, false), "partie, fenêtre pas la bande, voile levé");
        assert!(!stalled(true, false, true), "sous le voile, elle est en train de changer");
        assert!(!stalled(true, true, false), "la bande : le jeu va");
        assert!(!stalled(false, false, false), "pas de partie");
    }

    #[test]
    fn au_mur_les_pattes_sont_a_la_hauteur_du_noyau() {
        // À l'échelle 0,5 : au départ, la queue ne passe pas sous le sol ; plus haut, le point
        // d'appui est 40 points sous la hauteur visée (la tête 70 au-dessus de lui).
        assert_eq!(cling_support(0.0, 0.5), 110.0);
        assert_eq!(cling_support(500.0, 0.5), 460.0);
    }

    #[test]
    fn la_zone_utile_retire_les_quatre_bords() {
        // Un écran de 1280 × 720 points, une barre de 27 points en haut (celle de GNOME).
        let screen = work_screen((0, 0), (1280, 720), Insets { left: 0, top: 27, right: 0, bottom: 0 }, 1.0);
        assert_eq!((screen.left, screen.top, screen.width, screen.height), (0.0, 27.0, 1280.0, 693.0));
        // À l'échelle 2 (pixels doubles), un dock de 80 pixels à gauche, une barre de 60 en bas.
        let screen = work_screen((100, 0), (2560, 1440), Insets { left: 80, top: 0, right: 0, bottom: 60 }, 2.0);
        assert_eq!((screen.left, screen.top, screen.width, screen.height), (90.0, 0.0, 1240.0, 690.0));
    }

    #[test]
    fn les_zones_de_travail_de_gnome_se_prennent_ecran_par_ecran() {
        // Ce que GNOME annonce chez Jonas : une zone par écran (_GTK_WORKAREAS), puis la zone
        // de tous les écrans à la fois (_NET_WORKAREA).
        let announced = [(1969, 32, 1871, 1048), (3840, 0, 1920, 1200), (0, 0, 1920, 1080), (0, 32, 5760, 1168)];
        assert_eq!(reserved((1920, 0), (1920, 1080), 1.0, &announced), Insets { left: 49, top: 32, right: 0, bottom: 0 }, "le dock et la barre");
        assert_eq!(reserved((0, 0), (1920, 1080), 1.0, &announced), Insets::default());
        assert_eq!(reserved((3840, 0), (1920, 1200), 1.0, &announced), Insets::default());
        // Sans zones par écran : la zone de tous les écrans, coupée à celui-ci.
        assert_eq!(reserved((0, 0), (1920, 1080), 1.0, &[(0, 32, 5760, 1168)]), Insets { left: 0, top: 32, right: 0, bottom: 0 });
        // Un seul écran, comme aujourd'hui.
        assert_eq!(reserved((0, 0), (1280, 720), 1.0, &[(0, 27, 1280, 693)]), Insets { left: 0, top: 27, right: 0, bottom: 0 });
        assert_eq!(reserved((0, 0), (1280, 720), 1.0, &[]), Insets::default());
    }

    #[test]
    fn un_appui_maintenu_ou_deplace_attrape_le_chat() {
        assert!(!grip_after(10.0, 10.299, 5.0), "299 ms et 5 points : encore un clic");
        assert!(grip_after(10.0, 10.3, 0.0), "300 ms : attrapé");
        assert!(grip_after(10.0, 10.05, 6.0), "6 points : attrapé");
    }

    #[test]
    fn une_chute_accelere() {
        let drop = fall((100.0, 500.0), 100.0, 2.0);
        assert!((drop.seconds - (2.0 * 400.0 / 2500.0_f64).sqrt()).abs() < 1e-6, "{}", drop.seconds);
        let (x, y) = drop.at(2.0 + drop.seconds / 2.0);
        assert!((x - 100.0).abs() < 1e-3 && (y - 400.0).abs() < 0.5, "à mi-temps, le quart de la hauteur : ({x}, {y})");
        assert_eq!(drop.at(2.0 + drop.seconds + 0.01), (100.0, 100.0));
        assert!(drop.gliding(2.0 + drop.seconds / 2.0) && !drop.gliding(2.0 + drop.seconds + 0.01));
    }

    #[test]
    fn lache_sous_son_sol_il_s_y_pose_aussitot() {
        // Lâché plus bas que le sol de l'écran sous lui (un recoin sans écran, sous l'écran
        // du milieu chez Jonas) : il est posé sur ce sol, sans chute.
        let drop = fall((2500.0, 50.0), 120.0, 0.0);
        assert_eq!(drop.at(0.0), (2500.0, 120.0));
        assert!(!drop.gliding(0.0));
    }

    #[test]
    fn un_saut_suit_une_parabole() {
        let leap = Motion { from: (100.0, 0.0), to: (300.0, 0.0), peak: 80.0, start: 10.0, seconds: 1.0, fall: false };
        let (x, y) = leap.at(10.5);
        assert!((x - 200.0).abs() <= 1.0 && (y - 80.0).abs() <= 1.0, "({x}, {y})");
        assert_eq!(leap.at(11.0), (300.0, 0.0));
        assert_eq!(leap.at(9.0), (100.0, 0.0));
        // D'un mur vers le sol : le sommet est au-dessus du plus haut des deux bouts.
        let drop = Motion { from: (0.0, 200.0), to: (0.0, 0.0), peak: 0.0, start: 0.0, seconds: 1.0, fall: false };
        assert_eq!(drop.at(0.5), (0.0, 100.0));
        assert!(leap.gliding(10.5) && !leap.gliding(11.0));
    }

    #[test]
    fn les_crans_de_fermeture() {
        assert_eq!(CLOSE_CHOICES.len(), 8);
        assert_eq!(CLOSE_CHOICES[0], Some(5000));
        assert_eq!(CLOSE_CHOICES[7], None);
        let (fr, en, ja) = (Texts::new("fr"), Texts::new("en"), Texts::new("ja"));
        assert_eq!([close_label(&fr, Some(5000)), close_label(&fr, Some(60000)), close_label(&fr, None)], ["5 s", "1 min", "Jamais"]);
        assert_eq!([close_label(&en, Some(30000)), close_label(&en, Some(180000)), close_label(&en, None)], ["30 s", "3 min", "Never"]);
        assert_eq!([close_label(&ja, Some(5000)), close_label(&ja, Some(120000)), close_label(&ja, None)], ["5秒", "2分", "しない"]);
        assert_eq!(close_index(Some(10000)), 1);
        assert_eq!(close_index(None), 7);
        assert_eq!(close_index(Some(12345)), 1, "une valeur hors crans : 10 s");
    }

    #[test]
    fn la_fermeture_dans_les_choix() {
        let coats = pacha_lib::coat::Coats::parse(pacha_lib::builtin::COATS).unwrap();
        assert_eq!(Prefs::from(&serde_json::json!({"closeMs": null}), &coats).close_ms, None);
        assert_eq!(Prefs::from(&serde_json::json!({"closeMs": 60000}), &coats).close_ms, Some(60000));
        assert_eq!(Prefs::from(&serde_json::json!({}), &coats).close_ms, Some(10000));
    }

    #[test]
    fn une_demande_de_demarrage_sans_effet_se_dit() {
        let fr = Texts::new("fr");
        assert_eq!(startup_note(&fr, true, true, Ok("lancé".into())), None);
        assert_eq!(startup_note(&fr, false, false, Ok("rien".into())), None);
        assert_eq!(startup_note(&fr, true, false, Err("refusé".into())).as_deref(), Some("refusé"));
        let silent = startup_note(&Texts::new("fr"), true, false, Ok("lancé".into())).expect("une note");
        assert!(silent.contains("pas pris"), "{silent}");
        let silent = startup_note(&Texts::new("en"), true, false, Ok("launched".into())).expect("une note");
        assert!(silent.contains("did not accept"), "{silent}");
    }
    use pacha_lib::builtin;
    use pacha_lib::coat::Coats;
    use serde_json::json;

    #[test]
    fn prefs_abimees_donnent_les_defauts() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        let prefs = Prefs::from(&json!({"coat": "zebre", "pattern": null, "volume": 300}), &coats);
        assert_eq!((prefs.coat.as_str(), prefs.pattern.as_str(), prefs.sound, prefs.volume), ("taupe", "taches", true, 50));
        let prefs = Prefs::from(&json!({"coat": "roux", "pattern": "tigre", "sound": false, "volume": 30}), &coats);
        assert_eq!((prefs.coat.as_str(), prefs.pattern.as_str(), prefs.sound, prefs.volume), ("roux", "tigre", false, 30));
        let prefs = Prefs::from(&serde_json::Value::Null, &coats);
        assert_eq!((prefs.coat.as_str(), prefs.pattern.as_str(), prefs.sound, prefs.volume), ("taupe", "taches", true, 50));
    }

    #[test]
    fn la_ligne_des_quotas_prend_un_tiret_simple() {
        assert_eq!(quota_line(&Texts::new("fr"), Some(8.0), Some(78.0)).as_deref(), Some("Quota - 5 h : 8 % · 7 j : 78 %"));
        assert_eq!(quota_line(&Texts::new("en"), Some(8.0), None).as_deref(), Some("Quota - 5h: 8%"));
        assert_eq!(quota_line(&Texts::new("ja"), None, Some(78.4)).as_deref(), Some("利用枠 - 7日：78%"));
        assert_eq!(quota_line(&Texts::new("fr"), None, None), None);
    }

    #[test]
    fn la_langue_se_lit_dans_les_choix() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        let prefs = Prefs::from(&json!({"language": "en", "languageShown": "en", "languageSystem": "ja"}), &coats);
        assert_eq!((prefs.language.as_str(), prefs.language_shown.as_str(), prefs.language_system.as_str()), ("en", "en", "ja"));
        let prefs = Prefs::from(&json!({"language": "klingon", "languageShown": 3}), &coats);
        assert_eq!((prefs.language.as_str(), prefs.language_shown.as_str(), prefs.language_system.as_str()), ("en", "en", "en"));
    }

    /// Le personnage de Claude Code, tel que son logo en quarts de bloc le dessine :
    /// « ▐▛███▜▌ / ▝▜█████▛▘ / ▘▘ ▝▝ ».
    #[test]
    fn le_personnage_de_claude_code_suit_son_logo() {
        assert_eq!(CLAUDE_MASCOT.len(), 5, "deux lignes de caractères pour le corps, une demi pour les pattes");
        assert!(CLAUDE_MASCOT.iter().all(|row| row.len() == 18), "neuf caractères de deux pixels");
        for row in CLAUDE_MASCOT {
            assert_eq!(row.chars().rev().collect::<String>().as_str(), row, "symétrique : {row}");
        }
        let count = |mark: char| CLAUDE_MASCOT.iter().map(|row| row.chars().filter(|c| *c == mark).count()).sum::<usize>();
        assert_eq!(count('o'), 2, "deux yeux");
        assert_eq!(CLAUDE_MASCOT[4].chars().filter(|c| *c == '#').count(), 4, "quatre pattes");
        assert_eq!(CLAUDE_MASCOT[2].chars().position(|c| c == '#'), Some(1), "les bras dépassent du corps");
    }

    /// Peint d'un seul tenant : pas de jour entre ses pixels (rendu du 02/12 : des carrés
    /// peints un à un laissaient des rayures claires).
    #[test]
    fn le_personnage_est_peint_sans_couture() {
        let pixmap = mascot_pixmap(24).expect("peint");
        assert_eq!(pixmap.height(), 24);
        assert_eq!(pixmap.width(), 44, "18 colonnes de 2,4 pixels, arrondi au-dessus");
        // La ligne des bras (la troisième) : pleine d'un bout à l'autre du corps.
        for x in 3..40 {
            let alpha = pixmap.pixel(x, 12).unwrap().alpha();
            assert!(alpha > 230, "couture en x = {x} (opacité {alpha})");
        }
        // Les yeux sont foncés, le corps orange.
        let eye = pixmap.pixel((5.5 * 2.4) as u32, 7).unwrap().demultiply();
        assert!(eye.red() < 120, "œil : {eye:?}");
        let body = pixmap.pixel(20, 7).unwrap().demultiply();
        assert!(body.red() > 180 && body.blue() < 120, "corps : {body:?}");
    }

    #[test]
    fn chaque_pelage_et_chaque_motif_a_son_nom_dans_chaque_langue() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        for code in ["fr", "en", "ja"] {
            let texts = Texts::new(code);
            for id in coats.names() {
                assert!(texts.has(&format!("coat.{id}")), "{code} coat.{id}");
            }
            for (id, _, _) in builtin::PATTERNS {
                assert!(texts.has(&format!("pattern.{id}")), "{code} pattern.{id}");
            }
        }
    }

    /// Le japonais n'a pas d'espaces : une ligne de bulle doit pourtant se couper dans sa largeur.
    #[test]
    fn une_ligne_japonaise_se_coupe_dans_la_bulle() {
        let ctx = egui::Context::default();
        let line = "お邪魔してすみません。セッションが許可をお待ちです。ターミナルに戻らなくても、ここから確認できます。";
        let mut size = egui::Vec2::ZERO;
        let mut rows = 0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.ctx().fonts_mut(|fonts| fonts.layout(line.to_string(), egui::FontId::proportional(15.0), egui::Color32::BLACK, 240.0));
            size = galley.size();
            rows = galley.rows.len();
        });
        // Pas de carte graphique ici : les textures produites ne vont nulle part.
        output.textures_delta.clear();
        assert!(rows > 1, "{rows} ligne(s)");
        assert!(size.x <= 241.0, "largeur {}", size.x);
    }

    #[test]
    fn le_branchement_se_lit_dans_les_choix() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        assert_eq!(Prefs::from(&json!({"hooked": false}), &coats).hooked, Some(false));
        assert_eq!(Prefs::from(&json!({"hooked": true}), &coats).hooked, Some(true));
        assert_eq!(Prefs::from(&json!({"hooked": null}), &coats).hooked, None);
        assert_eq!(Prefs::from(&json!({}), &coats).hooked, None);
    }

    #[test]
    fn les_reponses_d_une_bulle_se_lisent() {
        let data = json!({"choices": [
            {"label": "Brancher", "action": {"type": "hookup"}},
            {"label": "Plus tard", "action": {"type": "hookupLater"}},
            {"label": 3, "action": {"type": "x"}},
            {"label": "Sans action"},
        ]});
        let read = choices(&data);
        assert_eq!(read, [("Brancher".to_string(), json!({"type": "hookup"})), ("Plus tard".to_string(), json!({"type": "hookupLater"}))]);
        assert!(choices(&json!({"choices": null})).is_empty());
    }
}
