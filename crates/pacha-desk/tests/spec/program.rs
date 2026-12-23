use pacha_desk::setup::{place_program, remove_program, settled};

use crate::home::Home;

#[test]
fn the_program_is_copied_into_place_and_replaces_the_old_one() {
    for windows in [false, true] {
        let home = Home::new();
        let fresh = home.0.join("downloads").join("pacha");
        std::fs::create_dir_all(fresh.parent().unwrap()).unwrap();
        std::fs::write(&fresh, "version 2").unwrap();
        let target = home.0.join("programs").join("pacha").join("pacha.exe");

        let lines = place_program(&fresh, &target, windows).expect("first copy");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 2");
        assert!(lines[0].contains("pacha.exe"), "{lines:?}");

        std::fs::write(&fresh, "version 3").unwrap();
        place_program(&fresh, &target, windows).expect("update");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 3");
        let left: Vec<String> = std::fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != "pacha.exe")
            .collect();
        if windows {
            assert_eq!(left, ["pacha.old.exe"], "windows: {left:?}");
            assert_eq!(
                std::fs::read_to_string(target.with_file_name("pacha.old.exe")).unwrap(),
                "version 2"
            );
        } else {
            assert!(left.is_empty(), "{left:?}");
        }

        let lines = place_program(&target, &target, windows).expect("already in place");
        assert!(lines[0].contains("already in place"), "{lines:?}");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 3");
    }
}

#[cfg(unix)]
#[test]
fn the_copied_program_stays_executable() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let fresh = home.0.join("pacha");
    std::fs::write(&fresh, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let target = home.0.join("share").join("pacha").join("pacha");
    place_program(&fresh, &target, false).unwrap();
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o111,
        0o111
    );
}

#[test]
fn a_failed_copy_leaves_nothing_behind() {
    let home = Home::new();
    let target = home.0.join("programs").join("pacha");
    let error = place_program(&home.0.join("absent"), &target, false).unwrap_err();
    assert!(error.to_string().contains("absent"), "{error}");
    assert!(!target.exists());
    assert_eq!(
        std::fs::read_dir(target.parent().unwrap()).map_or(0, std::iter::Iterator::count),
        0,
        "no temporary file"
    );
}

#[test]
fn the_program_is_removed_with_what_it_set_aside() {
    let home = Home::new();
    let target = home.0.join("programs").join("pacha.exe");
    assert!(
        matches!(remove_program(&target), Ok(false)),
        "nothing to remove"
    );
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "x").unwrap();
    std::fs::write(target.with_file_name("pacha.old.exe"), "x").unwrap();
    assert!(matches!(remove_program(&target), Ok(true)));
    assert!(!target.exists());
    assert!(
        !target.with_file_name("pacha.old.exe").exists(),
        "the old program set aside goes too"
    );
}

#[test]
fn a_program_that_cannot_be_removed_is_reported() {
    let home = Home::new();
    let target = home.0.join("programs").join("pacha.exe");
    std::fs::create_dir_all(target.join("inside")).unwrap();
    let error = remove_program(&target).unwrap_err();
    assert!(error.to_string().contains("pacha.exe"), "{error}");
    assert!(target.exists());
}

#[test]
fn a_program_replaced_under_the_cat_is_named_as_before() {
    assert_eq!(
        settled(std::path::Path::new("/nowhere/pacha (deleted)")),
        std::path::Path::new("/nowhere/pacha")
    );
    let home = Home::new();
    let real = home.0.join("x (deleted)");
    std::fs::write(&real, "x").unwrap();
    assert_eq!(settled(&real), real);
}
