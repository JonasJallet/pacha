use super::pose::{COUNT, Pose, TRAITS, Values};

pub(super) fn clamp(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

pub(super) fn lerp(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

pub(super) fn smooth(from: f64, to: f64, value: f64) -> f64 {
    let t = clamp((value - from) / (to - from), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Debug, Clone)]
struct Track {
    index: usize,
    values: Vec<f64>,
    slopes: Vec<f64>,
}

impl Track {
    fn new(index: usize, times: &[f64], values: Vec<f64>, loops: bool) -> Track {
        let rises: Vec<f64> = values
            .windows(2)
            .zip(times.windows(2))
            .map(|(values, times)| match (values, times) {
                ([before, after], [from, to]) => (after - before) / (to - from).max(1e-6),
                _ => 0.0,
            })
            .collect();
        let between = |before: f64, after: f64| {
            if before * after <= 0.0 {
                0.0
            } else {
                2.0 * before * after / (before + after)
            }
        };
        let ends = match (rises.first(), rises.last()) {
            (Some(&first), Some(&last)) if loops => between(last, first),
            _ => 0.0,
        };
        let mut slopes = Vec::with_capacity(values.len());
        slopes.push(ends);
        slopes.extend(rises.windows(2).map(|pair| match pair {
            [before, after] => between(*before, *after),
            _ => 0.0,
        }));
        slopes.push(ends);
        Track {
            index,
            values,
            slopes,
        }
    }

    fn at(&self, times: &[f64], time: f64) -> f64 {
        let knots = times.iter().zip(self.values.iter().zip(&self.slopes));
        let mut before = None;
        for (&to, (&after, &leaving)) in knots {
            let Some((from, value, slope)) = before else {
                if time <= to {
                    return after;
                }
                before = Some((to, after, leaving));
                continue;
            };
            if time <= to {
                let span = to - from;
                let u = (time - from) / span;
                let (u2, u3) = (u * u, u * u * u);
                return (2.0 * u3 - 3.0 * u2 + 1.0) * value
                    + (u3 - 2.0 * u2 + u) * span * slope
                    + (-2.0 * u3 + 3.0 * u2) * after
                    + (u3 - u2) * span * leaving;
            }
            before = Some((to, after, leaving));
        }
        self.values.last().copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub(super) struct Tracks {
    lasts: f64,
    loops: bool,
    times: Vec<f64>,
    resting: Values,
    moving: Vec<Track>,
}

impl Tracks {
    pub(super) fn new(keys: &[(f64, Pose)], lasts: f64, loops: bool) -> Tracks {
        let times: Vec<f64> = keys.iter().map(|(share, _)| share * lasts).collect();
        let poses: Vec<Values> = keys.iter().map(|(_, pose)| pose.values()).collect();
        let resting = poses.first().copied().unwrap_or([0.0; COUNT]);
        let moving = resting
            .iter()
            .enumerate()
            .filter_map(|(index, &first)| {
                let values: Vec<f64> = poses
                    .iter()
                    .filter_map(|pose| pose.get(index).copied())
                    .collect();
                let changes = values
                    .iter()
                    .any(|value| value.to_bits() != first.to_bits());
                changes.then(|| Track::new(index, &times, values, loops))
            })
            .collect();
        Tracks {
            lasts,
            loops,
            times,
            resting,
            moving,
        }
    }

    pub(super) fn at(&self, time: f64) -> Pose {
        let wrap = |time: f64| time - (time / self.lasts).floor() * self.lasts;
        let local = if self.loops { wrap(time) } else { time };
        let mut values = self.resting;
        for track in &self.moving {
            let lead = TRAITS.get(track.index).map_or(0.0, |kind| kind.lead());
            let mut time = local + lead;
            if self.loops {
                time = wrap(time);
            }
            if let Some(value) = values.get_mut(track.index) {
                *value = track.at(&self.times, time);
            }
        }
        Pose::from_values(values)
    }
}
