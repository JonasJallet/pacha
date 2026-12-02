//! Les sons du chat : quel lecteur du système, avec quels arguments, quel volume ; les
//! fichiers embarqués et leur copie sur disque.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pacha_lib::builtin;
use pacha_lib::sound::{Reader, command, duration, ensure, pick, scaled};

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

const FILE: &str = "/cache/sons/miaou.wav";

#[test]
fn pw_play_recoit_le_volume() {
    assert_eq!(command(&Reader::PwPlay, Path::new(FILE), 50), (OsString::from("pw-play"), args(&["--volume=0.50", FILE])));
    assert_eq!(command(&Reader::PwPlay, Path::new(FILE), 100).1[0], OsString::from("--volume=1.00"));
}

#[test]
fn paplay_compte_sur_65536() {
    assert_eq!(command(&Reader::Paplay, Path::new(FILE), 50), (OsString::from("paplay"), args(&["--volume=32768", FILE])));
}

#[test]
fn afplay_prend_v() {
    assert_eq!(command(&Reader::Afplay, Path::new(FILE), 50), (OsString::from("afplay"), args(&["-v", "0.50", FILE])));
}

#[test]
fn le_lecteur_d_essai_passe_en_premier() {
    let custom = PathBuf::from("/essai/lecteur.sh");
    assert_eq!(pick(Some(custom.clone()), |_| true), Some(Reader::Custom(custom.clone())));
    assert_eq!(command(&Reader::Custom(custom.clone()), Path::new(FILE), 50), (custom.into_os_string(), args(&[FILE, "0.50"])));
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn sans_lecteur_rien() {
    assert_eq!(pick(None, |_| false), None);
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn pw_play_avant_paplay() {
    assert_eq!(pick(None, |name| name == "paplay"), Some(Reader::Paplay));
    assert_eq!(pick(None, |_| true), Some(Reader::PwPlay));
}

/// Un petit WAV : en-tête de 44 octets, puis des échantillons 16 bits.
fn wav(samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&22050u32.to_le_bytes());
    bytes.extend_from_slice(&44100u32.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&data);
    bytes
}

#[test]
fn le_volume_divise_les_echantillons() {
    let original = wav(&[1000, -1000, 32767, -32768, 0, 7]);
    let half = scaled(&original, 50);
    assert_eq!(half.len(), original.len());
    assert_eq!(&half[..44], &original[..44], "en-tête gardé");
    let samples: Vec<i16> = half[44..].chunks(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect();
    for (got, want) in samples.iter().zip([500i16, -500, 16383, -16384, 0, 3]) {
        assert!((got - want).abs() <= 1, "{got} au lieu de {want}");
    }
    assert_eq!(scaled(&original, 100), original);
}

#[test]
fn le_fichier_n_est_ecrit_qu_une_fois() {
    let folder = std::env::temp_dir().join(format!("pacha-sons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let first = ensure(&folder, "mrrp").expect("écrit");
    assert_eq!(first, folder.join("mrrp.wav"));
    let written = std::fs::metadata(&first).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let second = ensure(&folder, "mrrp").expect("déjà là");
    assert_eq!(second, first);
    assert_eq!(std::fs::metadata(&second).unwrap().modified().unwrap(), written, "pas réécrit");
    assert!(ensure(&folder, "zebre").is_err(), "son inconnu");
}

#[test]
fn six_sons_embarques() {
    let names: Vec<&str> = builtin::SOUNDS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["miaou", "miaouLong", "miaouDouble", "miaouTriste", "mrrp", "ronron"]);
    for (name, bytes) in builtin::SOUNDS {
        assert!(bytes.starts_with(b"RIFF"), "{name}");
    }
}

#[test]
fn un_son_refait_remplace_sa_copie() {
    let folder = std::env::temp_dir().join(format!("pacha-sons-refait-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let file = ensure(&folder, "miaou").expect("écrit");
    // Une copie d'une autre version du son, de la même taille : elle doit être remplacée.
    let (_, bytes) = builtin::SOUNDS.iter().find(|(name, _)| *name == "miaou").unwrap();
    let mut old = bytes.to_vec();
    let last = old.len() - 1;
    old[last] ^= 0xff;
    std::fs::write(&file, &old).unwrap();
    ensure(&folder, "miaou").expect("réécrit");
    assert!(std::fs::read(&file).unwrap() == *bytes, "la copie est celle du son embarqué");
}

#[test]
fn la_duree_d_un_son_se_lit_dans_son_en_tete() {
    assert_eq!(duration(&wav(&vec![0; 22050])), Some(std::time::Duration::from_secs(1)));
    assert_eq!(duration(&wav(&vec![0; 11025])), Some(std::time::Duration::from_millis(500)));
    assert_eq!(duration(b"pas un son"), None);
    for (name, bytes) in builtin::SOUNDS {
        let seconds = duration(bytes).unwrap_or_else(|| panic!("{name}")).as_secs_f64();
        assert!((0.3..2.0).contains(&seconds), "{name} : {seconds} s");
    }
}
