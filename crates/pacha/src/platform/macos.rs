use objc2_foundation::MainThreadMarker;

pub(crate) fn screen_edges() -> Option<[f64; 4]> {
    use objc2_app_kit::NSScreen;
    let (frame, visible) = MainThreadMarker::new().and_then(|main| {
        NSScreen::screens(main)
            .iter()
            .next()
            .map(|screen| (screen.frame(), screen.visibleFrame()))
    })?;
    Some([
        visible.origin.x - frame.origin.x,
        (frame.origin.y + frame.size.height) - (visible.origin.y + visible.size.height),
        (frame.origin.x + frame.size.width) - (visible.origin.x + visible.size.width),
        visible.origin.y - frame.origin.y,
    ])
}

pub(crate) fn settle(_window: &winit::window::Window) {
    settle_windows();
}

pub(crate) fn settle_windows() {
    use objc2_app_kit::{NSApplication, NSWindowCollectionBehavior};
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces
        | NSWindowCollectionBehavior::Stationary
        | NSWindowCollectionBehavior::FullScreenAuxiliary;
    for window in &NSApplication::sharedApplication(main).windows() {
        // SAFETY: the marker proves this is the main thread, as AppKit requires,
        // and the mask holds three valid behaviors, one of each kind.
        unsafe { window.setCollectionBehavior(everywhere) };
    }
}
