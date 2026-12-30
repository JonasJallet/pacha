use std::cell::{Cell, RefCell};
use std::env;
use std::fmt::Debug;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::bus::Bus;
use crate::cat::{Cat, Question};
use crate::clock::{need, pause, wait};
use crate::desktop::{Desktop, shoot};
use crate::hand::Hand;
use crate::rect::{Point, Rect};

pub(crate) const FIRST: &str = "aaaaaaaa-0000-4000-8000-000000000001";
pub(crate) const SECOND: &str = "bbbbbbbb-0000-4000-8000-000000000002";
pub(crate) const REPORT: &str = "report.txt";
pub(crate) const SOUNDS: &str = "sounds.log";
pub(crate) const PLAYER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/desktop/player.sh");
const START: u64 = 15_000;

pub(crate) struct Scene {
    pub(crate) desk: Desktop,
    pub(crate) hand: Hand,
    pub(crate) display: String,
    pub(crate) shell: u32,
    pub(crate) out: PathBuf,
    pub(crate) home: PathBuf,
    bus: RefCell<Bus>,
    report: File,
    checks: Cell<(usize, usize)>,
}

pub(crate) struct Answer {
    pub(crate) code: Option<i32>,
    pub(crate) said: String,
}

impl Scene {
    pub(crate) fn new(work: &Path, display: String, shell: u32) -> Scene {
        let home = work.join("home");
        fs::create_dir_all(home.join(".config/pacha")).unwrap();
        Scene {
            desk: Desktop::open(&display),
            hand: Hand::new(),
            display,
            shell,
            out: work.join("out"),
            home,
            bus: RefCell::new(Bus::open()),
            report: File::create(work.join(REPORT)).unwrap(),
            checks: Cell::default(),
        }
    }

    fn write(&self, line: &str) {
        writeln!(&self.report, "  {line}").unwrap();
    }

    pub(crate) fn check(&self, label: &str, passed: bool, detail: impl Debug) {
        let (all, failed) = self.checks.get();
        self.checks.set((all + 1, failed + usize::from(!passed)));
        if passed {
            self.write(&format!("ok      {label}"));
        } else {
            self.write(&format!("FAILED  {label}: {detail:?}"));
        }
    }

    pub(crate) fn note(&self, label: &str, value: impl Debug) {
        self.write(&format!("        {label}: {value:?}"));
    }

    pub(crate) fn end(&self) -> bool {
        let (all, failed) = self.checks.get();
        self.write(&format!("{}/{all} checks passed", all - failed));
        failed == 0 && all > 0
    }

    pub(crate) fn picture(&self, name: &str) {
        let file = self.out.join(format!("{name}.png"));
        shoot(&mut self.bus.borrow_mut(), None, &file);
    }

    pub(crate) fn config(&self, name: &str) -> PathBuf {
        self.home.join(".config/pacha").join(name)
    }

    pub(crate) fn settings(&self, settings: &Value) {
        fs::write(self.config("settings.json"), settings.to_string()).unwrap();
    }

    pub(crate) fn write_prefs(&self, prefs: &Value) {
        fs::write(self.config("prefs.json"), prefs.to_string()).unwrap();
    }

    pub(crate) fn prefs(&self) -> Value {
        let text = fs::read(self.config("prefs.json")).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    pub(crate) fn has_a_player(&self) -> bool {
        let sounds = self.out.join(SOUNDS);
        let processes = fs::read_dir("/proc").unwrap().flatten();
        processes.map(|process| process.path()).any(|process| {
            let says = |file: &str, words: &str| {
                let text = fs::read(process.join(file)).unwrap_or_default();
                String::from_utf8_lossy(&text).contains(words)
            };
            says("cmdline", PLAYER) && says("environ", sounds.to_str().unwrap())
        })
    }

    pub(crate) fn sounds(&self) -> Vec<String> {
        let heard = fs::read_to_string(self.out.join(SOUNDS)).unwrap_or_default();
        heard.lines().map(str::to_owned).collect()
    }

    pub(crate) fn program(&self) -> Command {
        let built = env!("CARGO_BIN_EXE_pacha").into();
        let mut program = Command::new(env::var_os("PACHA_BINARY").unwrap_or(built));
        program.env("DISPLAY", &self.display);
        program
    }

    pub(crate) fn launch(&self, name: &str) -> Cat {
        self.launch_as(name, self.program())
    }

    pub(crate) fn launch_greeted(&self, name: &str) -> Cat {
        let cat = self.launch(name);
        need(START, "the greeting", || {
            self.spot(&cat, "Fermer").is_some()
        });
        self.close_panel(&cat);
        cat
    }

    pub(crate) fn launch_as(&self, name: &str, program: Command) -> Cat {
        let _ = fs::remove_file(self.home.join(".local/state/pacha/starting"));
        let cat = Cat::start(program, self.out.join(format!("{name}.log")));
        need(START, "the cat's window", || self.desk.cat().is_some());
        cat
    }

    pub(crate) fn run(&self, words: &[&str]) -> Answer {
        let output = self.program().args(words).output().unwrap();
        let said = [output.stdout, output.stderr].concat();
        Answer {
            code: output.status.code(),
            said: String::from_utf8_lossy(&said).into_owned(),
        }
    }

    pub(crate) fn tell(&self, event: &str, session: &str, facts: Value) {
        let mut payload = json!({
            "session_id": session,
            "cwd": "/home/demo/Dev/shop",
            "hook_event_name": event,
        });
        if let Value::Object(facts) = facts {
            payload.as_object_mut().unwrap().extend(facts);
        }
        let mut hook = self.program();
        hook.arg("hook").stdin(Stdio::piped());
        let mut hook = hook.spawn().unwrap();
        let mut input = hook.stdin.take().unwrap();
        input.write_all(payload.to_string().as_bytes()).unwrap();
        drop(input);
        hook.wait().unwrap();
    }

    pub(crate) fn ask(&self, session: &str, tool: &str, input: &Value) -> Question {
        let mut hook = self.program();
        hook.args(["hook", "--wait"]);
        hook.env("PACHA_REQUEST_WAIT_MS", "30000");
        let payload = json!({
            "session_id": session,
            "cwd": "/home/demo/Dev/shop",
            "hook_event_name": "PermissionRequest",
            "tool_name": tool,
            "tool_input": input,
        });
        Question::ask(hook, &payload)
    }

    pub(crate) fn cat_place(&self) -> Rect {
        self.desk.cat().expect("the cat's window").place
    }

    pub(crate) fn has_panel(&self) -> bool {
        self.desk.panel().is_some()
    }

    pub(crate) fn settled(&self) -> Rect {
        let mut last = None;
        let mut same = 0;
        wait(START, || {
            let place = self.desk.cat().map(|cat| cat.place);
            same = if place == last { same + 1 } else { 0 };
            last = place;
            same >= 5 && place.is_some()
        });
        last.expect("the cat's window")
    }

    pub(crate) fn spot(&self, cat: &Cat, label: &str) -> Option<Point> {
        let panel = self.desk.panel()?.place;
        let (across, down) = cat.control(label)?.middle();
        Some((across + f64::from(panel.x), down + f64::from(panel.y)))
    }

    pub(crate) fn need_spot(&self, cat: &Cat, label: &str) -> Point {
        let mut spot = None;
        need(6000, label, || {
            spot = self.spot(cat, label);
            spot.is_some()
        });
        spot.unwrap()
    }

    pub(crate) fn click_on(&self, cat: &Cat, label: &str) {
        self.hand.click(self.need_spot(cat, label));
    }

    pub(crate) fn board_is_open(&self, cat: &Cat) -> bool {
        let trace = cat.trace();
        self.has_panel() && crate::cat::labels(&trace).ends_with(&["Quitter", "Fermer"])
    }

    pub(crate) fn open_board(&self, cat: &Cat) {
        for _ in 0..4 {
            if self.board_is_open(cat) {
                break;
            }
            self.hand.click(self.cat_place().body());
            wait(1500, || self.board_is_open(cat));
        }
        pause(500);
    }

    pub(crate) fn open_settings(&self, cat: &Cat) {
        self.open_board(cat);
        self.click_on(cat, "Réglages");
        pause(400);
    }

    pub(crate) fn close_panel(&self, cat: &Cat) {
        for _ in 0..3 {
            let Some(cross) = self.spot(cat, "Fermer") else {
                break;
            };
            self.hand.click(cross);
            if wait(2000, || !self.has_panel()) {
                break;
            }
        }
    }
}
