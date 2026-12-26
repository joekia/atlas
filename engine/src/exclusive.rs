//! Windows' exclusive mode: a sound device that ATLAS has to itself, so that every sample gets there as it is.
//!
//! Built on Windows only. As `output.rs` it is kept thin, for no test on the NAS runs it: what a device is asked for and
//! what happens when it says no is decided in `alone.rs` and `play.rs`, and the samples are laid out by the queue
//! (`Feed::pull_bytes`). `tools/nas-try-windows.sh sound` plays through it under Wine and compares every bit.
//!
//! How it goes, as Windows' own documentation has it:
//!
//! - The device is opened with the song's format, or it refuses. Nothing is converted, and nothing else is heard on it.
//! - It has two buffers. While it plays one, it asks for the other by an event. A thread of its own answers.
//! - Not every driver knows events, and Wine does not. Then there is one longer buffer, and the thread looks by the clock
//!   how much of it has played, and fills that.
//! - Some devices want buffers of a certain size, say so, and are opened a second time with that.
//!
//! **A pause gives the device back.** Otherwise the PC would be silent for as long as a song is paused, and a music video,
//! which the web view plays, would have no sound. Going on takes the device again, with the very next sample. When it can't be
//! had any more, the song is played on another way (`Feed::give_away`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, S_OK, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_BUFFER_ERROR, AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED, AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED,
    AUDCLNT_E_UNSUPPORTED_FORMAT, AUDCLNT_SHAREMODE_EXCLUSIVE, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0,
};
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::System::Threading::{AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject};
use windows::core::{HSTRING, w};

use crate::alone;
use crate::play::{Feed, Offer, Output, Plan, Wire};

/// How long the device is given to open, which can mean a change of its rate.
const OPENING: Duration = Duration::from_secs(5);
/// How long it runs on silence before the music starts, as in `output.rs`: many swallow the first samples at a new rate.
const SETTLE: Duration = Duration::from_millis(300);
/// How long a pause is before the device is given back. To have it again takes a third of a second or more, so whoever presses
/// Play and Pause in quick turns would hear nothing in between. Much longer would be no better: a program that starts its sound
/// meanwhile gets none.
const LET_GO: Duration = Duration::from_secs(1);
/// How long it is tried to get it back after a pause: another program may take a moment to let go of it.
const TAKING_BACK: Duration = Duration::from_secs(1);
/// A device takes samples every hundredth of a second or so. One that does not for this long has stopped.
const SILENT: Duration = Duration::from_secs(2);
/// How many times what a device takes at once the buffer holds, for one that is filled by the clock.
const BY_CLOCK: i64 = 8;
/// How many times in a row a device may ask for sound and then have no room for it, before it counts as broken.
const MISSED_AT_MOST: u32 = 50;

/// True while a music video is on show, which waits for the device.
static WANTED: AtomicBool = AtomicBool::new(false);

/// While ATLAS itself wants the device for something else, a pause gives it back at once.
pub fn wanted(on: bool) {
    WANTED.store(on, Ordering::SeqCst);
}

/// A device to have to itself, by the name Windows knows it by.
pub struct Alone {
    id: String,
    name: String,
    running: Option<Running>,
}

struct Running {
    rate: u32,
    ends: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Alone {
    pub fn new(id: &str, name: &str) -> Alone {
        Alone { id: id.to_string(), name: name.to_string(), running: None }
    }
}

impl Output for Alone {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        offers(&self.id)
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        let ends = Arc::new(AtomicBool::new(false));
        let (tell, told) = mpsc::channel();
        let (id, plan_there, ends_there) = (self.id.clone(), *plan, ends.clone());
        let thread = thread::Builder::new()
            .name("sound out".to_string())
            .spawn(move || run(&id, &plan_there, &feed, &ends_there, &tell))
            .map_err(|why| format!("its thread could not be started: {why}"))?;
        match told.recv_timeout(OPENING) {
            Ok(Ok(())) => {}
            Ok(Err(why)) => return Err(why),
            Err(_) => {
                ends.store(true, Ordering::SeqCst);
                return Err("it did not open in time".to_string());
            }
        }
        // Nothing is queued until this returns, so for this long the device is running and is handed silence.
        thread::sleep(SETTLE);
        self.running = Some(Running { rate: plan.rate, ends, thread: Some(thread) });
        // Windows has no way to ask. But it converts nothing here, and a device that can't run at the rate refuses to open.
        Ok(Some(plan.rate))
    }

    fn stop(&mut self) {
        if let Some(mut running) = self.running.take() {
            running.ends.store(true, Ordering::SeqCst);
            if let Some(thread) = running.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn rate_now(&self) -> Option<u32> {
        self.running.as_ref().map(|running| running.rate)
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What the device takes from one program that has it to itself.
pub fn offers(id: &str) -> Result<Vec<Offer>, String> {
    let _com = Com::begin();
    let client = client(id).map_err(|why| words(&why))?;
    // Two channels, and as many as the device itself has.
    let (own, _) = mixed(&client).map_err(|why| words(&why))?;
    Ok(alone::offers(&[2, own], |channels, rate, wire| takes(&client, channels, rate, wire).is_some()))
}

/// How Windows has the device while it is shared: how many channels, and at which rate.
fn mixed(client: &IAudioClient) -> windows::core::Result<(u16, u32)> {
    unsafe {
        let mix = client.GetMixFormat()?;
        let found = ((*mix).nChannels, (*mix).nSamplesPerSec);
        CoTaskMemFree(Some(mix as *const _));
        Ok(found)
    }
}

/// The words in which the device takes this kind of sound, or None when it does not take it. Some drivers know one or two
/// channels only by the short words from before there were more, so Windows says to ask both ways.
fn takes(client: &IAudioClient, channels: u16, rate: u32, wire: Wire) -> Option<WAVEFORMATEXTENSIBLE> {
    let long = format(channels, rate, wire);
    let mut short = long;
    (short.Format.wFormatTag, short.Format.cbSize) = (WAVE_FORMAT_PCM as u16, 0);
    // The short ones can't say that some of the bits are empty.
    let short = (channels <= 2 && wire != Wire::I24In32).then_some(short);
    [Some(long), short].into_iter().flatten().find(|format| unsafe { client.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, (&raw const *format).cast(), None) == S_OK })
}

/// The use of Windows' objects on a thread, for as long as this lives.
struct Com(bool);

impl Com {
    fn begin() -> Com {
        // A thread that was set up another way can use them too, and is left as it is.
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

fn client(id: &str) -> windows::core::Result<IAudioClient> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDevice(&HSTRING::from(id))?.Activate(CLSCTX_ALL, None)
    }
}

/// A kind of sound, as Windows wants it said.
fn format(channels: u16, rate: u32, wire: Wire) -> WAVEFORMATEXTENSIBLE {
    let block = channels * wire.bytes() as u16;
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
            nChannels: channels,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: wire.bytes() as u16 * 8,
            cbSize: (size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()) as u16,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: wire.carries() as u16 },
        dwChannelMask: alone::speakers(channels),
        SubFormat: KSDATAFORMAT_SUBTYPE_PCM,
    }
}

/// What Windows says went wrong, as words to put in a sentence.
fn words(why: &windows::core::Error) -> String {
    match why.code() {
        AUDCLNT_E_DEVICE_IN_USE => "another program has it to itself".to_string(),
        AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED => "Windows is set not to give it to one program".to_string(),
        AUDCLNT_E_UNSUPPORTED_FORMAT => "it does not take this kind of sound".to_string(),
        AUDCLNT_E_DEVICE_INVALIDATED => "the device went away".to_string(),
        code => format!("{} ({:#010x})", why.message().trim_end_matches(['.', ' ', '\r', '\n']), code.0),
    }
}

/// The device, open and running.
struct Open {
    client: IAudioClient,
    render: IAudioRenderClient,
    /// Set by Windows each time it wants a buffer. None when it is filled by the clock.
    event: Option<HANDLE>,
    /// How many frames the buffer holds, and how many bytes one is.
    frames: u32,
    frame: usize,
    /// How long it is between two times that the device takes some.
    period: Duration,
    /// How long until what is handed over is heard.
    late: Duration,
    /// How many times in a row it had no room when it had asked for sound.
    missed: u32,
}

impl Open {
    fn new(id: &str, plan: &Plan) -> windows::core::Result<Open> {
        Open::by(id, plan, true).or_else(|_| Open::by(id, plan, false))
    }

    fn by(id: &str, plan: &Plan, events: bool) -> windows::core::Result<Open> {
        let mut client = client(id)?;
        let format = takes(&client, plan.device_channels, plan.rate, plan.wire).unwrap_or_else(|| format(plan.device_channels, plan.rate, plan.wire));
        let mut usual = 0;
        unsafe { client.GetDevicePeriod(Some(&mut usual), None)? };
        let initialize = |client: &IAudioClient, holds: i64| unsafe {
            let (flags, period) = if events { (AUDCLNT_STREAMFLAGS_EVENTCALLBACK, holds) } else { (0, usual) };
            client.Initialize(AUDCLNT_SHAREMODE_EXCLUSIVE, flags, holds, period, (&raw const format).cast(), None)
        };
        if let Err(why) = initialize(&client, if events { usual } else { usual * BY_CLOCK }) {
            if why.code() != AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED {
                return Err(why);
            }
            // It says how large its buffer has to be, and wants to be opened anew with that.
            let frames = unsafe { client.GetBufferSize()? };
            client = self::client(id)?;
            initialize(&client, alone::lasts(frames, plan.rate))?;
        }
        unsafe {
            let frames = client.GetBufferSize()?;
            let render: IAudioRenderClient = client.GetService()?;
            let holds = alone::time(alone::lasts(frames, plan.rate));
            let late = alone::time(client.GetStreamLatency().unwrap_or(0)).max(holds);
            let period = if events { holds } else { alone::time(usual) };
            let frame = usize::from(plan.device_channels) * plan.wire.bytes();
            let mut open = Open { client, render, event: None, frames, frame, period, late, missed: 0 };
            if events {
                let event = CreateEventW(None, false, false, None)?;
                open.event = Some(event);
                open.client.SetEventHandle(event)?;
            }
            // It starts on silence.
            open.render.GetBuffer(frames)?;
            open.render.ReleaseBuffer(frames, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
            open.client.Start()?;
            Ok(open)
        }
    }

    /// Waits until the device wants sound: how many frames, and whether it had run empty before that, which is a click.
    fn wants(&self) -> Result<(u32, bool), String> {
        let began = Instant::now();
        if let Some(event) = self.event {
            if unsafe { WaitForSingleObject(event, SILENT.as_millis() as u32) } != WAIT_OBJECT_0 {
                return Err("the device stopped asking for sound".to_string());
            }
            // Both buffers had played.
            return Ok((self.frames, began.elapsed() > self.period * 5 / 2));
        }
        loop {
            thread::sleep(self.period / 2);
            let left = unsafe { self.client.GetCurrentPadding() }.map_err(|why| words(&why))?;
            if left < self.frames {
                return Ok((self.frames - left, left == 0));
            }
            if began.elapsed() >= SILENT {
                return Err("the device stopped taking sound".to_string());
            }
        }
    }

    /// The device's own memory for so many frames. None when it has none to give this time. Windows says that this can happen,
    /// and to come back the next time.
    fn room(&mut self, frames: u32) -> Result<Option<*mut u8>, String> {
        match unsafe { self.render.GetBuffer(frames) } {
            Ok(there) => {
                self.missed = 0;
                Ok(Some(there))
            }
            Err(why) if why.code() == AUDCLNT_E_BUFFER_ERROR && self.missed < MISSED_AT_MOST => {
                self.missed += 1;
                Ok(None)
            }
            Err(why) => Err(words(&why)),
        }
    }

    /// Waits until the device wants sound, and has the queue fill it. True when that was too late: a click.
    fn fill(&mut self, feed: &Feed, wire: Wire) -> Result<bool, String> {
        let (frames, empty) = self.wants()?;
        let Some(there) = self.room(frames)? else { return Ok(true) };
        feed.heard_after(self.late);
        unsafe {
            feed.pull_bytes(std::slice::from_raw_parts_mut(there, frames as usize * self.frame), wire, Instant::now());
            self.render.ReleaseBuffer(frames, 0).map_err(|why| words(&why))?;
        }
        Ok(empty)
    }

    /// Runs the device on silence for as long as at a song's start. Nothing is taken from the queue.
    fn settle(&mut self, feed: &Feed, wire: Wire) -> Result<(), String> {
        let began = Instant::now();
        while began.elapsed() < SETTLE {
            let (frames, _) = self.wants()?;
            if self.room(frames)?.is_some() {
                unsafe { self.render.ReleaseBuffer(frames, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) }.map_err(|why| words(&why))?;
            }
            feed.pull_bytes(&mut [], wire, Instant::now());
        }
        Ok(())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
            if let Some(event) = self.event {
                let _ = CloseHandle(event);
            }
        }
    }
}

/// The thread that answers the device, from its opening until `ends`. What came of the opening is told to `tell`.
fn run(id: &str, plan: &Plan, feed: &Feed, ends: &AtomicBool, tell: &mpsc::Sender<Result<(), String>>) {
    let _com = Com::begin();
    // Windows lets nothing keep a thread of this kind waiting. Without it, it goes on as any other.
    let mut task = 0;
    let _ = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) };
    let mut open = match Open::new(id, plan) {
        Ok(open) => open,
        Err(why) => {
            let _ = tell.send(Err(words(&why)));
            return;
        }
    };
    let _ = tell.send(Ok(()));
    let mut held = None;
    while !ends.load(Ordering::SeqCst) {
        if !feed.is_held() {
            held = None;
        } else if held.get_or_insert_with(Instant::now).elapsed() >= LET_GO || WANTED.load(Ordering::SeqCst) {
            drop(open);
            while feed.is_held() {
                if ends.load(Ordering::SeqCst) {
                    return;
                }
                // It is asked for nothing, so that the queue does not take the pause for a device that has stopped.
                feed.pull_bytes(&mut [], plan.wire, Instant::now());
                thread::sleep(Duration::from_millis(10));
            }
            open = match take_back(id, plan, ends) {
                Ok(open) => open,
                Err(why) => return feed.give_away(format!("the device could not be had again after the pause: {why}")),
            };
            feed.had_again();
            // Whoever had it meanwhile had it at Windows' own rate. At the song's, it only comes back to where it was.
            if mixed(&open.client).is_ok_and(|(_, rate)| rate != plan.rate)
                && let Err(why) = open.settle(feed, plan.wire)
            {
                return feed.fail(why);
            }
            held = None;
        }
        match open.fill(feed, plan.wire) {
            Ok(empty) if empty => feed.device_overload(),
            Ok(_) => {}
            Err(why) => return feed.fail(why),
        }
    }
    // What the device still holds has to be heard.
    let heard = Instant::now() + open.late + open.period * 2;
    while Instant::now() < heard && open.fill(feed, plan.wire).is_ok() {}
}

/// Opens the device again after a pause. Whoever had it meanwhile may still be letting go.
fn take_back(id: &str, plan: &Plan, ends: &AtomicBool) -> Result<Open, String> {
    let began = Instant::now();
    loop {
        match Open::new(id, plan) {
            Ok(open) => return Ok(open),
            Err(why) if why.code() == AUDCLNT_E_DEVICE_INVALIDATED || began.elapsed() >= TAKING_BACK || ends.load(Ordering::SeqCst) => return Err(words(&why)),
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
}
