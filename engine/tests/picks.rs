//! What is picked for an artist's page: kept, checked, put over what Atlas found, and put back.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use std::path::PathBuf;

use audio_probe::picks::{self, Picks};
use serde_json::{Value, json};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nthe rest";
const JPG: &[u8] = b"\xff\xd8\xff\xe0the rest";
const FONT: &[u8] = b"OTTOthe rest";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("atlas-picks-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }

    fn open(&self) -> Picks {
        let picks = Picks::default();
        picks.open(self.0.clone());
        picks
    }

    fn has(&self, file: &Value) -> bool {
        self.0.join(file.as_str().unwrap()).is_file()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn a_look() -> Value {
    json!({"video": {"f": "00112233445566778899.mp4", "w": 1920, "h": 1080}, "still": {"f": "aabbccddeeff00112233.webp", "w": 1920, "h": 1080, "kind": "wide"}, "logo": {"f": "aabbccddeeff44556677.webp", "w": 700, "h": 200}})
}

#[test]
fn a_pick_is_kept_for_its_artist_and_put_back() {
    let folder = Folder::new("kept");
    let picks = folder.open();
    // The folder is not there yet the first time.
    assert_eq!(picks.of("ar-1").unwrap(), json!({}));
    let pick = json!({"font": {"face": "Bodoni 72"}, "caps": true, "logo": "letters", "back": "cover", "cover": "al-1_66f1"});
    picks.set("ar-1", &pick).unwrap();
    picks.set("ar-2", &json!({"back": "colours", "font": null})).unwrap();
    // The app is closed and opened again.
    let picks = folder.open();
    assert_eq!(picks.of("ar-1").unwrap(), pick);
    assert_eq!(picks.of("ar-2").unwrap(), json!({"back": "colours"}), "what is null was not picked");
    picks.set("ar-1", &json!({})).unwrap();
    assert_eq!((picks.of("ar-1").unwrap(), picks.of("ar-2").unwrap()), (json!({}), json!({"back": "colours"})));
}

#[test]
fn only_what_is_known_and_what_is_here_is_kept() {
    let folder = Folder::new("checked");
    let picks = folder.open();
    let logo = picks.keep(false, "logo.png", PNG).unwrap()["f"].clone();
    for (pick, why) in [
        (json!({"font": {"face": "Didot\"; color: red"}}), "a face goes into the page's styles"),
        (json!({"font": {"face": ""}}), "a face has a name"),
        (json!({"font": {"f": "00112233445566778899.ttf"}}), "a font that was never added"),
        (json!({"logo": "theirs"}), "a word that is not known"),
        (json!({"logo": "own"}), "a logo of his that is not named"),
        (json!({"back": "cover"}), "no cover"),
        (json!({"own_back": {"f": "../../picks.json", "w": 1, "h": 1}}), "a file outside the folder"),
        (json!({"own_back": {"f": "00112233445566778899.jpg", "w": 1, "h": 1}}), "a picture that is not here"),
        (json!({"own_logo": {"f": logo, "w": 0, "h": 1}}), "a picture with no width"),
        (json!({"colour": "red"}), "something else"),
    ] {
        assert!(picks.set("ar-1", &pick).is_err(), "{why}");
    }
    assert_eq!(picks.of("ar-1").unwrap(), json!({}));
    let good = json!({"logo": "own", "own_logo": {"f": logo, "w": 600, "h": 200, "white": true}});
    picks.set("ar-1", &good).unwrap();
    assert_eq!(picks.of("ar-1").unwrap(), good);
}

#[test]
fn files_are_known_by_what_is_in_them() {
    let folder = Folder::new("files");
    let picks = folder.open();
    let font = picks.keep(true, "Tall%20Houses.otf", FONT).unwrap();
    assert_eq!(font["name"], "Tall Houses");
    assert!(font["f"].as_str().unwrap().ends_with(".otf") && folder.has(&font["f"]));
    // The same one again, under another name, is the same one.
    assert_eq!(picks.keep(true, "copy.otf", FONT).unwrap(), font);
    assert_eq!(picks.fonts().unwrap(), json!([font]));
    assert_eq!(picks.bytes(font["f"].as_str().unwrap()).unwrap(), FONT);
    assert!(picks.keep(true, "font.ttf", PNG).unwrap_err().contains("not a font"));
    assert!(picks.keep(true, "Several.ttc", b"ttcf and more").unwrap_err().contains("several fonts"));
    assert!(picks.keep(false, "photo.jpg", b"<svg/>").unwrap_err().contains("not a picture"));
    assert!(picks.keep(false, "photo.jpg", &[]).is_err());
    assert!(picks.keep(false, "photo.jpg", &[JPG, &vec![0; 17 * 1024 * 1024]].concat()).unwrap_err().contains("too large"));
    assert!(picks.bytes("picks.json").is_err() && picks.bytes("../picks.json").is_err());

    let photo = picks.keep(false, "photo.png", JPG).unwrap()["f"].as_str().unwrap().to_string();
    let answer = picks.answer(&format!("/pick/{photo}"));
    assert_eq!((answer.status, answer.header("Content-Type"), answer.body.as_slice()), (200, Some("image/jpeg"), JPG));
    assert!(picks::is_pick("/pick/x") && !picks::is_pick("/look/x"));
    for path in ["/pick/picks.json", "/pick/../picks.json", "/pick/", "/pick/00112233445566778899.png"] {
        assert_eq!(picks.answer(path).status, 404, "{path}");
    }
}

#[test]
fn a_font_that_is_taken_off_the_list_is_gone_for_every_artist() {
    let folder = Folder::new("fonts");
    let picks = folder.open();
    let font = picks.keep(true, "A.otf", FONT).unwrap()["f"].clone();
    picks.set("ar-1", &json!({"font": {"f": font}, "caps": true, "back": "colours"})).unwrap();
    picks.set("ar-2", &json!({"font": {"f": font}})).unwrap();
    picks.drop_font(font.as_str().unwrap()).unwrap();
    assert_eq!((picks.of("ar-1").unwrap(), picks.of("ar-2").unwrap(), picks.fonts().unwrap()), (json!({"back": "colours"}), json!({}), json!([])));
    assert!(!folder.has(&font));
    // Nothing but a font on the list is deleted.
    picks.drop_font("picks.json").unwrap();
    assert!(folder.0.join("picks.json").is_file());
}

#[test]
fn pictures_nobody_has_any_more_go_when_the_app_opens() {
    let folder = Folder::new("tidy");
    let picks = folder.open();
    let (logo, photo) = (picks.keep(false, "", PNG).unwrap()["f"].clone(), picks.keep(false, "", JPG).unwrap()["f"].clone());
    let font = picks.keep(true, "", FONT).unwrap();
    assert_eq!(font["name"], "Your font");
    picks.set("ar-1", &json!({"own_logo": {"f": logo, "w": 6, "h": 2}, "logo": "letters"})).unwrap();
    // While the app is open a picture may be on its way to a pick.
    assert!(folder.has(&photo));
    let picks = folder.open();
    assert!(folder.has(&logo) && folder.has(&font["f"]) && !folder.has(&photo), "a logo that is kept for later stays, and so do fonts");
    // A list that can't be read: nothing is written over it, and no file goes.
    std::fs::write(folder.0.join("picks.json"), b"{\"artists\": ").unwrap();
    assert!(picks.of("ar-1").unwrap_err().contains("damaged") && picks.set("ar-1", &json!({})).is_err() && picks.keep(true, "B", b"OTTOanother").is_err());
    folder.open();
    assert!(folder.has(&logo) && std::fs::read(folder.0.join("picks.json")).unwrap() == b"{\"artists\": ");
}

#[test]
fn a_pick_goes_over_what_atlas_found() {
    let look = a_look();
    // Nothing picked: as Atlas has it. Nothing found either: nothing.
    let plain = picks::dress(&look, &json!({}));
    assert_eq!((&plain["video"], &plain["still"], &plain["logo"], &plain["font"], &plain["light"]), (&look["video"], &look["still"], &look["logo"], &json!(null), &json!(null)));
    assert_eq!(plain["theirs"], json!({"video": true, "still": true, "logo": true}));
    let none = picks::dress(&json!(null), &json!({}));
    assert_eq!((&none["video"], &none["still"], &none["logo"], &none["theirs"]), (&json!(null), &json!(null), &json!(null), &json!({"video": false, "still": false, "logo": false})));

    let photo = picks::dress(&look, &json!({"back": "photo", "logo": "letters", "font": {"face": "Didot"}, "caps": false}));
    assert_eq!((&photo["video"], &photo["still"], &photo["logo"], &photo["font"]["face"], &photo["caps"]), (&json!(null), &look["still"], &json!(null), &json!("Didot"), &json!(false)));
    assert_eq!(photo["theirs"]["video"], true, "the menu can still offer the video");

    let colours = picks::dress(&look, &json!({"back": "colours"}));
    assert_eq!((&colours["video"], &colours["still"], &colours["logo"]), (&json!(null), &json!(null), &look["logo"]));

    let cover = picks::dress(&look, &json!({"back": "cover", "cover": "al-7"}));
    assert_eq!((&cover["video"], &cover["still"], &cover["light"]), (&json!(null), &json!({"cover": "al-7", "kind": "photo"}), &json!({"cover": "al-7"})));

    for (w, h, kind) in [(1920, 1080, "wide"), (1000, 1000, "photo"), (800, 1200, "photo")] {
        let own = picks::dress(&json!(null), &json!({"back": "own", "own_back": {"f": "a.jpg", "w": w, "h": h}, "logo": "own", "own_logo": {"f": "b.png", "w": 6, "h": 2, "white": true}}));
        assert_eq!(own["still"], json!({"f": "a.jpg", "w": w, "h": h, "own": true, "kind": kind}));
        assert_eq!((&own["light"], &own["logo"]), (&json!({"own": "a.jpg"}), &json!({"f": "b.png", "w": 6, "h": 2, "white": true, "own": true})));
    }
}
