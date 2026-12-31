use super::Stance;
use super::curve::clamp;
use super::pose::{Paw, swapped};

#[derive(Debug, Clone, Copy)]
pub(super) struct World {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) walks: bool,
}

#[derive(Debug, Clone, Copy)]
struct Hip {
    x: f64,
    y: f64,
    x_speed: f64,
    y_speed: f64,
    angle: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct Lag {
    angle: f64,
    speed: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Drag {
    hip: Option<Hip>,
    bend: Lag,
    curl: Lag,
    ears: f64,
    feet: Option<[f64; 4]>,
    lifts: [f64; 4],
}

impl Drag {
    pub(super) fn mirror(&mut self) {
        self.feet = self.feet.map(swapped);
        self.lifts = swapped(self.lifts);
    }

    pub(super) fn step(&mut self, stance: &mut Stance, world: World, h: f64) {
        let pose = &stance.pose;
        let x = world.x - pose.hip_f * stance.face;
        let y = world.y + pose.lift + pose.hip_y;
        let before = self.hip.unwrap_or(Hip {
            x,
            y,
            x_speed: 0.0,
            y_speed: 0.0,
            angle: stance.angle,
        });
        let x_speed = clamp((x - before.x) / h, -900.0, 900.0);
        let y_speed = clamp((y - before.y) / h, -900.0, 900.0);
        let along = clamp((x_speed - before.x_speed) / h, -9000.0, 9000.0);
        let up = clamp((y_speed - before.y_speed) / h, -9000.0, 9000.0);
        let turning = clamp((stance.angle - before.angle) / h, -14.0, 14.0) * stance.near();
        self.hip = Some(Hip {
            x,
            y,
            x_speed,
            y_speed,
            angle: stance.angle,
        });
        self.trail(stance, along, up, turning, h);
        self.tread(stance, world, h);
    }

    fn trail(&mut self, stance: &mut Stance, along: f64, up: f64, turning: f64, h: f64) {
        let bend = &mut self.bend;
        bend.speed +=
            (-90.0 * bend.angle - 13.0 * bend.speed - up * 0.16 + along * stance.face * 0.05) * h;
        bend.angle += bend.speed * h;
        let curl = &mut self.curl;
        curl.speed += (-60.0 * curl.angle - 10.0 * curl.speed - up * 0.3 - turning * 160.0) * h;
        curl.angle += curl.speed * h;
        stance.pose.tail_bend += clamp(bend.angle, -60.0, 60.0);
        stance.pose.tail_curl += clamp(curl.angle, -90.0, 90.0);
        self.ears += (clamp(-up * 0.0016, -9.0, 9.0) - self.ears) * (1.0 - (-h * 18.0).exp());
        stance.pose.ear_l += self.ears;
        stance.pose.ear_r += self.ears;
    }

    fn tread(&mut self, stance: &mut Stance, world: World, h: f64) {
        let (across, along) = stance.angle.sin_cos();
        let aside = across * stance.near();
        let feet = Paw::ALL.map(|paw| {
            let foot = stance.pose.foot(paw);
            world.x - foot.f * along + foot.s * aside
        });
        let before = self.feet.replace(feet);
        let Some(before) = before.filter(|_| !world.walks) else {
            return;
        };
        let grounded = stance.pose.lift == 0.0 && stance.aloft <= 0.0;
        let moved = feet
            .iter()
            .zip(before)
            .map(|(now, before)| (now - before).abs() / h);
        for ((paw, moved), lift) in Paw::ALL.into_iter().zip(moved).zip(&mut self.lifts) {
            let mut foot = stance.pose.foot(paw);
            let wanted = if foot.y < 24.0 && grounded {
                clamp((moved - 14.0) * 0.075, 0.0, 13.0)
            } else {
                0.0
            };
            *lift += (wanted - *lift) * (1.0 - (-h * 22.0).exp());
            foot.y += *lift;
            stance.pose.set_foot(paw, foot);
        }
    }
}
