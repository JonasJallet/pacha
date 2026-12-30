use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use serde_json::Value;

use crate::clock::{pause, wait};
use crate::rect::Rect;

pub(crate) struct Cat {
    child: Child,
    log: PathBuf,
}

pub(crate) struct Question(Child);

pub(crate) fn numbers(text: &str) -> Vec<f64> {
    let parts = text.split(|letter: char| !(letter.is_ascii_digit() || "-.".contains(letter)));
    parts.filter_map(|part| part.parse().ok()).collect()
}

fn read_control(line: &str) -> Option<(&str, Rect)> {
    let (label, place) = line.split_once("control \"")?.1.rsplit_once('"')?;
    let [x, y, width, height] = numbers(place)[..] else {
        return None;
    };
    let place = Rect {
        x: x as i32,
        y: y as i32,
        width: width as i32,
        height: height as i32,
    };
    Some((label, place))
}

pub(crate) fn labels(trace: &str) -> Vec<&str> {
    let controls = trace.lines().filter_map(read_control);
    let mut labels: Vec<&str> = controls.map(|(label, _)| label).collect();
    labels.dedup();
    labels
}

impl Cat {
    pub(crate) fn start(mut program: Command, log: PathBuf) -> Cat {
        let trace = File::create(&log).unwrap();
        program.env("PACHA_TRACE", "1").stderr(trace);
        let child = program.stdout(Stdio::null()).spawn().expect("the program");
        Cat { child, log }
    }

    pub(crate) fn pid(&self) -> u32 {
        self.child.id()
    }

    pub(crate) fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    pub(crate) fn follow(&self) -> BufReader<File> {
        BufReader::new(File::open(&self.log).unwrap())
    }

    pub(crate) fn trace(&self) -> String {
        String::from_utf8_lossy(&fs::read(&self.log).unwrap_or_default()).into_owned()
    }

    pub(crate) fn mark(&self) -> usize {
        self.trace().len()
    }

    pub(crate) fn since(&self, mark: usize) -> String {
        self.trace().split_off(mark)
    }

    pub(crate) fn says(&self, words: &str) -> bool {
        self.trace().contains(words)
    }

    pub(crate) fn count(&self, words: &str) -> usize {
        self.trace().matches(words).count()
    }

    pub(crate) fn lines(&self, words: &str) -> Vec<String> {
        let trace = self.trace();
        let lines = trace.lines().filter(|line| line.contains(words));
        lines.map(str::to_owned).collect()
    }

    pub(crate) fn last(&self, words: &str) -> Option<Vec<f64>> {
        let line = self.lines(words).pop()?;
        Some(numbers(line.split_once(words)?.1))
    }

    pub(crate) fn control(&self, wanted: &str) -> Option<Rect> {
        let trace = self.trace();
        let mut controls = trace.lines().rev().filter_map(read_control);
        controls
            .find(|(label, _)| *label == wanted)
            .map(|(_, place)| place)
    }

    pub(crate) fn errors(&self) -> Vec<String> {
        let trace = self.trace();
        let is_error = |line: &&str| {
            let line = line.to_ascii_lowercase();
            line.contains("error") || line.contains("panicked")
        };
        trace.lines().filter(is_error).map(str::to_owned).collect()
    }

    pub(crate) fn stop(mut self) {
        self.end();
    }

    pub(crate) fn kill(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn end(&mut self) {
        if !self.is_running() {
            return;
        }
        let asked = Command::new("kill").arg(self.pid().to_string()).status();
        let gone = asked.is_ok() && wait(3000, || !self.is_running());
        if !gone {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        pause(300);
    }
}

impl Drop for Cat {
    fn drop(&mut self) {
        self.end();
    }
}

impl Question {
    pub(crate) fn ask(mut program: Command, payload: &Value) -> Question {
        program.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = program.spawn().expect("the program");
        let mut input = child.stdin.take().unwrap();
        input.write_all(payload.to_string().as_bytes()).unwrap();
        Question(child)
    }

    pub(crate) fn answer(&mut self, limit: u64) -> Option<Value> {
        if !wait(limit, || self.0.try_wait().unwrap().is_some()) {
            return None;
        }
        let output = self.0.stdout.take()?;
        let answer: Value = serde_json::from_reader(output).unwrap_or_default();
        Some(answer["hookSpecificOutput"]["decision"].clone())
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
