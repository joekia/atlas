//! A photo for everyone on the Artists tab.
//!
//! What stands for an artist is, in this order: the picture that was picked for them by hand (`picks`), the photo
//! Atlas has of them (`looks`), and the cover of their newest album. Atlas checks that a photo is really of that
//! artist. Nothing is taken from anywhere else, so nobody gets the face of a namesake.
//!
//! Atlas's photos are made to fill a window, up to 2160 pixels wide. A hundred of those on one page would take
//! hundreds of megabytes of memory once they are drawn. The tab gets small copies (`small`), made here once and
//! kept beside the large ones.

use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageEncoder};
use serde_json::{Map, Value, json};

use crate::browse::{Json, in_words};
use crate::looks::Looks;
use crate::shelf;
use crate::subsonic::{Album, AlbumOrder, MAX_ALBUMS_AT_ONCE, Server};

/// A small photo covers a card of this many pixels: 360 by 240 points on a sharp screen.
const CARD: (u32, u32) = (720, 480);
/// How much wider than high a small photo is at the most. A card shows no more of a wider one.
const WIDEST: f64 = 1.6;
/// The most pixels a photo may have on a side. Atlas makes none above 2160.
const MOST: u32 = 8192;
const QUALITY: u8 = 88;

/// What stands for each artist, by Navidrome's id: `{f}`, a small photo for `/look/<f>`, or `{cover}`, a cover. An
/// artist who is not in it has neither. Atlas not being there is no failure: the covers are.
pub fn of_all(server: &Server, looks: &Looks) -> Result<Json, String> {
    let letters = server.artists().map_err(in_words)?;
    let mut albums: Vec<Album> = Vec::new();
    loop {
        let more = server.albums(AlbumOrder::Newest, MAX_ALBUMS_AT_ONCE, albums.len()).map_err(in_words)?;
        let full = more.len() >= MAX_ALBUMS_AT_ONCE;
        albums.extend(more);
        if !full {
            break;
        }
    }
    let mut by: HashMap<&str, Vec<&Album>> = HashMap::new();
    for album in &albums {
        for id in &album.artist_ids {
            by.entry(id).or_default().push(album);
        }
    }
    let list = looks.list(server).map_err(|why| eprintln!("Photos of the artists: {why}")).ok();
    let mut all = Map::new();
    for artist in letters.iter().flat_map(|letter| &letter.artists) {
        let theirs = by.get(artist.id.as_str()).map(Vec::as_slice).unwrap_or_default();
        let ids: Vec<String> = theirs.iter().map(|album| album.id.clone()).collect();
        let look = list.as_ref().and_then(|list| shelf::whose(list, &artist.name, &ids));
        if let Some(photo) = one(looks, look, theirs) {
            all.insert(artist.id.clone(), photo);
        }
    }
    Ok(Value::Object(all))
}

/// Puts what was picked by hand over an answer of `of_all`: `{f, own: true}` for a picture that was added, `{cover}` for
/// a cover. Apart from it, since picks are on this computer and are there offline.
pub fn picked(all: &mut Json, picks: &BTreeMap<String, Json>) {
    let Some(all) = all.as_object_mut() else { return };
    for (id, pick) in picks {
        let photo = match (pick["back"].as_str(), pick["own_back"]["f"].as_str(), pick["cover"].as_str()) {
            (Some("own"), Some(file), _) => json!({"f": file, "own": true}),
            (Some("cover"), _, Some(cover)) => json!({"cover": cover}),
            _ => continue,
        };
        all.insert(id.clone(), photo);
    }
}

/// The files of Atlas's photos in an answer of `of_all`.
pub fn files(all: &Json) -> Vec<String> {
    all.as_object().into_iter().flat_map(Map::values).filter_map(|photo| photo["f"].as_str().map(str::to_string)).collect()
}

fn one(looks: &Looks, look: Option<&Value>, albums: &[&Album]) -> Option<Json> {
    // The still of an artist with a video is the video's first picture, which need not show anyone. Atlas has a photo
    // beside it then.
    if let Some(file) = look.and_then(|look| ["photo", "still"].iter().find_map(|part| looks.small_of(&look[part]))) {
        return Some(json!({"f": file}));
    }
    // Of albums of one year, the one that was added last.
    let newest = albums.iter().filter(|album| album.cover_art.is_some()).rev().max_by_key(|album| album.year)?;
    Some(json!({"cover": newest.cover_art}))
}

/// The small copy of a photo: a JPEG that covers a card, cut to the middle when it is very wide, and never larger than
/// the photo is. Its colours are told in the same way (the profile goes along).
pub fn small(webp: &[u8]) -> Result<Vec<u8>, String> {
    let wrong = |why: image::ImageError| format!("The photo could not be read: {why}.");
    let mut decoder = WebPDecoder::new(Cursor::new(webp)).map_err(wrong)?;
    let (wide, high) = decoder.dimensions();
    if wide == 0 || high == 0 || wide > MOST || high > MOST {
        return Err(format!("The photo is {wide} by {high} pixels, which is not a size it can have."));
    }
    let profile = decoder.icc_profile().ok().flatten();
    let photo = DynamicImage::from_decoder(decoder).map_err(wrong)?;
    let shown = wide.min((f64::from(high) * WIDEST).round() as u32);
    let photo = photo.crop_imm((wide - shown) / 2, 0, shown, high);
    let by = (f64::from(CARD.0) / f64::from(shown)).max(f64::from(CARD.1) / f64::from(high)).min(1.0);
    let size = |side: u32| ((f64::from(side) * by).round() as u32).max(1);
    let photo = if by < 1.0 { photo.resize_exact(size(shown), size(high), FilterType::Lanczos3) } else { photo };
    let mut made = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut made, QUALITY);
    if let Some(profile) = profile {
        let _ = encoder.set_icc_profile(profile);
    }
    photo.to_rgb8().write_with_encoder(encoder).map_err(|why| format!("The small photo could not be made: {why}."))?;
    Ok(made)
}
