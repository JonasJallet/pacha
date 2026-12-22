use crate::stage::input::grip_after;

#[test]
fn a_held_or_moved_press_grabs_the_cat() {
    assert!(
        !grip_after(10.0, 10.299, 5.0),
        "299 ms and 5 points: still a click"
    );
    assert!(grip_after(10.0, 10.3, 0.0), "300 ms: grabbed");
    assert!(grip_after(10.0, 10.05, 6.0), "6 points: grabbed");
}
