use crate::basics::{serialize_number, serialize_optional_number};
use crate::engine::Verdict;
use crate::ids::{RequestId, SessionId};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    Seen {
        session_id: SessionId,
    },
    SeenAll,
    BubbleClosed {
        id: u64,
    },
    BubbleHover {
        on: bool,
    },
    Pet,
    Decide {
        request_id: RequestId,
        value: Verdict,
    },
    Answer {
        request_id: RequestId,
        label: String,
    },
    Rename {
        session_id: SessionId,
        name: String,
    },
    Quiet {
        value: bool,
    },
    Discreet {
        value: bool,
    },
    Language {
        value: String,
    },
    Theme {
        value: String,
    },
    Coat {
        value: String,
    },
    Pattern {
        value: String,
    },
    Sound {
        value: bool,
    },
    Volume {
        #[serde(serialize_with = "serialize_number")]
        value: f64,
    },
    CloseMs {
        #[serde(serialize_with = "serialize_optional_number")]
        value: Option<f64>,
    },
    Play,
    Yarn,
    Home {
        screen: Option<String>,
        #[serde(serialize_with = "serialize_number")]
        fraction: f64,
    },
    ResetHome,
    MenuOpened,
    Hookup,
    HookupLater,
}
