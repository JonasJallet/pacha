use eframe::egui;
use pacha_puppet::skin::Model;
use serde_json::Value;

#[cfg(all(unix, not(target_os = "macos")))]
use super::cat::badge_square;
use super::motion::Motion;
use super::{Stage, note};
use crate::floor::{Area, floor_at, home_area};
use crate::veil::{After, Veil};

pub(super) const TOP: f32 = 70.0;
pub(super) const RIGHT: f32 = 40.0;
pub(super) const BELOW: f32 = 14.0;
pub(super) const EARS: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Look {
    pub(super) height: f32,
    pub(super) margin_right: f32,
    pub(super) margin_bottom: f32,
}

impl Look {
    pub(super) fn from(settings: &Value) -> Look {
        let number = |key: &str, default: f32| {
            settings
                .get(key)
                .and_then(Value::as_f64)
                .map_or(default, |value| value as f32)
        };
        Look {
            height: number("height", 130.0).clamp(80.0, 600.0),
            margin_right: number("marginRight", 48.0).max(0.0),
            margin_bottom: number("marginBottom", 0.0).max(0.0),
        }
    }

    pub(super) fn scale(&self, model: &Model) -> f32 {
        self.height / (model.ground - EARS)
    }

    pub(super) fn window(&self, model: &Model) -> egui::Vec2 {
        let scale = self.scale(model);
        egui::vec2(
            ((model.canvas.0 + RIGHT) * scale).round(),
            ((model.ground + BELOW + TOP) * scale).round(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Screen {
    pub(super) left: f32,
    pub(super) top: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Insets {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

pub(super) fn work_screen(
    origin: (i32, i32),
    area: (u32, u32),
    insets: Insets,
    scale: f64,
) -> Screen {
    let points = |pixels: i32| (f64::from(pixels) / scale) as f32;
    Screen {
        left: points(origin.0 + insets.left),
        top: points(origin.1 + insets.top),
        width: points((area.0 as i32 - insets.left - insets.right).max(1)),
        height: points((area.1 as i32 - insets.top - insets.bottom).max(1)),
    }
}

pub(super) struct Found {
    pub(super) area: Area,
    pub(super) origin: (i32, i32),
    pub(super) size: (u32, u32),
    pub(super) insets: Insets,
}

pub(super) fn corner(
    found: &Found,
    window: (u32, u32),
    scale: f64,
    look: &Look,
    fraction: Option<f32>,
    strip: Option<(f32, f32)>,
) -> (i32, i32) {
    if let Some((left, top)) = strip {
        return (
            (f64::from(left) * scale).round() as i32,
            (f64::from(top) * scale).round() as i32,
        );
    }
    let (width, height) = (window.0 as i32, window.1 as i32);
    let left = found.origin.0 + found.insets.left;
    let usable = (found.size.0 as i32 - found.insets.left - found.insets.right).max(1);
    let x = match fraction {
        Some(fraction) => {
            left + (f64::from(fraction) * f64::from((usable - width).max(0))).round() as i32
        }
        None => left + usable - width - (f64::from(look.margin_right) * scale) as i32,
    };
    let bottom = found.origin.1 + found.size.1 as i32 - found.insets.bottom;
    (
        x,
        bottom - height - (f64::from(look.margin_bottom) * scale) as i32,
    )
}

pub(super) fn overlay(title: &str) -> egui::ViewportBuilder {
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
        .with_window_type(egui::X11WindowType::Dock);
    if cfg!(windows) {
        builder
            .with_minimize_button(false)
            .with_maximize_button(false)
    } else {
        builder
    }
}

#[cfg_attr(
    not(target_os = "macos"),
    expect(unused_variables, reason = "only macOS converts points with the scale")
)]
#[cfg_attr(
    windows,
    expect(
        unsafe_code,
        reason = "Windows gives its work area through its C interface"
    )
)]
pub(super) fn reserved(
    origin: (i32, i32),
    area: (u32, u32),
    scale: f64,
    announced: &[(i32, i32, u32, u32)],
) -> Insets {
    let (right, bottom) = (origin.0 + area.0 as i32, origin.1 + area.1 as i32);
    let inside = |(x, y, width, height): (i32, i32, i32, i32)| {
        (width > 0
            && height > 0
            && x >= origin.0
            && y >= origin.1
            && x + width <= right
            && y + height <= bottom)
            .then(|| Insets {
                left: x - origin.0,
                top: y - origin.1,
                right: right - (x + width),
                bottom: bottom - (y + height),
            })
    };
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
        let mut work = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: work is a live RECT that the call fills, as SPI_GETWORKAREA expects.
        let known =
            unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } != 0;
        if let Some(insets) = known
            .then(|| {
                inside((
                    work.left,
                    work.top,
                    work.right - work.left,
                    work.bottom - work.top,
                ))
            })
            .flatten()
        {
            return insets;
        }
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSScreen;
        use objc2_foundation::MainThreadMarker;
        if let Some(screen) = MainThreadMarker::new().and_then(|main| {
            NSScreen::screens(main)
                .iter()
                .next()
                .map(|screen| (screen.frame(), screen.visibleFrame()))
        }) {
            let (frame, visible) = screen;
            let pixels = |points: f64| (points.max(0.0) * scale).round() as i32;
            return Insets {
                left: pixels(visible.origin.x - frame.origin.x),
                top: pixels(
                    (frame.origin.y + frame.size.height) - (visible.origin.y + visible.size.height),
                ),
                right: pixels(
                    (frame.origin.x + frame.size.width) - (visible.origin.x + visible.size.width),
                ),
                bottom: pixels(visible.origin.y - frame.origin.y),
            };
        }
    }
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

#[cfg_attr(
    not(any(windows, target_os = "macos")),
    expect(unused_variables, reason = "Linux needs nothing more from the window")
)]
#[cfg_attr(
    target_os = "macos",
    expect(
        unsafe_code,
        reason = "AppKit is reached through the raw view winit hands out"
    )
)]
pub(super) fn settle(window: &winit::window::Window) {
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(false);
        window.set_skip_taskbar(true);
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSView, NSWindowCollectionBehavior};
        use objc2_foundation::MainThreadMarker;
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let (Some(_main), Ok(RawWindowHandle::AppKit(handle))) = (
            MainThreadMarker::new(),
            window.window_handle().map(|handle| handle.as_raw()),
        ) {
            // SAFETY: winit gives the NSView of this live window, which outlives the borrow
            // of window for the whole call, and the marker proves this is the main thread.
            let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
            if let Some(native) = view.window() {
                let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary;
                // SAFETY: the marker proves this is the main thread, as AppKit requires,
                // and the mask holds two valid behaviors.
                unsafe { native.setCollectionBehavior(everywhere) };
            }
        }
    }
}

impl Stage {
    #[cfg(all(unix, not(target_os = "macos")))]
    #[expect(clippy::type_complexity, reason = "split when the stage is reshaped")]
    pub(super) fn read_monitors(
        &mut self,
        now: f64,
    ) -> Option<Vec<(String, i32, i32, u32, u32, bool)>> {
        let monitors = self.monitors.as_ref()?;
        if monitors.changed()
            || self
                .monitor_list
                .as_ref()
                .is_none_or(|(_, at)| now - at > 5.0)
        {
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
        Some(
            list.iter()
                .map(|monitor| {
                    (
                        monitor.name.clone(),
                        monitor.x,
                        monitor.y,
                        monitor.width,
                        monitor.height,
                        monitor.primary,
                    )
                })
                .collect(),
        )
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    #[expect(
        clippy::unused_self,
        clippy::type_complexity,
        reason = "only Linux reads the screens itself"
    )]
    pub(super) fn read_monitors(
        &mut self,
        _now: f64,
    ) -> Option<Vec<(String, i32, i32, u32, u32, bool)>> {
        None
    }

    #[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
    pub(super) fn place(&mut self, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 {
            return;
        }
        let scale = window.scale_factor();
        let now = self.time();
        let monitors: Vec<(
            String,
            winit::dpi::PhysicalPosition<i32>,
            winit::dpi::PhysicalSize<u32>,
            bool,
        )> = if let Some(list) = self.read_monitors(now) {
            list.into_iter()
                .map(|(name, x, y, width, height, primary)| {
                    (
                        name,
                        winit::dpi::PhysicalPosition::new(x, y),
                        winit::dpi::PhysicalSize::new(width, height),
                        primary,
                    )
                })
                .collect()
        } else {
            let primary = window
                .primary_monitor()
                .or_else(|| window.current_monitor());
            let handles: Vec<winit::monitor::MonitorHandle> = if cfg!(target_os = "linux") {
                window.available_monitors().collect()
            } else {
                primary.clone().into_iter().collect()
            };
            handles
                .iter()
                .map(|monitor| {
                    let (origin, area) = (monitor.position(), monitor.size());
                    let name = monitor
                        .name()
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| {
                            format!("{}x{}+{}+{}", area.width, area.height, origin.x, origin.y)
                        });
                    (name, origin, area, primary.as_ref() == Some(monitor))
                })
                .collect()
        };
        let geometry = format!(
            "{scale} {}",
            monitors
                .iter()
                .map(|monitor| format!("{monitor:?}"))
                .collect::<Vec<_>>()
                .join(";")
        );
        if self
            .work_cache
            .as_ref()
            .is_none_or(|(known, at, _)| *known != geometry || now - at > 5.0)
        {
            #[cfg(all(unix, not(target_os = "macos")))]
            let read = self
                .shaper
                .as_ref()
                .map_or_default(crate::shape::Shaper::work_areas);
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let read: Vec<(i32, i32, u32, u32)> = Vec::new();
            self.work_cache = Some((geometry, now, read));
            self.area_reads += 1;
        }
        let announced = self
            .work_cache
            .as_ref()
            .map_or_default(|(_, _, areas)| areas.clone());
        let mut found = Vec::new();
        for (name, origin, area, primary) in monitors {
            let (origin, size) = ((origin.x, origin.y), (area.width, area.height));
            let insets = reserved(origin, size, scale, &announced);
            let screen = work_screen(origin, size, insets, scale);
            found.push(Found {
                area: Area {
                    name,
                    left: screen.left,
                    top: screen.top,
                    width: screen.width,
                    height: screen.height,
                    primary,
                },
                origin,
                size,
                insets,
            });
        }
        let areas: Vec<Area> = found.iter().map(|found| found.area.clone()).collect();
        if areas != self.areas {
            if self.trace {
                for Found {
                    area, origin, size, ..
                } in &found
                {
                    note(&format!(
                        "screen {} {}x{}+{}+{}{}",
                        area.name,
                        size.0,
                        size.1,
                        origin.0,
                        origin.1,
                        if area.primary { " (primary)" } else { "" }
                    ));
                }
            }
            self.areas = areas;
        }
        let key = format!(
            "{}x{} {:?} {:?} {}",
            size.width,
            size.height,
            self.areas,
            self.home,
            (scale * 1000.0) as i64
        );
        if self.placed_for.as_deref() == Some(key.as_str()) {
            return;
        }
        let Some((area, fraction)) = home_area(&self.areas, self.home.as_ref()) else {
            return;
        };
        let Some(found) = found.iter().find(|known| known.area.name == area.name) else {
            return;
        };
        let screen = work_screen(found.origin, found.size, found.insets, scale);
        self.screen_name = Some(area.name.clone());
        self.screen = Some(screen);
        if self
            .yarn
            .as_ref()
            .is_some_and(|yarn| yarn.areas != self.areas)
        {
            self.cat.yarn(None);
            self.yarn = None;
            self.yarn_offered = None;
            if self.trace {
                note("yarn: the screens changed, the game stops");
            }
        }
        if self
            .game
            .as_ref()
            .is_some_and(|game| !game.over && game.areas != self.areas)
        {
            self.cat.play(None);
            if let Some(game) = self
                .game
                .as_mut()
                .filter(|game| game.carried.is_some() || game.falling)
            {
                let x = game.motion.to.0;
                let ground = floor_at(&game.terrain.floors, x).map_or(0.0, |floor| floor.ground);
                game.carried = None;
                game.falling = true;
                game.motion = Motion::still((x, ground));
            }
        }
        let strip = self
            .game
            .as_ref()
            .filter(|game| {
                game.fills(
                    (f64::from(size.width) / scale) as f32,
                    (f64::from(size.height) / scale) as f32,
                )
            })
            .map(|game| (game.terrain.left, game.terrain.top));
        let (x, y) = corner(
            found,
            (size.width, size.height),
            scale,
            &self.look,
            fraction,
            strip,
        );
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
            note(&format!(
                "window {}x{} placed at {x},{y} (screen {} {}x{})",
                size.width, size.height, area.name, found.size.0, found.size.1
            ));
        }
    }

    #[cfg_attr(
        not(all(unix, not(target_os = "macos"))),
        expect(clippy::unused_self, reason = "only Linux shapes the input")
    )]
    pub(super) fn input_shaped(&self) -> bool {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            self.shaper.is_some()
        }
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        {
            false
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub(super) fn shape(&mut self, frame: &eframe::Frame, density: f32, at: f64) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let mut extra = Vec::new();
        if self.state["badge"]["count"]
            .as_u64()
            .is_some_and(|count| count > 0)
        {
            let reach = (16.0 * density * (self.look.height / 170.0)).max(12.0);
            if let Some((left, top, width, height)) = badge_square(
                &self.model,
                &self.player.values(at),
                &self.view(density, at),
                reach,
            ) {
                extra.push(x11rb::protocol::xproto::Rectangle {
                    x: left as i16,
                    y: top as i16,
                    width: width as u16,
                    height: height as u16,
                });
            }
        }
        let (Some(shaper), Some(pixmap), Some(window)) = (
            self.shaper.as_mut(),
            self.pixmap.as_ref(),
            frame.winit_window(),
        ) else {
            return;
        };
        let id = match window.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Xlib(handle)) => handle.window as u32,
            Ok(RawWindowHandle::Xcb(handle)) => handle.window.get(),
            _ => return,
        };
        let size = window.inner_size();
        let size = (size.width, size.height);
        if let Some(game) = self.game.as_ref().filter(|game| !game.over) {
            let pixels = |value: f32| (value * density).round();
            let rects: Vec<(i16, i16, u16, u16)> = game
                .areas
                .iter()
                .map(|area| {
                    let (x, y) = (
                        pixels(area.left - game.terrain.left),
                        pixels(area.top - game.terrain.top),
                    );
                    (
                        x as i16,
                        y as i16,
                        pixels(area.width) as u16,
                        pixels(area.height) as u16,
                    )
                })
                .collect();
            shaper.cover(id, size, &rects);
            if self.trace {
                note(&format!("shape: the screens, at {at:.3} s"));
            }
            return;
        }
        shaper.apply(id, size, pixmap, &extra);
        if self.trace {
            note(&format!(
                "shape: the silhouette {}x{}, at {at:.3} s",
                pixmap.width(),
                pixmap.height()
            ));
        }
    }

    pub(super) fn resize(&mut self, ctx: &egui::Context, size: egui::Vec2) {
        let at = self.time();
        let send = if let Some(veil) = self.veil.as_mut() {
            veil.retarget((size.x, size.y))
        } else {
            self.veil = Some(Veil::new((size.x, size.y), at));
            true
        };
        if send {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        ctx.request_repaint();
        if self.trace {
            note(&format!(
                "veil: drops for {:.0}x{:.0} at {at:.3} s",
                size.x, size.y
            ));
        }
    }

    pub(super) fn lift_veil(&mut self, ctx: &egui::Context, frame: &eframe::Frame, at: f64) {
        let Some(veil) = self.veil.as_mut() else {
            return;
        };
        let in_place = frame.winit_window().is_none_or(|window| {
            let scale = window.scale_factor();
            let size = window.inner_size();
            let wanted = (
                (f64::from(veil.size.0) * scale).round() as i64,
                (f64::from(veil.size.1) * scale).round() as i64,
            );
            let sized = (i64::from(size.width) - wanted.0).abs() <= 1
                && (i64::from(size.height) - wanted.1).abs() <= 1;
            let placed = self.placed_at.is_none_or(|placed| {
                window
                    .inner_position()
                    .is_ok_and(|position| (position.x, position.y) == placed)
            });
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
            note(&format!(
                "veil: lifted at {at:.3} s{}",
                if after == After::Gave {
                    ", the window did not follow in time"
                } else {
                    ""
                }
            ));
        }
    }
}
