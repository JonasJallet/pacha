use serde_json::Value;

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
    colors: Vec<String>,
}

pub struct Coats {
    coats: Vec<Coat>,
}

fn rgb(color: &str) -> Option<[u8; 3]> {
    let hex = color
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))?;
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

impl Coats {
    pub fn parse(json: &str) -> Result<Coats, String> {
        let root: Value =
            serde_json::from_str(json).map_err(|error| format!("unreadable coats: {error}"))?;
        let entries = root.as_object().ok_or("coats: an object is expected")?;
        let mut coats = Vec::with_capacity(entries.len());
        for (id, entry) in entries {
            let label = entry["label"]
                .as_str()
                .ok_or_else(|| format!("coat {id}: no label"))?;
            let mut colors = Vec::with_capacity(ROLES.len());
            for role in ROLES {
                let color = entry[role].as_str().filter(|color| rgb(color).is_some());
                colors.push(
                    color
                        .ok_or_else(|| format!("coat {id}: color \"{role}\" missing or malformed"))?
                        .to_string(),
                );
            }
            coats.push(Coat {
                id: id.clone(),
                label: label.to_string(),
                colors,
            });
        }
        if coats.is_empty() {
            return Err("coats: no coat".into());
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

    pub fn swatch(&self, coat: &str) -> Option<([u8; 3], [u8; 3])> {
        let coat = self.find(coat)?;
        let color = |role: &str| {
            ROLES
                .iter()
                .position(|known| *known == role)
                .and_then(|index| rgb(&coat.colors[index]))
        };
        Some((color("main")?, color("light")?))
    }

    pub fn dress(&self, template: &str, coat: &str) -> Result<String, String> {
        let palette = self
            .find(coat)
            .ok_or_else(|| format!("unknown coat: {coat}"))?;
        let mut dressed = String::with_capacity(template.len());
        let mut rest = template;
        while let Some(start) = rest.find('@') {
            dressed.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            let end = after.find('@').ok_or("unterminated color role")?;
            let role = &after[..end];
            let index = ROLES
                .iter()
                .position(|known| *known == role)
                .ok_or_else(|| format!("unknown color role: {role}"))?;
            dressed.push_str(&palette.colors[index]);
            rest = &after[end + 1..];
        }
        dressed.push_str(rest);
        Ok(dressed)
    }
}
