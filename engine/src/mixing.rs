//! Which songs are mixed into each other: what the engine asks (`deck::Mixes`), answered from the queue and the store.
//!
//! The listener's to switch on, and off to begin with, since a mix changes the sound. With it on, a song goes over into
//! the one after it (`mix`), except where the two belong together, as two tracks in a row on an album do.
//!
//! What is known of the songs comes from three places: their tempos from the queue, their keys from Atlas, and when the
//! last word of the one is over and the first of the other comes from their lyrics. Atlas and Navidrome are asked while
//! the mix is worked out, never on the thread that plays. Without an answer the songs are mixed by ear alone, or not at
//! all.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::json;

use crate::browse::Json;
use crate::deck::{Follower, Mixes, Pair};
use crate::media::Desk;
use crate::mix::Hints;
use crate::queue::Queue;
use crate::smart::{Facts, Key};
use crate::subsonic::Server;
use crate::{atlas, lyrics};

/// The listener's choice as it is kept in a file: off until it was switched on.
pub fn read(text: &str) -> bool {
    serde_json::from_str::<Json>(text).unwrap_or(Json::Null)["on"] == true
}

/// The choice as it goes into the file.
pub fn keep(on: bool) -> String {
    json!({"on": on}).to_string()
}

/// Where the queue, the store and Navidrome are.
pub trait Has: Clone + Send + 'static {
    /// Does something with the queue. Nobody may hold it for long.
    fn queue<R>(&self, what: impl FnOnce(&mut Queue) -> R) -> R;
    fn desk(&self) -> Arc<Desk>;
    fn server(&self) -> Option<Arc<Server>>;
}

/// Answers the engine from the queue.
pub struct Mixer<T>(pub T);

impl<T: Has> Mixes for Mixer<T> {
    fn pair(&self, now: &str) -> Option<Pair> {
        let (next, known) = self.0.queue(|queue| queue.mixes_into(now))?;
        let (server, desk) = (self.0.server()?, self.0.desk());
        // The song's end is listened to, so all of it has to be here.
        let (_, total) = desk.song_here(&server, now).filter(|(here, total)| here == total)?;
        if !server.line().up && !desk.song_on_disk(&server, &next) {
            return None;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let one = desk.follow(&server, now, total, move |_| stopped.load(Ordering::SeqCst));
        let other = desk.reader(&server, &next, stop.clone());
        let (has, ids) = (self.0.clone(), (now.to_string(), next.clone()));
        let hints = Box::new(move || hints(&has, &server, &ids, &known));
        Some(Pair { now: Box::new(one), next: Follower { name: next, reader: Box::new(other), stop, joined: false }, hints })
    }

    fn stands(&self, now: &str, next: &str) -> bool {
        self.0.queue(|queue| queue.mixes_into(now)).is_some_and(|(id, _)| id == next)
    }
}

/// What is known of two songs without listening to them.
fn hints(has: &impl Has, server: &Server, (now, next): &(String, String), (one, other): &(Facts, Facts)) -> Hints {
    let mut key = (one.key, other.key);
    if key.0.is_none() || key.1.is_none() {
        // Asked once: from then on the queue has them.
        if !has.queue(|queue| queue.has_keys()) && let Ok(keys) = atlas::keys(server) {
            key = (key_of(&keys, now), key_of(&keys, next));
            has.queue(|queue| queue.set_keys(keys));
        }
    }
    let sung = |id: &str| lyrics::page(server, id).ok().and_then(|page| sung(&page));
    Hints { bpm: (one.bpm, other.bpm), key, sung: (sung(now).map(|(_, over)| over), sung(next).map(|(comes, _)| comes)) }
}

fn key_of(keys: &BTreeMap<String, String>, id: &str) -> Option<Key> {
    Key::read(keys.get(id)?.split(' ').next()?)
}

/// When the first word of a song comes and the last one is over, in seconds. None when its words have no times, or when
/// it is said to have none: that nobody wrote them down does not mean that nobody sings.
fn sung(page: &Json) -> Option<(f64, f64)> {
    let lines = page["lines"].as_array().filter(|_| page["timing"] == "lines")?;
    let first = lines.iter().filter_map(|line| line["at"].as_f64()).min_by(f64::total_cmp)?;
    let last = lines.iter().filter_map(|line| line["end"].as_f64()).max_by(f64::total_cmp)?;
    Some((first / 1000.0, last / 1000.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_off_until_it_was_switched_on() {
        assert_eq!((read(""), read("{}"), read("{\"on\": 1}"), read(&keep(false)), read(&keep(true))), (false, false, false, false, true));
    }

    #[test]
    fn only_words_with_their_times_say_when_somebody_sings() {
        let page = |timing: &str| json!({"timing": timing, "lines": [{"at": 12_500, "end": 14_000}, {"at": 9_000, "end": 61_250}, {"at": 58_000, "end": 60_000}]});
        assert_eq!(sung(&page("lines")), Some((9.0, 61.25)));
        assert_eq!((sung(&page("plain")), sung(&json!({"timing": "none", "lines": []})), sung(&json!({"timing": "lines", "lines": []}))), (None, None, None));
    }
}
