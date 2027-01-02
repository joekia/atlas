//! Songs kept on disk, so that they are still here after the app is closed and opened again.
//!
//! A song that has arrived whole (`media::Desk`) is written to a folder as one file: a line that says what
//! it is, then the song's file byte for byte.
//!
//! ```text
//! atlas-song 1 31000000 audio/flac
//! fLaC...
//! ```
//!
//! A song that came as a file of its own is moved here as it is, and no byte of it is read or written (`take`): `<name>.<bytes>.file`.
//! How long it has to be stands in its name.
//!
//! - A file's name is made from who is signed in, where, and the song's id, so nothing of those can be read
//!   off it: 32 hex digits and `.song`.
//! - A file is written under another name first and given its own name when all of it is there. A file
//!   whose length is not what its first line or its name says is not a kept song: it is deleted when the folder is read.
//! - The folder holds so many bytes at the most. When a new song does not fit, the ones asked for longest
//!   ago go first. That order outlives the app: it is read from each file's date, which is set whenever a
//!   song is asked for that was not the one asked for last.
//! - Only files this wrote are ever touched: `*.song`, `*.file` and `*.part`. Anything else in the folder is left.
//!
//! Nothing here asks Navidrome anything, and a failure to read or write is never a failure to play: the
//! caller fetches the song instead.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use md5::{Digest, Md5};

use crate::source::hex;

/// How a kept song's first line starts.
const MARK: &str = "atlas-song 1 ";
/// The longest a first line may be.
const LONGEST_LINE: usize = 200;

/// The name a song is kept under on disk, made from the name it has on the shelf. 32 hex digits.
pub fn key(name: &str) -> String {
    hex(&Md5::digest(name.as_bytes()))
}

/// One song on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// How long the song's file is.
    pub total: u64,
    /// What kind of file Navidrome said it is.
    pub content_type: String,
    path: PathBuf,
    /// Where in the kept file the song's own bytes start: after the first line.
    start: u64,
    /// When it was last asked for, by the folder's clock.
    asked: u64,
}

impl Stored {
    /// The song's bytes from `from`, `most` of them at the most. Fewer at the end of the file, none past it.
    /// An error when the kept file is not what it was: gone, or shorter than it should be.
    pub fn read(&self, from: u64, most: u64) -> io::Result<Vec<u8>> {
        if from >= self.total {
            return Ok(Vec::new());
        }
        let count = most.min(self.total - from);
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(self.start + from))?;
        let mut bytes = Vec::new();
        file.take(count).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != count {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the kept song is shorter than it was"));
        }
        Ok(bytes)
    }
}

/// The folder of kept songs.
pub struct Disk {
    dir: PathBuf,
    room: u64,
    songs: HashMap<String, Stored>,
    clock: u64,
    /// How many files have been written under another name: the next one's number.
    written: u64,
}

impl Disk {
    /// Reads the folder, making it when it is not there. `room` is how many bytes of songs it may hold. A
    /// folder that can't be made or read holds nothing, and writing to it fails.
    pub fn open(dir: &Path, room: u64) -> Disk {
        let mut disk = Disk { dir: dir.to_path_buf(), room, songs: HashMap::new(), clock: 0, written: 0 };
        let _ = fs::create_dir_all(dir);
        let Ok(entries) = fs::read_dir(dir) else { return disk };
        let mut found: Vec<(SystemTime, String, Stored)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            // A file that was being written when the app was closed.
            if name.ends_with(".part") {
                let _ = fs::remove_file(&path);
                continue;
            }
            let (key, read) = if let Some(key) = name.strip_suffix(".song").filter(|key| is_a_key(key)) {
                (key, read_first_line(&path).filter(|(stored, _)| !is_a_refusal(stored)))
            } else if let Some((key, total)) = name.strip_suffix(".file").and_then(|name| name.split_once('.')).filter(|(key, _)| is_a_key(key)) {
                (key, as_it_came(&path).filter(|(stored, _)| stored.total.to_string() == total))
            } else {
                continue;
            };
            match read {
                Some((stored, date)) => found.push((date, key.to_string(), stored)),
                _ => {
                    let _ = fs::remove_file(&path);
                }
            }
        }
        // The one with the oldest date was asked for longest ago.
        found.sort_by(|one, other| (one.0, &one.1).cmp(&(other.0, &other.1)));
        for (_, key, mut stored) in found {
            disk.clock += 1;
            stored.asked = disk.clock;
            disk.put(key, stored);
        }
        disk.make_room();
        disk
    }

    /// A song has one file: the one it had before goes.
    fn put(&mut self, key: String, stored: Stored) {
        let path = stored.path.clone();
        if let Some(old) = self.songs.insert(key, stored).filter(|old| old.path != path) {
            let _ = fs::remove_file(old.path);
        }
    }

    /// The folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// How many songs are kept, and how many bytes they take.
    pub fn used(&self) -> (usize, u64) {
        (self.songs.len(), self.songs.values().map(size).sum())
    }

    /// What is kept, each by the name it has here.
    pub fn keys(&self) -> Vec<String> {
        self.songs.keys().cloned().collect()
    }

    /// True when a song is kept.
    pub fn has(&self, key: &str) -> bool {
        self.songs.contains_key(key)
    }

    /// How long a kept song's file is. Looking does not count as asking for it.
    pub fn total(&self, key: &str) -> Option<u64> {
        self.songs.get(key).map(|stored| stored.total)
    }

    /// A kept song, to look at without asking for it: the order in which songs go stays as it is.
    pub fn peek(&self, key: &str) -> Option<&Stored> {
        self.songs.get(key)
    }

    /// A kept song, to read from. Asking counts: this one is now the one asked for last.
    pub fn get(&mut self, key: &str) -> Option<Stored> {
        self.clock += 1;
        let now = self.clock;
        let stored = self.songs.get_mut(key)?;
        let was_last = stored.asked + 1 == now;
        stored.asked = now;
        // The file's date says when it was last asked for, to whoever reads the folder next time. A song
        // that is asked for part after part is dated once, not for every part.
        if !was_last && let Ok(file) = File::options().write(true).open(&stored.path) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(stored.clone())
    }

    /// Writes a song under a name of its own for now, in `dir`. Nothing is kept until `adopt` is told of
    /// it. This takes as long as the disk takes, and needs nothing of the folder's that another may be
    /// using meanwhile: `number` only has to differ from one such file to the next.
    pub fn write(dir: &Path, number: u64, content_type: &str, song: &[u8]) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let path = dir.join(format!("{}-{number}.part", std::process::id()));
        let written = (|| {
            let mut file = File::create(&path)?;
            file.write_all(first_line(song.len() as u64, content_type).as_bytes())?;
            file.write_all(song)?;
            file.sync_all()
        })();
        if let Err(why) = written {
            let _ = fs::remove_file(&path);
            return Err(why);
        }
        Ok(path)
    }

    /// A number for the next file `write` makes.
    pub fn next_number(&mut self) -> u64 {
        self.written += 1;
        self.written
    }

    /// Keeps a song that `write` wrote: gives the file its own name and makes room for it, the songs asked
    /// for longest ago going first. Hands back true when it is kept. A song that is bigger than all the
    /// room is not kept, and its file is deleted.
    pub fn adopt(&mut self, key: &str, written: &Path) -> io::Result<bool> {
        let read = read_first_line(written);
        let Some((mut stored, _)) = read.filter(|_| is_a_key(key)) else {
            let _ = fs::remove_file(written);
            return Err(io::Error::new(io::ErrorKind::InvalidData, "that is not a song that was written whole"));
        };
        if size(&stored) > self.room {
            let _ = fs::remove_file(written);
            return Ok(false);
        }
        let path = self.dir.join(format!("{key}.song"));
        if let Err(why) = fs::rename(written, &path) {
            let _ = fs::remove_file(written);
            return Err(why);
        }
        self.clock += 1;
        stored.path = path;
        stored.asked = self.clock;
        self.put(key.to_string(), stored);
        // The new one was asked for last, so it is never the one that goes.
        self.make_room();
        Ok(true)
    }

    /// Keeps a file as it is, by moving it here from a place on the same disk. However long it is, that takes no time.
    pub fn take(&mut self, key: &str, file: &Path) -> io::Result<()> {
        let (mut stored, _) = as_it_came(file).filter(|_| is_a_key(key)).ok_or(io::ErrorKind::InvalidData)?;
        stored.path = self.dir.join(format!("{key}.{}.file", stored.total));
        fs::rename(file, &stored.path)?;
        self.clock += 1;
        stored.asked = self.clock;
        self.put(key.to_string(), stored);
        self.make_room();
        Ok(())
    }

    /// Deletes one kept song.
    pub fn remove(&mut self, key: &str) {
        if let Some(stored) = self.songs.remove(key) {
            let _ = fs::remove_file(&stored.path);
        }
    }

    /// Deletes songs until what is left fits in the room: the one asked for longest ago first.
    fn make_room(&mut self) {
        while self.used().1 > self.room {
            let oldest = self.songs.iter().min_by_key(|(_, stored)| stored.asked).map(|(key, _)| key.clone());
            let Some(oldest) = oldest else { return };
            self.remove(&oldest);
        }
    }
}

/// How many bytes a kept song takes on disk: its first line and the song.
fn size(stored: &Stored) -> u64 {
    stored.start + stored.total
}

/// True for a name this gives a kept song: 32 hex digits, small letters.
fn is_a_key(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The first line of a kept song. The kind of file is cut to what a line can hold, and to one line.
fn first_line(total: u64, content_type: &str) -> String {
    let kind: String = content_type.chars().filter(|mark| !mark.is_control()).take(100).collect();
    let kind = kind.trim();
    format!("{MARK}{total} {}\n", if kind.is_empty() { "application/octet-stream" } else { kind })
}

/// What Navidrome said when it could not make a song, kept as if it were the song (until Jan 1, 2027).
fn is_a_refusal(stored: &Stored) -> bool {
    stored.total < 1_000 && stored.read(0, stored.total).is_ok_and(|bytes| bytes.starts_with(br#"{"subsonic-response""#))
}

/// A song's file as it came, when it begins like one: what stands in front of a server answers with a page of words, whatever it
/// was asked for.
fn as_it_came(path: &Path) -> Option<(Stored, SystemTime)> {
    let mut file = File::open(path).ok()?;
    let (about, mut start) = (file.metadata().ok()?, [0; 12]);
    file.read_exact(&mut start).ok()?;
    let content_type = match &start {
        [b'O', b'g', b'g', b'S', ..] => "audio/ogg",
        [b'f', b'L', b'a', b'C', ..] => "audio/flac",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "audio/mp4",
        // An MP3 begins with its tags, or with the eleven bits of a frame.
        [b'I', b'D', b'3', ..] => "audio/mpeg",
        [0xFF, next, ..] if *next >= 0xE0 => "audio/mpeg",
        _ => return None,
    };
    let stored = Stored { total: about.len(), content_type: content_type.to_string(), path: path.to_path_buf(), start: 0, asked: 0 };
    Some((stored, about.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

/// Reads a kept song's first line and checks the file is as long as the line says. None when it is not a
/// kept song, or not a whole one.
fn read_first_line(path: &Path) -> Option<(Stored, SystemTime)> {
    let file = File::open(path).ok()?;
    let about = file.metadata().ok()?;
    let mut line = Vec::new();
    BufReader::new(file).take(LONGEST_LINE as u64).read_until(b'\n', &mut line).ok()?;
    let text = std::str::from_utf8(&line).ok()?.strip_suffix('\n')?;
    let (total, kind) = text.strip_prefix(MARK)?.split_once(' ')?;
    if total.is_empty() || !total.bytes().all(|byte| byte.is_ascii_digit()) || kind.is_empty() {
        return None;
    }
    let total: u64 = total.parse().ok()?;
    let start = line.len() as u64;
    if about.len() != start.checked_add(total)? {
        return None;
    }
    let stored = Stored { total, content_type: kind.to_string(), path: path.to_path_buf(), start, asked: 0 };
    Some((stored, about.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}
