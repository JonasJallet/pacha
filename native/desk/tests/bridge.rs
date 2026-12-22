use std::time::Duration;

use pacha_desk::bridge::{Bridge, Host, now};
use serde_json::json;

fn quiet_bridge() -> Bridge {
    let mut bridge = Bridge::new(|| {});
    bridge.desk.verbose = false;
    bridge
}

#[test]
fn alarms_ring_on_time_and_in_order() {
    let mut desk = quiet_bridge();
    desk.call("arm", &[json!(1), json!(60)]).unwrap();
    desk.call("arm", &[json!(2), json!(20)]).unwrap();
    desk.call("arm", &[json!(3), json!(100_000)]).unwrap();
    let clock = desk.clock();
    assert_eq!(desk.due_alarms(clock), [] as [u32; 0]);
    let next = desk.next_wake().unwrap();
    assert!(
        (next - clock - 20.0).abs() < 5.0,
        "next wake in 20 ms: {}",
        next - clock
    );
    assert_eq!(desk.due_alarms(clock + 80.0), [2, 1]);
    assert_eq!(desk.alarm_count(), 1);
    desk.call("disarm", &[json!(3)]).unwrap();
    assert_eq!(desk.next_wake(), None);
}

#[test]
fn the_desk_clock_moves_forward_and_never_back() {
    let desk = quiet_bridge();
    let first = desk.clock();
    std::thread::sleep(Duration::from_millis(15));
    let second = desk.clock();
    assert!(
        first >= 0.0 && second - first >= 14.0 && second - first < 500.0,
        "{first} then {second}"
    );
    assert!(second < 60_000.0 && now() > 1_600_000_000_000.0);
}
