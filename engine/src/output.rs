//! The part of playing that talks to a real sound device, through cpal. Built only on the Mac and on Windows.
//!
//! Nothing here can be run on the NAS, only type-checked (`tools/nas-check-targets.sh`). So it is kept thin:
//! every decision is made in `play.rs`, which is tested everywhere. This file lists devices, opens one the way
//! a `Plan` says, and hands the device's requests for samples to a `Feed`.
//!
//! No test runs this file, on any machine: the Mac test is its test (`docs/MAC-TEST.md`). The type-check
//! catches a wrong type and nothing else. So nothing here turns one number into another: `Feed` has one way
//! in for each kind of number a device takes, and that way brings its own conversion.
//!
//! What cpal 0.18.2 does on the Mac, read in its source (`src/host/coreaudio/macos/`):
//!
//! - Opening a device at a rate sets that rate on the device itself, and waits for the change to land.
//! - A stream does not run until it is told to play.
//! - When the device says its rate was changed, cpal stops the stream and reports it, without looking at the
//!   rate. When the device says it fell behind (an overload), cpal reports that too.
//! - It offers 32-bit floats and nothing else, so floats are what is sent. A float holds 24 bits exactly.
//!   (It also has a 24-bit whole-number kind. On the Mac it tells the system those are 32-bit numbers and
//!   does not shift them up, so they would play 48 dB too quiet with 8 bits lost. Not used.)
//! - A device picked from the list stays the device played to. Only "the default device" follows the system
//!   when the default changes, and then it goes on at whatever rate the other device has. So the default is
//!   never asked for as such here: `moved` says when it is another one, and `deck.rs` opens that one anew, at
//!   the song's own rate.
//! - It has no hog mode. Other programs can play to the same device at the same time, and the system mixes
//!   them in. That is the accepted trade: untouched whenever this is the only thing playing.
//!
//! On Windows cpal opens a device in shared mode, where Windows mixes and resamples. That is never
//! bit-perfect, and the readout says so. It is the way back there from exclusive mode (`exclusive.rs`), which
//! `either` tries first.

use std::sync::Arc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::play::{self, Feed, Offer, Output, Plan, Wire};

/// How long the device is given to change its rate.
const RATE_CHANGE: Duration = Duration::from_secs(3);
/// How long the device runs on silence before the music starts. A device that has just been started, or has
/// just changed its rate, can swallow the first few samples.
const SETTLE: Duration = Duration::from_millis(300);
/// A pause between handing over the last sample and closing the device: what the device still holds in its
/// own buffer has to play.
const PLAY_OUT: Duration = Duration::from_millis(400);

/// One output device, as `audio-probe devices` and the app show it. What it holds is in `play.rs`, where the
/// NAS can test what is said about it.
pub use crate::play::Listed;

/// Every output device the system has.
pub fn list() -> Result<Vec<Listed>, String> {
    let host = cpal::default_host();
    let default = default_id(&host);
    let devices = host.output_devices().map_err(|err| words(&err))?;
    Ok(devices
        .map(|device| Listed {
            name: name_of(&device),
            is_default: default.is_some() && device.id().ok() == default,
            rate_now: device.default_output_config().map(|config| config.sample_rate()).map_err(|err| words(&err)),
            offers: own_offers(&device),
        })
        .collect())
}

/// A device to play to.
pub struct Device {
    device: cpal::Device,
    name: String,
    stream: Option<cpal::Stream>,
    /// True when it was picked for being the system's default output.
    as_default: bool,
}

/// What the device itself can do, to be shown. In shared mode Windows takes every rate and changes it, so that says nothing
/// about the device: it is asked what it takes in exclusive mode, when it can be had so.
fn own_offers(device: &cpal::Device) -> Result<Vec<Offer>, String> {
    #[cfg(target_os = "windows")]
    if let Some(offers) = device.id().ok().and_then(|id| crate::exclusive::offers(id.id()).ok()).filter(|offers| !offers.is_empty()) {
        return Ok(offers);
    }
    offers_of(device)
}

/// The device to itself when it can be had and is wanted so, and shared when not.
#[cfg(target_os = "windows")]
pub fn either(device: Device, alone: bool) -> crate::alone::Either {
    let id = device.device.id().ok().filter(|_| alone);
    let alone = id.map(|id| Box::new(crate::exclusive::Alone::new(id.id(), &device.name)) as Box<dyn Output>);
    crate::alone::Either::new(Box::new(device), alone)
}

/// The device the system plays to.
fn default_id(host: &cpal::Host) -> Option<cpal::DeviceId> {
    host.default_output_device().and_then(|device| device.id().ok())
}

/// Finds the device to play to: see `play::pick` for which. The second part is a line to tell the user, when
/// the choice is one they may not expect.
pub fn open(wanted: Option<&str>) -> Result<(Device, Option<String>), String> {
    open_by(wanted, |names, default| play::pick(names, default, wanted))
}

/// Finds the device to play to for the app, where one may be chosen: see `play::pick_chosen`. A chosen
/// device that is not connected is no failure: the usual one is played to, and the line says so.
pub fn open_chosen(chosen: Option<&str>) -> Result<(Device, Option<String>), String> {
    open_by(chosen, |names, default| play::pick_chosen(names, default, chosen))
}

/// Opens the device that `pick` chooses out of the system's output devices. `named` is the name that was asked
/// for, if one was.
fn open_by(named: Option<&str>, pick: impl Fn(&[String], Option<usize>) -> Result<(usize, Option<String>), String>) -> Result<(Device, Option<String>), String> {
    let host = cpal::default_host();
    let default = default_id(&host);
    let mut devices: Vec<cpal::Device> = host.output_devices().map_err(|err| words(&err))?.collect();
    let names: Vec<String> = devices.iter().map(name_of).collect();
    let default = devices.iter().position(|device| default.is_some() && device.id().ok() == default);
    let (at, note) = pick(&names, default)?;
    let as_default = default == Some(at) && named != Some(names[at].as_str());
    Ok((Device { device: devices.swap_remove(at), name: names[at].clone(), stream: None, as_default }, note))
}

fn name_of(device: &cpal::Device) -> String {
    device.description().map(|description| description.name().to_string()).unwrap_or_else(|_| "a device with no name".to_string())
}

/// What cpal says went wrong, as words to put in a sentence: its messages end in a full stop of their own.
fn words(err: &cpal::Error) -> String {
    err.to_string().trim_end_matches('.').to_string()
}

/// How long from now until the samples asked for are heard, as the system says.
fn late(info: &cpal::OutputCallbackInfo) -> Duration {
    let at = info.timestamp();
    at.playback.checked_duration_since(at.callback).unwrap_or_default()
}

fn offers_of(device: &cpal::Device) -> Result<Vec<Offer>, String> {
    let ranges = device.supported_output_configs().map_err(|err| words(&err))?;
    Ok(ranges
        .filter_map(|range| {
            let wire = match range.sample_format() {
                cpal::SampleFormat::F32 => Wire::F32,
                cpal::SampleFormat::I32 => Wire::I32,
                cpal::SampleFormat::I16 => Wire::I16,
                // Other kinds of number are not sent by this build.
                _ => return None,
            };
            Some(Offer { channels: range.channels(), min_rate: range.min_sample_rate(), max_rate: range.max_sample_rate(), wire })
        })
        .collect())
}

impl Output for Device {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        offers_of(&self.device)
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        let config = cpal::StreamConfig { channels: plan.device_channels, sample_rate: plan.rate, buffer_size: cpal::BufferSize::Default };
        // What the device reports while it plays. This runs on threads of the sound system's own.
        let on_error = {
            let feed = feed.clone();
            let device = self.device.clone();
            let wanted = plan.rate;
            move |err: cpal::Error| match err.kind() {
                // The device fell behind. The queue decides whether music was going out at the time.
                cpal::ErrorKind::Xrun => feed.device_overload(),
                // The music goes on. Only the promise about timing is weaker.
                cpal::ErrorKind::RealtimeDenied => {}
                cpal::ErrorKind::DeviceNotAvailable => feed.fail("the device went away".to_string()),
                // The device said its rate was changed, and cpal has stopped the stream. The rate is read
                // here, so that what is said tells a change by something else from news that changed nothing.
                // After news that changed nothing, whoever plays starts the device again.
                cpal::ErrorKind::StreamInvalidated => {
                    let now = device.default_output_config().ok().map(|config| config.sample_rate());
                    feed.rate_told(wanted, now)
                }
                _ => feed.fail(format!("the device reported a fault ({})", words(&err))),
            }
        };
        let timeout = Some(RATE_CHANGE);
        // Each time the device wants samples it gets the next ones from the queue, as the kind of number it
        // was opened with. The queue does the conversion: see the top of this file. It is told the time too,
        // so that it can tell when the device stops asking for a while.
        let built = match plan.wire {
            Wire::F32 => self.device.build_output_stream(
                config,
                move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    feed.heard_after(late(info));
                    feed.pull_f32(out, Instant::now());
                },
                on_error,
                timeout,
            ),
            Wire::I32 => self.device.build_output_stream(
                config,
                move |out: &mut [i32], info: &cpal::OutputCallbackInfo| {
                    feed.heard_after(late(info));
                    feed.pull_i32(out, Instant::now());
                },
                on_error,
                timeout,
            ),
            Wire::I16 => self.device.build_output_stream(
                config,
                move |out: &mut [i16], info: &cpal::OutputCallbackInfo| {
                    feed.heard_after(late(info));
                    feed.pull_i16(out, Instant::now());
                },
                on_error,
                timeout,
            ),
            // Never offered above.
            Wire::I24In32 | Wire::I24 => return Err("shared, it does not take 24-bit whole numbers".to_string()),
        };
        let stream = built.map_err(|err| words(&err))?;
        stream.play().map_err(|err| words(&err))?;
        // Nothing is queued until this returns, so for this long the device is running and is handed silence.
        std::thread::sleep(SETTLE);
        self.stream = Some(stream);
        // The truth about the rate is asked of the device, after the fact.
        Ok(self.device.default_output_config().ok().map(|config| config.sample_rate()))
    }

    fn start_again(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        // cpal has stopped this stream, so there is nothing in the device to play out.
        self.stream = None;
        self.start(plan, feed)
    }

    fn stop(&mut self) {
        if let Some(stream) = self.stream.take() {
            std::thread::sleep(PLAY_OUT);
            let _ = stream.pause();
        }
    }

    fn rate_now(&self) -> Option<u32> {
        self.device.default_output_config().ok().map(|config| config.sample_rate())
    }

    fn moved(&self) -> bool {
        // A system that names none just now, as while a device is being plugged in, has not chosen another.
        self.as_default && default_id(&cpal::default_host()).is_some_and(|now| self.device.id().is_ok_and(|mine| mine != now))
    }

    #[cfg(target_os = "windows")]
    fn never_exact(&self) -> Option<&'static str> {
        Some("on Windows this build plays through shared mode, where Windows mixes and resamples")
    }
}
