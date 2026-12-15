use pacha_core::engine::Command;
use pacha_core::reader::{ProcState, RequestKind, Tone};

pub(super) const HOUR: i64 = 3_600_000;

pub(super) const FIVE_HOURS: i64 = 5 * HOUR;

pub(super) const DAY: i64 = 24 * HOUR;

pub(super) const SECRET: &str = "SECRETWORD";

pub(super) const SESSIONS: [Sample; 5] = [
    Sample {
        id: "11111111-0000-4000-8000-000000000001",
        pid: 101,
    },
    Sample {
        id: "22222222-0000-4000-8000-000000000002",
        pid: 102,
    },
    Sample {
        id: "33333333-0000-4000-8000-000000000003",
        pid: 103,
    },
    Sample {
        id: "44444444-0000-4000-8000-000000000004",
        pid: 104,
    },
    Sample {
        id: "55555555-0000-4000-8000-000000000005",
        pid: 105,
    },
];

pub(super) const EVENTS: [&str; 9] = [
    "UserPromptSubmit",
    "PermissionRequest",
    "Notification",
    "Stop",
    "Stop",
    "StopFailure",
    "SessionEnd",
    "SessionStart",
    "FutureEvent",
];

pub(super) const WIDER_EVENTS: [&str; 12] = [
    "UserPromptSubmit",
    "PermissionRequest",
    "PermissionRequest",
    "Notification",
    "Stop",
    "Stop",
    "StopFailure",
    "SessionEnd",
    "SessionStart",
    "RequestEnd",
    "RequestEnd",
    "FutureEvent",
];

pub(super) const MESSAGES: [Option<&str>; 7] = [
    Some("I am done SECRETWORD."),
    Some("Shall we go on with SECRETWORD?"),
    Some("There.\n\nDo you approve? (yes/no)"),
    Some("Plan:\n- a\n- b\n\nWhich option SECRETWORD?\n- 1\n- 2"),
    Some(""),
    None,
    Some("```\ncode\n```"),
];

pub(super) const DONE_MESSAGES: [Option<&str>; 4] = [
    Some("I am done SECRETWORD."),
    Some("All set 🐱, the build passes."),
    Some(""),
    None,
];

pub(super) const NOTIFICATIONS: [&str; 6] = [
    "permission_prompt",
    "idle_prompt",
    "elicitation_dialog",
    "agent_needs_input",
    "auth_success",
    "unknown",
];

pub(super) const ERRORS: [&str; 3] = ["rate_limit", "server_error", "other"];

pub(super) const STATUSES: [&str; 4] = ["busy", "idle", "waiting", "future-status"];

pub(super) const WAITS: [Option<&str>; 4] = [
    Some("dialog open"),
    Some("input needed"),
    Some("permission prompt"),
    None,
];

pub(super) const FOLDERS: [Option<&str>; 8] = [
    None,
    Some(""),
    Some("/"),
    Some("/home/u/session"),
    Some("C:\\Users\\u\\pacha"),
    Some("/home/u/pacha"),
    Some("/home/u/pacha/"),
    Some("/srv/notes"),
];

pub(super) const NAMES: [&str; 5] = ["pacha", "pacha-2", "pacha-10", "notes-3", "session-1"];

pub(super) const START_TIMES: [&str; 3] = ["1000", "1000", "9"];

pub(super) const PROCESS_STATES: [ProcState; 3] =
    [ProcState::Running, ProcState::Stopped, ProcState::Missing];

pub(super) const COMMANDS: [Option<Command>; 10] = [
    Some(Command::Test),
    Some(Command::Hello),
    None,
    Some(Command::Sick),
    None,
    Some(Command::Hookup),
    Some(Command::HookupUpdate),
    Some(Command::HookupLater),
    Some(Command::HookupDone),
    Some(Command::HookupFailed),
];

pub(super) const ALL_COMMANDS: [Command; 8] = [
    Command::Test,
    Command::Hello,
    Command::Sick,
    Command::Hookup,
    Command::HookupUpdate,
    Command::HookupLater,
    Command::HookupDone,
    Command::HookupFailed,
];

pub(super) const REQUEST_IDS: [&str; 4] = ["r1", "r2", "r3", "r4"];

pub(super) const WRONG_REQUEST: &str = "r9";

pub(super) const REQUEST_KINDS: [RequestKind; 6] = [
    RequestKind::Question,
    RequestKind::Plan,
    RequestKind::Command,
    RequestKind::Edit,
    RequestKind::Write,
    RequestKind::Other,
];

pub(super) const TONES: [Tone; 4] = [Tone::Plain, Tone::Muted, Tone::Removed, Tone::Added];

pub(super) const LABELS: [&str; 5] = ["Yes", "No", "Maybe 🐱", "", "Later"];

pub(super) const TOOLS: [Option<&str>; 5] =
    [Some("Bash"), Some("Edit"), Some("Write 🐱"), Some(""), None];

pub(super) const TITLES: [&str; 8] = [
    "",
    "  \n ",
    "Fix the build",
    "Fix the build",
    "First line\nsecond line",
    "Refactor 🐱 the cat",
    "\u{3000}spaced\u{a0}title ",
    "A rather long title that goes on and on 🐾 past the cut",
];

pub(super) const NICKNAMES: [&str; 4] = [
    "🐱",
    "👍🏽🐾🐈\u{200d}⬛",
    "Le chat 🐱 de la maison au nom bien trop long pour la bulle",
    "minou",
];

pub(super) const CLOSE_CHOICES: [i64; 7] = [5000, 10_000, 20_000, 30_000, 60_000, 120_000, 180_000];

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub(super) id: &'static str,
    pub(super) pid: u64,
}
