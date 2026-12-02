//! Essais du pantin : lecture des fichiers, ordre de dessin, lecteur de mouvements
//! (comparé à la maquette `tools/dessine.py`), rendu.
use std::sync::Arc;

use pacha_lib::anim::{FADE_OUT, Player};
use pacha_lib::builtin;
use pacha_lib::paint::{Painter, View, locate};
use pacha_lib::skin::{Ease, Layer, Model, Values};
use resvg::tiny_skia::Pixmap;

fn model() -> Arc<Model> {
    Arc::new(Model::parse(builtin::RIG, builtin::MOVES).expect("le chat livré se lit"))
}

fn place(model: &Model, layer: Layer, id: &str) -> usize {
    let part = model.part(id).unwrap_or_else(|| panic!("pièce {id}"));
    model
        .draw
        .iter()
        .position(|&(l, p)| l == layer && p == part)
        .unwrap_or_else(|| panic!("{id} n'est pas dessinée en {layer:?}"))
}

#[test]
fn le_chat_livre_a_ses_pieces_ses_poses_et_ses_animations() {
    let model = model();
    assert_eq!(model.parts.len(), 19);
    assert_eq!(model.rest_pose, "sit");
    for pose in ["sit", "stand", "loaf", "wave", "sad", "happy", "scream", "crouch"] {
        assert!(model.pose(pose).is_some(), "pose {pose}");
    }
    for animation in ["blink", "walk", "hop", "snooze", "waving", "talk", "purr", "pounce"] {
        assert!(model.animation(animation).is_some(), "animation {animation}");
    }
    // Les parents précèdent toujours leurs enfants.
    for (index, part) in model.parts.iter().enumerate() {
        if let Some(parent) = part.parent {
            assert!(parent < index, "{} avant son parent", part.id);
        }
    }
    // Une pièce cachée au repos l'est dans la pose de repos.
    let lids = model.part("lids").unwrap();
    assert_eq!(model.pose("sit").unwrap()[lids].o, 0.0);
    assert_eq!(model.pose("loaf").unwrap()[lids].o, 1.0);
}

#[test]
fn les_liseres_passent_derriere_tout_le_reste() {
    let model = model();
    let first_color = model.draw.iter().position(|&(layer, _)| layer != Layer::Contour).unwrap();
    assert!(model.draw[first_color..].iter().all(|&(layer, _)| layer != Layer::Contour));
    assert!(first_color >= 10);
}

#[test]
fn les_traits_de_la_queue_passent_sous_toutes_ses_couleurs() {
    let model = model();
    let inks = ["tail1", "tail2", "tail3"].map(|id| place(&model, Layer::Ink, id));
    let arts = ["tail1", "tail2", "tail3"].map(|id| place(&model, Layer::Art, id));
    assert!(inks.iter().max() < arts.iter().min(), "traits {inks:?}, couleurs {arts:?}");
    assert!(arts[0] < arts[1] && arts[1] < arts[2]);
}

#[test]
fn chaque_piece_est_dessinee_a_son_rang() {
    let model = model();
    let art = |id: &str| place(&model, Layer::Art, id);
    assert!(art("tail3") < art("body"), "la queue est derrière le corps");
    assert!(art("legFF") < art("body") && art("body") < art("legFN"), "une patte derrière, une devant");
    assert!(art("body") < art("head"));
    assert!(art("earL") < art("head") && art("earR") < art("head"), "les oreilles sont derrière la tête");
    assert!(art("head") < art("eyes") && art("head") < art("mouth"));
}

#[test]
fn un_fichier_fautif_est_refuse_avec_la_raison() {
    let rig = r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":null,"pivot":[0,0]},{"id":"b","parent":"a","pivot":[1,1]}]}"#;
    let ok = r#"{"rest":"sit","poses":{"sit":{}},"animations":{}}"#;
    assert!(Model::parse(rig, ok).is_ok());

    let unknown_part = r#"{"rest":"sit","poses":{"sit":{"zzz":{"r":1}}}}"#;
    assert!(Model::parse(rig, unknown_part).unwrap_err().contains("zzz"));

    let no_rest = r#"{"rest":"debout","poses":{"sit":{}}}"#;
    assert!(Model::parse(rig, no_rest).unwrap_err().contains("debout"));

    let bad_ease = r#"{"rest":"sit","poses":{"sit":{}},"animations":{"x":{"ease":"rebond","tracks":{"a":{"r":[0,1]}}}}}"#;
    assert!(Model::parse(rig, bad_ease).unwrap_err().contains("rebond"));

    let orphan = r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":"fantome","pivot":[0,0]}]}"#;
    assert!(Model::parse(orphan, ok).unwrap_err().contains("fantome"));

    let cycle = r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":"b","pivot":[0,0]},{"id":"b","parent":"a","pivot":[0,0]}]}"#;
    assert!(Model::parse(cycle, ok).is_err());

    let typo = r#"{"rest":"sit","poses":{"sit":{"a":{"rotation":3}}}}"#;
    assert!(Model::parse(rig, typo).is_err(), "une clé inconnue dans une pose est une faute de frappe");
}

#[test]
fn une_pose_glisse_vers_la_suivante() {
    let model = model();
    let head = model.part("head").unwrap();
    let mut player = Player::new(model.clone());
    assert_eq!(player.values(0.0)[head], Values::REST);
    assert!(player.set_pose("wave", 1.0, 0.2, Ease::Lin));
    assert!(player.moving(1.1));
    let middle = player.values(1.1)[head];
    assert!((middle.r - 3.0).abs() < 1e-4, "à mi-chemin : {middle:?}");
    assert_eq!(player.values(1.2)[head].r, 6.0);
    assert!(!player.moving(1.2));
    assert!(!player.set_pose("pose-inconnue", 2.0, 0.2, Ease::Lin));
    assert_eq!(player.pose(), "wave");
}

#[test]
fn une_piece_qui_s_efface_part_tot_et_une_qui_apparait_arrive_tard() {
    let model = model();
    let (eyes, lids) = (model.part("eyes").unwrap(), model.part("lids").unwrap());
    let mut player = Player::new(model.clone());
    player.set_pose("loaf", 0.0, 0.9, Ease::Lin);
    let early = player.values(0.3);
    assert!(early[eyes].o < 0.01, "les yeux sont déjà fermés : {}", early[eyes].o);
    assert!(early[lids].o < 0.01, "les paupières ne sont pas encore là : {}", early[lids].o);
    let late = player.values(0.75);
    assert!(late[lids].o > 0.4 && late[lids].o < 0.6, "{}", late[lids].o);
}

#[test]
fn les_animations_s_ajoutent_a_la_pose_et_finissent() {
    let model = model();
    let cat = model.part("cat").unwrap();
    let mut player = Player::new(model.clone());
    assert!(player.play("hop", 2.0));
    assert!(!player.play("animation-inconnue", 2.0));
    let up = player.values(2.0 + 0.56 * 0.5)[cat];
    assert!((up.y + 38.0).abs() < 0.01, "au sommet du saut : {up:?}");
    assert!(player.moving(2.3));
    player.prune(2.6);
    assert!(!player.moving(2.6));
    assert_eq!(player.values(2.6)[cat], Values::REST);
}

#[test]
fn une_boucle_entre_et_sort_en_douceur() {
    let model = model();
    let leg = model.part("legFN").unwrap();
    let mut player = Player::new(model.clone());
    player.set_pose("stand", 0.0, 0.0, Ease::Lin);
    let still = player.values(1.0)[leg].r;
    player.play("walk", 1.0);
    player.play("walk", 1.2);
    assert!(player.is_playing("walk"));
    // Un quart de cycle (130 ms) après le départ, la patte est au bout de sa course.
    assert!((player.values(1.13)[leg].r - still - 22.0).abs() < 0.05);
    // Le second « play » n'a pas relancé la boucle : même phase 1,04 s après le premier départ.
    assert!((player.values(2.17)[leg].r - still - 22.0).abs() < 0.05);
    player.stop("walk", 2.17);
    assert!(!player.is_playing("walk"));
    let fading = player.values(2.17 + FADE_OUT / 2.0)[leg].r - still;
    assert!(fading.abs() < 12.0 && fading.abs() > 4.0, "en cours d'arrêt : {fading}");
    assert!((player.values(2.17 + FADE_OUT)[leg].r - still).abs() < 1e-4);
    player.prune(2.17 + FADE_OUT);
    assert!(!player.moving(2.17 + FADE_OUT));
}

#[test]
fn le_lecteur_calcule_comme_la_maquette() {
    let reference: serde_json::Value =
        serde_json::from_str(include_str!("data/histoire.json")).expect("valeurs de référence");
    let model = model();
    let names: Vec<&str> = reference["parts"].as_array().unwrap().iter().map(|name| name.as_str().unwrap()).collect();
    let indices: Vec<usize> = names.iter().map(|name| model.part(name).unwrap()).collect();
    let commands = reference["commands"].as_array().unwrap();
    let mut player = Player::new(model.clone());
    let mut next = 0;
    let mut worst = 0f32;
    for sample in reference["samples"].as_array().unwrap() {
        let at = sample["at"].as_f64().unwrap();
        while next < commands.len() && commands[next]["at"].as_f64().unwrap() <= at {
            let command = &commands[next];
            let (when, name) = (command["at"].as_f64().unwrap(), command["name"].as_str().unwrap());
            match command["kind"].as_str().unwrap() {
                "pose" => {
                    let ease = Ease::parse(command["ease"].as_str().unwrap()).unwrap();
                    assert!(player.set_pose(name, when, command["seconds"].as_f64().unwrap(), ease));
                }
                "play" => assert!(player.play(name, when)),
                "stop" => player.stop(name, when),
                other => panic!("commande {other}"),
            }
            next += 1;
        }
        let values = player.values(at);
        for (row, &index) in sample["values"].as_array().unwrap().iter().zip(&indices) {
            let expected: Vec<f32> = row.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            let got = values[index];
            for (key, (a, b)) in [got.r, got.x, got.y, got.sx, got.sy, got.o].into_iter().zip(expected).enumerate() {
                worst = worst.max((a - b).abs());
                assert!(
                    (a - b).abs() < 3e-3,
                    "à {at} s, pièce {}, grandeur {key} : {a} au lieu de {b}",
                    model.parts[index].id
                );
            }
        }
        player.prune(at);
    }
    assert_eq!(next, commands.len(), "toutes les commandes ont été jouées");
    println!("plus grand écart avec la maquette : {worst}");
}

fn render(pose: &str, flip: bool) -> Pixmap {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("dessin");
    let mut pixmap = Pixmap::new(200, 200).unwrap();
    painter.paint(&model, model.pose(pose).unwrap(), &View { scale: 0.5, dx: 0.0, dy: 0.0, flip, turn: 0.0 }, &mut pixmap);
    pixmap
}

fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let color = pixmap.pixel(x, y).unwrap();
    (color.red(), color.green(), color.blue(), color.alpha())
}

#[test]
fn le_chat_assis_est_dessine_la_ou_on_l_attend() {
    let image = render("sit", false);
    assert_eq!(pixel(&image, 2, 2).3, 0, "le coin est transparent");
    let fur = pixel(&image, 92, 50);
    assert!(fur.3 == 255 && fur.0 > 235 && fur.1 > 230, "front clair : {fur:?}");
    // La tête réduite à 0,92 autour de (200, 222) le 01/12/2026 : les points de la tête suivent.
    let eye = pixel(&image, 73, 69);
    assert!(eye.3 == 255 && eye.0 < 90, "œil sombre : {eye:?}");
    let patch = pixel(&image, 135, 64);
    assert!(patch.0 > 80 && patch.0 < 140 && patch.0 > patch.2, "tache brune : {patch:?}");
    let halo = pixel(&image, 93, 35);
    assert!(halo == (255, 255, 255, 255), "liseré blanc au-dessus de la tête : {halo:?}");
    let ground = pixel(&image, 100, 199);
    assert_eq!(ground.3, 0, "rien sous le sol : {ground:?}");
}

#[test]
fn retourne_le_chat_est_son_reflet() {
    let (plain, flipped) = (render("sit", false), render("sit", true));
    for (x, y) in [(73, 69), (92, 55), (135, 64), (30, 120), (160, 170)] {
        let (a, b) = (pixel(&plain, x, y), pixel(&flipped, 199 - x, y));
        let near = |p: u8, q: u8| (p as i32 - q as i32).abs() <= 40;
        assert!(near(a.0, b.0) && near(a.1, b.1) && near(a.2, b.2) && near(a.3, b.3), "({x},{y}) : {a:?} et {b:?}");
    }
}

#[test]
fn le_meme_etat_donne_la_meme_image() {
    assert_eq!(render("stand", false).data(), render("stand", false).data());
    assert_ne!(render("stand", false).data(), render("sit", false).data());
}

#[test]
fn une_piece_a_demi_effacee_est_a_demi_visible() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let mut values = model.pose("sit").unwrap().to_vec();
    let eyes = model.part("eyes").unwrap();
    values[eyes].o = 0.5;
    let mut pixmap = Pixmap::new(200, 200).unwrap();
    painter.paint(&model, &values, &View { scale: 0.5, dx: 0.0, dy: 0.0, flip: false, turn: 0.0 }, &mut pixmap);
    let eye = pixel(&pixmap, 73, 69);
    assert!(eye.0 > 110 && eye.0 < 180, "œil à moitié fondu dans le pelage : {eye:?}");
}

#[test]
fn un_dessin_sans_une_piece_est_refuse() {
    let model = model();
    let broken = builtin::ART.replace(r#"<g id="head">"#, r#"<g id="tete">"#);
    let error = Painter::new(&broken, &model).err().expect("refus");
    assert!(error.contains("head"), "{error}");
}

#[test]
fn le_rendu_d_une_image_reste_bon_marche() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let mut player = Player::new(model.clone());
    player.set_pose("stand", 0.0, 0.0, Ease::Lin);
    player.play("walk", 0.0);
    // Taille d'une vraie fenêtre : le chat fait 170 points de haut.
    let (scale, mut pixmap) = (0.425f32, Pixmap::new(190, 200).unwrap());
    let started = std::time::Instant::now();
    let frames = 60;
    for frame in 0..frames {
        pixmap.fill(resvg::tiny_skia::Color::TRANSPARENT);
        painter.paint(&model, &player.values(frame as f64 / 60.0), &View { scale, dx: 0.0, dy: 30.0, flip: false, turn: 0.0 }, &mut pixmap);
    }
    let each = started.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    println!("une image de marche : {each:.2} ms");
    assert!(each < 25.0, "le rendu d'une image prend {each:.1} ms");
}

#[test]
fn un_point_de_la_tete_suit_la_tete() {
    let model = model();
    let head = model.part("head").unwrap();
    let rest = model.pose("sit").unwrap();
    assert_eq!(locate(&model, rest, head, (268.0, 92.0)), (268.0, 92.0), "au repos, rien ne bouge");
    // Couché, la tête descend avec son point (d'une centaine d'unités : posée sur l'avant du corps).
    let (x, y) = locate(&model, model.pose("loaf").unwrap(), head, (268.0, 92.0));
    assert!(y > 92.0 + 90.0 && (x - 268.0).abs() < 60.0, "({x}, {y})");
    // Un saut du chat entier emporte la tête.
    let mut values = rest.to_vec();
    values[model.part("cat").unwrap()].y = -30.0;
    assert_eq!(locate(&model, &values, head, (268.0, 92.0)), (268.0, 62.0));
}

/// Le chat dans une image plus large que son dessin, comme dans sa fenêtre : une marge
/// de 40 unités d'un côté, pour la queue.
fn framed(pose: &str, flip: bool) -> Pixmap {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("dessin");
    let mut pixmap = Pixmap::new(220, 200).unwrap();
    painter.paint(&model, model.pose(pose).unwrap(), &View::framed(0.5, 0.0, 40.0, flip), &mut pixmap);
    pixmap
}

#[test]
fn retourne_dans_sa_fenetre_le_chat_garde_toute_sa_queue() {
    for pose in ["stand", "sit", "loaf", "crouch"] {
        let (normal, flipped) = (framed(pose, false), framed(pose, true));
        let (width, height) = (normal.width(), normal.height());
        // À l'endroit, la queue dépasse du dessin à droite : la marge est là pour elle.
        // Retourné, c'est à gauche qu'il la lui faut : rien ne doit toucher le bord.
        for y in 0..height {
            assert_eq!(pixel(&flipped, 0, y).3, 0, "{pose} retourné : coupé au bord gauche (ligne {y})");
            assert_eq!(pixel(&normal, width - 1, y).3, 0, "{pose} : coupé au bord droit (ligne {y})");
        }
        // Et l'image retournée est le reflet de l'autre, à un liseré de lissage près.
        let mut different = 0;
        for y in 0..height {
            for x in 0..width {
                if pixel(&flipped, x, y).3.abs_diff(pixel(&normal, width - 1 - x, y).3) > 48 {
                    different += 1;
                }
            }
        }
        assert!(different < 40, "{pose} : {different} points diffèrent du reflet");
    }
}

#[test]
fn la_vue_dit_ou_tombe_un_point_du_dessin() {
    let model = model();
    let normal = View::framed(0.5, 0.0, 40.0, false);
    let flipped = View::framed(0.5, 0.0, 40.0, true);
    assert_eq!(normal.x(&model, 0.0), 0.0);
    assert_eq!(normal.x(&model, 200.0), 100.0, "le milieu du chat");
    assert_eq!(flipped.x(&model, 200.0), 120.0, "retourné, son milieu se décale de la marge");
    assert_eq!(flipped.x(&model, 400.0), 20.0);
    assert_eq!(flipped.x(&model, 0.0), 220.0);
}

#[test]
fn couche_en_pain_les_pattes_avant_restent_sous_le_menton() {
    // Choix de Jonas du 28/11/2026 : couché « en pain », la tête posée sur l'avant du corps,
    // le bout des deux pattes avant visible sous le menton ; les pattes arrière restent cachées.
    let model = model();
    let loaf = model.pose("loaf").expect("pose couchée");
    let opacity = |id: &str| loaf[model.part(id).unwrap_or_else(|| panic!("pièce {id}"))].o;
    assert_eq!((opacity("legFN"), opacity("legFF")), (1.0, 1.0), "pattes avant visibles");
    assert_eq!((opacity("legHN"), opacity("legHF")), (0.0, 0.0), "pattes arrière cachées");
}

#[test]
fn la_respiration_endormie_se_dessine_a_cadence_reduite() {
    // Mesuré le 28/11/2026 : endormi, redessiner 30 fois par seconde une respiration de
    // 1,2 point d'amplitude coûtait de 4 à 7 % d'un cœur. Six images par seconde suffisent.
    use pacha_lib::anim::DEFAULT_FPS;
    let model = model();
    let snooze = model.animation("snooze").expect("respiration");
    assert_eq!(model.animations()[snooze].fps, Some(6.0));
    let mut player = Player::new(model.clone());
    assert_eq!(player.wanted_fps(0.0), None, "au repos, rien à redessiner");
    player.set_pose("loaf", 0.0, 0.5, Ease::InOut);
    assert_eq!(player.wanted_fps(0.2), Some(DEFAULT_FPS), "pendant un changement de pose, cadence pleine");
    player.play("snooze", 1.0);
    assert_eq!(player.wanted_fps(1.5), Some(6.0), "la respiration seule : cadence réduite");
    assert!(player.play("earTwitch", 1.6));
    assert_eq!(player.wanted_fps(1.7), Some(DEFAULT_FPS), "une oreille qui bouge : cadence pleine");
}

/// La boîte des pixels non transparents d'une image : (largeur, hauteur).
fn ink_box(pixmap: &Pixmap) -> (u32, u32) {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..pixmap.height() {
        for x in 0..pixmap.width() {
            if pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 0) {
                (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
            }
        }
    }
    (right.saturating_sub(left), bottom.saturating_sub(top))
}

#[test]
fn un_chat_tourne_d_un_quart_de_tour_est_plus_haut_que_large() {
    // Contre un bord, le chat debout est tourné d'un quart de tour autour de son point d'appui.
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let stand = model.pose("stand").unwrap();
    let draw = |turn: f32| {
        let mut pixmap = Pixmap::new(900, 900).unwrap();
        painter.paint(&model, stand, &View { scale: 1.0, dx: 250.0, dy: 250.0, flip: false, turn }, &mut pixmap);
        ink_box(&pixmap)
    };
    let (width, height) = draw(0.0);
    assert!(width > height, "debout : {width} × {height}");
    let (width, height) = draw(-90.0);
    assert!(height > width, "tourné : {width} × {height}");
    assert_eq!(View::framed(1.0, 0.0, 0.0, false).turn, 0.0);
}

#[test]
fn la_pastille_est_a_cote_du_chat() {
    // Demande de Jonas du 30/11/2026 : la pastille du nombre de notifications à côté du
    // chat, pas sur lui. Son centre et une couronne autour restent hors du dessin, quelle
    // que soit la pose, et dans le cadre de la fenêtre (dessin de 400 de large, plus 40).
    use pacha_lib::paint::BADGE_AT;
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let head = model.part("head").unwrap();
    for pose in ["sit", "loaf", "wave", "happy", "sad", "scream", "curious"] {
        let values = model.pose(pose).unwrap();
        let mut pixmap = Pixmap::new(440, 480).unwrap();
        painter.paint(&model, values, &View { scale: 1.0, dx: 0.0, dy: 70.0, flip: false, turn: 0.0 }, &mut pixmap);
        let (x, y) = locate(&model, values, head, BADGE_AT);
        assert!((20.0..420.0).contains(&x) && (20.0..460.0).contains(&(y + 70.0)), "{pose} : pastille hors cadre ({x}, {y})");
        // La pastille dessinée : 11 × 342 / 170 unités de rayon et un liseré blanc, soit 28
        // unités à la taille par défaut ; plus un petit jour (demande de Jonas du 02/12/2026 :
        // elle était collée à l'oreille).
        // Oreilles basses (« sad »), l'oreille droite tombe vers elle : elle ne la touche pas.
        let wanted = if pose == "sad" { BADGE_DISC } else { BADGE_CLEAR };
        let clear = nearest_ink(&pixmap, x, y + 70.0, 60.0);
        assert!(clear >= wanted, "{pose} : la pastille est à {clear:.1} du chat (au moins {wanted} voulu)");
    }
}

/// Rayon de la pastille et de son liseré, à la taille par défaut ; et ce rayon plus le jour
/// qui la sépare du chat.
const BADGE_DISC: f32 = 28.0;
const BADGE_CLEAR: f32 = 32.0;

/// La distance du point (x, y) au pixel du chat le plus proche, cherchée jusqu'à `reach`.
fn nearest_ink(pixmap: &Pixmap, x: f32, y: f32, reach: f32) -> f32 {
    let mut nearest = reach;
    let (low_x, high_x) = ((x - reach).max(0.0) as u32, ((x + reach) as u32).min(pixmap.width() - 1));
    let (low_y, high_y) = ((y - reach).max(0.0) as u32, ((y + reach) as u32).min(pixmap.height() - 1));
    for py in low_y..=high_y {
        for px in low_x..=high_x {
            if pixmap.pixel(px, py).is_some_and(|pixel| pixel.alpha() > 24) {
                nearest = nearest.min(((px as f32 - x).powi(2) + (py as f32 - y).powi(2)).sqrt());
            }
        }
    }
    nearest
}

#[test]
fn la_pose_suspendu_est_plus_haute_et_plus_etroite_qu_assis() {
    // Attrapé par la peau du cou (demande de Jonas du 01/12/2026) : il pend, pattes et queue
    // vers le bas ; et il se balance doucement.
    let model = model();
    assert!(model.pose("held").is_some(), "pose held");
    assert!(model.animation("dangle").is_some_and(|index| model.animations()[index].looping), "animation dangle, en boucle");
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let draw = |pose: &str| {
        let mut pixmap = Pixmap::new(900, 900).unwrap();
        painter.paint(&model, model.pose(pose).unwrap(), &View { scale: 1.0, dx: 250.0, dy: 250.0, flip: false, turn: 0.0 }, &mut pixmap);
        ink_box(&pixmap)
    };
    let (sit_width, sit_height) = draw("sit");
    let (width, height) = draw("held");
    assert!(height as f32 > sit_height as f32 * 1.1, "suspendu {width} × {height}, assis {sit_width} × {sit_height}");
    assert!(width < sit_width, "suspendu {width} × {height}, assis {sit_width} × {sit_height}");
}

// ── l'assemblage par la carte graphique (01/12/2026) ─────────────────────────
// Chaque couche de chaque pièce est peinte une fois (`Sprites`), puis le chat est assemblé
// à chaque image par des quadrilatères (`assemble`) que la carte graphique dessine. Ici,
// le même assemblage rejoué par le processeur (`draw_quads`) doit ressembler au dessin
// vectoriel de toujours.

/// Part des pixels presque identiques (au plus 32/255 d'écart sur chaque canal), et écart
/// entre les boîtes des pixels opaques.
fn likeness(a: &Pixmap, b: &Pixmap) -> (f32, u32) {
    let close = a.pixels().iter().zip(b.pixels()).filter(|(p, q)| {
        let (p, q) = (p.demultiply(), q.demultiply());
        let near = |x: u8, y: u8| x.abs_diff(y) <= 32;
        (p.alpha() < 16 && q.alpha() < 16) || (near(p.red(), q.red()) && near(p.green(), q.green()) && near(p.blue(), q.blue()) && near(p.alpha(), q.alpha()))
    }).count();
    let bounds = |pixmap: &Pixmap| {
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..pixmap.height() {
            for x in 0..pixmap.width() {
                if pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 64) {
                    (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
                }
            }
        }
        [left, top, right, bottom]
    };
    let drift = bounds(a).iter().zip(bounds(b)).map(|(x, y)| x.abs_diff(y)).max().unwrap_or(0);
    (close as f32 / a.pixels().len() as f32, drift)
}

#[test]
fn l_assemblage_ressemble_au_dessin_vectoriel() {
    use pacha_lib::paint::{assemble, draw_quads};
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let views = [
        View { scale: 0.5, dx: 30.0, dy: 40.0, flip: false, turn: 0.0 },
        View { scale: 0.5, dx: 30.0, dy: 40.0, flip: true, turn: 0.0 },
        View { scale: 0.5, dx: 30.0, dy: 40.0, flip: false, turn: 90.0 },
    ];
    for view in views {
        let sprites = painter.sprites(&model, view.scale * 2.0);
        for pose in ["sit", "stand", "loaf", "wave", "crouch", "held"] {
            let values = model.pose(pose).unwrap();
            let mut vector = Pixmap::new(280, 300).unwrap();
            painter.paint(&model, values, &view, &mut vector);
            let mut assembled = Pixmap::new(280, 300).unwrap();
            draw_quads(&assemble(&model, values, &view, &sprites), &sprites, &mut assembled);
            let (share, drift) = likeness(&vector, &assembled);
            assert!(share >= 0.97 && drift <= 2, "{pose}, retourné {}, tourné {} : {:.1} % de pixels proches, boîtes à {drift} px", view.flip, view.turn, share * 100.0);
        }
    }
}

#[test]
fn les_images_des_couches_suivent_l_echelle() {
    use pacha_lib::paint::SPRITE_PAD;
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    for scale in [0.4_f32, 1.0] {
        let sprites = painter.sprites(&model, scale);
        assert_eq!(sprites.scale, scale);
        assert!(sprites.items.len() >= model.parts.len(), "une image par couche dessinée : {}", sprites.items.len());
        for sprite in &sprites.items {
            let expected = (sprite.bounds.2 * scale).ceil() as u32 + 2 * SPRITE_PAD;
            assert!(sprite.pixmap.width().abs_diff(expected) <= 1, "{} × {scale} : {} pixels, attendu {expected}", sprite.bounds.2, sprite.pixmap.width());
        }
    }
}

// ── la patte avant droite (demande de Jonas du 01/12/2026 : « fait bizarre ») ──────────
// Assis et suspendu, la patte avant lointaine (la droite du chat) sort du poitrail, cachée
// derrière lui : elle ne doit pas élargir la silhouette à hauteur du poitrail, comme un
// poteau collé sur le côté. Seul son pied peut dépasser.

/// Le bord gauche de la silhouette, ligne par ligne, entre `from` et `to` (pixels).
fn left_edges(pixmap: &Pixmap, from: u32, to: u32) -> Vec<Option<u32>> {
    (from..to).map(|y| (0..pixmap.width()).find(|&x| pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 64))).collect()
}

#[test]
fn la_patte_avant_lointaine_sort_du_poitrail() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let far = model.part("legFF").unwrap();
    let view = View { scale: 1.0, dx: 0.0, dy: 60.0, flip: false, turn: 0.0 };
    for pose in ["sit", "held"] {
        let shown = model.pose(pose).unwrap().to_vec();
        let mut hidden = shown.clone();
        hidden[far].o = 0.0;
        let draw = |values: &[Values]| {
            let mut pixmap = Pixmap::new(400, 560).unwrap();
            painter.paint(&model, values, &view, &mut pixmap);
            pixmap
        };
        // Du haut de la patte au-dessus de son pied : de 20 unités au-dessus de son point
        // d'attache à 45 en dessous.
        let top = (model.parts[far].pivot.1 + shown[far].y - 20.0 + 60.0) as u32;
        let (with, without) = (left_edges(&draw(&shown), top, top + 65), left_edges(&draw(&hidden), top, top + 65));
        let worst = with.iter().zip(&without).filter_map(|(a, b)| Some(b.unwrap_or(400).saturating_sub((*a)?))).max().unwrap_or(0);
        assert!(worst <= 2, "{pose} : la patte avant droite dépasse du poitrail de {worst} px");
    }
}

// ── les yeux suivent le point rouge (demande de Jonas du 01/12/2026) ──────────────────

#[test]
fn les_yeux_regardent_le_point() {
    use pacha_lib::paint::gaze;
    let model = model();
    let eye = (186.0, 135.0);
    let reach = (7.0, 5.0);
    let plain = View { scale: 0.5, dx: 0.0, dy: 0.0, flip: false, turn: 0.0 };
    let (x, y) = gaze(&model, &plain, eye, (900.0, 67.5), reach);
    assert!((x - 7.0).abs() < 0.2 && y.abs() < 0.3, "à droite : ({x}, {y})");
    let (x, y) = gaze(&model, &plain, eye, (93.0, -400.0), reach);
    assert!(y < -4.5 && x.abs() < 0.5, "en haut : ({x}, {y})");
    // Retourné (il regarde à droite) : le dessin est en miroir, le décalage aussi.
    let flipped = View { flip: true, ..plain };
    let (x, _) = gaze(&model, &flipped, eye, (-900.0, 67.5), reach);
    assert!((x - 7.0).abs() < 0.2, "retourné, un point à gauche de l'image : ({x})");
    // Contre un mur (quart de tour) : à droite dans l'image, c'est vers le haut du dessin.
    let turned = View { turn: 90.0, ..plain };
    let (x, y) = gaze(&model, &turned, eye, (2000.0, 0.0), reach);
    assert!(y < -3.0 && x.abs() < 3.0, "tourné : ({x}, {y})");
    // Tout près : un petit coup d'œil seulement.
    let (x, _) = gaze(&model, &plain, eye, (98.0, 67.5), reach);
    assert!(x > 0.0 && x < 3.5, "tout près : ({x})");
}

