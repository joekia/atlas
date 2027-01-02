//! What Joey picks himself for an artist's page: a font for the name, a logo, what lies behind it. `looks` is what
//! Atlas found for the page. A pick goes over it (`dress`), and taking the pick back brings Atlas's again.
//!
//! The picks are in `picks.json` in a folder of the app's settings, by Navidrome's id of the artist, with the files
//! he added beside it. A file is named by its contents, so the same one is kept once. They are this computer's.
//!
//! A pick, each part there only when it was picked:
//! - `font`: `{face}`, a font of this computer, or `{f}`, a file of his; `caps`: whether the name is in capitals
//! - `logo`: "letters" (the name instead of a logo) or "own"
//! - `back`: "photo" (no video), "colours" (neither), "cover" or "own"; `cover`: the id of the cover
//! - `own_logo`: `{f, w, h, white}` and `own_back`: `{f, w, h}`, kept while something else is picked, so that he can
//!   go back to them

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value as Json, json};

use crate::album::Moved;
use crate::looks::refused;
use crate::media::{Answer, plain};
use crate::shelf::{held, put};
use crate::updates::sum;

/// The most a font may weigh: one with all of Chinese in it is about 20 MB.
const FONT_MOST: usize = 30 * 1024 * 1024;
/// The most a picture may weigh. The page makes it as small as it is shown before it sends it.
const PICTURE_MOST: usize = 16 * 1024 * 1024;

#[derive(Default)]
pub struct Picks {
    dir: OnceLock<PathBuf>,
    /// One change at a time: each reads the file and writes it again.
    turn: Mutex<()>,
}

/// All that is in `picks.json`.
#[derive(Default)]
struct Kept {
    artists: BTreeMap<String, Json>,
    /// The fonts he added, `{f, name}`. Every artist can have them.
    fonts: Vec<Json>,
}

impl Picks {
    /// Keeps the picks in this folder, and takes out the pictures that no pick names any more.
    pub fn open(&self, dir: PathBuf) {
        // With no list, or one that can't be read, nothing is known about the files: they stay.
        if dir.join("picks.json").is_file()
            && let Ok(kept) = read(&dir)
        {
            let named = |name: &str| kept.artists.values().any(|pick| ["own_logo", "own_back"].iter().any(|part| pick[part]["f"] == name)) || kept.fonts.iter().any(|font| font["f"] == name);
            for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
                if file.file_name().to_str().is_some_and(|name| ending(name).is_some() && !named(name)) {
                    let _ = fs::remove_file(file.path());
                }
            }
        }
        let _ = self.dir.set(dir);
    }

    fn dir(&self) -> Result<&Path, String> {
        self.dir.get().map(PathBuf::as_path).ok_or_else(|| "There is no folder to keep your picks in.".to_string())
    }

    /// What is picked for the artist with this id. Nothing is `{}`.
    pub fn of(&self, id: &str) -> Result<Json, String> {
        Ok(read(self.dir()?)?.artists.remove(id).unwrap_or_else(|| json!({})))
    }

    /// Every pick there is, by the artist's id.
    pub fn all(&self) -> Result<BTreeMap<String, Json>, String> {
        Ok(read(self.dir()?)?.artists)
    }

    /// The fonts he added: `[{f, name}]`, the newest last.
    pub fn fonts(&self) -> Result<Json, String> {
        Ok(Json::Array(read(self.dir()?)?.fonts))
    }

    /// Keeps a pick for an artist in place of the one there was. An empty one puts everything back.
    pub fn set(&self, id: &str, pick: &Json) -> Result<(), String> {
        let _mine = held(&self.turn);
        let dir = self.dir()?;
        let mut kept = read(dir)?;
        let pick = checked(dir, &kept, pick)?;
        if pick.as_object().is_some_and(Map::is_empty) {
            kept.artists.remove(id);
        } else {
            kept.artists.insert(id.to_string(), pick);
        }
        write(dir, &kept)
    }

    /// Keeps a file he chose, and says what it is called here: `{f, name}` for a font, `{f}` for a picture. A font
    /// is on the list at once. A picture belongs to nobody until a pick names it. `name` is what the file was called,
    /// written as in an address.
    pub fn keep(&self, font: bool, name: &str, bytes: &[u8]) -> Result<Json, String> {
        let _mine = held(&self.turn);
        let dir = self.dir()?;
        let ending = if font { font_ending(bytes)? } else { picture_ending(bytes)? };
        if bytes.len() > if font { FONT_MOST } else { PICTURE_MOST } {
            return Err(format!("That file is too large. {} MB is the most.", if font { FONT_MOST } else { PICTURE_MOST } / 1024 / 1024));
        }
        let mut kept = read(dir)?;
        let file = format!("{}.{ending}", &sum(bytes)[..20]);
        let failed = |why: std::io::Error| format!("The file could not be kept: {}.", why.kind());
        fs::create_dir_all(dir).map_err(failed)?;
        if !dir.join(&file).is_file() {
            put(&dir.join(&file), bytes).map_err(failed)?;
        }
        if !font {
            return Ok(json!({"f": file}));
        }
        if let Some(had) = kept.fonts.iter().find(|one| one["f"] == *file) {
            return Ok(had.clone());
        }
        // A font is called after its file, without the ending: "Blurryface.ttf".
        let name = plain(name).unwrap_or_default();
        let called = name.rsplit_once('.').map_or(name.as_str(), |(stem, _)| stem);
        let called: String = called.chars().filter(|letter| !letter.is_control()).take(80).collect();
        let new = json!({"f": file, "name": if called.trim().is_empty() { "Your font" } else { called.trim() }});
        kept.fonts.push(new.clone());
        write(dir, &kept)?;
        Ok(new)
    }

    /// An album has another number now, or another cover. An artist's page may have that behind it.
    pub fn follow(&self, moved: &Moved) {
        let _mine = held(&self.turn);
        if let Ok(dir) = self.dir() {
            moved.in_file(&dir.join("picks.json"));
        }
    }

    /// Takes a font of his off the list. Artists who had it have the app's own again.
    pub fn drop_font(&self, file: &str) -> Result<(), String> {
        let _mine = held(&self.turn);
        let dir = self.dir()?;
        let mut kept = read(dir)?;
        if !kept.fonts.iter().any(|font| font["f"] == file) {
            return Ok(());
        }
        kept.fonts.retain(|font| font["f"] != file);
        for pick in kept.artists.values_mut() {
            if pick["font"]["f"] == file
                && let Some(parts) = pick.as_object_mut()
            {
                parts.remove("font");
                parts.remove("caps");
            }
        }
        kept.artists.retain(|_, pick| pick.as_object().is_some_and(|parts| !parts.is_empty()));
        write(dir, &kept)?;
        let _ = fs::remove_file(dir.join(file));
        Ok(())
    }

    /// The bytes of a file he added: a font for the page to write with, a picture to work out its colours from.
    pub fn bytes(&self, file: &str) -> Result<Vec<u8>, String> {
        if ending(file).is_none() {
            return Err("That is not the name of a file you added.".to_string());
        }
        fs::read(self.dir()?.join(file)).map_err(|why| format!("The file you added could not be read: {}.", why.kind()))
    }

    /// Answers a page that shows a picture he added: `/pick/<file>`.
    pub fn answer(&self, path: &str) -> Answer {
        let file = path.strip_prefix("/pick/").unwrap_or_default();
        let kind = match ending(file) {
            Some("png") => "image/png",
            Some("jpg") => "image/jpeg",
            _ => return refused(404, "There is no picture at that address."),
        };
        match self.bytes(file) {
            Ok(body) => Answer {
                status: 200,
                // A file never changes under its name.
                headers: vec![("Content-Type", kind.to_string()), ("Content-Length", body.len().to_string()), ("Cache-Control", "private, max-age=86400".to_string())],
                body,
            },
            Err(why) => refused(404, &why),
        }
    }
}

/// True for a path that is answered here.
pub fn is_pick(path: &str) -> bool {
    path.starts_with("/pick/")
}

/// What an artist's page is dressed in, with a pick over what Atlas found (`looks::Looks::of`, or null):
/// `{video, still, logo, font, caps, light, theirs, pick}`.
///
/// A picture of his has `own: true`, a cover is `{cover, kind}`. `light` says where the colours behind the page come
/// from when that is not all of the artist's covers: `{cover}` or `{own}`. `theirs` is what Atlas has, whatever is
/// picked, and `pick` is the pick itself: both are for the menu.
pub fn dress(look: &Json, pick: &Json) -> Json {
    let theirs = |part: &str| look.get(part).filter(|part| part["f"].is_string()).cloned().unwrap_or(Json::Null);
    let own = |part: &str| {
        let mut part = pick[part].clone();
        if part.is_object() {
            part["own"] = true.into();
        }
        part
    };
    let (mut video, mut still, mut light) = (theirs("video"), theirs("still"), Json::Null);
    match pick["back"].as_str() {
        Some("photo") => video = Json::Null,
        Some("colours") => (video, still) = (Json::Null, Json::Null),
        Some("cover") => {
            (video, still) = (Json::Null, json!({"cover": pick["cover"], "kind": "photo"}));
            light = json!({"cover": pick["cover"]});
        }
        Some("own") => {
            (video, still) = (Json::Null, own("own_back"));
            // A picture that is about square stands on the right. Over the whole window little would be left of it.
            let wide = still["w"].as_f64().unwrap_or(0.0) >= 1.25 * still["h"].as_f64().unwrap_or(1.0);
            still["kind"] = if wide { "wide" } else { "photo" }.into();
            light = json!({"own": still["f"]});
        }
        _ => {}
    }
    let logo = match pick["logo"].as_str() {
        Some("letters") => Json::Null,
        Some("own") => own("own_logo"),
        _ => theirs("logo"),
    };
    json!({
        "video": video, "still": still, "logo": logo, "font": pick["font"], "caps": pick["caps"], "light": light,
        "theirs": {"video": theirs("video").is_object(), "still": theirs("still").is_object(), "logo": theirs("logo").is_object()},
        "pick": if pick.is_object() { pick.clone() } else { json!({}) },
    })
}

/// A pick with nothing in it but what is known here, or a sentence that says what is wrong with it.
fn checked(dir: &Path, kept: &Kept, pick: &Json) -> Result<Json, String> {
    let wrong = |what: &str| Err(format!("That can't be kept: {what}."));
    let mut good = Map::new();
    for (part, value) in pick.as_object().into_iter().flatten().filter(|(_, value)| !value.is_null()) {
        let value = match (part.as_str(), value) {
            ("font", font) => match (font["face"].as_str(), font["f"].as_str()) {
                // It goes into the page's styles, between quotes.
                (Some(face), None) if (1..=80).contains(&face.len()) && !face.contains(['"', '\\', ';', '{', '}']) && !face.chars().any(char::is_control) => json!({"face": face}),
                (None, Some(file)) if kept.fonts.iter().any(|one| one["f"] == file) => json!({"f": file}),
                _ => return wrong("the font is not one that is here"),
            },
            ("caps", Json::Bool(caps)) => json!(caps),
            ("logo", Json::String(which)) if matches!(which.as_str(), "letters" | "own") => json!(which),
            ("back", Json::String(which)) if matches!(which.as_str(), "photo" | "colours" | "cover" | "own") => json!(which),
            ("cover", Json::String(id)) if (1..=200).contains(&id.len()) => json!(id),
            ("own_logo" | "own_back", picture) => {
                let there = picture["f"].as_str().filter(|file| matches!(ending(file), Some("png" | "jpg")) && dir.join(file).is_file());
                let side = |side: &str| picture[side].as_u64().filter(|much| (1..=20_000).contains(much));
                let (Some(file), Some(w), Some(h)) = (there, side("w"), side("h")) else { return wrong("the picture is not here") };
                let mut good = json!({"f": file, "w": w, "h": h});
                if part == "own_logo" && picture["white"] == true {
                    good["white"] = true.into();
                }
                good
            }
            _ => return wrong(&format!("\"{part}\" is not something to pick")),
        };
        good.insert(part.clone(), value);
    }
    for (part, which, needs) in [("logo", "own", "own_logo"), ("back", "own", "own_back"), ("back", "cover", "cover")] {
        if good.get(part).is_some_and(|picked| picked == which) && !good.contains_key(needs) {
            return wrong("the picture is missing");
        }
    }
    Ok(Json::Object(good))
}

fn read(dir: &Path) -> Result<Kept, String> {
    let text = match fs::read(dir.join("picks.json")) {
        Ok(text) => text,
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Kept::default()),
        Err(why) => return Err(format!("Your picks could not be read: {}.", why.kind())),
    };
    // One that can't be read is never written over: all the other picks would be lost.
    let damaged = || "Your picks could not be read: their file is damaged.".to_string();
    let all: Json = serde_json::from_slice(&text).map_err(|_| damaged())?;
    let (Some(artists), Some(fonts)) = (all["artists"].as_object(), all["fonts"].as_array()) else { return Err(damaged()) };
    Ok(Kept { artists: artists.clone().into_iter().collect(), fonts: fonts.clone() })
}

fn write(dir: &Path, kept: &Kept) -> Result<(), String> {
    let words = json!({"artists": kept.artists, "fonts": kept.fonts}).to_string();
    fs::create_dir_all(dir).and_then(|()| put(&dir.join("picks.json"), words.as_bytes())).map_err(|why| format!("Your pick could not be kept: {}.", why.kind()))
}

/// How the name of a file kept here ends, or nothing when it is not such a name: twenty hex digits and one of these.
fn ending(file: &str) -> Option<&str> {
    let (stem, end) = file.split_once('.')?;
    let named = stem.len() == 20 && stem.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    (named && ["ttf", "otf", "woff", "woff2", "png", "jpg"].contains(&end)).then_some(end)
}

/// What a font is, by how its file starts. The name of a file says nothing.
fn font_ending(bytes: &[u8]) -> Result<&'static str, String> {
    match bytes.get(..4) {
        Some([0, 1, 0, 0] | b"true") => Ok("ttf"),
        Some(b"OTTO") => Ok("otf"),
        Some(b"wOFF") => Ok("woff"),
        Some(b"wOF2") => Ok("woff2"),
        Some(b"ttcf") => Err("That file has several fonts in it (.ttc), which can't be used here. Choose a .ttf or .otf file.".to_string()),
        _ => Err("That is not a font. Choose a .ttf, .otf, .woff or .woff2 file.".to_string()),
    }
}

fn picture_ending(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Ok("jpg")
    } else {
        Err("That is not a picture that can be used here.".to_string())
    }
}
