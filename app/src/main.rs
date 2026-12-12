//! The Atlas desktop client: the app's window, and what its pages ask of it.
//!
//! The pages in `ui/` are plain HTML, CSS and JavaScript. They never talk to Navidrome, Atlas or Doctor
//! themselves, and they are never given a sign-in. They ask this side in two ways:
//!
//! - **Commands**, for facts: `about`, `song`, `look`.
//! - **Addresses that start `media:`**, for a cover in a picture and a song in a player. This side answers
//!   them by asking Navidrome itself. What is answered, and how, is in the engine (`audio_probe::media`),
//!   where it is tested. Here it is only passed along.

// On Windows, a release build opens no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use audio_probe::media;
use audio_probe::subsonic::Server;
use serde::Serialize;
use tauri::{Manager, http};

/// Navidrome, signed in to the first time it is needed.
///
/// For now the sign-in comes from ND_URL, ND_USER and ND_PASS in the environment the app was started from.
/// The sign-in screen and the keychain come next.
#[derive(Default)]
struct Navidrome(Mutex<Option<Arc<Server>>>);

impl Navidrome {
    fn server(&self) -> Result<Arc<Server>, String> {
        let mut held = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(server) = held.as_ref() {
            return Ok(server.clone());
        }
        let server = Arc::new(Server::from_env().map_err(|why| sentence(&why.to_string()))?);
        *held = Some(server.clone());
        Ok(server)
    }
}

/// What the app is, for the pages to show.
#[derive(Serialize)]
struct About {
    name: &'static str,
    version: &'static str,
    /// "macos" or "windows".
    system: &'static str,
}

#[tauri::command]
fn about() -> About {
    About { name: "Atlas", version: env!("CARGO_PKG_VERSION"), system: std::env::consts::OS }
}

/// One song, as a page shows it. No address in it: the page makes the `media:` addresses from the ids.
#[derive(Serialize)]
struct SongInfo {
    id: String,
    title: String,
    artist: String,
    album: Option<String>,
    /// The id to ask for the cover by.
    cover: Option<String>,
    seconds: Option<u64>,
    /// "FLAC 24/48", as Navidrome has it.
    readout: String,
}

/// Looks a song up in Navidrome. An error is a sentence for the page to show.
#[tauri::command]
async fn song(navidrome: tauri::State<'_, Navidrome>, id: String) -> Result<SongInfo, String> {
    let server = navidrome.server()?;
    // The call waits on the network, so it runs where waiting holds nothing else up.
    let found = tauri::async_runtime::spawn_blocking(move || server.song(&id)).await;
    let song = match found {
        Ok(Ok(song)) => song,
        Ok(Err(why)) => return Err(sentence(&why.to_string())),
        Err(_) => return Err("The lookup stopped part way.".to_string()),
    };
    let readout = song.readout();
    Ok(SongInfo { id: song.id, title: song.title, artist: song.artist, album: song.album, cover: song.cover_art, seconds: song.duration, readout })
}

/// Says what this side answers for a `media:` address, in a line: "200, image/jpeg, 34,112 bytes, a JPEG
/// picture", or the status and the reason it was refused. A page can't see why a picture did not load. With
/// this it can ask, and put the answer in its record.
#[tauri::command]
async fn look(navidrome: tauri::State<'_, Navidrome>, path: String) -> Result<String, String> {
    let server = navidrome.server()?;
    let said = tauri::async_runtime::spawn_blocking(move || media::describe(&media::answer(&server, &path, None))).await;
    said.map_err(|_| "The look stopped part way.".to_string())
}

/// Ends a message with a full stop and starts it with a capital, unless it already has them.
fn sentence(text: &str) -> String {
    let mut text = text.to_string();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if !text.ends_with(['.', '?', '!']) {
        text.push('.');
    }
    text
}

/// Turns the engine's answer into the kind the window takes.
fn respond(answer: media::Answer) -> http::Response<Vec<u8>> {
    let mut response = http::Response::builder().status(answer.status);
    for (name, value) in &answer.headers {
        response = response.header(*name, value.as_str());
    }
    response.body(answer.body).unwrap_or_else(|_| {
        let mut broken = http::Response::new(b"The answer could not be put together.".to_vec());
        *broken.status_mut() = http::StatusCode::INTERNAL_SERVER_ERROR;
        broken
    })
}

fn main() {
    let app = tauri::Builder::default()
        .manage(Navidrome::default())
        .invoke_handler(tauri::generate_handler![about, song, look])
        // A page's picture or player asks for `media://localhost/cover/<id>` or `media://localhost/song/<id>`
        // (on Windows, `http://media.localhost/...`). Each is answered on a thread of its own, since the
        // answer waits on Navidrome.
        .register_asynchronous_uri_scheme_protocol("media", |context, request, responder| {
            let server = context.app_handle().state::<Navidrome>().server();
            let path = request.uri().path().to_string();
            let range = request.headers().get(http::header::RANGE).and_then(|value| value.to_str().ok()).map(str::to_string);
            std::thread::spawn(move || {
                let answer = match server {
                    Ok(server) => media::answer(&server, &path, range.as_deref()),
                    Err(why) => media::Answer {
                        status: 503,
                        headers: vec![("Content-Type", "text/plain; charset=utf-8".to_string())],
                        body: why.into_bytes(),
                    },
                };
                responder.respond(respond(answer));
            });
        });
    if let Err(why) = app.run(tauri::generate_context!()) {
        eprintln!("Atlas could not start: {why}");
        std::process::exit(1);
    }
}
