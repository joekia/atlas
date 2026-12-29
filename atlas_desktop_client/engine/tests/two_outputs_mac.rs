//! `Deck::move_there` between two real outputs of a Mac, both open at once for a moment. The second is made for it out of the
//! one the system plays to, is known to this program alone, and is gone with it.
//!
//! Nothing is heard: the song is one step above silence, and the volume is off. It is as fast as the output runs already, so that
//! stays as it is for everybody else. Not run with the others, as a computer may have no output:
//! `cargo test --release --test two_outputs_mac -- --ignored --nocapture`

#![cfg(all(target_os = "macos", feature = "navidrome"))]

mod common;

use std::ffi::{c_char, c_void, CStr};
use std::io::Cursor;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::deck::Deck;
use audio_probe::output;
use audio_probe::play::{Feed, Offer, Output, Plan};
use common::*;

const SECOND: &str = "ATLAS trial output";

#[repr(C)]
struct Address(u32, u32, u32);

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(object: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    fn AudioHardwareCreateAggregateDevice(description: *const c_void, device: *mut u32) -> i32;
    fn AudioHardwareDestroyAggregateDevice(device: u32) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataCreate(allocator: *const c_void, bytes: *const u8, length: isize) -> *const c_void;
    fn CFPropertyListCreateWithData(allocator: *const c_void, data: *const c_void, options: usize, format: *mut isize, error: *mut c_void) -> *const c_void;
    fn CFStringGetCString(text: *const c_void, into: *mut c_char, size: isize, encoding: u32) -> u8;
    fn CFRelease(what: *const c_void);
}

/// The second output, for as long as this lives.
struct Second(u32);

impl Second {
    fn over_the_usual_one() -> Second {
        let global = |what: &[u8; 4]| Address(u32::from_be_bytes(*what), u32::from_be_bytes(*b"glob"), 0);
        unsafe {
            let (mut usual, mut size) = (0u32, 4u32);
            assert_eq!(AudioObjectGetPropertyData(1, &global(b"dOut"), 0, std::ptr::null(), &mut size, (&raw mut usual).cast()), 0);
            let (mut uid, mut size) = (std::ptr::null::<c_void>(), 8u32);
            assert_eq!(AudioObjectGetPropertyData(usual, &global(b"uid "), 0, std::ptr::null(), &mut size, (&raw mut uid).cast()), 0);
            let mut name = [0 as c_char; 512];
            assert_eq!(CFStringGetCString(uid, name.as_mut_ptr(), 512, 0x0800_0100), 1);
            CFRelease(uid);
            let uid = CStr::from_ptr(name.as_ptr()).to_str().unwrap().replace('&', "&amp;").replace('<', "&lt;");
            let words = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>name</key><string>{SECOND}</string>\
                 <key>uid</key><string>local.atlas.trial.{}</string><key>private</key><integer>1</integer><key>master</key><string>{uid}</string>\
                 <key>subdevices</key><array><dict><key>uid</key><string>{uid}</string></dict></array></dict></plist>",
                std::process::id()
            );
            let data = CFDataCreate(std::ptr::null(), words.as_ptr(), words.len() as isize);
            let description = CFPropertyListCreateWithData(std::ptr::null(), data, 0, std::ptr::null_mut(), std::ptr::null_mut());
            assert!(!description.is_null());
            let mut device = 0;
            assert_eq!(AudioHardwareCreateAggregateDevice(description, &mut device), 0, "the second output could not be made");
            CFRelease(description);
            CFRelease(data);
            // The system takes a moment until it lists it.
            thread::sleep(Duration::from_millis(500));
            Second(device)
        }
    }
}

impl Drop for Second {
    fn drop(&mut self) {
        unsafe { AudioHardwareDestroyAggregateDevice(self.0) };
    }
}

type Feeds = Arc<Mutex<Vec<(String, Arc<Feed>)>>>;

/// The real output, and what it was given to play from is kept to look at.
struct Seen(output::Device, Feeds);

impl Output for Seen {
    fn name(&self) -> String {
        self.0.name()
    }
    fn offers(&self) -> Result<Vec<Offer>, String> {
        self.0.offers()
    }
    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.1.lock().unwrap().push((self.0.name(), feed.clone()));
        self.0.start(plan, feed)
    }
    fn stop(&mut self) {
        self.0.stop();
    }
    fn rate_now(&self) -> Option<u32> {
        self.0.rate_now()
    }
}

/// When the last sample of each output is heard and the first of the next one, looked at every millisecond.
fn seam(old: &Feed, new: &Feed, wide: f64) -> f64 {
    let (began, mut last) = (Instant::now(), (old.handed_over(), 0.0, 0.0));
    let mut first: Option<f64> = None;
    while began.elapsed() < Duration::from_secs(4) {
        let now = began.elapsed().as_secs_f64();
        let there = old.handed_over();
        if there != last.0 {
            // What it took last is heard from then on, for as long as it is.
            last = (there, now + old.late().as_secs_f64(), (there - last.0) as f64 / wide);
        }
        if first.is_none() && new.handed_over() > 0 {
            first = Some(now + new.late().as_secs_f64());
        }
        thread::sleep(Duration::from_millis(1));
    }
    first.expect("the next output took nothing") - (last.1 + last.2)
}

#[test]
#[ignore = "opens the outputs of this Mac, unheard"]
fn between_two_real_outputs_without_a_gap() {
    let usual = output::list().unwrap().into_iter().find(|one| one.is_default).expect("an output");
    let rate = usual.rate_now.clone().unwrap();
    let _second = Second::over_the_usual_one();
    let second = output::list().unwrap().into_iter().find(|one| one.name == SECOND).expect("the second output is listed");
    assert_eq!(second.rate_now, Ok(rate));
    println!("{} and a second one over it, at {rate} Hz", usual.name);

    let (feeds, chosen) = (Feeds::default(), Arc::new(Mutex::new(usual.name.clone())));
    let (keeps, chooses) = (feeds.clone(), chosen.clone());
    let deck = Deck::new(Box::new(move || {
        let (device, note) = output::open(Some(&chooses.lock().unwrap()))?;
        Ok((Box::new(Seen(device, keeps.clone())) as Box<dyn Output>, note))
    }));
    deck.set_volume(0);
    let samples: Vec<i32> = (0..60 * rate as usize).flat_map(|at| [(at % 2) as i32; 2]).collect();
    let answer = deck.play("almost nothing", Box::new(Cursor::new(wav(&samples, 16, rate, 2))), Arc::new(AtomicBool::new(false)));
    assert_eq!(answer["then"], "engine", "{answer}");
    let at = || deck.told(0)["at"].as_f64().unwrap();
    let picks = |name: &str| {
        *chosen.lock().unwrap() = name.to_string();
        deck.move_there();
    };
    let opened = |count: usize| {
        let began = Instant::now();
        while feeds.lock().unwrap().len() < count {
            assert!(began.elapsed() < Duration::from_secs(8), "it did not move: {}", deck.told(0));
            thread::sleep(Duration::from_millis(1));
        }
        let feeds = feeds.lock().unwrap();
        (feeds[count - 2].1.clone(), feeds[count - 1].clone())
    };
    thread::sleep(Duration::from_millis(1500));

    let mut count = 1;
    for name in [SECOND, &usual.name, SECOND, &usual.name] {
        let (began, from) = (Instant::now(), at());
        picks(name);
        count += 1;
        let (old, (to, new)) = opened(count);
        assert_eq!(to, name);
        let gap = seam(&old, &new, f64::from(rate) * 2.0);
        let off = at() - from - began.elapsed().as_secs_f64();
        println!("to {name}: the next begins {:.0} ms after the last, the time shown is off by {:.0} ms", gap * 1000.0, off * 1000.0);
        assert!(gap.abs() < 0.08 && off.abs() < 0.15, "a gap of {gap} s, off by {off} s");
        assert_eq!((old.gaps(), new.gaps()), (0, 0));
        assert_eq!(deck.told(0)["state"], "playing");
    }

    // Paused it stays where it is, and goes on there.
    deck.pause();
    thread::sleep(Duration::from_millis(300));
    let stood = at();
    picks(SECOND);
    let (_, (_, new)) = opened(count + 1);
    thread::sleep(Duration::from_millis(1200));
    assert!((at() - stood).abs() < 0.05 && deck.told(0)["state"] == "paused" && new.handed_over() == 0, "{} and not {stood}", at());
    deck.go_on();
    thread::sleep(Duration::from_millis(1000));
    println!("paused at {stood:.2}, and a second after Play at {:.2}", at());
    assert!(at() > stood + 0.5 && at() < stood + 1.2);
    deck.stop();
    thread::sleep(Duration::from_millis(600));
    assert_eq!(output::list().unwrap().into_iter().find(|one| one.is_default).unwrap().rate_now, Ok(rate), "the rate is as it was");
}
