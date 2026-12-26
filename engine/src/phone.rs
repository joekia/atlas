//! The part of playing that talks to an iPhone or an iPad, through cpal. Built only for iOS.
//!
//! As in `output.rs`, nothing here turns one number into another, and no test runs it. When the sound is let go and when it
//! is started again is decided in `rests.rs`, which is tested everywhere.
//!
//! What is different from a computer:
//!
//! - There is one way out at a time, which iOS chooses: the speaker, headphones, AirPods, a DAC on the cable. An app can ask
//!   for a rate and is told which one it got. Where that is another than the song's, iOS changes the samples, and the
//!   readout says so.
//! - iOS stops the sound for a call or an alarm. cpal starts it again when iOS says that it may, and else nobody does: so
//!   it is looked at whether the device still asks for samples.
//! - What kind of sound ATLAS makes (music, which goes on with the screen off) is said once, by the app at its start.
//!   Whether a song stands or goes on after a call is the app's to say too.
//! - The whole app has one session with iOS, and a music video plays in it as well. So in a pause only the device is let go,
//!   never the session: ending that would stop the video.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use objc2::rc::autoreleasepool;
use objc2_avf_audio::{AVAudioSession, AVAudioSessionPort, AVAudioSessionPortHDMI, AVAudioSessionPortHeadphones, AVAudioSessionPortLineOut, AVAudioSessionPortUSBAudio};
use objc2_avf_audio::{AVAudioSessionPortBluetoothA2DP, AVAudioSessionPortBluetoothHFP, AVAudioSessionPortBluetoothLE, AVAudioSessionPortBuiltInReceiver, AVAudioSessionPortBuiltInSpeaker};
use objc2_foundation::NSError;

use crate::play::{Feed, Listed, Offer, Output, Plan, Wire};
use crate::rests::{Does, Rests};

/// The rates a song may have. iOS has no list of what a device takes: it is asked for the song's, and says what it gave.
const RATES: [u32; 8] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000];
/// How long the device is given to open.
const OPENING: Duration = Duration::from_secs(5);
/// How long it runs on silence before the music starts, as in `output.rs`, and before it goes on.
const SETTLE: Duration = Duration::from_millis(300);
const SETTLE_AGAIN: Duration = Duration::from_millis(120);
/// What the device still holds after the last sample has to play.
const PLAY_OUT: Duration = Duration::from_millis(400);
/// How often it is looked at whether the song stands and the device still asks.
const LOOK: Duration = Duration::from_millis(50);
/// How often, in a pause, it is looked at where the sound would go.
const LOOK_WHERE: Duration = Duration::from_millis(500);
/// How long it is tried to get the sound back: whoever had it may take a moment to let go.
const TAKING_BACK: Duration = Duration::from_secs(2);

/// Where the sound goes now.
#[derive(Clone, PartialEq, Eq)]
struct Way {
    name: String,
    id: String,
    never: Option<&'static str>,
}

fn way() -> Way {
    autoreleasepool(|_| unsafe {
        let outputs = AVAudioSession::sharedInstance().currentRoute().outputs();
        let Some(port) = outputs.firstObject() else { return Way { name: "this device".to_string(), id: String::new(), never: None } };
        Way { name: port.portName().to_string(), id: port.UID().to_string(), never: never(&port.portType()) }
    })
}

/// Why nothing gets there untouched, for the ways out of which that is known.
fn never(kind: &AVAudioSessionPort) -> Option<&'static str> {
    let is = |ports: &[Option<&'static AVAudioSessionPort>]| ports.iter().flatten().any(|port| **port == *kind);
    unsafe {
        if is(&[AVAudioSessionPortUSBAudio, AVAudioSessionPortHeadphones, AVAudioSessionPortLineOut, AVAudioSessionPortHDMI]) {
            None
        } else if is(&[AVAudioSessionPortBuiltInSpeaker, AVAudioSessionPortBuiltInReceiver]) {
            Some("iOS shapes the sound for its own speakers")
        } else if is(&[AVAudioSessionPortBluetoothA2DP, AVAudioSessionPortBluetoothLE, AVAudioSessionPortBluetoothHFP]) {
            Some("Bluetooth packs the sound anew on its way")
        } else {
            Some("iOS sends the sound on in its own way there")
        }
    }
}

fn rate() -> Option<u32> {
    let rate = unsafe { AVAudioSession::sharedInstance().sampleRate() };
    (rate > 0.0).then_some(rate.round() as u32)
}

/// Rates for any song in stereo, and with as many channels as the device has when those are more.
fn offers() -> Vec<Offer> {
    let most = unsafe { AVAudioSession::sharedInstance().outputNumberOfChannels() }.clamp(2, 32) as u16;
    let widths = if most > 2 { vec![2, most] } else { vec![2] };
    widths.into_iter().flat_map(|channels| RATES.map(|rate| Offer { channels, min_rate: rate, max_rate: rate, wire: Wire::F32 })).collect()
}

/// The one way out there is, for the Settings.
pub fn list() -> Result<Vec<Listed>, String> {
    Ok(vec![Listed { name: way().name, is_default: true, rate_now: rate().ok_or_else(|| "iOS does not say".to_string()), offers: Ok(offers()) }])
}

/// The sound of an iPhone or an iPad.
pub struct Phone {
    way: Way,
    /// The rate it ran at once it was open.
    opened_at: Option<u32>,
    /// Both, for the thread that looks after the device: the way's id, and the rate. None until they are known.
    opened: Opened,
    runs: Option<Runs>,
}

type Opened = Arc<Mutex<Option<(String, Option<u32>)>>>;

struct Runs {
    feed: Arc<Feed>,
    ends: Arc<AtomicBool>,
    rests: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// The way out that iOS plays to now.
pub fn open() -> Phone {
    Phone { way: way(), opened_at: None, opened: Opened::default(), runs: None }
}

impl Output for Phone {
    fn name(&self) -> String {
        self.way.name.clone()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok(offers())
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        let (ends, rests) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (tell, told) = mpsc::channel();
        self.opened = Opened::default();
        let (plan, theirs) = (*plan, (feed.clone(), ends.clone(), rests.clone(), self.opened.clone()));
        let thread = thread::spawn(move || run(&plan, &theirs.0, &theirs.1, &theirs.2, &theirs.3, &tell));
        self.runs = Some(Runs { feed, ends, rests, thread });
        match told.recv_timeout(OPENING) {
            Ok(Ok(())) => {}
            Ok(Err(why)) => {
                self.stop();
                return Err(why);
            }
            // Its thread is told to end and not waited for: whatever holds it up would hold this up too.
            Err(_) => {
                if let Some(runs) = self.runs.take() {
                    runs.ends.store(true, Ordering::SeqCst);
                }
                return Err("it did not open in time".to_string());
            }
        }
        // Nothing is queued until this returns. The rate can take as long to change, so both are read after it.
        thread::sleep(SETTLE);
        self.way = way();
        self.opened_at = rate();
        *self.opened.lock().unwrap() = Some((self.way.id.clone(), self.opened_at));
        Ok(self.opened_at)
    }

    fn stop(&mut self) {
        if let Some(runs) = self.runs.take() {
            runs.ends.store(true, Ordering::SeqCst);
            let _ = runs.thread.join();
        }
    }

    fn rate_now(&self) -> Option<u32> {
        rate()
    }

    /// The way out is another one, or its rate was changed. Not while the song stands or the sound is let go: opening the new
    /// one would take the sound from whoever is heard meanwhile.
    fn moved(&self) -> bool {
        let Some(runs) = &self.runs else { return false };
        if runs.feed.is_held() || runs.rests.load(Ordering::SeqCst) {
            return false;
        }
        let now = way();
        !now.id.is_empty() && (now.id != self.way.id || rate() != self.opened_at)
    }

    fn never_exact(&self) -> Option<&'static str> {
        self.way.never
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.stop();
    }
}

fn words(why: &NSError) -> String {
    why.localizedDescription().to_string().trim_end_matches(['.', ' ']).to_string()
}

/// Says to iOS that ATLAS is heard now, at this rate. The rate is a wish, and which one it became is read later.
fn wake(rate: u32) -> Result<(), String> {
    autoreleasepool(|_| unsafe {
        let session = AVAudioSession::sharedInstance();
        let _ = session.setPreferredSampleRate_error(f64::from(rate));
        session.setActive_error(true).map_err(|why| words(&why))
    })
}

/// What the device and the thread that looks after it share.
#[derive(Default)]
struct Ear {
    asks: AtomicU64,
    /// It is given silence, and nothing is taken from the queue: it has only just been started.
    settles: AtomicBool,
}

fn open_stream(plan: &Plan, feed: &Arc<Feed>, ear: &Arc<Ear>) -> Result<cpal::Stream, String> {
    wake(plan.rate)?;
    let device = cpal::default_host().default_output_device().ok_or("iOS names no sound output")?;
    let config = cpal::StreamConfig { channels: plan.device_channels, sample_rate: plan.rate, buffer_size: cpal::BufferSize::Default };
    let (feed, ear) = (feed.clone(), ear.clone());
    let pull = move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
        ear.asks.fetch_add(1, Ordering::Relaxed);
        let at = info.timestamp();
        feed.heard_after(at.playback.checked_duration_since(at.callback).unwrap_or_default());
        if ear.settles.load(Ordering::Relaxed) {
            out.fill(0.0);
            feed.pull_f32(&mut [], Instant::now());
        } else {
            feed.pull_f32(out, Instant::now());
        }
    };
    // What it reports needs no answer of its own: another way out is seen by `moved`, and a device that stopped by `Rests`.
    let stream = device.build_output_stream(config, pull, |_| {}, None).map_err(|why| why.to_string())?;
    stream.play().map_err(|why| why.to_string())?;
    Ok(stream)
}

/// Looks after the device, from its opening until `ends`. What came of the opening is told to `tell`.
fn run(plan: &Plan, feed: &Arc<Feed>, ends: &AtomicBool, resting: &AtomicBool, opened: &Opened, tell: &mpsc::Sender<Result<(), String>>) {
    let ear = Arc::new(Ear::default());
    let mut stream = match open_stream(plan, feed, &ear) {
        Ok(stream) => Some(stream),
        Err(why) => {
            let _ = tell.send(Err(why));
            return;
        }
    };
    let _ = tell.send(Ok(()));
    let asks = || ear.asks.load(Ordering::Relaxed);
    let opened = || opened.lock().unwrap().clone();
    let elsewhere = || opened().is_some_and(|(id, _)| {
        let now = way().id;
        !now.is_empty() && now != id
    });
    let (mut rests, mut looked) = (Rests::new(asks(), Instant::now()), Instant::now());
    while !ends.load(Ordering::SeqCst) {
        thread::sleep(LOOK);
        let held = feed.is_held();
        let away = held && !rests.is_resting() && looked.elapsed() >= LOOK_WHERE && {
            looked = Instant::now();
            elsewhere()
        };
        let does = rests.look(held, away, asks(), Instant::now());
        match does {
            Does::Nothing => {}
            Does::Rest => {
                resting.store(true, Ordering::SeqCst);
                drop(stream.take());
            }
            Does::Wake | Does::Again => {
                match does {
                    Does::Again => feed.device_overload(),
                    // How long the song stood is no stop in the sound.
                    _ => feed.had_again(),
                }
                drop(stream.take());
                // The deck opens the new one from the start, and the readout is about that one. Else a moment would be heard
                // before it moved the song there.
                if does == Does::Wake && elsewhere() {
                    return feed.give_away("the sound goes another way than before the pause".to_string());
                }
                ear.settles.store(true, Ordering::Relaxed);
                stream = match take_back(plan, feed, &ear, ends) {
                    Ok(stream) => Some(stream),
                    Err(why) => return feed.give_away(format!("the sound could not be had again: {why}")),
                };
                thread::sleep(SETTLE_AGAIN);
                // A device can take as long to change its rate as at the start. That is not to be taken for a move.
                let since = Instant::now();
                while opened().is_some_and(|(_, at)| at != rate()) && since.elapsed() < SETTLE {
                    thread::sleep(LOOK / 5);
                }
                ear.settles.store(false, Ordering::Relaxed);
                resting.store(false, Ordering::SeqCst);
                rests = Rests::new(asks(), Instant::now());
            }
        }
        if held {
            // The queue is not to take the pause for a device that has stopped.
            feed.had_again();
        }
    }
    if stream.is_some() && feed.failure().is_none() {
        thread::sleep(PLAY_OUT.max(feed.late() + LOOK));
    }
}

fn take_back(plan: &Plan, feed: &Arc<Feed>, ear: &Arc<Ear>, ends: &AtomicBool) -> Result<cpal::Stream, String> {
    let began = Instant::now();
    loop {
        match open_stream(plan, feed, ear) {
            Ok(stream) => return Ok(stream),
            Err(why) if began.elapsed() >= TAKING_BACK || ends.load(Ordering::SeqCst) => return Err(why),
            Err(_) => thread::sleep(Duration::from_millis(200)),
        }
    }
}
