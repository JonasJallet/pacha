use crate::basics::serialize_number;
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
    pub still: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        WindowSettings::read(&Map::new())
    }
}

impl WindowSettings {
    pub fn read(settings: &Map<String, Value>) -> WindowSettings {
        let number =
            |key: &str, default: f64| settings.get(key).and_then(Value::as_f64).unwrap_or(default);
        WindowSettings {
            height: number("height", HEIGHT).clamp(HEIGHT_LOWEST, HEIGHT_HIGHEST),
            margin_right: number("marginRight", MARGIN_RIGHT).max(0.0),
            margin_bottom: number("marginBottom", MARGIN_BOTTOM).max(0.0),
            still: settings.get("life").and_then(Value::as_str) == Some("frozen"),
        }
    }
}
