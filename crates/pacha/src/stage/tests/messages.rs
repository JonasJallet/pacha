use std::fmt::Display;
use std::path::PathBuf;

use pacha_desk::paths::Paths;
use pacha_desk::sound::Reader;

use crate::error::Failure;
use crate::stage::run;
use crate::voice::Voice;

fn told<T, E: Display>(result: Result<T, E>) -> String {
    match result {
        Ok(_) => "no error".to_owned(),
        Err(error) => error.to_string(),
    }
}

#[test]
fn every_message_of_the_program_is_kept() {
    let root = std::env::temp_dir().join(format!("pacha-messages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("file");
    std::fs::write(&file, "").unwrap();

    let play = |reader: Option<Reader>, name: &str| {
        told(Voice::new(root.join("sounds"), reader).play(name))
    };
    assert_eq!(play(None, "meow"), "no sound player");
    let player = Reader::Custom(PathBuf::from("/nonexistent/player"));
    assert_eq!(
        play(Some(player.clone()), "meow"),
        "/nonexistent/player: No such file or directory (os error 2)"
    );
    assert_eq!(play(Some(player.clone()), "bark"), "unknown sound: bark");
    assert_eq!(
        told(Voice::new(file.clone(), Some(player)).play("meow")),
        "File exists (os error 17)"
    );
    let mut silent = Voice::in_memory(root.join("sounds"));
    assert_eq!(told(silent.play("bark")), "unknown sound");

    let mut paths = Paths::from_env(&root, |_| None);
    paths.state = file.clone();
    assert_eq!(
        told(run(paths, "0")),
        format!("{}: File exists (os error 17)", file.display())
    );
    std::fs::remove_dir_all(&root).unwrap();

    assert_eq!(Failure::UnreadableSound.to_string(), "unreadable sound");
    assert_eq!(
        Failure::UnknownPattern("x".to_owned()).to_string(),
        "unknown pattern: x"
    );
}
