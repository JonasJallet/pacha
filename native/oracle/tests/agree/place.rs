use pacha_oracle::{Run, guarded, replay_hint};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Display;

#[derive(Clone, Copy)]
pub(crate) enum Replay {
    Case,
    WholeRun,
}

#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) name: &'static str,
    pub(crate) what: &'static str,
    pub(crate) run: Run,
    pub(crate) sequence: usize,
    pub(crate) round: usize,
    pub(crate) replay: Replay,
}

impl Place {
    fn hint(self) -> String {
        match self.replay {
            Replay::Case => replay_hint(self.name, self.run, self.sequence),
            Replay::WholeRun => format!(
                "tools/cargo-capped.sh test -p pacha-oracle --locked -- {} (its run is written in the test, so the whole run replays)",
                self.name
            ),
        }
    }

    fn whereabouts(self) -> String {
        format!(
            "sequence {} of seed {}, move {}",
            self.sequence, self.run.seed, self.round
        )
    }

    #[expect(
        clippy::panic,
        reason = "a disagreement ends the run with what it takes to replay it"
    )]
    pub(crate) fn differ(self, step: &Value, path: &str) -> ! {
        panic!(
            "the {}s differ in {}\n  step: {step}\n  first difference: {path}\n  replay: {}",
            self.what,
            self.whereabouts(),
            self.hint()
        )
    }

    #[expect(
        clippy::panic,
        reason = "an exception on the JavaScript side ends the run with what it takes to replay it"
    )]
    pub(crate) fn threw(self, step: &Value, message: &str) -> ! {
        panic!(
            "the JavaScript {} threw in {}: {message}\n  step: {step}\n  replay: {}",
            self.what,
            self.whereabouts(),
            self.hint()
        )
    }

    #[expect(
        clippy::panic,
        reason = "a panic on the Rust side ends the run with what it takes to replay it"
    )]
    pub(crate) fn panicked(self, step: &Value, message: &str) -> ! {
        panic!(
            "the Rust {} panicked in {}: {message}\n  step: {step}\n  replay: {}",
            self.what,
            self.whereabouts(),
            self.hint()
        )
    }

    pub(crate) fn guard<T>(self, step: impl FnOnce() -> Value, work: impl FnOnce() -> T) -> T {
        guarded(work).unwrap_or_else(|message| self.panicked(&step(), &message))
    }

    #[expect(
        clippy::panic,
        reason = "a JavaScript side that moves before its deadline ends the run with what it takes to replay it"
    )]
    pub(crate) fn moved_early(
        self,
        step: &Value,
        commands: &Value,
        deadline: f64,
        after: &Value,
    ) -> ! {
        panic!(
            "the JavaScript {} moved before its deadline in {}\n  step: {step}\n  commands: {commands}\n  deadline before: {deadline}, after: {after}\n  replay: {}",
            self.what,
            self.whereabouts(),
            self.hint()
        )
    }

    #[expect(
        clippy::panic,
        reason = "a duel that keeps asking to wake up ends the run with what it takes to replay it"
    )]
    pub(crate) fn stuck(self, step: &Value, wakeups: usize, target: &dyn Display) -> ! {
        panic!(
            "the {}s woke up more than {wakeups} times before {target} in {}\n  step: {step}\n  replay: {}",
            self.what,
            self.whereabouts(),
            self.hint()
        )
    }
}

#[derive(Default)]
pub(crate) struct Counts {
    by_name: BTreeMap<String, u64>,
}

impl Counts {
    pub(crate) fn add(&mut self, name: &str) {
        let count = self.by_name.entry(name.to_owned()).or_default();
        *count = count.saturating_add(1);
    }

    pub(crate) fn count(&self, name: &str) -> u64 {
        self.by_name.get(name).copied().unwrap_or(0)
    }

    pub(crate) fn merge(&mut self, other: Counts) {
        for (name, count) in other.by_name {
            let total = self.by_name.entry(name).or_default();
            *total = total.saturating_add(count);
        }
    }

    #[expect(
        clippy::print_stderr,
        reason = "the counts of the run are read in its output"
    )]
    pub(crate) fn report(&self, name: &str) {
        for (count_name, count) in &self.by_name {
            eprintln!("{name}: {count_name}: {count}");
        }
    }

    pub(crate) fn close(&self, name: &str, covered: bool, minimums: &[(&str, u64)]) {
        self.report(name);
        if covered {
            self.check(minimums);
        }
    }

    pub(crate) fn check(&self, minimums: &[(&str, u64)]) {
        let missed: Vec<String> = minimums
            .iter()
            .filter(|&&(name, minimum)| self.count(name) < minimum)
            .map(|&(name, minimum)| format!("{name} {} < {minimum}", self.count(name)))
            .collect();
        assert!(
            missed.is_empty(),
            "the run fell below its minimums: {}",
            missed.join(", ")
        );
    }
}
