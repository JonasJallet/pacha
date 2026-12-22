use super::failures::status_file;
use super::{A, PATHS, advance, boot, bubbles, deliver, hook, outputs};
use pacha_core::memory::T0;
use serde_json::json;

#[test]
fn the_reset_time_is_said_on_the_local_clock() {
    let mut brain = boot(|world| world.set_utc_offset(|_| 90));
    let mut said = Vec::new();
    for (name, pct) in [("1.json", 40), ("2.json", 91)] {
        let quota = json!({"used_percentage": pct, "resets_at": (T0.0 + 3_600_000) / 1000});
        let status = json!({"session_id": A, "rate_limits": {"five_hour": quota}});
        let prompt = hook(A, "UserPromptSubmit", json!({"prompt": "x"}));
        let world = brain.host_mut();
        world.put(&status_file(), &status.to_string());
        world.drop_file(&PATHS.events, name, &prompt);
        deliver(&mut brain);
        advance(&mut brain, 20_000);
        for bubble in bubbles(&outputs(&mut brain)) {
            said.extend(bubble.lines.clone());
        }
    }
    let local = (T0.0 / 60_000 + 60 + 90) % 1440;
    let clock = format!("{:02}:{:02}", local / 60, local % 60);
    assert!(
        said.iter().any(|line| line.contains(&clock)),
        "{clock}: {said:?}"
    );
}
