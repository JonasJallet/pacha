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

pub(crate) fn settle(window: &winit::window::Window) {
    use objc2_app_kit::{NSView, NSWindowCollectionBehavior};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let (Some(_main), Ok(RawWindowHandle::AppKit(handle))) = (
        MainThreadMarker::new(),
        window.window_handle().map(|handle| handle.as_raw()),
    ) {
        // SAFETY: winit gives the NSView of this live window, which outlives the borrow
        // of window for the whole call, and the marker proves this is the main thread.
        let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        if let Some(native) = view.window() {
            let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary;
            // SAFETY: the marker proves this is the main thread, as AppKit requires,
            // and the mask holds two valid behaviors.
            unsafe { native.setCollectionBehavior(everywhere) };
        }
    }
}
