//! A sound device that makes no sound. It takes the songs at their own rate and at the pace of a real device, so the
//! clock, the waveform, the lyrics, gapless joins and the readout are as they are on a real one. For trying a version of
//! ATLAS while somebody is at the computer.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use audio_probe::play::{Feed, Offer, Output, Plan, Wire};

const RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
/// How much is taken at a time. A Mac's own devices take 512 frames, about 11 ms.
const FRAMES: usize = 512;

#[derive(Default)]
pub struct Silent(Option<(Arc<AtomicBool>, JoinHandle<()>)>);

impl Output for Silent {
    fn name(&self) -> String {
        "Silent".to_string()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok(RATES.iter().map(|&rate| Offer { channels: 2, min_rate: rate, max_rate: rate, wire: Wire::F32 }).collect())
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, rate) = (stop.clone(), plan.rate);
        let mut out = vec![0.0f32; FRAMES * usize::from(plan.device_channels)];
        let device = thread::spawn(move || {
            // Each block has its moment, counted from the start: a sleep for each would add up, and the song run slow.
            let (began, mut blocks) = (Instant::now(), 0u32);
            while !stopped.load(Ordering::SeqCst) && !feed.is_played_out() {
                feed.pull_f32(&mut out, Instant::now());
                blocks += 1;
                let due = began + Duration::from_secs_f64(f64::from(blocks) * FRAMES as f64 / f64::from(rate));
                thread::sleep(due.saturating_duration_since(Instant::now()));
            }
        });
        self.0 = Some((stop, device));
        Ok(Some(rate))
    }

    fn stop(&mut self) {
        if let Some((stop, device)) = self.0.take() {
            stop.store(true, Ordering::SeqCst);
            let _ = device.join();
        }
    }
}

impl Drop for Silent {
    fn drop(&mut self) {
        self.stop();
    }
}
