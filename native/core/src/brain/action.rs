use crate::js::{serialize_number, serialize_optional_number};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    Seen {
        session_id: String,
    },
    SeenAll,
    BubbleClosed {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<u64>,
    },
    BubbleHover {
        on: bool,
    },
    Pet,
    Decide {
        request_id: String,
        value: String,
    },
    Answer {
        request_id: String,
        label: String,
    },
    Rename {
        session_id: String,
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
