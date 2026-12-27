//! What Swift calls. It is small on purpose: everything is asked by its name, as the pages of the Tauri app do, and
//! answered in JSON. What the names mean is in `../../../shared`.
//!
//! Every call but `new` may wait for the network. Swift never calls one on the main thread (`Engine.swift`).

use std::sync::Arc;

use atlas_shared::{Home, Locker};
use serde_json::Value as Json;

uniffi::setup_scaffolding!();

/// Why something did not work: a sentence to show.
#[derive(Debug, uniffi::Error)]
pub enum Refusal {
    Because { why: String },
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Refusal::Because { why } = self;
        f.write_str(why)
    }
}

impl std::error::Error for Refusal {}

/// Something that went wrong in Swift itself while it was called from here.
impl From<uniffi::UnexpectedUniFFICallbackError> for Refusal {
    fn from(why: uniffi::UnexpectedUniFFICallbackError) -> Refusal {
        Refusal::Because { why: why.reason }
    }
}

fn because(why: String) -> Refusal {
    Refusal::Because { why }
}

/// The system's keychain, which Swift reaches (`audio_probe::keys::Locker` says what each is to do).
#[uniffi::export(callback_interface)]
pub trait Keychain: Send + Sync {
    fn peek(&self, account: String) -> Result<Option<String>, Refusal>;
    fn read(&self, account: String) -> Result<Option<String>, Refusal>;
    fn write(&self, account: String, secret: String) -> Result<(), Refusal>;
    fn remove(&self, account: String) -> Result<(), Refusal>;
}

struct Chain(Box<dyn Keychain>);

impl Locker for Chain {
    fn peek(&self, account: &str) -> Result<Option<String>, String> {
        self.0.peek(account.to_string()).map_err(|why| why.to_string())
    }
    fn read(&self, account: &str) -> Result<Option<String>, String> {
        self.0.read(account.to_string()).map_err(|why| why.to_string())
    }
    fn write(&self, account: &str, secret: &str) -> Result<(), String> {
        self.0.write(account.to_string(), secret.to_string()).map_err(|why| why.to_string())
    }
    fn remove(&self, account: &str) -> Result<(), String> {
        self.0.remove(account.to_string()).map_err(|why| why.to_string())
    }
}

/// Hears what changes by itself: "player" with how the player stands, and "autoplay-failed" with why. Called on the
/// engine's own threads.
#[uniffi::export(callback_interface)]
pub trait Listener: Send + Sync {
    fn hears(&self, name: String, news: Vec<u8>);
}

#[derive(uniffi::Record)]
pub struct Places {
    pub settings: String,
    pub cache: String,
    pub client: String,
    pub version: String,
    /// True to play every song to a device that makes no sound, for trying the app while somebody is at the computer.
    pub silent: bool,
}

/// An answer to an address of a picture, a song or a video.
#[derive(uniffi::Record)]
pub struct Media {
    pub status: u16,
    pub headers: std::collections::HashMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(uniffi::Object)]
pub struct Bridge(Arc<Home>);

#[uniffi::export]
impl Bridge {
    #[uniffi::constructor]
    pub fn new(places: Places, keychain: Box<dyn Keychain>, listener: Box<dyn Listener>) -> Arc<Bridge> {
        let silent = places.silent;
        let places = atlas_shared::Places { settings: places.settings.into(), cache: places.cache.into(), client: places.client, version: places.version };
        let tells = move |name: &str, news: &Json| listener.hears(name.to_string(), news.to_string().into_bytes());
        let make = if silent { Home::silent } else { Home::new };
        Arc::new(Bridge(make(places, Box::new(Chain(keychain)), Box::new(tells))))
    }

    /// Asks something by its name. `with` holds the words beside it, as JSON, and so does the answer.
    pub fn ask(&self, what: String, with: Vec<u8>) -> Result<Vec<u8>, Refusal> {
        let with = if with.is_empty() { Json::Null } else { serde_json::from_slice(&with).map_err(|why| because(format!("What was asked could not be read: {why}.")))? };
        self.0.ask(&what, with).map(|answer| answer.to_string().into_bytes()).map_err(because)
    }

    /// A picture, or a part of a song or a video, by its path: "/cover/al-1/400".
    pub fn media(&self, path: String, range: Option<String>) -> Media {
        let answer = self.0.media(&path, range.as_deref());
        Media { status: answer.status, headers: answer.headers.into_iter().map(|(name, value)| (name.to_string(), value)).collect(), body: answer.body }
    }

    /// Keeps a font or a picture that was chosen by hand.
    pub fn keep_pick(&self, font: bool, name: String, bytes: Vec<u8>) -> Result<Vec<u8>, Refusal> {
        self.0.keep_pick(font, &name, &bytes).map(|answer| answer.to_string().into_bytes()).map_err(because)
    }

    pub fn video_over(&self) {
        self.0.video_over();
    }

    /// Whether plays, hearts and changes to playlists go out to Navidrome. Off until it is switched on.
    pub fn report(&self, on: bool) {
        self.0.report(on);
    }

    /// Writes the queue down as it stands.
    pub fn save(&self) -> Result<(), Refusal> {
        self.0.save().map_err(because)
    }
}
