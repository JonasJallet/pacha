#![expect(
    clippy::cast_possible_truncation,
    reason = "the test values are small and whole"
)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pacha_puppet::builtin;
use pacha_puppet::sound::{Reader, command, duration, ensure, pick, scaled};

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

const FILE: &str = "/cache/sounds/meow.wav";

#[test]
fn pw_play_gets_the_volume() {
    assert_eq!(
        command(&Reader::PwPlay, Path::new(FILE), 50),
        (OsString::from("pw-play"), args(&["--volume=0.50", FILE]))
    );
    assert_eq!(
        command(&Reader::PwPlay, Path::new(FILE), 100).1[0],
        OsString::from("--volume=1.00")
    );
}

#[test]
fn paplay_counts_out_of_65536() {
    assert_eq!(
        command(&Reader::Paplay, Path::new(FILE), 50),
        (OsString::from("paplay"), args(&["--volume=32768", FILE]))
    );
}

#[test]
fn afplay_takes_v() {
    assert_eq!(
        command(&Reader::Afplay, Path::new(FILE), 50),
        (OsString::from("afplay"), args(&["-v", "0.50", FILE]))
    );
}

#[test]
fn the_test_player_comes_first() {
    let custom = PathBuf::from("/test/player.sh");
    assert_eq!(
        pick(Some(custom.clone()), |_| true),
        Some(Reader::Custom(custom.clone()))
    );
    assert_eq!(
        command(&Reader::Custom(custom.clone()), Path::new(FILE), 50),
        (custom.into_os_string(), args(&[FILE, "0.50"]))
    );
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn no_player_nothing() {
    assert_eq!(pick(None, |_| false), None);
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn pw_play_before_paplay() {
    assert_eq!(pick(None, |name| name == "paplay"), Some(Reader::Paplay));
    assert_eq!(pick(None, |_| true), Some(Reader::PwPlay));
}

fn wav(samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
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
fn the_volume_scales_the_samples() {
    let original = wav(&[1000, -1000, 32767, -32768, 0, 7]);
    let half = scaled(&original, 50);
    assert_eq!(half.len(), original.len());
    assert_eq!(&half[..44], &original[..44], "header kept");
    let samples: Vec<i16> = half[44..]
        .chunks(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    for (got, want) in samples.iter().zip([500i16, -500, 16383, -16384, 0, 3]) {
        assert!((got - want).abs() <= 1, "{got} instead of {want}");
    }
    assert_eq!(scaled(&original, 100), original);
}

#[test]
fn the_file_is_written_only_once() {
    let folder = std::env::temp_dir().join(format!("pacha-sounds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let first = ensure(&folder, "mrrp").expect("written");
    assert_eq!(first, folder.join("mrrp.wav"));
    let written = std::fs::metadata(&first).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let second = ensure(&folder, "mrrp").expect("already there");
    assert_eq!(second, first);
    assert_eq!(
        std::fs::metadata(&second).unwrap().modified().unwrap(),
        written,
        "not rewritten"
    );
    assert!(ensure(&folder, "zebra").is_err(), "unknown sound");
}

#[test]
fn six_embedded_sounds() {
    let names: Vec<&str> = builtin::SOUNDS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        ["meow", "meowLong", "meowDouble", "meowSad", "mrrp", "purr"]
    );
    for (name, bytes) in builtin::SOUNDS {
        assert!(bytes.starts_with(b"RIFF"), "{name}");
    }
}

#[test]
fn a_remade_sound_replaces_its_copy() {
    let folder = std::env::temp_dir().join(format!("pacha-sounds-remade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let file = ensure(&folder, "meow").expect("written");
    let (_, bytes) = builtin::SOUNDS
        .iter()
        .find(|(name, _)| *name == "meow")
        .unwrap();
    let mut old = bytes.to_vec();
    let last = old.len() - 1;
    old[last] ^= 0xff;
    std::fs::write(&file, &old).unwrap();
    ensure(&folder, "meow").expect("rewritten");
    assert!(
        std::fs::read(&file).unwrap() == *bytes,
        "the copy is the embedded sound"
    );
}

#[test]
fn a_sound_duration_is_read_from_its_header() {
    assert_eq!(
        duration(&wav(&vec![0; 22050])),
        Some(std::time::Duration::from_secs(1))
    );
    assert_eq!(
        duration(&wav(&vec![0; 11025])),
        Some(std::time::Duration::from_millis(500))
    );
    assert_eq!(duration(b"not a sound"), None);
    for (name, bytes) in builtin::SOUNDS {
        let seconds = duration(bytes)
            .unwrap_or_else(|| panic!("{name}"))
            .as_secs_f64();
        assert!((0.3..2.0).contains(&seconds), "{name}: {seconds} s");
    }
}
