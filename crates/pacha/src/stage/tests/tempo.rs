use crate::stage::SMOOTH;
use crate::stage::tempo::Tempo;

const LATENESS: f64 = 0.0004;

#[test]
fn pictures_never_drift_away_from_the_screen() {
    let mut tempo = Tempo::default();
    let mut at = 0.0;
    for _ in 0..600 {
        at = tempo.next(at, SMOOTH) + LATENESS;
    }
    let drift = at - 600.0 * SMOOTH;
    assert!(drift < 2.0 * LATENESS, "{drift} s in 600 pictures");
}

#[test]
fn a_late_picture_skips_whole_beats() {
    let mut tempo = Tempo::default();
    let due = tempo.next(0.0, SMOOTH);
    let next = tempo.next(due + 2.5 * SMOOTH, SMOOTH);
    assert!((next - due - 3.0 * SMOOTH).abs() < 1e-9, "{next}");
}

#[test]
fn a_wake_between_two_pictures_never_puts_the_next_one_off() {
    let mut tempo = Tempo::default();
    let due = tempo.next(0.0, 0.5);
    assert_eq!(tempo.next(0.1, 0.5), due, "nothing new");
    let sooner = tempo.next(0.2, SMOOTH);
    assert!((sooner - 0.2 - SMOOTH).abs() < 1e-9, "a new movement");
}

#[test]
fn a_wake_just_before_its_time_counts_as_on_time() {
    let mut tempo = Tempo::default();
    let due = tempo.next(0.0, SMOOTH);
    let next = tempo.next(due - 0.0005, SMOOTH);
    assert!((next - due - SMOOTH).abs() < 1e-9, "{next}");
}
