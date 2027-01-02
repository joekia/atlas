//! ATLAS Connect in the Swift app: this device beside the others (`audio_probe::connect`). It is asked by the names "connect",
//! "connect_send", "connect_here", "connect_there", "connect_play", "connect_name" and "connect_app", and tells "connect" when
//! the list changed, "mix" when the Daily mix may be another one, and "bring" when a phone asks this Mac for the new ATLAS.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use audio_probe::connect::{self, Connect};
use audio_probe::system::Press;
use serde_json::{Value as Json, json};

use crate::home::{Here, Home};

pub(crate) type Connected = Arc<Connect<Here>>;

impl connect::House for Here {
    fn connected(&self, news: Json) {
        self.0.tell("connect", &news);
    }

    fn mixed(&self) {
        self.0.tell("mix", &json!({}));
    }

    fn brings(&self, to: &str) -> Result<(), String> {
        if self.0.with_pages {
            return Err("This ATLAS doesn't know that yet.".to_string());
        }
        self.0.tell("bring", &json!({"to": to}));
        Ok(())
    }

    fn video_takes(&self, press: Press) -> bool {
        let Some(words) = press.for_video().filter(|_| self.0.watches.load(Ordering::SeqCst)) else { return false };
        self.0.tell("video-press", &words);
        true
    }
}

impl Home {
    /// Has this device seen by the others from now on. `kind` is `mac`, `windows`, `iphone` or `ipad`, `computer` the name it has until it is
    /// given another one. An app that does not call this stays by itself.
    pub fn connect(&self, kind: &str, computer: &str) -> Result<(), String> {
        let kind = ["mac", "windows", "iphone", "ipad"].into_iter().find(|known| *known == kind).ok_or("Connect does not know this kind of device.")?;
        let connect = Connect::new(self.playing.clone(), &self.parts.places.settings.join("connect.json"), kind, computer)?;
        if self.connect.set(connect.clone()).is_ok() {
            connect.start();
        }
        Ok(())
    }

    pub(crate) fn connected(&self) -> Result<&Connected, String> {
        self.connect.get().ok_or_else(|| "Connect is not switched on.".to_string())
    }

    /// For an app that asks on threads of its own: called where the presses still come one after the other, it gives each the
    /// `place` to hand to "connect_send", and they reach the other device in that order.
    pub fn connect_joins(&self) -> Option<u64> {
        self.connect.get().map(|connect| connect.joins())
    }

    /// The app closes: the others see it as away at once. A second at the most.
    pub fn connect_bye(&self) {
        if let Some(connect) = self.connect.get() {
            connect.bye();
        }
    }

    /// Whether a music video is on show: it then takes what another device presses.
    pub fn video_on(&self, on: bool) {
        self.parts.watches.store(on, Ordering::SeqCst);
    }

    pub fn is_video_on(&self) -> bool {
        self.parts.watches.load(Ordering::SeqCst)
    }
}
