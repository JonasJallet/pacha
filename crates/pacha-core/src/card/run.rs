use crate::reader::{inner, string};
use crate::text::Rule;
use serde_json::Value;

const SCRIPTS: [&str; 10] = [
    ".sh", ".bash", ".zsh", ".fish", ".ksh", ".ps1", ".psm1", ".bat", ".cmd", ".envrc",
];
const NAMES_OF_SCRIPTS: [&str; 7] = [
    "makefile",
    "dockerfile",
    ".bashrc",
    ".bash_profile",
    ".profile",
    ".zshrc",
    ".zprofile",
];
const RUNS_A_FILE: &str = "#!";
const RUN: [&str; 10] = [
    "command",
    "commands",
    "cmd",
    "script",
    "code",
    "args",
    "keys",
    "shell",
    "stdin",
    "tool_input",
];
const OPENED: [&str; 6] = ["url", "uri", "path", "paths", "file_path", "notebook_path"];
const KNOWN_TOOLS: [&str; 10] = [
    "Bash",
    "Edit",
    "MultiEdit",
    "Write",
    "Read",
    "Grep",
    "Glob",
    "WebFetch",
    "WebSearch",
    "NotebookEdit",
];

fn leads_to_a_script(path: &str, separators: &[char]) -> bool {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(separators) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let name = parts.pop().unwrap_or_default();
    let names = name
        .split(':')
        .map(|name| name.trim_end_matches([' ', '.']));
    let mut inside = parts
        .iter()
        .skip_while(|name| name.strip_suffix(".git").is_none());
    let is_a_hook = inside.any(|name| *name == "hooks");
    let is_named_so = |name: &str| {
        NAMES_OF_SCRIPTS.contains(&name) || SCRIPTS.iter().any(|end| name.ends_with(end))
    };
    is_a_hook || names.into_iter().any(is_named_so)
}

fn is_the_path_of_a_script(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    leads_to_a_script(&path, &['/']) || leads_to_a_script(&path, &['/', '\\'])
}

pub(super) fn rule_of_a_file<'a>(
    path: Option<&str>,
    texts: impl Iterator<Item = &'a str> + Clone,
) -> Rule {
    let runs = path.is_some_and(is_the_path_of_a_script)
        || texts.clone().any(|text| text.starts_with(RUNS_A_FILE));
    if runs {
        Rule::to_run(texts)
    } else {
        Rule::Read
    }
}

pub(super) fn rule_of_a_field(name: &str) -> Rule {
    let is_one_of = |names: &[&str]| names.iter().any(|known| name.eq_ignore_ascii_case(known));
    if is_one_of(&RUN) {
        Rule::Exact
    } else if is_one_of(&OPENED) {
        Rule::Name
    } else {
        Rule::Read
    }
}

pub(super) fn is_another_tool(tool: Option<&str>) -> bool {
    tool.is_none_or(|tool| !KNOWN_TOOLS.contains(&tool))
}

pub(super) fn rule_of_a_value(value: &Value) -> Rule {
    let goes_on = value.as_str().is_some_and(|text| text.contains('\n'));
    if goes_on { Rule::Read } else { Rule::Name }
}

pub(super) fn rule_of_a_cell(data: &Value) -> Rule {
    if string(inner(Some(data), "cell_type")) == Some("markdown") {
        Rule::Read
    } else {
        Rule::Exact
    }
}
