use pacha_desk::scheme::{said_by_gnome, said_by_the_portal};

#[test]
fn the_portal_says_which_theme_is_preferred() {
    for (answer, dark) in [
        ("(<<uint32 1>>,)\n", Some(true)),
        ("(<<uint32 0>>,)\n", Some(false)),
        ("(<<uint32 2>>,)\n", Some(false)),
        ("(<uint32 1>,)", Some(true)),
        ("(<<uint32 12>>,)", None),
        ("(<<uint32 >>,)", None),
        ("(<<'dark'>>,)", None),
        ("", None),
    ] {
        assert_eq!(said_by_the_portal(answer), dark, "{answer:?}");
    }
}

#[test]
fn gnome_says_which_theme_is_preferred() {
    for (answer, dark) in [
        ("'prefer-dark'\n", Some(true)),
        ("'prefer-light'\n", Some(false)),
        ("'default'\n", Some(false)),
        ("No such key", None),
        ("", None),
    ] {
        assert_eq!(said_by_gnome(answer), dark, "{answer:?}");
    }
}
