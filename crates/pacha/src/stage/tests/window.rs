use serde_json::{Value, json};

use crate::stage::view_trace;
use crate::stage::window::{Insets, work_screen};

#[test]
fn the_view_trace_is_one_line_cut_at_160_characters() {
    assert_eq!(view_trace("update", &json!({"sessions": []})), None);
    assert_eq!(
        view_trace("startPlay", &Value::Null).as_deref(),
        Some("view: startPlay null")
    );
    assert_eq!(
        view_trace("hideBubble", &json!(7)).as_deref(),
        Some("view: hideBubble 7")
    );
    let line = view_trace(
        "showBubble",
        &json!({"type": "bubble", "id": 3, "lines": ["é".repeat(200)]}),
    )
    .unwrap();
    assert!(line.starts_with(r#"view: showBubble {"type":"bubble","id":3,"lines":["éé"#));
    assert_eq!(line.chars().count(), "view: showBubble ".len() + 160);
}

#[test]
fn the_work_area_removes_the_four_edges() {
    let screen = work_screen(
        (0, 0),
        (1280, 720),
        Insets {
            left: 0,
            top: 27,
            right: 0,
            bottom: 0,
        },
        1.0,
    );
    assert_eq!(
        (screen.left, screen.top, screen.width, screen.height),
        (0.0, 27.0, 1280.0, 693.0)
    );
    let screen = work_screen(
        (100, 0),
        (2560, 1440),
        Insets {
            left: 80,
            top: 0,
            right: 0,
            bottom: 60,
        },
        2.0,
    );
    assert_eq!(
        (screen.left, screen.top, screen.width, screen.height),
        (90.0, 0.0, 1240.0, 690.0)
    );
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn gnome_work_areas_are_taken_screen_by_screen() {
    use crate::stage::window::reserved;
    let announced = [
        (1969, 32, 1871, 1048),
        (3840, 0, 1920, 1200),
        (0, 0, 1920, 1080),
        (0, 32, 5760, 1168),
    ];
    assert_eq!(
        reserved((1920, 0), (1920, 1080), 1.0, &announced),
        Insets {
            left: 49,
            top: 32,
            right: 0,
            bottom: 0
        },
        "the dock and the bar"
    );
    assert_eq!(
        reserved((0, 0), (1920, 1080), 1.0, &announced),
        Insets::default()
    );
    assert_eq!(
        reserved((3840, 0), (1920, 1200), 1.0, &announced),
        Insets::default()
    );
    assert_eq!(
        reserved((0, 0), (1920, 1080), 1.0, &[(0, 32, 5760, 1168)]),
        Insets {
            left: 0,
            top: 32,
            right: 0,
            bottom: 0
        }
    );
    assert_eq!(
        reserved((0, 0), (1280, 720), 1.0, &[(0, 27, 1280, 693)]),
        Insets {
            left: 0,
            top: 27,
            right: 0,
            bottom: 0
        }
    );
    assert_eq!(reserved((0, 0), (1280, 720), 1.0, &[]), Insets::default());
}

#[test]
fn the_core_window_settings_agree_with_the_window_look() {
    for raw in [
        json!({}),
        json!({"height": 1000, "marginRight": -5, "marginBottom": -1}),
        json!({"height": 10, "marginRight": -0.5}),
        json!({"height": "200", "marginRight": true, "marginBottom": null}),
    ] {
        let map = raw.as_object().expect("an object");
        let core = pacha_core::brain::WindowSettings::read(map);
        let sent = serde_json::to_value(core).expect("settings serialize");
        assert_eq!(
            crate::stage::window::Look::from(&sent),
            crate::stage::window::Look::from(&raw),
            "{raw}"
        );
    }
}
