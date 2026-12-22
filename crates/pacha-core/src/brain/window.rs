use super::Output;
use crate::engine::Effect;
use crate::js::serialize_number;
use serde::Serialize;
use serde_json::{Map, Value};

const HEIGHT: f64 = 130.0;
const HEIGHT_LOWEST: f64 = 80.0;
const HEIGHT_HIGHEST: f64 = 600.0;
const MARGIN_RIGHT: f64 = 48.0;
const MARGIN_BOTTOM: f64 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSettings {
    #[serde(serialize_with = "serialize_number")]
    pub height: f64,
    #[serde(serialize_with = "serialize_number")]
    pub margin_right: f64,
    #[serde(serialize_with = "serialize_number")]
    pub margin_bottom: f64,
}

impl WindowSettings {
    pub fn read(settings: &Map<String, Value>) -> WindowSettings {
        let number =
            |key: &str, default: f64| settings.get(key).and_then(Value::as_f64).unwrap_or(default);
        WindowSettings {
            height: number("height", HEIGHT).clamp(HEIGHT_LOWEST, HEIGHT_HIGHEST),
            margin_right: number("marginRight", MARGIN_RIGHT).max(0.0),
            margin_bottom: number("marginBottom", MARGIN_BOTTOM).max(0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    View {
        method: &'static str,
        data: Option<Value>,
    },
    Cat(Value),
    Stopped,
}

fn plain<T: Serialize>(item: &T) -> Value {
    serde_json::to_value(item).unwrap_or_default()
}

impl Output {
    pub fn into_call(self) -> Call {
        let (method, data) = match self {
            Output::Create(creation) => ("create", Some(plain(&creation))),
            Output::View(board) => ("update", Some(plain(&board))),
            Output::ShowBubble(bubble) => ("showBubble", Some(plain(&Effect::Bubble(bubble)))),
            Output::HideBubble(id) => ("hideBubble", Some(Value::from(id))),
            Output::StartPlay => ("startPlay", None),
            Output::StartYarn => ("startYarn", None),
            Output::ResetHome => ("resetHome", None),
            Output::Settings(settings) => ("applySettings", Some(plain(&settings))),
            Output::Prefs(prefs) => ("applyPrefs", Some(plain(&prefs))),
            Output::Destroy => ("destroy", None),
            Output::Cat(command) => return Call::Cat(plain(&command)),
            Output::Stopped => return Call::Stopped,
        };
        Call::View { method, data }
    }
}
