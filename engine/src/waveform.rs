//! A song's waveform: how loud it is from its start to its end, measured from its own samples.
//!
//! The player bar draws it, so that a quiet opening or a drop can be seen and pressed. It is worked out from
//! the copy of the song the store keeps (`media::Desk`), once all of the song is here:
//!
//! - **Nothing is fetched for it**, and the store is not asked the way a player asks. A waveform that is
//!   being measured never changes which song is fetched next, or from where.
//! - **It never touches the sound.** It has a decoder of its own and reads a copy. What goes to the device
//!   is the player's business alone.
//! - **Measured once.** The answer is kept on disk by server, user and song, with the length of the file it
//!   was measured from. A file that was changed on the server is measured again.
//! - **One at a time.** Skipping through ten songs measures the one that is stopped at: a newer asking ends
//!   the one that is running.
//!
//! The song is cut in slices of equal length, a thousand to two thousand of them however long it is. Each has
//! one number from 0 to 255: how loud it is on the whole (the root of the mean square), against the loudest
//! slice of the same song, so a quiet recording fills the height too. Not its highest sample: on six songs of
//! Joey's library those stood at the top nearly from start to end, and drew a block.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value as Json, json};

use crate::decode::{DecodeError, Decoder};
use crate::media::Desk;
use crate::offline::Snapshots;
use crate::source::{self, Song};
use crate::subsonic::Server;

/// The most slices a song is cut in. A song whose length is known only at its end is cut finely at first,
/// and two slices are made one each time there would be more than this.
pub const MOST: usize = 2048;
/// How many frames a slice holds at first.
const FINEST: u64 = 64;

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

/// Measures a song from its start to its end: how loud each slice is. `None` when `stop` said to give up.
pub fn measure(song: Box<dyn Song>, stop: &dyn Fn() -> bool) -> Result<Option<Vec<u8>>, DecodeError> {
    let source = source::jumpable(song).map_err(|(why, _)| DecodeError::Read(why.to_string()))?;
    let mut decoder = Decoder::open(source, None)?;
    let channels = decoder.format().channels;
    let mut slices: Vec<Slice> = Vec::new();
    let mut wide = FINEST;
    let mut block = Vec::new();
    while decoder.next_block(&mut block)? {
        if stop() {
            return Ok(None);
        }
        // By where the block starts, not by what came before it: a hole in a damaged file stays a hole.
        let start = decoder.block_start();
        for (at, frame) in block.chunks_exact(channels).enumerate() {
            let frame_at = start + at as u64;
            while frame_at / wide >= MOST as u64 {
                slices = slices.chunks(2).map(|pair| pair.iter().fold(Slice::default(), |sum, one| sum.with(*one))).collect();
                wide *= 2;
            }
            let into = (frame_at / wide) as usize;
            if into >= slices.len() {
                slices.resize(into + 1, Slice::default());
            }
            let slice = &mut slices[into];
            for &sample in frame {
                slice.squares += f64::from(sample) * f64::from(sample);
            }
            slice.samples += channels as u64;
        }
    }
    let loudest = slices.iter().map(Slice::loud).fold(0.0, f64::max);
    let share = |loud: f64| if loudest > 0.0 { (loud / loudest * 255.0).round() as u8 } else { 0 };
    Ok(Some(slices.iter().map(|slice| share(slice.loud())).collect()))
}

/// The waveforms measured so far, and the one being measured.
#[derive(Default)]
pub struct Waveforms {
    kept: Snapshots,
    turn: Mutex<()>,
    asked: AtomicU64,
}

impl Waveforms {
    /// Keeps them in this folder from now on, `megabytes` of them at the most.
    pub fn open(&self, dir: &Path, megabytes: u64) {
        self.kept.open(dir, megabytes);
    }

    /// A song's waveform, for a page:
    ///
    /// - `{state: "here", loud}`: see `measure`.
    /// - `{state: "waiting"}` when the song is not all here yet, or a newer asking took this one's place.
    ///   Worth asking again a little later.
    /// - `{state: "none", why}` for a song this build can't decode.
    pub fn of(&self, desk: &Desk, server: &Server, id: &str) -> Json {
        let mine = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let outdated = || self.asked.load(Ordering::SeqCst) != mine;
        let waiting = || json!({"state": "waiting"});
        let name = json!([server.address(), server.user(), id]).to_string();
        let whole = desk.song_here(server, id).filter(|(here, total)| here == total).map(|(_, total)| total);
        if let Some(kept) = self.had(&name, whole) {
            return kept;
        }
        if whole.is_none() {
            return waiting();
        }
        let _turn = self.turn.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if outdated() {
            return waiting();
        }
        let Some((total, song)) = desk.whole_song(server, id) else { return waiting() };
        match measure(song, &outdated) {
            Ok(Some(loud)) => {
                let told = json!({"state": "here", "total": total, "loud": loud});
                self.kept.put(&name, "application/json", told.to_string().as_bytes());
                told
            }
            Ok(None) => waiting(),
            Err(why) => json!({"state": "none", "why": why.to_string()}),
        }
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
