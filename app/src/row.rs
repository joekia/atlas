//! The top of the window. On the Mac there is no title bar: the system's own three buttons stand in ATLAS's top row, the
//! window is moved by the row's empty spots, and a double click there does what it does on any title bar. The rule is the
//! engine's (`engine/src/window.rs`), and the row is the page's (`app/ui/window-row.js`).
//!
//! On Windows the window keeps its title bar, and none of this does anything.
//!
//! Tauri can put the buttons somewhere, but only once, when the window is made. This row grows with the window.

/// Asked by the page when it opens, and told each time the row goes out of sight or comes back: the buttons go with it.
/// Answers whether they stand in the row.
#[tauri::command]
pub fn window_row(window: tauri::WebviewWindow, away: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = window.run_on_main_thread({
            let window = window.clone();
            move || mac::goes(&window, away)
        });
        !window.is_fullscreen().unwrap_or(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, away);
        false
    }
}

/// The mouse is down on an empty spot of the row: the window goes with it, until it is let go.
#[tauri::command]
pub fn window_drag(window: tauri::WebviewWindow) {
    let _ = window.start_dragging();
}

/// A double click on an empty spot of the row.
#[tauri::command]
pub fn window_twice(window: tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    let _ = window.run_on_main_thread({
        let window = window.clone();
        move || mac::twice(&window)
    });
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

#[cfg(target_os = "macos")]
pub use mac::{again, follow};

#[cfg(target_os = "macos")]
mod mac {
    use std::ptr::NonNull;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

    use audio_probe::window::{self as rule, Twice};
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAnimatablePropertyContainer, NSAnimationContext, NSButton, NSView, NSWindow, NSWindowButton, NSWindowDidExitFullScreenNotification, NSWindowDidResizeNotification,
        NSWindowDidUpdateNotification, NSWindowTitleVisibility, NSWindowWillEnterFullScreenNotification, NSWindowWillExitFullScreenNotification,
    };
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName, NSPoint, NSString, NSUserDefaults};
    use tauri::Emitter;

    /// The row is out of sight, and the buttons with it.
    static AWAY: AtomicBool = AtomicBool::new(false);
    /// The window has a desktop of its own, or is on its way there or back. The buttons are the Mac's then: it hides them,
    /// and shows them with its menu bar.
    static FULL: AtomicBool = AtomicBool::new(false);

    /// Everything here runs on the main thread, where the window is.
    fn of(window: &tauri::WebviewWindow) -> Option<&NSWindow> {
        // Tauri's own pointer to it, which is there for as long as the window is.
        window.ns_window().ok().map(|window| unsafe { &*window.cast::<NSWindow>() })
    }

    /// The strip that the three buttons lie on, and the buttons from left to right. A window that fills the screen without a
    /// desktop of its own (`room_whole`) has none.
    fn parts(window: &NSWindow) -> Option<(Retained<NSView>, [Retained<NSButton>; 3])> {
        let button = |which| window.standardWindowButton(which);
        let buttons = [button(NSWindowButton::CloseButton)?, button(NSWindowButton::MiniaturizeButton)?, button(NSWindowButton::ZoomButton)?];
        let strip = unsafe { buttons[0].superview()?.superview()? };
        Some((strip, buttons))
    }

    /// Puts the buttons in the middle of the row. The Mac puts them back in their corner whenever it lays out the window
    /// anew, so this is asked often. When all stands right it changes nothing.
    fn place(window: &NSWindow) {
        if FULL.load(SeqCst) {
            return;
        }
        let Some((strip, buttons)) = parts(window) else { return };
        let (size, one) = (window.frame().size, buttons[0].frame());
        let to = rule::buttons((size.width, size.height), one.size.height, buttons[1].frame().origin.x - one.origin.x);
        // As high as the row, at the top of the window. Heights count from the foot here.
        let mut frame = strip.frame();
        let foot = size.height - to.row;
        if frame.size.height != to.row || frame.origin.y != foot {
            (frame.size.height, frame.origin.y) = (to.row, foot);
            strip.setFrame(frame);
        }
        for (button, x) in buttons.iter().zip(to.x) {
            let (is, at) = (button.frame().origin, NSPoint::new(x, to.y));
            if is.x != at.x || is.y != at.y {
                button.setFrameOrigin(at);
            }
        }
    }

    /// Shows the buttons or takes them away, in so many seconds.
    fn show(window: &NSWindow, on: bool, seconds: f64) {
        let Some((strip, _)) = parts(window) else { return };
        let light = if on { 1.0 } else { 0.0 };
        NSAnimationContext::beginGrouping();
        NSAnimationContext::currentContext().setDuration(seconds);
        strip.animator().setAlphaValue(light);
        NSAnimationContext::endGrouping();
    }

    pub fn goes(window: &tauri::WebviewWindow, away: bool) {
        let was = AWAY.swap(away, SeqCst);
        let Some(window) = of(window) else { return };
        if was != away && !FULL.load(SeqCst) {
            // As long as the row itself takes (app/ui/orbits.css).
            show(window, !away, 0.32);
        }
    }

    /// No title bar is drawn, and no title. The Mac makes the top of the window anew when its kind changes, and that
    /// may be forgotten: so it is said from the start.
    fn bare(window: &NSWindow) {
        window.setTitlebarAppearsTransparent(false);
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Visible);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    }

    /// The window had the whole screen without a desktop of its own, and is back.
    pub fn again(window: &tauri::WebviewWindow) {
        let Some(window) = of(window) else { return };
        bare(window);
        place(window);
        show(window, !AWAY.load(SeqCst), 0.0);
    }

    pub fn twice(window: &tauri::WebviewWindow) {
        if FULL.load(SeqCst) {
            return;
        }
        let Some(window) = of(window) else { return };
        let kept = NSUserDefaults::standardUserDefaults().stringForKey(&NSString::from_str("AppleActionOnDoubleClick"));
        match rule::twice(kept.map(|kept| kept.to_string()).as_deref()) {
            Twice::Enlarge => window.performZoom(None),
            Twice::Shrink => window.performMiniaturize(None),
            Twice::Nothing => {}
        }
    }

    /// Puts the buttons in their place, keeps them there, and tells the page when they leave the row for the full screen and
    /// when they are back. Run once, on the main thread, with the window that is there for as long as the app runs.
    pub fn follow(window: &tauri::WebviewWindow) {
        let Some(own) = of(window) else { return };
        place(own);
        let hears = |name: &'static NSNotificationName, does: fn(&tauri::WebviewWindow, &NSWindow)| {
            let window = window.clone();
            let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| {
                if let Some(own) = of(&window) {
                    does(&window, own);
                }
            });
            // Said on the main thread. The centre keeps the block for as long as the app runs.
            unsafe { NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(Some(name), Some(own.as_ref()), None, &block) };
        };
        hears(unsafe { NSWindowDidResizeNotification }, |_, own| place(own));
        // After anything that was pressed or moved: also what is laid out anew with no word of it.
        hears(unsafe { NSWindowDidUpdateNotification }, |_, own| place(own));
        hears(unsafe { NSWindowWillEnterFullScreenNotification }, |window, own| {
            FULL.store(true, SeqCst);
            // They come down with the menu bar there, over the row: with a bar behind them they can be read.
            show(own, true, 0.0);
            own.setTitlebarAppearsTransparent(false);
            let _ = window.emit_to("main", "window-row", false);
        });
        hears(unsafe { NSWindowWillExitFullScreenNotification }, |window, own| {
            own.setTitlebarAppearsTransparent(true);
            // They would be seen in their corner until the window is back.
            show(own, false, 0.0);
            let _ = window.emit_to("main", "window-row", true);
        });
        hears(unsafe { NSWindowDidExitFullScreenNotification }, |_, own| {
            FULL.store(false, SeqCst);
            bare(own);
            place(own);
            show(own, !AWAY.load(SeqCst), 0.2);
        });
    }
}
