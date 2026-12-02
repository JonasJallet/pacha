use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub name: String,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub primary: bool,
}

impl Area {
    pub fn right(&self) -> f32 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Floor {
    pub name: String,
    pub left: f32,
    pub right: f32,
    pub ground: f32,
    pub top: f32,
}

pub fn lowest_bottom(areas: &[Area]) -> f32 {
    areas.iter().map(Area::bottom).fold(0.0, f32::max)
}

pub fn floors(areas: &[Area]) -> Vec<Floor> {
    let lowest = lowest_bottom(areas);
    let mut cuts: Vec<f32> = areas.iter().flat_map(|area| [area.left, area.right()]).collect();
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let mut out: Vec<Floor> = Vec::new();
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let middle = (from + to) / 2.0;
        let Some(best) = areas
            .iter()
            .filter(|area| area.left <= middle && middle < area.right())
            .max_by(|a, b| a.bottom().total_cmp(&b.bottom()))
        else {
            continue;
        };
        match out.last_mut() {
            Some(last) if last.name == best.name && (last.right - from).abs() < 0.5 => last.right = to,
            _ => out.push(Floor { name: best.name.clone(), left: from, right: to, ground: lowest - best.bottom(), top: lowest - best.top }),
        }
    }
    for index in 1..out.len() {
        let next = out[index].left;
        out[index - 1].right = next;
    }
    out
}

pub fn floor_at(floors: &[Floor], x: f32) -> Option<&Floor> {
    floors.iter().find(|floor| x < floor.right).or(floors.last())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub base: f32,
    pub floors: Vec<Floor>,
}

pub fn terrain(areas: &[Area]) -> Option<Terrain> {
    let left = areas.iter().map(|area| area.left).reduce(f32::min)?;
    let top = areas.iter().map(|area| area.top).reduce(f32::min)?;
    let right = areas.iter().map(Area::right).reduce(f32::max)?;
    let bottom = lowest_bottom(areas);
    let floors = floors(areas).into_iter().map(|floor| Floor { left: floor.left - left, right: floor.right - left, ..floor }).collect();
    Some(Terrain { left, top, width: right - left, height: bottom - top, base: bottom - top, floors })
}

pub fn home_after(terrain: &Terrain, areas: &[Area], x: f32, middle: f32, width: f32) -> Option<Home> {
    let name = &floor_at(&terrain.floors, x)?.name;
    let area = areas.iter().find(|area| &area.name == name)?;
    let span = (area.width - width).max(1.0);
    let fraction = ((terrain.left + x - middle - area.left) / span).clamp(0.0, 1.0);
    Some(Home { screen: Some(area.name.clone()), fraction })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Home {
    pub screen: Option<String>,
    pub fraction: f32,
}

impl Home {
    pub fn from(value: &Value) -> Option<Home> {
        let fraction = |number: &Value| number.as_f64().filter(|value| value.is_finite()).map(|value| (value as f32).clamp(0.0, 1.0));
        match value {
            Value::Number(_) => Some(Home { screen: None, fraction: fraction(value)? }),
            Value::Object(map) => {
                let screen = match map.get("screen") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(name)) if !name.is_empty() && name.chars().count() <= 64 => Some(name.clone()),
                    _ => return None,
                };
                Some(Home { screen, fraction: fraction(map.get("fraction")?)? })
            }
            _ => None,
        }
    }
}

pub fn home_area<'a>(areas: &'a [Area], home: Option<&Home>) -> Option<(&'a Area, Option<f32>)> {
    let primary = areas.iter().find(|area| area.primary).or(areas.first())?;
    Some(match home {
        None => (primary, None),
        Some(Home { screen: None, fraction }) => (primary, Some(*fraction)),
        Some(Home { screen: Some(name), fraction }) => match areas.iter().find(|area| &area.name == name) {
            Some(area) => (area, Some(*fraction)),
            None => (primary, None),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{Area, Home, floor_at, floors, home_after, home_area, lowest_bottom, terrain};
    use serde_json::json;

    fn area(name: &str, left: f32, top: f32, width: f32, height: f32, primary: bool) -> Area {
        Area { name: name.into(), left, top, width, height, primary }
    }

    fn bureau() -> Vec<Area> {
        vec![
            area("HDMI-1", 0.0, 0.0, 1920.0, 1080.0, false),
            area("DP-1", 1920.0, 32.0, 1920.0, 1048.0, true),
            area("eDP-1", 3840.0, 0.0, 1920.0, 1200.0, false),
        ]
    }

    #[test]
    fn les_trois_ecrans_du_bureau() {
        let areas = bureau();
        assert_eq!(lowest_bottom(&areas), 1200.0);
        let floors = floors(&areas);
        let names: Vec<&str> = floors.iter().map(|floor| floor.name.as_str()).collect();
        assert_eq!(names, ["HDMI-1", "DP-1", "eDP-1"]);
        assert_eq!(floors.iter().map(|floor| floor.ground).collect::<Vec<_>>(), [120.0, 120.0, 0.0]);
        assert_eq!(floors.iter().map(|floor| floor.top).collect::<Vec<_>>(), [1200.0, 1168.0, 1200.0]);
        assert_eq!(floors.iter().map(|floor| (floor.left, floor.right)).collect::<Vec<_>>(), [(0.0, 1920.0), (1920.0, 3840.0), (3840.0, 5760.0)]);
    }

    #[test]
    fn un_trou_entre_deux_ecrans_est_comble() {
        let floors = floors(&[area("A", 0.0, 0.0, 1000.0, 800.0, true), area("B", 1200.0, 0.0, 800.0, 800.0, false)]);
        assert_eq!(floors.iter().map(|floor| (floor.left, floor.right)).collect::<Vec<_>>(), [(0.0, 1200.0), (1200.0, 2000.0)]);
    }

    #[test]
    fn un_ecran_au_dessus_d_un_autre_est_ignore() {
        let floors = floors(&[area("haut", 0.0, 0.0, 1000.0, 500.0, true), area("bas", 0.0, 500.0, 1000.0, 500.0, false)]);
        assert_eq!(floors.len(), 1);
        assert_eq!(floors[0].name, "bas");
        assert_eq!(floors[0].ground, 0.0);
        let floors = super::floors(&[area("A", 0.0, 0.0, 1000.0, 700.0, true), area("B", 500.0, 0.0, 1000.0, 800.0, false)]);
        assert_eq!(floors.iter().map(|floor| (floor.name.as_str(), floor.left, floor.right)).collect::<Vec<_>>(), [("A", 0.0, 500.0), ("B", 500.0, 1500.0)]);
    }

    #[test]
    fn floor_at_hors_de_tout_ecran_prend_le_plus_proche() {
        let floors = floors(&bureau());
        assert_eq!(floor_at(&floors, -50.0).unwrap().name, "HDMI-1");
        assert_eq!(floor_at(&floors, 1919.0).unwrap().name, "HDMI-1");
        assert_eq!(floor_at(&floors, 1920.0).unwrap().name, "DP-1");
        assert_eq!(floor_at(&floors, 9000.0).unwrap().name, "eDP-1");
        assert!(floor_at(&[], 10.0).is_none());
    }

    #[test]
    fn une_place_sur_un_ecran_absent_tombe_sur_le_principal() {
        let areas = bureau();
        let away = Home { screen: Some("DP-9".into()), fraction: 0.3 };
        let (area, fraction) = home_area(&areas, Some(&away)).unwrap();
        assert_eq!((area.name.as_str(), fraction), ("DP-1", None), "dans son coin de l'écran principal");
        let there = Home { screen: Some("eDP-1".into()), fraction: 0.3 };
        let (area, fraction) = home_area(&areas, Some(&there)).unwrap();
        assert_eq!((area.name.as_str(), fraction), ("eDP-1", Some(0.3)));
        let (area, fraction) = home_area(&areas, None).unwrap();
        assert_eq!((area.name.as_str(), fraction), ("DP-1", None));
        assert!(home_area(&[], None).is_none());
    }

    #[test]
    fn l_ancien_nombre_vaut_l_ecran_principal() {
        assert_eq!(Home::from(&json!(0.25)), Some(Home { screen: None, fraction: 0.25 }));
        assert_eq!(Home::from(&json!({"screen": "eDP-1", "fraction": 0.5})), Some(Home { screen: Some("eDP-1".into()), fraction: 0.5 }));
        assert_eq!(Home::from(&json!({"screen": null, "fraction": 0.5})), Some(Home { screen: None, fraction: 0.5 }));
        assert_eq!(Home::from(&json!(null)), None);
        assert_eq!(Home::from(&json!({"screen": 3, "fraction": 0.5})), None);
        assert_eq!(Home::from(&json!(2.0)).map(|home| home.fraction), Some(1.0), "ramenée entre 0 et 1");
        let areas = bureau();
        let (area, fraction) = home_area(&areas, Home::from(&json!(0.25)).as_ref()).unwrap();
        assert_eq!((area.name.as_str(), fraction), ("DP-1", Some(0.25)));
    }

    #[test]
    fn le_terrain_de_jeu_couvre_tous_les_ecrans() {
        let whole = terrain(&bureau()).unwrap();
        assert_eq!((whole.left, whole.top, whole.width, whole.height), (0.0, 0.0, 5760.0, 1200.0));
        assert_eq!(whole.base, 1200.0, "le bas le plus bas, dans la fenêtre");
        assert_eq!(whole.floors.iter().map(|floor| (floor.left, floor.right, floor.ground)).collect::<Vec<_>>(),
            [(0.0, 1920.0, 120.0), (1920.0, 3840.0, 120.0), (3840.0, 5760.0, 0.0)]);
        let shifted = terrain(&[area("A", 100.0, 50.0, 800.0, 600.0, true), area("B", 900.0, 50.0, 800.0, 700.0, false)]).unwrap();
        assert_eq!((shifted.left, shifted.top, shifted.width, shifted.height, shifted.base), (100.0, 50.0, 1600.0, 700.0, 700.0));
        assert_eq!(shifted.floors.iter().map(|floor| (floor.left, floor.right, floor.ground)).collect::<Vec<_>>(), [(0.0, 800.0, 100.0), (800.0, 1600.0, 0.0)]);
        assert!(terrain(&[]).is_none());
    }

    #[test]
    fn la_fin_de_partie_dit_l_ecran_et_la_fraction() {
        let areas = bureau();
        let whole = terrain(&areas).unwrap();
        let home = home_after(&whole, &areas, 4800.0, 60.0, 167.0).unwrap();
        assert_eq!(home.screen.as_deref(), Some("eDP-1"));
        assert!((home.fraction - 900.0 / 1753.0).abs() < 1e-4, "{}", home.fraction);
        assert_eq!(home_after(&whole, &areas, 10.0, 60.0, 167.0).unwrap().fraction, 0.0);
    }
}
