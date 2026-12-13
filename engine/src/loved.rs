//! The favourite: Navidrome's own star on a song, set and taken off by one button.
//!
//! Other systems call it loved, liked or starred. Here it is one thing, kept in one place: Navidrome.
//! The queue's songs carry `loved`, as Navidrome said when they were fetched, and this file keeps that in
//! step when the button is pressed.
//!
//! What a song carries can be out of date: a list on a page keeps what it knew when it was fetched, and
//! the star can be set from Navidrome's own page or from another player. So when a song starts, Navidrome
//! is asked (`refresh`), and what it says is what the button shows.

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

/// Asks Navidrome whether the song that is current in the queue has its star, and marks the queue's song
/// as Navidrome says. Gives the queue as a page is told it, and the player stays as it is. When Navidrome
/// could not be asked, the queue stays as it was and the reason comes back.
pub fn refresh(server: &Server, queue: &Mutex<Queue>) -> Result<Json, String> {
    let lock = || queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (id, _) = lock().loved().ok_or_else(|| "Nothing is playing.".to_string())?;
    let starred = server.song(&id).map_err(in_words)?.starred;
    let mut queue = lock();
    let then = queue.set_loved(&id, starred);
    Ok(queue.told(then))
}

