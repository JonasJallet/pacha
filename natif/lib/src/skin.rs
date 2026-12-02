//! Le pantin tel qu'il est décrit sur disque : ses pièces (`rig.json`, écrit par
//! `tools/dessine.py`), ses poses et ses animations (`moves.json`, écrit à la main).
//!
//! Ce module lit ces deux fichiers et en fait un modèle prêt à jouer : pièces rangées
//! parents d'abord, ordre de dessin, poses complètes, pistes d'animation indexées.
use std::collections::HashMap;

use serde::Deserialize;

/// Ce qu'on peut faire à une pièce autour de son point d'attache.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Values {
    /// Rotation, en degrés (sens des aiguilles d'une montre).
    pub r: f32,
    /// Déplacement, en unités du dessin.
    pub x: f32,
    pub y: f32,
    /// Étirement.
    pub sx: f32,
    pub sy: f32,
    /// Opacité, de 0 à 1.
    pub o: f32,
}

impl Values {
    pub const REST: Values = Values { r: 0.0, x: 0.0, y: 0.0, sx: 1.0, sy: 1.0, o: 1.0 };

    pub fn get(&self, key: Key) -> f32 {
        match key {
            Key::R => self.r,
            Key::X => self.x,
            Key::Y => self.y,
            Key::Sx => self.sx,
            Key::Sy => self.sy,
            Key::O => self.o,
        }
    }

    pub fn set(&mut self, key: Key, value: f32) {
        match key {
            Key::R => self.r = value,
            Key::X => self.x = value,
            Key::Y => self.y = value,
            Key::Sx => self.sx = value,
            Key::Sy => self.sy = value,
            Key::O => self.o = value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    R,
    X,
    Y,
    Sx,
    Sy,
    O,
}

impl Key {
    pub const ALL: [Key; 6] = [Key::R, Key::X, Key::Y, Key::Sx, Key::Sy, Key::O];
}

/// Courbe d'un mouvement entre deux valeurs-clés.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ease {
    Lin,
    In,
    Out,
    InOut,
    Sine,
    Cubic,
    OutCubic,
    Back,
}

impl Ease {
    pub fn parse(name: &str) -> Option<Ease> {
        Some(match name {
            "lin" => Ease::Lin,
            "in" => Ease::In,
            "out" => Ease::Out,
            "inout" => Ease::InOut,
            "sine" => Ease::Sine,
            "cubic" => Ease::Cubic,
            "outcubic" => Ease::OutCubic,
            "back" => Ease::Back,
            _ => return None,
        })
    }

    /// Part du chemin faite à l'instant `t` (de 0 à 1). `Back` dépasse un peu avant de revenir.
    pub fn at(self, t: f32) -> f32 {
        match self {
            Ease::Lin => t,
            Ease::In => t * t,
            Ease::Out => 1.0 - (1.0 - t) * (1.0 - t),
            Ease::InOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
                }
            }
            Ease::Sine => -((std::f32::consts::PI * t).cos() - 1.0) / 2.0,
            Ease::Cubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Ease::OutCubic => 1.0 - (1.0 - t).powi(3),
            Ease::Back => 1.0 + 2.70158 * (t - 1.0).powi(3) + 1.70158 * (t - 1.0).powi(2),
        }
    }
}

/// Une pièce du pantin.
#[derive(Debug, Clone)]
pub struct Part {
    pub id: String,
    pub parent: Option<usize>,
    pub pivot: (f32, f32),
    pub z: f32,
    /// Valeurs de la pièce quand aucune pose n'en dit rien (une paupière est cachée).
    pub rest: Values,
    /// Noms des groupes du dessin : la pièce, son trait de dessous, son liseré blanc.
    pub art: Option<String>,
    pub ink: Option<String>,
    pub contour: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Contour,
    Ink,
    Art,
}

/// Valeurs d'une piste au fil de l'animation.
#[derive(Debug, Clone)]
pub enum Curve {
    /// Valeurs-clés, chacune à son moment (de 0 à 1).
    Keys { values: Vec<f32>, times: Vec<f32>, ease: Ease },
    /// Onde : `bias + amplitude × sin(2π × (cycles × t − phase))`.
    Wave { amplitude: f32, phase: f32, cycles: f32, bias: f32 },
}

impl Curve {
    pub fn is_wave(&self) -> bool {
        matches!(self, Curve::Wave { .. })
    }

    pub fn sample(&self, at: f32) -> f32 {
        match self {
            Curve::Wave { amplitude, phase, cycles, bias } => {
                bias + amplitude * (2.0 * std::f32::consts::PI * (cycles * at - phase)).sin()
            }
            Curve::Keys { values, times, ease } => {
                if at <= times[0] {
                    return values[0];
                }
                for index in 1..values.len() {
                    if at <= times[index] {
                        let span = times[index] - times[index - 1];
                        let local = if span <= 0.0 { 0.0 } else { (at - times[index - 1]) / span };
                        return values[index - 1] + (values[index] - values[index - 1]) * ease.at(local);
                    }
                }
                values[values.len() - 1]
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Track {
    pub part: usize,
    pub key: Key,
    pub curve: Curve,
}

#[derive(Debug, Clone)]
pub struct Animation {
    pub name: String,
    /// Durée d'un passage, en secondes.
    pub duration: f64,
    pub looping: bool,
    /// Images par seconde suffisantes pour cette animation (une respiration lente) ; rien :
    /// la cadence pleine.
    pub fps: Option<f32>,
    /// Pose pour laquelle l'animation est pensée (indication, non imposée).
    pub pose: Option<String>,
    pub tracks: Vec<Track>,
}

/// Le pantin prêt à jouer.
#[derive(Debug, Clone)]
pub struct Model {
    pub canvas: (f32, f32),
    /// Ordonnée du sol dans le dessin.
    pub ground: f32,
    /// Les pièces, parents d'abord.
    pub parts: Vec<Part>,
    /// L'ordre de dessin : tous les liserés blancs, puis les pièces.
    pub draw: Vec<(Layer, usize)>,
    pub rest_pose: String,
    poses: HashMap<String, Vec<Values>>,
    animations: Vec<Animation>,
    animation_index: HashMap<String, usize>,
}

// ───────────────────────────── fichiers ─────────────────────────────

#[derive(Deserialize)]
struct RigFile {
    canvas: [f32; 2],
    ground: f32,
    parts: Vec<PartFile>,
}

#[derive(Deserialize)]
struct PartFile {
    id: String,
    parent: Option<String>,
    pivot: [f32; 2],
    #[serde(default)]
    z: f32,
    o: Option<f32>,
    art: Option<String>,
    ink: Option<String>,
    contour: Option<String>,
}

#[derive(Deserialize)]
struct MovesFile {
    rest: Option<String>,
    #[serde(default)]
    poses: HashMap<String, HashMap<String, PoseFile>>,
    #[serde(default)]
    animations: HashMap<String, AnimationFile>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct PoseFile {
    r: Option<f32>,
    x: Option<f32>,
    y: Option<f32>,
    sx: Option<f32>,
    sy: Option<f32>,
    o: Option<f32>,
}

#[derive(Deserialize)]
struct AnimationFile {
    duration: Option<f64>,
    #[serde(default, rename = "loop")]
    looping: bool,
    fps: Option<f32>,
    ease: Option<String>,
    pose: Option<String>,
    #[serde(default)]
    tracks: HashMap<String, TrackFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackFile {
    r: Option<CurveFile>,
    x: Option<CurveFile>,
    y: Option<CurveFile>,
    sx: Option<CurveFile>,
    sy: Option<CurveFile>,
    o: Option<CurveFile>,
    at: Option<Vec<f32>>,
    ease: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CurveFile {
    Keys(Vec<f32>),
    Wave {
        wave: Vec<f32>,
        #[serde(default)]
        bias: f32,
    },
}

impl Model {
    /// Lit le pantin depuis le contenu de `rig.json` et de `moves.json`.
    pub fn parse(rig: &str, moves: &str) -> Result<Model, String> {
        let rig: RigFile = serde_json::from_str(rig).map_err(|error| format!("rig.json illisible : {error}"))?;
        let moves: MovesFile =
            serde_json::from_str(moves).map_err(|error| format!("moves.json illisible : {error}"))?;

        // Les pièces, parents d'abord.
        let by_name: HashMap<&str, &PartFile> = rig.parts.iter().map(|part| (part.id.as_str(), part)).collect();
        if by_name.len() != rig.parts.len() {
            return Err("rig.json : deux pièces portent le même nom".into());
        }
        let mut ordered: Vec<&PartFile> = Vec::with_capacity(rig.parts.len());
        let mut placed: HashMap<&str, usize> = HashMap::new();
        fn place<'a>(
            part: &'a PartFile,
            by_name: &HashMap<&'a str, &'a PartFile>,
            placed: &mut HashMap<&'a str, usize>,
            ordered: &mut Vec<&'a PartFile>,
            depth: usize,
        ) -> Result<(), String> {
            if placed.contains_key(part.id.as_str()) {
                return Ok(());
            }
            if depth > by_name.len() {
                return Err(format!("rig.json : la pièce « {} » est son propre ancêtre", part.id));
            }
            if let Some(parent) = &part.parent {
                let parent = by_name
                    .get(parent.as_str())
                    .ok_or_else(|| format!("rig.json : parent inconnu « {parent} » pour « {} »", part.id))?;
                place(parent, by_name, placed, ordered, depth + 1)?;
            }
            placed.insert(part.id.as_str(), ordered.len());
            ordered.push(part);
            Ok(())
        }
        for part in &rig.parts {
            place(part, &by_name, &mut placed, &mut ordered, 0)?;
        }
        let parts: Vec<Part> = ordered
            .iter()
            .map(|part| Part {
                id: part.id.clone(),
                parent: part.parent.as_ref().map(|parent| placed[parent.as_str()]),
                pivot: (part.pivot[0], part.pivot[1]),
                z: part.z,
                rest: Values { o: part.o.unwrap_or(1.0), ..Values::REST },
                art: part.art.clone(),
                ink: part.ink.clone(),
                contour: part.contour.clone(),
            })
            .collect();
        let index: HashMap<&str, usize> = parts.iter().enumerate().map(|(i, part)| (part.id.as_str(), i)).collect();

        // Les poses : ce qu'une pose ne dit pas reste au repos.
        let mut poses = HashMap::new();
        for (name, pose) in &moves.poses {
            let mut values: Vec<Values> = parts.iter().map(|part| part.rest).collect();
            for (part, given) in pose {
                let at = *index.get(part.as_str()).ok_or_else(|| format!("pose « {name} » : pièce inconnue « {part} »"))?;
                let value = &mut values[at];
                value.r = given.r.unwrap_or(value.r);
                value.x = given.x.unwrap_or(value.x);
                value.y = given.y.unwrap_or(value.y);
                value.sx = given.sx.unwrap_or(value.sx);
                value.sy = given.sy.unwrap_or(value.sy);
                value.o = given.o.unwrap_or(value.o);
            }
            poses.insert(name.clone(), values);
        }
        let rest_pose = moves.rest.clone().unwrap_or_else(|| "sit".to_string());
        if !poses.contains_key(&rest_pose) {
            return Err(format!("moves.json : la pose de repos « {rest_pose} » n'existe pas"));
        }

        // Les animations.
        let mut names: Vec<&String> = moves.animations.keys().collect();
        names.sort();
        let mut animations = Vec::with_capacity(names.len());
        let mut animation_index = HashMap::new();
        for name in names {
            let file = &moves.animations[name];
            let default_ease = match &file.ease {
                Some(ease) => Ease::parse(ease).ok_or_else(|| format!("animation « {name} » : courbe inconnue « {ease} »"))?,
                None => Ease::Sine,
            };
            if let Some(pose) = &file.pose {
                if !poses.contains_key(pose) {
                    return Err(format!("animation « {name} » : pose inconnue « {pose} »"));
                }
            }
            let mut track_names: Vec<&String> = file.tracks.keys().collect();
            track_names.sort();
            let mut tracks = Vec::new();
            for part in track_names {
                let track = &file.tracks[part];
                let at = *index
                    .get(part.as_str())
                    .ok_or_else(|| format!("animation « {name} » : pièce inconnue « {part} »"))?;
                let ease = match &track.ease {
                    Some(ease) => {
                        Ease::parse(ease).ok_or_else(|| format!("animation « {name} » : courbe inconnue « {ease} »"))?
                    }
                    None => default_ease,
                };
                let curves = [
                    (Key::R, &track.r),
                    (Key::X, &track.x),
                    (Key::Y, &track.y),
                    (Key::Sx, &track.sx),
                    (Key::Sy, &track.sy),
                    (Key::O, &track.o),
                ];
                for (key, curve) in curves {
                    let Some(curve) = curve else { continue };
                    let curve = match curve {
                        CurveFile::Wave { wave, bias } => {
                            if wave.is_empty() {
                                return Err(format!("animation « {name} », « {part} » : onde sans amplitude"));
                            }
                            Curve::Wave {
                                amplitude: wave[0],
                                phase: wave.get(1).copied().unwrap_or(0.0),
                                cycles: wave.get(2).copied().unwrap_or(1.0),
                                bias: *bias,
                            }
                        }
                        CurveFile::Keys(values) => {
                            if values.is_empty() {
                                return Err(format!("animation « {name} », « {part} » : piste vide"));
                            }
                            let times = match &track.at {
                                Some(times) if times.len() == values.len() => times.clone(),
                                _ => (0..values.len())
                                    .map(|i| if values.len() > 1 { i as f32 / (values.len() - 1) as f32 } else { 0.0 })
                                    .collect(),
                            };
                            Curve::Keys { values: values.clone(), times, ease }
                        }
                    };
                    tracks.push(Track { part: at, key, curve });
                }
            }
            animation_index.insert(name.clone(), animations.len());
            animations.push(Animation {
                name: name.clone(),
                duration: (file.duration.unwrap_or(400.0) / 1000.0).max(0.001),
                looping: file.looping,
                fps: file.fps.filter(|fps| fps.is_finite() && *fps >= 1.0).map(|fps| fps.min(60.0)),
                pose: file.pose.clone(),
                tracks,
            });
        }

        let draw = draw_order(&parts);
        Ok(Model {
            canvas: (rig.canvas[0], rig.canvas[1]),
            ground: rig.ground,
            parts,
            draw,
            rest_pose,
            poses,
            animations,
            animation_index,
        })
    }

    pub fn pose(&self, name: &str) -> Option<&[Values]> {
        self.poses.get(name).map(Vec::as_slice)
    }

    pub fn pose_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.poses.keys().map(String::as_str).collect();
        names.sort();
        names
    }

    pub fn animation(&self, name: &str) -> Option<usize> {
        self.animation_index.get(name).copied()
    }

    pub fn animations(&self) -> &[Animation] {
        &self.animations
    }

    pub fn part(&self, id: &str) -> Option<usize> {
        self.parts.iter().position(|part| part.id == id)
    }
}

/// Ordre de dessin. Dans chaque pièce : ses enfants au z négatif, elle-même, puis ses
/// autres enfants. Une chaîne de pièces à trait de dessous (les tronçons de la queue)
/// pose tous ses traits avant ses couleurs : aucun trait ne barre une jointure.
fn draw_order(parts: &[Part]) -> Vec<(Layer, usize)> {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
    let mut roots = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        match part.parent {
            Some(parent) => children[parent].push(index),
            None => roots.push(index),
        }
    }
    for kids in &mut children {
        kids.sort_by(|a, b| parts[*a].z.total_cmp(&parts[*b].z));
    }
    fn visit(index: usize, parts: &[Part], children: &[Vec<usize>], out: &mut Vec<usize>) {
        for &kid in &children[index] {
            if parts[kid].z < 0.0 {
                visit(kid, parts, children, out);
            }
        }
        out.push(index);
        for &kid in &children[index] {
            if parts[kid].z >= 0.0 {
                visit(kid, parts, children, out);
            }
        }
    }
    fn chain(index: usize, parts: &[Part], children: &[Vec<usize>], out: &mut Vec<usize>) {
        out.push(index);
        for &kid in &children[index] {
            if parts[kid].ink.is_some() {
                chain(kid, parts, children, out);
            }
        }
    }
    let mut order = Vec::with_capacity(parts.len());
    for root in roots {
        visit(root, parts, &children, &mut order);
    }
    let mut draw = Vec::new();
    for &index in &order {
        if parts[index].contour.is_some() {
            draw.push((Layer::Contour, index));
        }
    }
    for &index in &order {
        let part = &parts[index];
        let parent_inked = part.parent.is_some_and(|parent| parts[parent].ink.is_some());
        if part.ink.is_some() && !parent_inked {
            let mut members = Vec::new();
            chain(index, parts, &children, &mut members);
            draw.extend(members.into_iter().map(|member| (Layer::Ink, member)));
        }
        if part.art.is_some() {
            draw.push((Layer::Art, index));
        }
    }
    draw
}
