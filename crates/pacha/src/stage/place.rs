use eframe::egui;

use super::motion::Motion;
use super::window::{Found, corner, reserved, work_screen};
use super::{Stage, note};
use crate::floor::{Area, floor_at, home_area};

#[derive(Debug)]
struct Monitor {
    name: String,
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    primary: bool,
}

pub(super) struct WorkAreas {
    geometry: String,
    read_at: f64,
    areas: Vec<(i32, i32, u32, u32)>,
}

fn monitors_of_winit(window: &winit::window::Window) -> Vec<Monitor> {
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
            Monitor {
                name,
                left: origin.x,
                top: origin.y,
                width: area.width,
                height: area.height,
                primary: primary.as_ref() == Some(monitor),
            }
        })
        .collect()
}

fn less_the_reserved_edges(
    monitors: Vec<Monitor>,
    scale: f64,
    announced: &[(i32, i32, u32, u32)],
) -> Vec<Found> {
    let mut found = Vec::new();
    for monitor in monitors {
        let (origin, size) = ((monitor.left, monitor.top), (monitor.width, monitor.height));
        let insets = reserved(origin, size, scale, announced);
        let screen = work_screen(origin, size, insets, scale);
        found.push(Found {
            area: Area {
                name: monitor.name,
                left: screen.left,
                top: screen.top,
                width: screen.width,
                height: screen.height,
                primary: monitor.primary,
            },
            origin,
            size,
            insets,
        });
    }
    found
}

impl Stage {
    #[cfg(all(unix, not(target_os = "macos")))]
    fn read_monitors(&mut self, now: f64) -> Option<Vec<Monitor>> {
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
                .map(|monitor| Monitor {
                    name: monitor.name.clone(),
                    left: monitor.x,
                    top: monitor.y,
                    width: monitor.width,
                    height: monitor.height,
                    primary: monitor.primary,
                })
                .collect(),
        )
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    #[expect(clippy::unused_self, reason = "only Linux reads the screens itself")]
    fn read_monitors(&mut self, _now: f64) -> Option<Vec<Monitor>> {
        None
    }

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
        #[cfg(all(unix, not(target_os = "macos")))]
        if self
            .monitors
            .as_ref()
            .is_some_and(crate::platform::x11::Monitors::moved_a_window)
        {
            self.placed_for = None;
            self.placed_at = None;
        }
        let monitors = self
            .read_monitors(now)
            .unwrap_or_else(|| monitors_of_winit(window));
        let announced = self.read_work_areas(&monitors, scale, now);
        let found = less_the_reserved_edges(monitors, scale, &announced);
        let Some((key, found, fraction)) = self.choose_screen(&found, size, scale) else {
            self.follow_the_walk(window, size, scale);
            return;
        };
        self.put_window(window, size, scale, found, fraction);
        self.placed_for = Some(key);
    }

    pub(super) fn choose_screen<'a>(
        &mut self,
        found: &'a [Found],
        size: winit::dpi::PhysicalSize<u32>,
        scale: f64,
    ) -> Option<(String, &'a Found, Option<f32>)> {
        self.keep_screens(found);
        let key = format!(
            "{}x{} {:?} {:?} {}",
            size.width,
            size.height,
            self.areas,
            self.home,
            (scale * 1000.0) as i64
        );
        if self.placed_for.as_deref() == Some(key.as_str()) {
            return None;
        }
        let (area, fraction) = home_area(&self.areas, self.home.as_ref())?;
        let found = found.iter().find(|known| known.area.name == area.name)?;
        let screen = work_screen(found.origin, found.size, found.insets, scale);
        self.screen_name = Some(area.name.clone());
        self.screen = Some(screen);
        self.stop_games_of_other_screens();
        Some((key, found, fraction))
    }

    fn read_work_areas(
        &mut self,
        monitors: &[Monitor],
        scale: f64,
        now: f64,
    ) -> Vec<(i32, i32, u32, u32)> {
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
            .is_none_or(|known| known.geometry != geometry || now - known.read_at > 5.0)
        {
            #[cfg(all(unix, not(target_os = "macos")))]
            let read = self
                .shaper
                .as_ref()
                .map_or_default(crate::platform::x11::Shaper::work_areas);
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let read: Vec<(i32, i32, u32, u32)> = Vec::new();
            self.work_cache = Some(WorkAreas {
                geometry,
                read_at: now,
                areas: read,
            });
            self.area_reads += 1;
        }
        self.work_cache
            .as_ref()
            .map_or_default(|known| known.areas.clone())
    }

    fn keep_screens(&mut self, found: &[Found]) {
        let areas: Vec<Area> = found.iter().map(|found| found.area.clone()).collect();
        if areas != self.areas {
            if self.trace {
                for Found {
                    area, origin, size, ..
                } in found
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
    }

    fn stop_games_of_other_screens(&mut self) {
        if self
            .yarn
            .as_ref()
            .is_some_and(|yarn| yarn.areas != self.areas)
        {
            self.cat.yarn(None);
            self.yarn = None;
            self.yarn_offered = None;
            self.actor.put_down();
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
    }

    fn put_window(
        &mut self,
        window: &winit::window::Window,
        size: winit::dpi::PhysicalSize<u32>,
        scale: f64,
        found: &Found,
        fraction: Option<f32>,
    ) {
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
        self.home_corner = strip.is_none().then_some((x, y));
        let x = if strip.is_some() {
            x
        } else {
            x + self.away(scale)
        };
        window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        self.stand_at((x, y), size, scale);
        if let Some(room) = self.room().filter(|_| strip.is_none()) {
            self.actor.stay_in(room);
        }
        crate::platform::settle(window);
        if self.trace {
            note(&format!(
                "window {}x{} placed at {x},{y} (screen {} {}x{})",
                size.width, size.height, found.area.name, found.size.0, found.size.1
            ));
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn settle_new_windows(&mut self) {
        if self.clear_tries > 0 {
            self.clear_tries -= 1;
            crate::platform::settle_windows();
        }
    }

    fn away(&self, scale: f64) -> i32 {
        (self.actor.offset() * f64::from(self.look.scale()) * scale).round() as i32
    }

    fn stand_at(&mut self, at: (i32, i32), size: winit::dpi::PhysicalSize<u32>, scale: f64) {
        let scale = scale as f32;
        self.placed_at = Some(at);
        self.anchor = Some(egui::Rect::from_min_size(
            egui::pos2(at.0 as f32 / scale, at.1 as f32 / scale),
            egui::vec2(size.width as f32 / scale, size.height as f32 / scale),
        ));
    }

    fn follow_the_walk(
        &mut self,
        window: &winit::window::Window,
        size: winit::dpi::PhysicalSize<u32>,
        scale: f64,
    ) {
        if self.game.is_some() || self.yarn.is_some() || self.veil.is_some() {
            return;
        }
        let Some((left, top)) = self.home_corner else {
            return;
        };
        let spot = (left + self.away(scale), top);
        if self.placed_at != Some(spot) {
            window.set_outer_position(winit::dpi::PhysicalPosition::new(spot.0, spot.1));
            self.stand_at(spot, size, scale);
        }
    }
}
