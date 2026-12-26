//! The top of the window. There is no title bar: the window is moved by the empty spots of ATLAS's top row, and a double
//! click there does what it does on any title bar. The rule is the engine's (`engine/src/window.rs`), and the row is the
//! page's (`app/ui/window-row.js`).
//!
//! - On the Mac the system's own three buttons stand in the row. Tauri can put them somewhere, but only once, when the
//!   window is made, and this row grows with the window (`mac`).
//! - Windows has no buttons without a title bar, so the page draws three keys at the right end of the row. A press on one
//!   comes here. Over the one that enlarges lies a small window that nobody sees: with it Windows 11 knows the key for what
//!   it is, and offers its places on the screen when the pointer rests there (`pc`).

/// Asked by the page when it opens, and told each time the row goes out of sight or comes back: the Mac's buttons go with it.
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
    enlarge(&window);
}

/// How the window stands, for the keys the page draws in the row where the system has no buttons to lend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Stands {
    /// It fills the screen above the taskbar.
    large: bool,
    /// It has the whole screen.
    whole: bool,
    /// It is the one that is worked in.
    front: bool,
}

#[cfg(not(target_os = "macos"))]
fn stands(window: &tauri::WebviewWindow) -> Stands {
    Stands { large: window.is_maximized().unwrap_or(false), whole: window.is_fullscreen().unwrap_or(false), front: front(window) }
}

/// Whether it is the window that is worked in. On Windows the page has the keyboard and not the window around it, which Tauri
/// then calls not focused: so Windows itself is asked which window is in front.
pub fn front(window: &tauri::WebviewWindow) -> bool {
    #[cfg(target_os = "windows")]
    return window.hwnd().is_ok_and(|own| own == unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() });
    #[cfg(not(target_os = "windows"))]
    window.is_focused().unwrap_or(false)
}

/// Asked by the page when it opens: how the window stands, when the page is to draw the keys. Null on the Mac.
#[tauri::command]
pub fn window_keys(window: tauri::WebviewWindow) -> Option<Stands> {
    #[cfg(not(target_os = "macos"))]
    return Some(stands(&window));
    #[cfg(target_os = "macos")]
    {
        let _ = window;
        None
    }
}

/// A press on one of the keys the page draws, or on F11, which is "whole". The Mac's page has none of them.
#[tauri::command]
pub fn window_key(window: tauri::WebviewWindow, name: String) {
    let _ = match name.as_str() {
        "shrink" => window.minimize(),
        #[cfg(not(target_os = "macos"))]
        "enlarge" => {
            enlarge(&window);
            Ok(())
        }
        "whole" => window.set_fullscreen(!window.is_fullscreen().unwrap_or(false)),
        // As a press on a title bar's: with the mini player open it is only put out of sight (`windows_go` in main.rs).
        "close" => window.close(),
        _ => Ok(()),
    };
}

/// Where the key that enlarges is in the window, in dots of the screen: left, top, width and height. Null while it is out of
/// sight. The page counts the dots: it knows how many it has to a unit, also when Windows is set to larger text.
#[tauri::command]
pub fn window_snaps(window: tauri::WebviewWindow, at: Option<[f64; 4]>) {
    #[cfg(target_os = "windows")]
    pc::snaps(window, at);
    #[cfg(not(target_os = "windows"))]
    let _ = (window, at);
}

/// Makes the window large, or gives it back the size it had. One that has the whole screen gives that back first.
#[cfg(not(target_os = "macos"))]
fn enlarge(window: &tauri::WebviewWindow) {
    let _ = match (window.is_fullscreen().unwrap_or(false), window.is_maximized().unwrap_or(false)) {
        (true, _) => window.set_fullscreen(false),
        (_, true) => window.unmaximize(),
        _ => window.maximize(),
    };
}

/// Something happened to the large window. The page is told when it stands differently now.
#[cfg(not(target_os = "macos"))]
pub fn changed(app: &tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    static LAST: std::sync::Mutex<Option<Stands>> = std::sync::Mutex::new(None);
    let Some(window) = app.get_webview_window("main") else { return };
    let now = stands(&window);
    if LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).replace(now) != Some(now) {
        let _ = window.emit_to("main", "window-keys", now);
    }
}

#[cfg(target_os = "macos")]
pub use mac::{again, follow};

#[cfg(target_os = "windows")]
mod pc {
    use std::cell::RefCell;

    use tauri::Emitter;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, HTMAXBUTTON, HWND_TOP, LWA_ALPHA, RegisterClassExW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
        WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP,
    };
    use windows::core::w;

    /// The window over the key, and what it knows. All of it is used on the main thread alone, where the windows are.
    struct Over {
        own: HWND,
        window: tauri::WebviewWindow,
        /// The pointer is on it, and a press began there.
        pointed: bool,
        pressed: bool,
    }

    thread_local! {
        static OVER: RefCell<Option<Over>> = const { RefCell::new(None) };
    }

    /// Puts it over the key, or takes it away. Without it the key works all the same, by the page's own press.
    pub fn snaps(window: tauri::WebviewWindow, at: Option<[f64; 4]>) {
        let there = window.clone();
        let _ = window.run_on_main_thread(move || {
            let at = at.and_then(audio_probe::window::dots);
            let own = OVER.with_borrow(|over| over.as_ref().map(|over| over.own));
            let Some(own) = own.or_else(|| at.and_then(|_| make(there))) else { return };
            // These call the window below at once, so nothing is held meanwhile.
            unsafe {
                let _ = match at {
                    Some([x, y, wide, high]) => SetWindowPos(own, Some(HWND_TOP), x, y, wide, high, SWP_NOACTIVATE | SWP_SHOWWINDOW),
                    None => ShowWindow(own, SW_HIDE).ok(),
                };
            }
            if at.is_none() {
                points(false);
            }
        });
    }

    /// A window inside the large one that draws nothing. Windows gives the mouse to one that nothing is drawn in only when
    /// it is a layered one, and to a layered one only once it was said how much of it shows.
    fn make(window: tauri::WebviewWindow) -> Option<HWND> {
        let above = window.hwnd().ok()?;
        let own = unsafe {
            let program = HINSTANCE(GetModuleHandleW(None).ok()?.0);
            let class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(hears), hInstance: program, lpszClassName: w!("ATLAS_ENLARGE"), ..Default::default() };
            RegisterClassExW(&class);
            CreateWindowExW(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP, w!("ATLAS_ENLARGE"), w!(""), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 0, 0, Some(above), None, Some(program), None)
                .and_then(|own| SetLayeredWindowAttributes(own, COLORREF(0), 255, LWA_ALPHA).map(|()| own))
        }
        .map_err(|why| eprintln!("row: Windows offers no places on the screen, because {why}"))
        .ok()?;
        OVER.with_borrow_mut(|over| *over = Some(Over { own, window, pointed: false, pressed: false }));
        Some(own)
    }

    /// The pointer came or went. The page can't see that itself, and shows it on the key.
    fn points(on: bool) {
        let told = OVER.with_borrow_mut(|over| {
            let over = over.as_mut()?;
            over.pressed &= on;
            (std::mem::replace(&mut over.pointed, on) != on).then(|| over.window.clone())
        });
        if let Some(window) = told {
            let _ = window.emit_to("main", "window-pointed", on);
        }
    }

    /// True when the press that ends here began here too.
    fn press(on: bool) -> bool {
        OVER.with_borrow_mut(|over| over.as_mut().is_some_and(|over| std::mem::replace(&mut over.pressed, on)))
    }

    unsafe extern "system" fn hears(own: HWND, what: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
        match what {
            // The one word all of this is for.
            WM_NCHITTEST => return LRESULT(HTMAXBUTTON as isize),
            WM_NCMOUSEMOVE => {
                points(true);
                let mut leaves = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: own, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut leaves) };
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => points(false),
            // Windows would draw a button of its own from long ago, and wait there for the end of the press.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => drop(press(true)),
            WM_NCLBUTTONUP => {
                if press(false) {
                    let window = OVER.with_borrow(|over| over.as_ref().map(|over| over.window.clone()));
                    if let Some(window) = window {
                        super::enlarge(&window);
                    }
                }
            }
            WM_NCRBUTTONDOWN | WM_NCRBUTTONUP => {}
            _ => return unsafe { DefWindowProcW(own, what, wide, long) },
        }
        LRESULT(0)
    }
}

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
