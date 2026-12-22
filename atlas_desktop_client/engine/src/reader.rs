//! A song read from the store, for a decoder (Phase 2, step 2).
//!
//! The app's song store (`media::Desk`) fetches a song ahead of whoever plays it, keeps it in memory, and
//! then on disk. Until now only a page's player read from it, in answers to `media:` addresses. This is the
//! engine's way in: the same song from the same store, as a plain `Read` and `Seek`, so that nothing is
//! fetched a second time.
//!
//! - It reads forward, and it can jump. A jump to a place that has not arrived makes the store fetch from
//!   there, as it does for a player.
//! - **A part that has not come is waited for,** however long the line is down. A player is told "504" after
//!   the store's wait and gives the song up. A decoder that is told of a failure has lost the song, so the
//!   reader asks again in place of that, until the part comes or it is told to stop.
//! - **It is stopped from outside,** by a flag (`stop`). Without that, a reader of a song nobody wants any
//!   more would wait for ever, and each of its askings would make that song the one asked for last again.
//!   The flag is looked at before each asking, and ten times a second while the store keeps the reader
//!   waiting for a part, so a reader stops within a moment.
//! - A song that can't be had fails with the store's sentence: no such song, a file that changed on the
//!   server part way.
//!
//! `Follower` is the other way to read a song: beside whoever plays it, without asking for anything.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::media::{Desk, Taken};
use crate::subsonic::Server;

/// What a read says when the reader was told to stop.
pub const STOPPED: &str = "The reading was stopped.";

/// One song, read from the store.
pub struct SongReader {
    desk: Arc<Desk>,
    server: Arc<Server>,
    id: String,
    /// The next byte to hand over, counted from the song's first.
    at: u64,
    /// How long the song's file is, once the store has said.
    total: Option<u64>,
    /// The part taken from the store last, and where in the song it starts.
    have: Vec<u8>,
    have_from: u64,
    stop: Arc<AtomicBool>,
}

impl SongReader {
    pub(crate) fn new(desk: Arc<Desk>, server: Arc<Server>, id: &str, stop: Arc<AtomicBool>) -> SongReader {
        SongReader { desk, server, id: id.to_string(), at: 0, total: None, have: Vec::new(), have_from: 0, stop }
    }

    /// How long the song's file is, in bytes. The store is asked for the song's start when it has not said
    /// yet. None when Navidrome does not say how long the file is.
    pub fn length(&mut self) -> io::Result<Option<u64>> {
        if self.total.is_none() {
            self.take(0)?;
        }
        Ok(self.total)
    }

    /// Takes the part that starts at `from` from the store, waiting for it for as long as it takes. False
    /// when the song has no byte there.
    fn take(&mut self, from: u64) -> io::Result<bool> {
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err(io::Error::other(STOPPED));
            }
            match self.desk.take(&self.server, &self.id, from, &self.stop) {
                Taken::Part { bytes, total } => {
                    self.total = total.or(self.total);
                    let any = !bytes.is_empty();
                    (self.have, self.have_from) = (bytes, from);
                    return Ok(any);
                }
                Taken::End(total) => {
                    self.total = total.or(self.total);
                    return Ok(false);
                }
                // The store has waited as long as it waits for a player. It is still fetching.
                Taken::NotYet => continue,
                Taken::Failed(why) => return Err(io::Error::other(why)),
            }
        }
    }

    /// The bytes that are in hand from the place the reader is at. Empty when that place is not in hand.
    fn in_hand(&self) -> &[u8] {
        let Some(skip) = self.at.checked_sub(self.have_from).and_then(|skip| usize::try_from(skip).ok()) else { return &[] };
        self.have.get(skip..).unwrap_or_default()
    }
}

impl Read for SongReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if self.in_hand().is_empty() {
            let at_the_end = self.total.is_some_and(|total| self.at >= total);
            if at_the_end || !self.take(self.at)? {
                return Ok(0);
            }
        }
        let ready = self.in_hand();
        let count = ready.len().min(out.len());
        out[..count].copy_from_slice(&ready[..count]);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for SongReader {
    /// Moves to another place in the song. Nothing is fetched until the next read, but for a place counted
    /// from the end, which needs the file's length.
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let place = match to {
            SeekFrom::Start(place) => Some(place),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
            SeekFrom::End(by) => match self.length()? {
                Some(total) => total.checked_add_signed(by),
                None => return Err(io::Error::other("Navidrome does not say how long the song's file is, so a place can't be counted from its end.")),
            },
        };
        self.at = place.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "That place is before the song's first byte, or too far on to count."))?;
        Ok(self.at)
    }
}

/// The most a follower takes at a time: 256 KB.
const STRIDE: u64 = 256 * 1024;
/// How often a follower that has caught up looks for more.
const LOOK: Duration = Duration::from_millis(50);

/// A song read beside whoever plays it. It reads what is here and waits for the rest to arrive. It never asks
/// for a part, so what is fetched, and in which order, is the player's doing alone.
pub struct Follower {
    desk: Arc<Desk>,
    /// The song, by its name in the store.
    name: String,
    /// How long its file is. A file that is another length by now is another file.
    total: u64,
    at: u64,
    have: Vec<u8>,
    have_from: u64,
    /// Asked before each look into the store, with whether the follower is waiting for bytes to arrive.
    stop: Box<dyn Fn(bool) -> bool + Send>,
    lost: Arc<AtomicBool>,
}

impl Follower {
    pub(crate) fn new(desk: Arc<Desk>, name: String, total: u64, stop: Box<dyn Fn(bool) -> bool + Send>) -> Follower {
        Follower { desk, name, total, at: 0, have: Vec::new(), have_from: 0, stop, lost: Arc::default() }
    }

    /// Becomes true when the song could not be read on: it was put away or changed, or the follower was
    /// stopped. A decoder's own error does not always say that it was the reading that failed.
    pub fn lost(&self) -> Arc<AtomicBool> {
        self.lost.clone()
    }

    fn in_hand(&self) -> &[u8] {
        let Some(skip) = self.at.checked_sub(self.have_from).and_then(|skip| usize::try_from(skip).ok()) else { return &[] };
        self.have.get(skip..).unwrap_or_default()
    }

    /// Takes the bytes at the place the follower is at, once they are here.
    fn take(&mut self) -> io::Result<()> {
        let mut waiting = false;
        loop {
            if (self.stop)(waiting) {
                return Err(io::Error::other(STOPPED));
            }
            match self.desk.peek(&self.name, self.at, STRIDE) {
                Some((total, bytes)) if total == self.total => {
                    if !bytes.is_empty() {
                        (self.have, self.have_from) = (bytes, self.at);
                        return Ok(());
                    }
                }
                Some(_) => return Err(io::Error::other("The song's file changed on the server.")),
                None => return Err(io::Error::other("The song was put away.")),
            }
            waiting = true;
            thread::sleep(LOOK);
        }
    }
}

impl Read for Follower {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.at >= self.total {
            return Ok(0);
        }
        if self.in_hand().is_empty() {
            self.take().inspect_err(|_| self.lost.store(true, Ordering::SeqCst))?;
        }
        let ready = self.in_hand();
        let count = ready.len().min(out.len());
        out[..count].copy_from_slice(&ready[..count]);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for Follower {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let place = match to {
            SeekFrom::Start(place) => Some(place),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
            SeekFrom::End(by) => self.total.checked_add_signed(by),
        };
        self.at = place.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "That place is before the song's first byte, or too far on to count."))?;
        Ok(self.at)
    }
}
