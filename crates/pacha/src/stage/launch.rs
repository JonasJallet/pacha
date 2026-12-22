use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use pacha_core::brain::WindowSettings;
use pacha_desk::paths::{LOCK, Paths};
use pacha_desk::sound;
use pacha_puppet::builtin;
use pacha_puppet::skin::Model;
use serde_json::Map;

use super::window::{Look, overlay};
use super::{Stage, note};
use crate::voice::Voice;

pub(crate) fn run(paths: Paths, version: &'static str) -> Result<(), String> {
    if paths.config.join("stop").exists() {
        note("the cat is stopped: \"pacha start\" to restart it");
        return Ok(());
    }
    let instance = take_the_lock(&paths)?;
    let model = Arc::new(Model::parse(builtin::RIG, builtin::MOVES)?);
    let look = Look::from(&WindowSettings::read(&Map::new()));
    let reader = sound::pick(
        std::env::var_os("PACHA_SOUND_PLAYER").map(std::path::PathBuf::from),
        sound::on_path,
    );
    let voice = Voice::new(paths.state.join("sounds"), reader);
    let options = window_options(look.window(&model));
    eframe::run_native(
        "pacha",
        options,
        Box::new(move |creation| {
            let ctx = &creation.egui_ctx;
            dress(ctx);
            let mut stage = Stage::new(ctx, &paths, version, instance, model, voice)?;
            stage.trace = std::env::var_os("PACHA_TRACE").is_some();
            #[cfg(all(unix, not(target_os = "macos")))]
            stage.connect_to_x11(ctx);
            Ok(Box::new(stage))
        }),
    )
    .map_err(|error| error.to_string())
}

fn take_the_lock(paths: &Paths) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(&paths.state)
        .map_err(|error| format!("{}: {error}", paths.state.display()))?;
    let instance =
        std::fs::File::create(paths.state.join(LOCK)).map_err(|error| error.to_string())?;
    let mut held = instance.try_lock().is_ok();
    for _ in 0..10 {
        if held {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
        held = instance.try_lock().is_ok();
    }
    if !held {
        return Err("the cat is already running (only one at a time)".into());
    }
    Ok(instance)
}

fn window_options(size: egui::Vec2) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: overlay("Pacha").with_inner_size(size),
        renderer: eframe::Renderer::Glow,
        event_loop_builder: Some(Box::new(|builder| {
            #[cfg(all(unix, not(target_os = "macos")))]
            if std::env::var_os("DISPLAY").is_some() && std::env::var_os("PACHA_WAYLAND").is_none()
            {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            }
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
    }
}

fn dress(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::light());
    let japanese = crate::fonts::install(ctx);
    if std::env::var_os("PACHA_TRACE").is_some() {
        note(&format!(
            "Japanese font: {}",
            japanese.map_or("none".into(), |path| path.display().to_string())
        ));
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Stage {
    fn connect_to_x11(&mut self, ctx: &egui::Context) {
        self.shaper = crate::platform::x11::Shaper::new();
        let waker = ctx.clone();
        self.monitors = (std::env::var_os("DISPLAY").is_some()
            && std::env::var_os("PACHA_WAYLAND").is_none())
        .then(|| crate::platform::x11::Monitors::new(move || waker.request_repaint()))
        .flatten();
    }
}
