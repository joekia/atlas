//! A song's waveform: how loud it is from its start to its end, measured from its own samples.
//!
//! The player bar draws it, so that a quiet opening or a drop can be seen and pressed. It is worked out from
//! the copy of the song the store keeps (`media::Desk`), as the song arrives:
//!
//! - **It grows with the song.** What has arrived is measured at once, and a page is told as far as that goes.
//!   The rest follows as it comes. (An M4A or Opus file may keep what a decoder needs first at its end. Such a
//!   song has nothing to show until its end is here.)
//! - **Nothing is fetched for it.** It reads beside the player (`reader::Follower`), so measuring never changes
//!   which song is fetched next, or from where.
//! - **It never touches the sound.** It has a decoder of its own and reads a copy. What goes to the device
//!   is the player's business alone.
//! - **Measured once.** The answer is kept on disk by server, user and song, with the length of the file it
//!   was measured from. A file that was changed on the server is measured again.
//! - **One at a time.** Skipping through ten songs measures the one that is stopped at: asking about another
//!   song ends the one that is under way.
//!
//! The song is cut in slices of equal length, a thousand to two thousand of them however long it is. Each has
//! one number from 0 to 255: how loud it is on the whole (the root of the mean square), against the loudest
//! slice of the same song, so a quiet recording fills the height too. Not its highest sample: on six songs of
//! Joey's library those stood at the top nearly from start to end, and drew a block.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::decode::{DecodeError, Decoder};
use crate::media::Desk;
use crate::offline::Snapshots;
use crate::reader::Follower;
use crate::source::{self, Song};
use crate::subsonic::Server;

/// The most slices a song is cut in. A song whose length is known only at its end is cut finely at first,
/// and two slices are made one each time there would be more than this.
pub const MOST: usize = 2048;
/// How many frames a slice holds at first.
const FINEST: u64 = 64;
/// A song that has stopped arriving is given up when nobody has asked about it for this long.
const FORGOTTEN: Duration = Duration::from_secs(90);

/// One slice while it is measured.
#[derive(Clone, Copy, Default)]
struct Slice {
    squares: f64,
    samples: u64,
}

impl Slice {
    fn with(self, other: Slice) -> Slice {
        Slice { squares: self.squares + other.squares, samples: self.samples + other.samples }
    }

    fn loud(&self) -> f64 {
        if self.samples == 0 { 0.0 } else { (self.squares / self.samples as f64).sqrt() }
    }
}

/// How loud a song is, as far as it has been measured.
struct SoFar {
    slices: Vec<Slice>,
    /// How many frames a slice holds.
    wide: u64,
    /// How many frames have been measured, and how many the song has in a second.
    frames: u64,
    rate: u32,
}

impl SoFar {
    fn new() -> SoFar {
        SoFar { slices: Vec::new(), wide: FINEST, frames: 0, rate: 0 }
    }

    /// Adds a block of samples that starts at this frame of the song. By where the block starts, not by what
    /// came before it: a hole in a damaged file stays a hole.
    fn add(&mut self, start: u64, block: &[i32], channels: usize) {
        for (at, frame) in block.chunks_exact(channels).enumerate() {
            let frame_at = start + at as u64;
            while frame_at / self.wide >= MOST as u64 {
                self.slices = self.slices.chunks(2).map(|pair| pair.iter().fold(Slice::default(), |sum, one| sum.with(*one))).collect();
                self.wide *= 2;
            }
            let into = (frame_at / self.wide) as usize;
            if into >= self.slices.len() {
                self.slices.resize(into + 1, Slice::default());
            }
            let slice = &mut self.slices[into];
            for &sample in frame {
                slice.squares += f64::from(sample) * f64::from(sample);
            }
            slice.samples += channels as u64;
            self.frames = self.frames.max(frame_at + 1);
        }
    }

    /// How loud each slice is, against the loudest so far.
    fn loud(&self) -> Vec<u8> {
        let loudest = self.slices.iter().map(Slice::loud).fold(0.0, f64::max);
        let share = |loud: f64| if loudest > 0.0 { (loud / loudest * 255.0).round() as u8 } else { 0 };
        self.slices.iter().map(|slice| share(slice.loud())).collect()
    }

    fn seconds(&self) -> f64 {
        if self.rate == 0 { 0.0 } else { self.frames as f64 / f64::from(self.rate) }
    }
}

/// Measures a song from its start to its end into `so_far`, which can be read meanwhile.
fn measure_into(song: Box<dyn Song>, so_far: &Mutex<SoFar>) -> Result<(), DecodeError> {
    let source = source::jumpable(song).map_err(|(why, _)| DecodeError::Read(why.to_string()))?;
    let mut decoder = Decoder::open(source, None)?;
    let channels = decoder.format().channels;
    lock(so_far).rate = decoder.format().sample_rate;
    let mut block = Vec::new();
    while decoder.next_block(&mut block)? {
        lock(so_far).add(decoder.block_start(), &block, channels);
    }
    Ok(())
}

/// Measures a song that is all here: how loud each slice of it is.
pub fn measure(song: Box<dyn Song>) -> Result<Vec<u8>, DecodeError> {
    let so_far = Mutex::new(SoFar::new());
    measure_into(song, &so_far)?;
    Ok(lock(&so_far).loud())
}

/// The song that is being measured, or was last.
struct Job {
    name: String,
    /// How long its file is.
    total: u64,
    /// Another song is asked about now.
    left: AtomicBool,
    /// When a page last asked about it.
    asked: Mutex<Instant>,
    so_far: Mutex<SoFar>,
    /// What came of it, once it is over.
    end: Mutex<Option<End>>,
}

enum End {
    /// All of it is measured: what a page is told.
    Here(Json),
    /// It can't be measured. Why, in a sentence.
    None(String),
    /// Its bytes stopped coming: it was put away, changed, or forgotten. It starts anew when it is asked about.
    CutOff,
}

impl Job {
    /// Whether to stop. `waiting` is true when there is nothing to do until more of the song arrives.
    fn stop(&self, waiting: bool) -> bool {
        self.left.load(Ordering::SeqCst) || (waiting && lock(&self.asked).elapsed() > FORGOTTEN)
    }

    fn run(&self, song: Follower, kept: &Snapshots) {
        let lost = song.lost();
        let end = match catch_unwind(AssertUnwindSafe(|| measure_into(Box::new(song), &self.so_far))) {
            Ok(Ok(())) => {
                let told = json!({"state": "here", "total": self.total, "loud": lock(&self.so_far).loud()});
                kept.put(&self.name, "application/json", told.to_string().as_bytes());
                End::Here(told)
            }
            Ok(Err(_)) if lost.load(Ordering::SeqCst) => End::CutOff,
            Ok(Err(why)) => End::None(why.to_string()),
            Err(_) => End::None("measuring it broke off".to_string()),
        };
        *lock(&self.end) = Some(end);
    }

    fn told(&self) -> Json {
        match lock(&self.end).as_ref() {
            Some(End::Here(told)) => return told.clone(),
            Some(End::None(why)) => return json!({"state": "none", "why": why}),
            Some(End::CutOff) => return json!({"state": "waiting"}),
            None => {}
        }
        let so_far = lock(&self.so_far);
        if so_far.frames == 0 {
            return json!({"state": "waiting"});
        }
        json!({"state": "arriving", "loud": so_far.loud(), "seconds": so_far.seconds()})
    }
}

/// The waveforms measured so far, and the one being measured.
#[derive(Default)]
pub struct Waveforms {
    kept: Arc<Snapshots>,
    job: Mutex<Option<Arc<Job>>>,
}

impl Waveforms {
    /// Keeps them in this folder from now on, `megabytes` of them at the most.
    pub fn open(&self, dir: &Path, megabytes: u64) {
        self.kept.open(dir, megabytes);
    }

    /// A song's waveform, for a page. It answers at once, with what there is:
    ///
    /// - `{state: "here", loud}`: all of it. See the top of this file.
    /// - `{state: "arriving", loud, seconds}`: its first so many seconds. `loud` is against the loudest of
    ///   those, so it can change as louder ones come. Worth asking again in a moment.
    /// - `{state: "waiting"}`: nothing yet. Worth asking again.
    /// - `{state: "none", why}` for a song this build can't decode.
    pub fn of(&self, desk: &Arc<Desk>, server: &Server, id: &str) -> Json {
        let name = json!([server.address(), server.user(), id]).to_string();
        let total = desk.song_here(server, id).map(|(_, total)| total);
        if let Some(kept) = self.had(&name, total) {
            return kept;
        }
        let Some(total) = total else { return json!({"state": "waiting"}) };
        let mut job = lock(&self.job);
        if let Some(job) = job.as_ref().filter(|job| job.name == name && job.total == total && !matches!(*lock(&job.end), Some(End::CutOff))) {
            *lock(&job.asked) = Instant::now();
            return job.told();
        }
        let new = Arc::new(Job {
            name,
            total,
            left: AtomicBool::new(false),
            asked: Mutex::new(Instant::now()),
            so_far: Mutex::new(SoFar::new()),
            end: Mutex::new(None),
        });
        if let Some(old) = job.replace(new.clone()) {
            old.left.store(true, Ordering::SeqCst);
        }
        let watched = new.clone();
        let song = desk.follow(server, id, total, move |waiting| watched.stop(waiting));
        let kept = self.kept.clone();
        thread::spawn(move || new.run(song, &kept));
        json!({"state": "waiting"})
    }

    /// The kept one, when it was measured from a file as long as the one that is here. When the song itself
    /// is not here there is nothing to hold it against, and it is taken as it is.
    fn had(&self, name: &str, total: Option<u64>) -> Option<Json> {
        let (_, bytes) = self.kept.get(name)?;
        let kept: Json = serde_json::from_slice(&bytes).ok()?;
        let same = total.is_none_or(|total| kept["total"].as_u64() == Some(total));
        (same && kept["state"] == "here").then_some(kept)
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
