//! What was done to an album on the NAS, whoever pressed it, and how everything that is kept here follows: an album that was named
//! or imported again can have another number in Navidrome, and one with another cover has another number for that
//! (`audio_probe::album`). Every place that keeps such a number is in `follow`, and a test goes through them all.

use std::sync::Arc;
use std::time::Duration;

use audio_probe::album::{self, Done, Moved};
use audio_probe::subsonic::{Server, SubsonicError};
use audio_probe::{browse, moving};
use serde_json::{Value as Json, json};

use crate::home::{Home, lock, now};

/// How long a moving cover is waited for that Atlas has to make first.
const MADE_WITHIN: Duration = Duration::from_secs(20 * 60);
/// An album that Navidrome does not know this many seconds after a job is not in the library any more.
const GONE_AFTER: i64 = 3600;

impl Home {
    /// What Doctor is at with albums, and what it did (`album::Albums::jobs`). What is done is taken in here first.
    pub(crate) fn album_jobs(self: &Arc<Self>, server: &Arc<Server>) -> Result<Json, String> {
        // Two that ask at once ask one after the other: each job is taken in once.
        let _mine = lock(&self.follows);
        let jobs = self.albums.jobs(server)?;
        let new = self.albums.hear(&jobs);
        if new.is_empty() {
            return Ok(jobs);
        }
        for done in new {
            match self.follow(server, &done) {
                Ok(()) => self.albums.took(&done),
                // It is tried again the next time.
                Err(why) => eprintln!("What was done to an album could not be taken in: {why}"),
            }
        }
        // Their covers have other numbers now.
        self.albums.jobs(server)
    }

    /// Asks something about an album. When there is none by that number, it may have been given another one a moment ago, on any
    /// device: then it is asked by that.
    pub(crate) fn of_album<T>(self: &Arc<Self>, server: &Arc<Server>, id: &str, ask: impl Fn(&str) -> Result<T, String>) -> Result<T, String> {
        let why = match ask(id) {
            Ok(told) => return Ok(told),
            Err(why) => why,
        };
        if self.albums.now_at(id).is_none() && server.line().up {
            let _ = self.album_jobs(server);
        }
        self.albums.now_at(id).map_or(Err(why), |now| ask(&now))
    }

    /// An album's page. One that was opened before is there without a connection too.
    pub(crate) fn album_page(self: &Arc<Self>, server: &Arc<Server>, id: &str) -> Result<Json, String> {
        let page = |id: &str| self.parts.pages.page(server, &format!("album/{id}"), || browse::album(server, id));
        self.of_album(server, id, page).inspect(|album| self.albums.is_there(album["id"].as_str().unwrap_or_default()))
    }

    /// The number an album has now, for what is asked of Atlas or done with it.
    pub(crate) fn album_now(&self, id: String) -> String {
        self.albums.now_at(&id).unwrap_or(id)
    }

    fn follow(self: &Arc<Self>, server: &Arc<Server>, done: &Done) -> Result<(), String> {
        let parts = &self.parts;
        // It may have been given yet another number since.
        let (before, id) = (&done.before, self.album_now(done.id.clone()));
        let mut old = server.marks().covers(before);
        let album = match browse::album(server, &id) {
            // It left the library since. (Right after a job it may be on its way to yet another number.)
            Err(_) if now().as_secs() as i64 - done.when > GONE_AFTER && matches!(server.album(&id), Err(SubsonicError::Refused { code: 70, .. })) => return Ok(()),
            album => album?,
        };
        let moves = if done.cover { Some(album::moves(server, &id)?) } else { None };
        let moved = Moved { server, before, id: &id, cover: album["cover"].as_str() };
        if *before != id {
            server.marks().forget(before);
        }

        // The pictures of the old cover, and what moves of it.
        if done.cover || *before != id {
            old.retain(|cover| Some(cover.as_str()) != moved.cover);
            parts.desk.let_go(server, &old);
            self.moving.changed(server, &moved, moves, done);
        }
        // What is lined up, and the pages that are kept for when there is no connection.
        self.playing.lines_up(|queue| queue.follow(&moved, &album));
        parts.pages.follow(server, &moved, &album);
        // The list of the downloads is read with the first question about them. A version that has none gets none.
        let settings = &parts.places.settings;
        if settings.join("downloads").exists() {
            self.of_downloads(server, |all| {
                all.follow(&parts.desk, server, &parts.pages, &moved, album["name"].as_str().unwrap_or_default());
                Ok(())
            })?;
        }
        self.picks.follow(&moved);
        self.notices.follow(&moved);
        self.videos.follow(&moved);
        moved.in_file(&settings.join("daily-mix.json"));
        self.inbox.anew();
        self.fixes.anew();

        let told = json!({"before": before, "album_id": id, "cover": album["cover"]});
        parts.tell("album", &told);
        self.bring_cover(server, &id, told);
        Ok(())
    }

    /// Has the new cover here in the sizes that an album is shown in without a connection too. One that moves has to be made by Atlas
    /// first: when it has, the pages are told again.
    fn bring_cover(self: &Arc<Self>, server: &Arc<Server>, id: &str, told: Json) {
        let (home, server, id) = (Arc::downgrade(self), server.clone(), id.to_string());
        std::thread::spawn(move || {
            if let (Some(home), Some(cover)) = (home.upgrade(), told["cover"].as_str()) {
                for size in ["400", "whole"] {
                    let _ = home.parts.desk.cover_bytes(&server, &format!("/cover/{cover}/{size}"));
                }
            }
            let begun = std::time::Instant::now();
            while begun.elapsed() < MADE_WITHIN {
                let Some(home) = home.upgrade().filter(|home| home.moving.is_to_come(&id)) else { return };
                if home.moving.has_come(&server, &id) {
                    return home.parts.tell("album", &told);
                }
                drop(home);
                std::thread::sleep(moving::LIST_SOON);
            }
        });
    }
}
