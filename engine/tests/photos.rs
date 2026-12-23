//! A photo for everyone on the Artists tab: whose photo is whose, what stands in when there is none, and the small
//! copies. Against a pretend Navidrome and Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use audio_probe::looks::Looks;
use audio_probe::media::Desk;
use audio_probe::photos;
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use image::{ImageFormat, Rgb, RgbImage};
use serde_json::json;

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-photos-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const TALL: &str = "aabbccddeeff00112233";
const VERA: &str = "aabbccddeeff44556677";
const FACE: &str = "aabbccddeeff8899aabb";

/// A photo as Atlas sends one: red at the left, green in the middle, blue at the right.
fn photo(wide: u32, high: u32) -> Vec<u8> {
    let picture = RgbImage::from_fn(wide, high, |x, _| match x * 3 / wide {
        0 => Rgb([220, 20, 20]),
        1 => Rgb([20, 200, 20]),
        _ => Rgb([20, 20, 220]),
    });
    let mut made = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut made, ImageFormat::WebP).unwrap();
    made.into_inner()
}

fn nas(up: Arc<AtomicBool>) -> FakeNavidrome {
    FakeNavidrome::start(move |call: &Call| {
        let looks = json!({"artists": [
            {"id": "x", "name": "Tall Houses", "albums": ["al-1", "al-2"], "still": {"f": format!("{TALL}.webp"), "w": 1500, "h": 400, "kind": "wide"}},
            // One with a video: its still is the video's first picture, and there is a photo beside it.
            {"id": "y", "name": "Mira Vale", "albums": ["al-3"], "still": {"f": format!("{VERA}.webp"), "w": 1920, "h": 1080}, "photo": {"f": format!("{FACE}.webp"), "w": 900, "h": 900}},
            // A namesake with other albums, and a file no list of Atlas's has.
            {"id": "z", "name": "The Quiet Hours", "albums": ["al-77"], "still": {"f": format!("{VERA}.webp"), "w": 1, "h": 1}},
            {"id": "w", "name": "Ines Duarte", "albums": ["al-6"], "still": {"f": "../../lib.webp", "w": 1, "h": 1}},
        ]});
        match call.path.as_str() {
            "/atlas/api/looks" if up.load(Ordering::SeqCst) => Reply::json(&looks.to_string()),
            path if path.contains(TALL) => Reply::file(call, "image/webp", &photo(1500, 400)),
            path if path.contains(FACE) => Reply::file(call, "image/webp", &photo(900, 900)),
            path if path.contains(VERA) => Reply::file(call, "image/webp", b"RIFF....WEBPnot one"),
            path if path.ends_with("getArtists.view") || path.ends_with("getArtists") => Reply::json(
                r#"{"subsonic-response":{"status":"ok","version":"1.16.1","artists":{"index":[
                {"name":"M","artist":[{"id":"ar-2","name":"Mira Vale","albumCount":1}]},
                {"name":"T","artist":[{"id":"ar-1","name":"Tall Houses","albumCount":2},{"id":"ar-3","name":"The Quiet Hours","albumCount":3},{"id":"ar-4","name":"Tim","albumCount":1},{"id":"ar-5","name":"Ines Duarte","albumCount":1},{"id":"ar-6","name":"Nobody","albumCount":0}]}]}}}"#,
            ),
            path if path.contains("getAlbumList2") => Reply::json(
                r#"{"subsonic-response":{"status":"ok","version":"1.16.1","albumList2":{"album":[
                {"id":"al-1","name":"One","artistId":"ar-1","coverArt":"c-1","year":2001},
                {"id":"al-2","name":"Two","artistId":"ar-1","coverArt":"c-2","year":2004},
                {"id":"al-3","name":"Three","artistId":"ar-2","coverArt":"c-3","year":2020},
                {"id":"al-4","name":"Four","artistId":"ar-3","artists":[{"id":"ar-3","name":"The Quiet Hours"},{"id":"ar-4","name":"Tim"}],"coverArt":"c-4","year":2010},
                {"id":"al-5","name":"Five","artistId":"ar-3","coverArt":"c-5","year":2010},
                {"id":"al-6","name":"Six","artistId":"ar-5","coverArt":"c-6"}]}}}"#,
            ),
            _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
        }
    })
}

#[test]
fn everyone_gets_their_own_photo_or_the_cover_of_their_newest_album() {
    let up = Arc::new(AtomicBool::new(true));
    let nas = nas(up.clone());
    let (server, folder, looks) = (Server::new(&nas.base, "joey-test", "zebra-7").unwrap(), Folder::new(), Looks::default());
    looks.open(folder.0.clone());
    let mut all = photos::of_all(&server, &looks).unwrap();
    assert_eq!(
        all,
        json!({
            "ar-1": {"f": format!("{TALL}.jpg")},
            "ar-2": {"f": format!("{FACE}.jpg")},
            // Of two albums of one year, the one that was added last.
            "ar-3": {"cover": "c-4"},
            // An album by two artists is by both.
            "ar-4": {"cover": "c-4"},
            "ar-5": {"cover": "c-6"},
        })
    );
    assert_eq!(photos::files(&all), [format!("{TALL}.jpg"), format!("{FACE}.jpg")]);
    // What was picked by hand comes first.
    let picks = BTreeMap::from([
        ("ar-1".to_string(), json!({"back": "own", "own_back": {"f": "00000000000000000001.png", "w": 3, "h": 2}})),
        ("ar-2".to_string(), json!({"back": "cover", "cover": "c-3"})),
        ("ar-3".to_string(), json!({"back": "colours", "font": {"face": "Futura"}})),
    ]);
    photos::picked(&mut all, &picks);
    assert_eq!((&all["ar-1"], &all["ar-2"], &all["ar-3"]), (&json!({"f": "00000000000000000001.png", "own": true}), &json!({"cover": "c-3"}), &json!({"cover": "c-4"})));
    // Without Atlas the covers are there.
    up.store(false, Ordering::SeqCst);
    let (folder, looks) = (Folder::new(), Looks::default());
    looks.open(folder.0.clone());
    assert_eq!(photos::of_all(&server, &looks).unwrap()["ar-1"], json!({"cover": "c-2"}));
}

#[test]
fn a_small_photo_is_made_once_and_kept_with_the_large_one() {
    let nas = nas(Arc::new(AtomicBool::new(true)));
    let (server, folder, looks, desk) = (Server::new(&nas.base, "joey-test", "zebra-7").unwrap(), Folder::new(), Looks::default(), Desk::new(3));
    looks.open(folder.0.clone());
    let got = looks.answer(&server, &desk, &format!("/look/{TALL}.jpg"), None);
    assert_eq!((got.status, got.header("Content-Type")), (200, Some("image/jpeg")));
    // 1500 by 400 is cut to the middle, as wide as a card shows at the most, and not made larger.
    let small = image::load_from_memory(&got.body).unwrap().to_rgb8();
    assert_eq!(small.dimensions(), (640, 400));
    let at = |x: u32| small.get_pixel(x, 200).0;
    assert!(at(320)[1] > 180 && at(5)[0] > 180 && at(634)[2] > 180, "{:?} {:?} {:?}", at(5), at(320), at(634));
    let asked = nas.calls().len();
    assert_eq!((looks.answer(&server, &desk, &format!("/look/{TALL}.jpg"), None).body == got.body, nas.calls().len()), (true, asked));
    let mut held: Vec<String> = std::fs::read_dir(&folder.0).unwrap().flatten().map(|file| file.file_name().to_string_lossy().into_owned()).collect();
    held.sort();
    assert_eq!(held, [format!("{TALL}.jpg"), format!("{TALL}.webp")]);
    // A square one covers the card both ways.
    let square = image::load_from_memory(&photos::small(&photo(1440, 1440)).unwrap()).unwrap();
    assert_eq!((square.width(), square.height()), (720, 720));
    let wide = image::load_from_memory(&photos::small(&photo(1920, 1080)).unwrap()).unwrap();
    assert_eq!((wide.width(), wide.height()), (768, 480));
    // What is no photo is said to be none, and nothing is kept for it.
    let wrong = looks.answer(&server, &desk, &format!("/look/{VERA}.jpg"), None);
    assert!(wrong.status == 502 && !folder.0.join(format!("{VERA}.jpg")).exists(), "{}", wrong.status);
    // The list names the large photos: their small ones stay with them.
    photos::of_all(&server, &looks).unwrap();
    assert!(folder.0.join(format!("{TALL}.jpg")).exists());
}
