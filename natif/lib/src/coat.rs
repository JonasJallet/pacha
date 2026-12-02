//! Les pelages du chat : chaque pelage donne une teinte à chaque rôle de couleur des
//! modèles de motif (`skins/poli/motifs/*.svg`, couleurs écrites « @rôle@ »). Habiller
//! un modèle, c'est remplacer ses rôles par les teintes d'un pelage.
use serde_json::Value;

/// Le pelage et le motif du chat d'origine.
pub const DEFAULT_COAT: &str = "taupe";
pub const DEFAULT_PATTERN: &str = "taches";

/// Les rôles de couleur, les mêmes que dans `tools/dessine.py`.
pub const ROLES: [&str; 10] = ["ink", "light", "lightShade", "main", "mainShade", "mainSoft", "stripe", "second", "muzzle", "eye"];

struct Coat {
    id: String,
    label: String,
    /// Une teinte « #rrggbb » par rôle, dans l'ordre de `ROLES`.
    colors: Vec<String>,
}

/// Les pelages livrés, dans l'ordre du fichier (celui de la page des réglages).
pub struct Coats {
    coats: Vec<Coat>,
}

fn rgb(color: &str) -> Option<[u8; 3]> {
    let hex = color.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))?;
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

impl Coats {
    /// Lit `pelages.json`. Échoue si un pelage n'a pas tous ses rôles en « #rrggbb ».
    pub fn parse(json: &str) -> Result<Coats, String> {
        let root: Value = serde_json::from_str(json).map_err(|error| format!("pelages illisibles : {error}"))?;
        let entries = root.as_object().ok_or("pelages : un objet est attendu")?;
        let mut coats = Vec::with_capacity(entries.len());
        for (id, entry) in entries {
            let label = entry["label"].as_str().ok_or_else(|| format!("pelage {id} : pas de libellé"))?;
            let mut colors = Vec::with_capacity(ROLES.len());
            for role in ROLES {
                let color = entry[role].as_str().filter(|color| rgb(color).is_some());
                colors.push(color.ok_or_else(|| format!("pelage {id} : teinte « {role} » absente ou mal écrite"))?.to_string());
            }
            coats.push(Coat { id: id.clone(), label: label.to_string(), colors });
        }
        if coats.is_empty() {
            return Err("pelages : aucun pelage".into());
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

    /// Les deux teintes qui montrent un pelage dans les réglages : principale, claire.
    pub fn swatch(&self, coat: &str) -> Option<([u8; 3], [u8; 3])> {
        let coat = self.find(coat)?;
        let color = |role: &str| ROLES.iter().position(|known| *known == role).and_then(|index| rgb(&coat.colors[index]));
        Some((color("main")?, color("light")?))
    }

    /// Le modèle `template` aux teintes du pelage `coat`. Échoue sur un pelage inconnu,
    /// un rôle inconnu ou un « @ » sans son second.
    pub fn dress(&self, template: &str, coat: &str) -> Result<String, String> {
        let palette = self.find(coat).ok_or_else(|| format!("pelage inconnu : {coat}"))?;
        let mut dressed = String::with_capacity(template.len());
        let mut rest = template;
        while let Some(start) = rest.find('@') {
            dressed.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            let end = after.find('@').ok_or("rôle de couleur sans fin")?;
            let role = &after[..end];
            let index = ROLES.iter().position(|known| *known == role).ok_or_else(|| format!("rôle de couleur inconnu : {role}"))?;
            dressed.push_str(&palette.colors[index]);
            rest = &after[end + 1..];
        }
        dressed.push_str(rest);
        Ok(dressed)
    }
}
