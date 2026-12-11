//! The part of playing that talks to a real sound device, through cpal. Built only on the Mac and on Windows.
//!
//! Nothing here can be run on the NAS, only type-checked (`tools/nas-check-targets.sh`). So it is kept thin:
//! every decision is made in `play.rs`, which is tested everywhere. This file lists devices, opens one the way
//! a `Plan` says, and hands the device's requests for samples to a `Feed`.
//!
//! What cpal 0.18.2 does on the Mac, read in its source (`src/host/coreaudio/macos/device.rs`):
//!
//! - Opening a device at a rate sets that rate on the device itself, and waits for the change to land.
//! - It offers 32-bit floats and nothing else, so floats are what is sent. A float holds 24 bits exactly.
//!   (It also has a 24-bit whole-number kind. On the Mac it tells the system those are 32-bit numbers and
//!   does not shift them up, so they would play 48 dB too quiet with 8 bits lost. Not used.)
//! - A device picked from the list stays the device played to. Only "the default device" follows the system
//!   when the default changes, so the default is never asked for as such here.
//! - It has no hog mode. Other programs can play to the same device at the same time, and the system mixes
//!   them in. That is the accepted trade: untouched whenever this is the only thing playing.
//!
//! On Windows cpal opens a device in shared mode, where Windows mixes and resamples. That is never
//! bit-perfect, and the readout says so. Exclusive mode is a later step.

use std::sync::Arc;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::decode;
use crate::play::{self, Feed, Offer, Output, Plan, Wire};

/// How long the device is given to change its rate.
const RATE_CHANGE: Duration = Duration::from_secs(3);
/// A pause between opening the device and starting the music. A device that has just changed its rate can
/// swallow the first few samples.
const SETTLE: Duration = Duration::from_millis(300);
/// A pause between handing over the last sample and closing the device: what the device still holds in its
/// own buffer has to play.
const PLAY_OUT: Duration = Duration::from_millis(400);

/// One output device, as `audio-probe devices` shows it.
pub struct Listed {
    pub name: String,
    /// True for the one the system plays to by default.
    pub is_default: bool,
    /// The rate it is running at now, or why that could not be read.
    pub rate_now: Result<u32, String>,
    /// What it can do, or why that could not be read.
    pub offers: Result<Vec<Offer>, String>,
}

/// Every output device the system has.
pub fn list() -> Result<Vec<Listed>, String> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|device| device.id().ok());
    let devices = host.output_devices().map_err(|err| err.to_string())?;
    Ok(devices
        .map(|device| Listed {
            name: name_of(&device),
            is_default: default.is_some() && device.id().ok() == default,
            rate_now: device.default_output_config().map(|config| config.sample_rate()).map_err(|err| err.to_string()),
            offers: offers_of(&device),
        })
        .collect())
}

/// A device to play to.
pub struct Device {
    device: cpal::Device,
    name: String,
    stream: Option<cpal::Stream>,
}

/// Finds the device to play to: see `play::pick` for which. The second part is a line to tell the user, when
/// the choice is one they may not expect.
pub fn open(wanted: Option<&str>) -> Result<(Device, Option<String>), String> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|device| device.id().ok());
    let mut devices: Vec<cpal::Device> = host.output_devices().map_err(|err| err.to_string())?.collect();
    let names: Vec<String> = devices.iter().map(name_of).collect();
    let default = devices.iter().position(|device| default.is_some() && device.id().ok() == default);
    let (at, note) = play::pick(&names, default, wanted)?;
    Ok((Device { device: devices.swap_remove(at), name: names[at].clone(), stream: None }, note))
}

fn name_of(device: &cpal::Device) -> String {
    device.description().map(|description| description.name().to_string()).unwrap_or_else(|_| "a device with no name".to_string())
}

fn offers_of(device: &cpal::Device) -> Result<Vec<Offer>, String> {
    let ranges = device.supported_output_configs().map_err(|err| err.to_string())?;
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
        // What the device reports while it plays. This runs on the device's own thread.
        let on_error = {
            let feed = feed.clone();
            move |err: cpal::Error| match err.kind() {
                cpal::ErrorKind::Xrun => feed.device_gap(),
                // The music goes on. Only the promise about timing is weaker.
                cpal::ErrorKind::RealtimeDenied => {}
                cpal::ErrorKind::DeviceNotAvailable => feed.fail("the device went away".to_string()),
                cpal::ErrorKind::StreamInvalidated | cpal::ErrorKind::DeviceChanged => {
                    feed.fail("the device's settings were changed by something else while it was playing".to_string())
                }
                _ => feed.fail(format!("the device reported a fault ({err})")),
            }
        };
        let timeout = Some(RATE_CHANGE);
        // Each time the device wants samples it gets the next ones from the queue, as the kind of number it
        // was opened with. Nothing else is done to them.
        let built = match plan.wire {
            Wire::F32 => self.device.build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    feed.pull(out, decode::to_f32);
                },
                on_error,
                timeout,
            ),
            Wire::I32 => self.device.build_output_stream(
                config,
                move |out: &mut [i32], _: &cpal::OutputCallbackInfo| {
                    feed.pull(out, |sample| sample);
                },
                on_error,
                timeout,
            ),
            Wire::I16 => self.device.build_output_stream(
                config,
                move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    feed.pull(out, play::to_i16);
                },
                on_error,
                timeout,
            ),
        };
        let stream = built.map_err(|err| err.to_string())?;
        std::thread::sleep(SETTLE);
        stream.play().map_err(|err| err.to_string())?;
        self.stream = Some(stream);
        // The truth about the rate is asked of the device, after the fact.
        Ok(self.device.default_output_config().ok().map(|config| config.sample_rate()))
    }

    fn stop(&mut self) {
        if let Some(stream) = self.stream.take() {
            std::thread::sleep(PLAY_OUT);
            let _ = stream.pause();
        }
    }

    #[cfg(target_os = "windows")]
    fn never_exact(&self) -> Option<&'static str> {
        Some("on Windows this build plays through shared mode, where Windows mixes and resamples")
    }
}
