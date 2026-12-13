//! The favourite: Navidrome's own star on a song, set and taken off by one button.
//!
//! Other systems call it loved, liked or starred. Here it is one thing, kept in one place: Navidrome.
//! The queue's songs carry `loved`, as Navidrome said when they were fetched, and this file keeps that in
//! step when the button is pressed.

use std::sync::Mutex;

use serde_json::Value as Json;

use crate::browse::in_words;
use crate::queue::Queue;
use crate::subsonic::Server;

/// A press on the favourite button: the song that is current in the queue gets Navidrome's star, or
/// loses it when it has one. Gives the queue as a page is told it, with the song's new standing. When
/// Navidrome could not be told, the queue stays as it was and the reason comes back.
pub fn toggle(server: &Server, queue: &Mutex<Queue>) -> Result<Json, String> {
    let lock = || queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (id, loved) = lock().loved().ok_or_else(|| "Nothing is playing.".to_string())?;
    // Navidrome is asked with the queue let go, so that a slow answer holds nothing up.
    if loved { server.unstar(&id) } else { server.star(&id) }.map_err(in_words)?;
    let mut queue = lock();
    let then = queue.set_loved(&id, !loved);
    Ok(queue.told(then))
}
