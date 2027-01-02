//! Songs kept on disk: written whole, read back in parts, still there when the folder is read again.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use audio_probe::kept::{Disk, key};
use common::noise;

/// A folder of its own for one test, deleted when the test is done.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-kept-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&path);
        Folder(path)
    }

    /// The names of the files in it, in order.
    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Keeps a song the way the desk does: written first, then adopted.
fn keep(disk: &mut Disk, name: &str, kind: &str, song: &[u8]) -> bool {
    let number = disk.next_number();
    let written = Disk::write(disk.dir(), number, kind, song).unwrap();
    disk.adopt(&key(name), &written).unwrap()
}

/// How long a kept song's first line is.
fn line_len(total: usize, kind: &str) -> u64 {
    format!("atlas-song 1 {total} {kind}\n").len() as u64
}

fn file_of(folder: &Folder, name: &str) -> PathBuf {
    folder.0.join(format!("{}.song", key(name)))
}

#[test]
fn a_song_is_kept_as_one_file_and_read_back_in_parts() {
    let folder = Folder::new();
    let song = noise(50_000, 91);
    let mut disk = Disk::open(&folder.0, 1_000_000);
    assert_eq!((disk.used(), disk.has(&key("one")), disk.get(&key("one"))), ((0, 0), false, None));
    assert!(keep(&mut disk, "one", "audio/flac", &song));

    // One file, named by 32 hex digits that say nothing of the song: a first line, then the song's bytes.
    let name = key("one");
    assert!(name.len() == 32 && name.bytes().all(|byte| byte.is_ascii_hexdigit()) && !name.contains("one"));
    assert_ne!(key("one"), key("two"));
    assert_eq!(folder.files(), [format!("{name}.song")]);
    let on_disk = fs::read(file_of(&folder, "one")).unwrap();
    assert_eq!(on_disk, [&b"atlas-song 1 50000 audio/flac\n"[..], &song].concat());
    assert_eq!(disk.used(), (1, 50_000 + line_len(50_000, "audio/flac")));

    let stored = disk.get(&name).unwrap();
    assert_eq!((stored.total, stored.content_type.as_str()), (50_000, "audio/flac"));
    assert_eq!(stored.read(0, 100).unwrap(), &song[..100]);
    assert_eq!(stored.read(0, u64::MAX).unwrap(), song);
    assert_eq!(stored.read(49_990, 100).unwrap(), &song[49_990..], "fewer at the end");
    assert_eq!(stored.read(12_345, 1).unwrap(), &song[12_345..12_346]);
    assert!(stored.read(100, 0).unwrap().is_empty());
    for past in [50_000, 50_001, u64::MAX] {
        assert!(stored.read(past, 10).unwrap().is_empty(), "{past}");
    }

    // A kind of file that would not fit on one line is cut to what does, and none is said as "not known".
    assert!(keep(&mut disk, "odd", "audio/x-flac;\nsecond: line", &song[..10]));
    assert_eq!(disk.get(&key("odd")).unwrap().content_type, "audio/x-flac;second: line");
    assert!(keep(&mut disk, "none", " \n ", &[]));
    let none = disk.get(&key("none")).unwrap();
    assert_eq!((none.total, none.content_type.as_str(), none.read(0, 10).unwrap().len()), (0, "application/octet-stream", 0));
    assert!(keep(&mut disk, "long", &"x".repeat(500), &song[..10]));
    assert_eq!(disk.get(&key("long")).unwrap().content_type, "x".repeat(100));
}

#[test]
fn kept_songs_are_still_there_when_the_folder_is_read_again() {
    let folder = Folder::new();
    let (one, two) = (noise(30_000, 92), noise(20_000, 93));
    {
        let mut disk = Disk::open(&folder.0, 1_000_000);
        assert!(keep(&mut disk, "one", "audio/flac", &one));
        assert!(keep(&mut disk, "two", "audio/mpeg", &two));
    }
    // What is not a whole kept song is cleared out, and what this did not write is left alone.
    fs::write(folder.0.join("123-9.part"), b"half a song").unwrap();
    fs::write(folder.0.join(format!("{}.song", key("cut"))), b"atlas-song 1 500 audio/flac\nonly this much").unwrap();
    fs::write(folder.0.join(format!("{}.song", key("long"))), b"atlas-song 1 3 audio/flac\nfour").unwrap();
    fs::write(folder.0.join(format!("{}.song", key("other"))), b"something else entirely").unwrap();
    fs::write(folder.0.join(format!("{}.song", key("no-kind"))), b"atlas-song 1 3 \nabc").unwrap();
    fs::write(folder.0.join(format!("{}.song", key("no-count"))), b"atlas-song 1  audio/flac\nabc").unwrap();
    fs::write(folder.0.join(format!("{}.song", key("signed"))), b"atlas-song 1 +3 audio/flac\nabc").unwrap();
    fs::write(folder.0.join(format!("{}.song", key("newer"))), b"atlas-song 2 3 audio/flac\nabc").unwrap();
    fs::write(folder.0.join("notes.txt"), b"mine").unwrap();
    fs::write(folder.0.join("Not-A-Key.song"), b"mine too").unwrap();
    fs::create_dir(folder.0.join("a folder")).unwrap();

    let mut disk = Disk::open(&folder.0, 1_000_000);
    assert_eq!(disk.used().0, 2);
    assert_eq!(disk.get(&key("one")).unwrap().read(0, u64::MAX).unwrap(), one);
    let two_again = disk.get(&key("two")).unwrap();
    assert_eq!((two_again.content_type.as_str(), two_again.read(0, u64::MAX).unwrap()), ("audio/mpeg", two));
    let mut left = vec!["Not-A-Key.song".to_string(), "a folder".to_string(), "notes.txt".to_string(), format!("{}.song", key("one")), format!("{}.song", key("two"))];
    left.sort();
    assert_eq!(folder.files(), left);
}

#[test]
fn the_song_asked_for_longest_ago_makes_room_and_that_order_outlives_the_app() {
    let folder = Folder::new();
    let song = |seed| noise(1000, seed);
    let each = 1000 + line_len(1000, "audio/flac");
    // Room for three, to the byte.
    let mut disk = Disk::open(&folder.0, 3 * each);
    for name in ["a", "b", "c"] {
        assert!(keep(&mut disk, name, "audio/flac", &song(1)));
        // Dates on disk are only so fine.
        thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(disk.used(), (3, 3 * each), "three fit to the byte");
    // "a" is asked for, so "b" is now the one asked for longest ago. A fourth song takes its place.
    disk.get(&key("a")).unwrap();
    assert!(keep(&mut disk, "d", "audio/flac", &song(2)));
    assert_eq!((disk.has(&key("a")), disk.has(&key("b")), disk.has(&key("c")), disk.has(&key("d"))), (true, false, true, true));
    assert!(!file_of(&folder, "b").exists() && file_of(&folder, "a").exists());

    // The app is closed and opened. The order is as it was: "c" goes next, then "a".
    thread::sleep(Duration::from_millis(15));
    let mut disk = Disk::open(&folder.0, 3 * each);
    assert!(keep(&mut disk, "e", "audio/flac", &song(3)));
    assert_eq!((disk.has(&key("a")), disk.has(&key("c")), disk.has(&key("d")), disk.has(&key("e"))), (true, false, true, true));
    // Asking for one after opening sets its date, once, so the next opening knows.
    thread::sleep(Duration::from_millis(15));
    disk.get(&key("a")).unwrap();
    thread::sleep(Duration::from_millis(15));
    let mut disk = Disk::open(&folder.0, 3 * each);
    assert!(keep(&mut disk, "f", "audio/flac", &song(4)));
    assert_eq!((disk.has(&key("a")), disk.has(&key("d")), disk.has(&key("e")), disk.has(&key("f"))), (true, false, true, true));

    // Opened with less room than is taken: the oldest go until the rest fits.
    let disk = Disk::open(&folder.0, each + 5);
    assert_eq!(disk.used(), (1, each));
    assert!(disk.has(&key("f")));
    assert_eq!(folder.files(), [format!("{}.song", key("f"))]);
}

#[test]
fn a_song_bigger_than_all_the_room_is_not_kept_and_keeping_one_again_takes_its_place() {
    let folder = Folder::new();
    let room = 2000 + line_len(2000, "audio/flac");
    let mut disk = Disk::open(&folder.0, room);
    assert!(keep(&mut disk, "small", "audio/flac", &noise(500, 94)));
    // One byte too many: not kept, nothing of it left behind, and what was kept stays.
    assert!(!keep(&mut disk, "big", "audio/flac", &noise(2001, 95)));
    assert_eq!(folder.files(), [format!("{}.song", key("small"))]);
    // One that fills the room to the byte is kept, and the other goes.
    let fits = noise(2000, 96);
    assert!(keep(&mut disk, "fits", "audio/flac", &fits));
    assert_eq!((disk.used(), disk.has(&key("small"))), ((1, room), false));
    // The same song kept again, with other bytes: the new ones are the ones kept, once.
    let again = noise(1500, 97);
    assert!(keep(&mut disk, "fits", "audio/flac", &again));
    assert_eq!(disk.used(), (1, 1500 + line_len(1500, "audio/flac")));
    assert_eq!(disk.get(&key("fits")).unwrap().read(0, u64::MAX).unwrap(), again);
    assert_eq!(folder.files(), [format!("{}.song", key("fits"))]);
}

#[test]
fn a_song_is_deleted_and_nothing_else_is() {
    let folder = Folder::new();
    let mut disk = Disk::open(&folder.0, 1_000_000);
    for name in ["a", "b", "c"] {
        assert!(keep(&mut disk, name, "audio/flac", &noise(100, 98)));
    }
    fs::write(folder.0.join("notes.txt"), b"mine").unwrap();
    disk.remove(&key("b"));
    disk.remove(&key("b"));
    disk.remove(&key("never kept"));
    assert_eq!((disk.used().0, disk.has(&key("b")), file_of(&folder, "b").exists()), (2, false, false));
    assert_eq!(folder.files().len(), 3, "a, c and the notes");
    assert_eq!(Disk::open(&folder.0, 1_000_000).used().0, 2);
}

#[test]
fn a_kept_file_that_is_not_what_it_was_is_an_error_to_read_and_never_a_wrong_song() {
    let folder = Folder::new();
    let song = noise(10_000, 99);
    let mut disk = Disk::open(&folder.0, 1_000_000);
    assert!(keep(&mut disk, "one", "audio/flac", &song));
    let stored = disk.get(&key("one")).unwrap();
    // Cut short behind the app's back.
    let path = file_of(&folder, "one");
    let whole = fs::read(&path).unwrap();
    fs::write(&path, &whole[..whole.len() - 100]).unwrap();
    assert_eq!(stored.read(0, 500).unwrap(), &song[..500], "what is still there reads");
    assert!(stored.read(9_800, 500).is_err());
    // Gone.
    fs::remove_file(&path).unwrap();
    assert!(stored.read(0, 10).is_err());
}

#[test]
fn a_folder_that_cant_be_used_keeps_nothing_and_breaks_nothing() {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    // A file where the folder should be.
    let blocked: &Path = &folder.0.join("in-the-way");
    fs::write(blocked, b"a file").unwrap();
    let mut disk = Disk::open(blocked, 1_000_000);
    assert_eq!(disk.used(), (0, 0));
    let number = disk.next_number();
    assert!(Disk::write(disk.dir(), number, "audio/flac", b"abc").is_err());
    assert_eq!(disk.get(&key("one")), None);
    disk.remove(&key("one"));
    assert_eq!(fs::read(blocked).unwrap(), b"a file");

    // A file that was never written, and a name that is not one this gives, are not adopted.
    let mut disk = Disk::open(&folder.0.join("songs"), 1_000_000);
    assert!(disk.adopt(&key("one"), &folder.0.join("songs").join("nothing.part")).is_err());
    let number = disk.next_number();
    let written = Disk::write(disk.dir(), number, "audio/flac", b"abc").unwrap();
    assert!(disk.adopt("../../somewhere-else", &written).is_err());
    assert!(!written.exists(), "and the file is not left lying about");
    assert_eq!(disk.used(), (0, 0));
    // Two files written at once have names of their own.
    let (first, second) = (disk.next_number(), disk.next_number());
    let (one, two) = (Disk::write(disk.dir(), first, "a/b", b"1").unwrap(), Disk::write(disk.dir(), second, "a/b", b"2").unwrap());
    assert_ne!(one, two);
}

/// A song that came as a file of its own is moved: nothing of it is written a second time.
#[test]
fn a_song_s_own_file_is_moved_here_as_it_is() {
    let (folder, from) = (Folder::new(), Folder::new());
    fs::create_dir_all(&from.0).unwrap();
    let put = |name: &str, bytes: &[u8]| { let path = from.0.join(name); fs::write(&path, bytes).unwrap(); path };
    let song = [&b"fLaC"[..], &noise(5000, 3)].concat();
    let mut disk = Disk::open(&folder.0, 1_000_000);
    keep(&mut disk, "one", "audio/ogg", b"what was here of it before");
    disk.take(&key("one"), &put("came", &song)).unwrap();
    assert_eq!((folder.files(), from.files()), (vec![format!("{}.5004.file", key("one"))], vec![]));
    for (name, start, kind) in [("opus", &b"OggS"[..], "audio/ogg"), ("m4a", b"\0\0\0\x20ftypM4A ", "audio/mp4"), ("tags", b"ID3\x04", "audio/mpeg"), ("mp3", b"\xff\xfb\x90\0", "audio/mpeg")] {
        disk.take(&key(name), &put(name, &[start, &noise(100, 4)].concat())).unwrap();
        assert_eq!(disk.get(&key(name)).unwrap().content_type, kind);
    }
    // A page of words is none, whatever it was asked for.
    assert!(disk.take(&key("words"), &put("words", b"<html>Who are you?</html>")).is_err() && from.files() == ["words"]);

    // The next time, one that is not as long as its name says goes.
    fs::write(folder.0.join(format!("{}.5004.file", key("cut"))), &song[..3000]).unwrap();
    let mut disk = Disk::open(&folder.0, 1_000_000);
    assert_eq!((disk.used().0, disk.has(&key("cut"))), (5, false));
    let one = disk.get(&key("one")).unwrap();
    assert_eq!((one.total, one.content_type.as_str(), one.read(0, 1 << 20).unwrap() == song, one.read(4, 10).unwrap() == song[4..14]), (5004, "audio/flac", true, true));
    disk.remove(&key("one"));
    assert_eq!(folder.files().len(), 4);
}
