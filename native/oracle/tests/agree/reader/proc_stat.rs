use super::{CASES, finish, readable};
use crate::place::Counts;
use pacha_core::js;
use pacha_core::reader::parse_proc_stat;
use pacha_oracle::{Draw, Js, agree};
use serde_json::json;

const MINIMUMS: &[(&str, u64)] = &[("readable", 837), ("unreadable", 662)];

const STATES: &[&str] = &[
    "R", "S", "T", "t", "Z", "X", "x", "D", "I", "", "TT", "Tt", " ",
];

const NAME_PIECES: &[&str] = &[
    "claude", "(", ")", " ", "a b", "x)", "(y", "é", "猫", "🐱", ":",
];

const STAT_FIELDS: &[&str] = &[
    "0",
    "1",
    "42",
    "-5",
    "1e3",
    "0x10",
    "abc",
    "Infinity",
    "-Infinity",
    "",
    "",
    " ",
    "1.5",
    "0b11",
    "9655",
    "  ",
    "\t",
    "+3",
    ".5",
    "5.",
    "1_0",
];

fn stat_source(draw: &mut Draw) -> String {
    if draw.chance(3) {
        return draw.pick(&["", "no paren", "(", "12 (x", ")"]).to_string();
    }
    let mut name = String::new();
    for _ in 0..draw.below(5) {
        name.push_str(draw.pick(NAME_PIECES));
    }
    let count = 15 + draw.below(11);
    let mut fields = vec![(*draw.pick(STATES)).to_owned()];
    for _ in 1..count {
        if draw.chance(75) {
            fields.push(draw.below(100_000).to_string());
        } else {
            fields.push((*draw.pick(STAT_FIELDS)).to_owned());
        }
    }
    let gap = draw.pick(&[" ", " ", " ", "  ", "\t", ""]);
    let tail = draw.pick(&["", "", "\n", " ", " \n", "\r\n", "\t"]);
    format!(
        "{} ({name}){gap}{}{tail}",
        draw.below(100_000),
        fields.join(" ")
    )
}

#[test]
fn parse_proc_stat_agrees() {
    let js = Js::new();
    let mut counts = Counts::default();
    let covered = agree("parse_proc_stat_agrees", 73, CASES, |draw| {
        let source = stat_source(draw);
        let javascript = js.call("reader.parseProcStat", &[json!(source)]).unwrap();
        let parent = js
            .eval(&format!(
                "((source) => {{ const stat = reader.parseProcStat(source); return stat === null ? null : String(stat.ppid); }})({})",
                json!(source)
            ))
            .unwrap();
        let stat = parse_proc_stat(&source);
        let rust_parent = stat
            .as_ref()
            .map(|stat| stat.ppid.map_or("NaN".to_owned(), js::number_to_string));
        let rust = serde_json::to_value(&stat).unwrap();
        readable(&mut counts, &javascript);
        (
            json!(source),
            json!([javascript, parent]),
            json!([rust, rust_parent]),
        )
    });
    finish(&counts, "parse_proc_stat_agrees", covered, MINIMUMS);
}
