use eframe::egui;

use super::motion::Motion;
use super::window::{Found, corner, reserved, settle, work_screen};
use super::{Stage, note};
use crate::floor::{Area, floor_at, home_area};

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
}
