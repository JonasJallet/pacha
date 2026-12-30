use serde_json::Value;

use crate::cat::{Outfit, Palette, Pattern, Rgb};
use crate::error::PuppetError;

pub const DEFAULT_COAT: &str = "taupe";
pub const DEFAULT_PATTERN: &str = "spots";

pub const ROLES: [&str; 10] = [
    "ink",
    "light",
    "lightShade",
    "main",
    "mainShade",
    "mainSoft",
    "stripe",
    "second",
    "muzzle",
    "eye",
];

struct Coat {
    id: String,
    label: String,
    colors: Vec<Rgb>,
}

pub struct Coats {
    coats: Vec<Coat>,
}

fn rgb(color: &str) -> Option<Rgb> {
    let hex = color
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))?;
    let byte = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

impl Coats {
    pub fn parse(json: &str) -> Result<Coats, PuppetError> {
        let root: Value = serde_json::from_str(json).map_err(PuppetError::UnreadableCoats)?;
        let entries = root.as_object().ok_or(PuppetError::CoatsNotAnObject)?;
        let mut coats = Vec::with_capacity(entries.len());
        for (id, entry) in entries {
            let label = entry["label"]
                .as_str()
                .ok_or_else(|| PuppetError::NoLabel { coat: id.clone() })?;
            let mut colors = Vec::with_capacity(ROLES.len());
            for role in ROLES {
                let color = entry[role].as_str().and_then(rgb);
                colors.push(color.ok_or_else(|| PuppetError::BadColor {
                    coat: id.clone(),
                    role,
                })?);
            }
            coats.push(Coat {
                id: id.clone(),
                label: label.to_string(),
                colors,
            });
        }
        if coats.is_empty() {
            return Err(PuppetError::NoCoat);
        }
        Ok(Coats { coats })
    }

    fn find(&self, coat: &str) -> Option<&Coat> {
        self.coats.iter().find(|entry| entry.id == coat)
    }

    pub fn names(&self) -> Vec<&str> {
        self.coats.iter().map(|coat| coat.id.as_str()).collect()
    }

    pub fn label(&self, coat: &str) -> Option<&str> {
        self.find(coat).map(|coat| coat.label.as_str())
    }

    pub fn swatch(&self, coat: &str) -> Option<(Rgb, Rgb)> {
        let coat = self.find(coat)?;
        let color = |role: &str| {
            ROLES
                .iter()
                .position(|known| *known == role)
                .and_then(|index| coat.colors.get(index).copied())
        };
        Some((color("main")?, color("light")?))
    }

    pub fn outfit(&self, coat: &str, pattern: Pattern) -> Option<Outfit> {
        let coat = self.find(coat)?;
        let mut colors = coat.colors.iter().copied();
        let mut next = || colors.next();
        let palette = Palette {
            ink: next()?,
            light: next()?,
            light_shade: next()?,
            main: next()?,
            main_shade: next()?,
            main_soft: next()?,
            stripe: next()?,
            second: next()?,
            muzzle: next()?,
            eye: next()?,
        };
        Some(Outfit::new(&palette, pattern))
    }
}
