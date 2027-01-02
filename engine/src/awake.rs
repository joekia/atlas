//! What the computer says of who is at it, and what keeps its screen on, or the computer itself awake. For the picture that
//! comes when ATLAS is left alone (`room.rs`), for the music that goes to a speaker in the house (`airplay.rs`), and for a
//! backup that runs with nobody at it (`backup.rs`).
//!
//! The Mac and Windows are asked through their own libraries, which every one of them has: so this needs no crate, and
//! `tools/nas-check-targets.sh` checks it for both. On anything else nothing is known and nothing is kept on.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// How long the screen stays on with nobody asking for it any more: a page that stopped working can't ask for it to end.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long nobody has touched the keyboard, the mouse or the trackpad, in any window.
pub fn still() -> Option<Duration> {
    system::still().filter(|seconds| seconds.is_finite() && *seconds >= 0.0).map(|seconds| Duration::from_secs_f64(seconds.min(1e9)))
}

/// Whether the computer is on the mains. One that does not say is.
pub fn plugged() -> bool {
    system::plugged()
}

/// Windows is not to go to sleep by itself from now on, or may again. The screen may go off all the same. It holds for the thread
/// that says it, and ends with that. Only Windows plays to a speaker in this way (`airplay.rs`), so the others are not asked.
pub fn at_work(on: bool) {
    system::at_work(on);
}

/// Does this work, and has the computer not go to sleep over it: it can take hours, with nobody at it. The screen may go off.
/// On its battery the computer sleeps when it always does.
pub fn keep_going<T>(work: impl FnOnce() -> T) -> T {
    let mut hold = plugged().then(|| system::holder(false));
    if let Some(hold) = &mut hold {
        hold(true);
    }
    let done = work();
    if let Some(hold) = &mut hold {
        hold(false);
    }
    done
}

/// Keeps the screen on for as long as it is asked to, again and again.
pub struct Awake(Sender<bool>);

impl Default for Awake {
    fn default() -> Awake {
        let (orders, told) = channel();
        // Windows ties it to the thread that asked, so one thread does all the asking.
        std::thread::spawn(move || follow(&told, PATIENCE, system::holder(true)));
        Awake(orders)
    }
}

impl Awake {
    pub fn keep(&self, on: bool) {
        let _ = self.0.send(on);
    }
}

/// Goes by the orders, and tells `hold` only of a change. Without a new order for this long the screen is let go.
fn follow(orders: &Receiver<bool>, patience: Duration, mut hold: impl FnMut(bool)) {
    let mut on = false;
    loop {
        let wanted = if on { orders.recv_timeout(patience) } else { orders.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        let wants = wanted.unwrap_or(false);
        if wants != on {
            hold(wants);
            on = wants;
        }
        if wanted == Err(RecvTimeoutError::Disconnected) {
            return;
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::ffi::{CStr, c_char, c_void};

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(allocator: *const c_void, words: *const c_char, encoding: u32) -> *const c_void;
        fn CFRelease(what: *const c_void);
    }
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMAssertionCreateWithName(kind: *const c_void, level: u32, name: *const c_void, id: *mut u32) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
        fn IOPSGetTimeRemainingEstimate() -> f64;
    }

    /// Everything that is done to this session: kCGEventSourceStateCombinedSessionState and kCGAnyInputEventType.
    const SESSION: i32 = 0;
    const ANY_INPUT: u32 = u32::MAX;
    /// kIOPSTimeRemainingUnlimited: no battery is being used.
    const MAINS: f64 = -2.0;
    /// kIOPMAssertionLevelOn, and kCFStringEncodingUTF8.
    const ON: u32 = 255;
    const UTF8: u32 = 0x0800_0100;

    pub fn still() -> Option<f64> {
        Some(unsafe { CGEventSourceSecondsSinceLastEventType(SESSION, ANY_INPUT) })
    }

    pub fn plugged() -> bool {
        unsafe { IOPSGetTimeRemainingEstimate() == MAINS }
    }

    /// Asks the Mac not to let the screen go off with nobody at it, or only not to sleep. `pmset -g assertions` shows it, by
    /// its name.
    fn hold_on(screen: bool) -> Option<u32> {
        let words = |words: &CStr| unsafe { CFStringCreateWithCString(std::ptr::null(), words.as_ptr(), UTF8) };
        let (kind, name) = match screen {
            true => (words(c"PreventUserIdleDisplaySleep"), words(c"ATLAS shows the song that plays")),
            false => (words(c"PreventUserIdleSystemSleep"), words(c"ATLAS makes a backup")),
        };
        let mut id = 0;
        let taken = !kind.is_null() && !name.is_null() && unsafe { IOPMAssertionCreateWithName(kind, ON, name, &raw mut id) } == 0;
        for one in [kind, name] {
            if !one.is_null() {
                unsafe { CFRelease(one) };
            }
        }
        taken.then_some(id)
    }

    pub fn at_work(_on: bool) {}

    /// What holds the screen on, or only the Mac awake.
    pub fn holder(screen: bool) -> impl FnMut(bool) {
        let mut held = None;
        move |on| {
            if let Some(id) = held.take() {
                unsafe { IOPMAssertionRelease(id) };
            }
            if on {
                held = hold_on(screen);
                if held.is_none() {
                    eprintln!("The Mac would not {}.", if screen { "keep its screen on" } else { "stay awake" });
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod system {
    /// LASTINPUTINFO: its own size, and when the last touch was, in ms since Windows started.
    #[repr(C)]
    struct LastInput {
        size: u32,
        at: u32,
    }

    /// SYSTEM_POWER_STATUS.
    #[repr(C)]
    #[derive(Default)]
    struct Power {
        mains: u8,
        battery: u8,
        percent: u8,
        saver: u8,
        left: u32,
        full: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetLastInputInfo(last: *mut LastInput) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount() -> u32;
        fn GetSystemPowerStatus(power: *mut Power) -> i32;
        fn SetThreadExecutionState(what: u32) -> u32;
    }

    /// ES_CONTINUOUS, ES_SYSTEM_REQUIRED and ES_DISPLAY_REQUIRED. By Microsoft's word this keeps the screen on, and does not
    /// hold off a screen saver.
    const FROM_NOW: u32 = 0x8000_0000;
    const AWAKE: u32 = 0x1;
    const SCREEN: u32 = AWAKE | 0x2;

    pub fn still() -> Option<f64> {
        let mut last = LastInput { size: 8, at: 0 };
        // The clock starts over after 49 days, and so does the difference.
        (unsafe { GetLastInputInfo(&raw mut last) } != 0).then(|| f64::from(unsafe { GetTickCount() }.wrapping_sub(last.at)) / 1000.0)
    }

    pub fn plugged() -> bool {
        let mut power = Power::default();
        unsafe { GetSystemPowerStatus(&raw mut power) == 0 || power.mains != 0 }
    }

    pub fn at_work(on: bool) {
        if unsafe { SetThreadExecutionState(if on { FROM_NOW | AWAKE } else { FROM_NOW }) } == 0 {
            eprintln!("Windows would not stay awake.");
        }
    }

    /// What holds the screen on, or only the PC awake. Windows ties it to the thread that asks.
    pub fn holder(screen: bool) -> impl FnMut(bool) {
        move |on| {
            if unsafe { SetThreadExecutionState(FROM_NOW | if !on { 0 } else if screen { SCREEN } else { AWAKE }) } == 0 {
                eprintln!("Windows would not {}.", if screen { "keep its screen on" } else { "stay awake" });
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    pub fn still() -> Option<f64> {
        None
    }

    pub fn plugged() -> bool {
        true
    }

    pub fn at_work(_on: bool) {}

    pub fn holder(_screen: bool) -> impl FnMut(bool) {
        |_| ()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn the_screen_is_held_once_and_let_go_once() {
        let (orders, told) = channel();
        for order in [false, true, true, true, false, false, true] {
            orders.send(order).unwrap();
        }
        drop(orders);
        let mut heard = Vec::new();
        follow(&told, Duration::from_secs(5), |on| heard.push(on));
        // The last one was still held when nobody could ask any more.
        assert_eq!(heard, [true, false, true, false]);
    }

    #[test]
    fn a_page_that_stops_asking_lets_the_screen_go() {
        let (orders, told) = channel();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hears = heard.clone();
        let following = std::thread::spawn(move || follow(&told, Duration::from_millis(40), |on| hears.lock().unwrap().push(on)));
        orders.send(true).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(*heard.lock().unwrap(), [true, false]);
        drop(orders);
        following.join().unwrap();
        assert_eq!(*heard.lock().unwrap(), [true, false]);
    }

    /// Only a Mac or a Windows machine can say what the system answers.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn the_system_answers() {
        assert!(still().is_some());
        plugged();
        for screen in [true, false] {
            let mut hold = system::holder(screen);
            hold(true);
            hold(false);
        }
        assert_eq!(keep_going(|| 5), 5);
    }
}
