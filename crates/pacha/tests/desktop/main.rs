#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    reason = "a failed step fails the scene, and every number here is a small whole one"
)]

mod bench;
mod bus;
mod cat;
mod clock;
mod desktop;
mod film;
mod hand;
mod measure;
mod rect;
mod scene;
mod screens;

const ONE: &[&str] = &["1280x720"];
const TALL: &[&str] = &["1920x1200"];
const LARGE: &[&str] = &["2560x1600"];
const TWO: &[&str] = &["1280x720", "1024x768"];

macro_rules! scenes {
    ($($name:ident on $screens:ident for $seconds:literal,)*) => {
        $(
            mod $name;

            #[test]
            #[ignore = "starts a GNOME Shell of its own"]
            fn $name() {
                bench::play(stringify!($name), $screens, $seconds, $name::play);
            }
        )*
    };
}

scenes! {
    everyday on ONE for 120,
    settings on ONE for 150,
    languages on ONE for 90,
    laser on ONE for 150,
    clicks on TALL for 150,
    connect on ONE for 90,
    answers on ONE for 150,
    nickname on ONE for 120,
    two_screens on TWO for 180,
    lost_screen on TWO for 120,
    yarn on TWO for 300,
    carry on TWO for 180,
    cost on TWO for 780,
    showreel on ONE for 120,
    pictures on LARGE for 90,
}
