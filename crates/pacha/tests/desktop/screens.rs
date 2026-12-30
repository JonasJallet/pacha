use serde_json::{Value, json};

use crate::bus::{Bus, Place};

const PLACE: Place = Place {
    name: "org.gnome.Mutter.DisplayConfig",
    path: "/org/gnome/Mutter/DisplayConfig",
    interface: "org.gnome.Mutter.DisplayConfig",
};
const TEMPORARY: u32 = 1;

pub(crate) struct Screens {
    bus: Bus,
    all: Value,
}

fn current(bus: &mut Bus) -> Value {
    bus.call(PLACE, "GetCurrentState", "", &json!([])).unwrap()
}

fn mode_of(state: &Value, connector: &Value) -> Value {
    let mut monitors = state[1].as_array().unwrap().iter();
    let monitor = monitors.find(|monitor| monitor[0][0] == *connector);
    let modes = monitor.unwrap()[1].as_array().unwrap();
    let is = |mode: &&Value, wanted: &str| {
        let mut facts = mode[6].as_array().unwrap().iter();
        facts.any(|fact| fact[0] == wanted && fact[1] == true)
    };
    let used = modes.iter().find(|mode| is(mode, "is-current"));
    let liked = modes.iter().find(|mode| is(mode, "is-preferred"));
    used.or(liked).unwrap_or(&modes[0])[0].clone()
}

fn layout(state: &Value) -> Value {
    let screens = state[2].as_array().unwrap().iter();
    screens
        .map(|screen| {
            let connectors = screen[5].as_array().unwrap().iter();
            let modes: Value = connectors
                .map(|connector| json!([connector[0], mode_of(state, &connector[0]), []]))
                .collect();
            json!([screen[0], screen[1], screen[2], screen[3], screen[4], modes])
        })
        .collect()
}

impl Screens {
    pub(crate) fn new() -> Screens {
        let mut bus = Bus::open();
        let all = layout(&current(&mut bus));
        Screens { bus, all }
    }

    fn apply(&mut self, layout: &Value) {
        let serial = current(&mut self.bus)[0].clone();
        let values = json!([serial, TEMPORARY, layout, []]);
        let kinds = "uua(iiduba(ssa{sv}))a{sv}";
        let applied = self.bus.call(PLACE, "ApplyMonitorsConfig", kinds, &values);
        applied.expect("another layout of the screens");
    }

    pub(crate) fn keep_the_first(&mut self) {
        let mut screens = self.all.as_array().unwrap().iter();
        let mut first = screens.find(|screen| screen[0] == 0).unwrap().clone();
        first[4] = true.into();
        self.apply(&json!([first]));
    }

    pub(crate) fn give_back(&mut self) {
        let all = self.all.clone();
        self.apply(&all);
    }
}
