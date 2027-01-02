//! What a screen asks of the downloads, and what an app hands over to its system, which fetches while ATLAS is closed.
//!
//! Most of it works before anybody is signed in, as when iOS opens the app in the background for what it has fetched: these ask
//! nobody anything.

use std::sync::Arc;

use audio_probe::downloads::Downloads;
use audio_probe::subsonic::Server;
use serde_json::{Value as Json, json};

use crate::commands::{Answer, With};
use crate::home::Home;

impl Home {
    /// None when it is no question about the downloads.
    pub(crate) fn of_the_downloads(&self, what: &str, with: &With) -> Option<Answer> {
        let whose = || if matches!(what, "downloads" | "library_pause" | "library_keep" | "library_retry" | "library_stop") || what.starts_with("downloads_") { self.holder() } else { self.parts.server() };
        let is_one = what == "downloads" || ["download_", "downloads_", "library_"].iter().any(|start| what.starts_with(start));
        is_one.then(|| self.answers_of_downloads(what, with, &whose()?))
    }

    fn answers_of_downloads(&self, what: &str, with: &With, server: &Arc<Server>) -> Answer {
        let (desk, all) = (&self.parts.desk, &self.downloads);
        self.open_downloads(server);
        match what {
            // As many songs for the system to fetch: `[{id, mark, address, bytes}]`. They are its own from then on, also after a restart.
            "downloads_give" => return Ok(all.give(desk, server, with.get("most")?)),
            "downloads_given" => return Ok(all.given()),
            "downloads_give_back" => all.give_back(&with.get::<Vec<String>>("ids")?),
            // One that has come is moved from `path`: `{taken, why}`.
            "downloads_take" => return Ok(all.take(desk, server, &with.text("id")?, &with.text("mark")?, with.text("path")?.as_ref())),
            "downloads_missed" => all.missed(&with.text("id")?, &with.text("mark")?, with.get("status")?),
            "downloads_room" => all.room(with.get("free")?),
            "library_sizes" => return all.library_sizes(server),
            _ => return self.changes_downloads(what, with, server),
        }
        self.fetch_downloads();
        Ok(Json::Null)
    }

    /// Does something with the downloads, and says how they stand. The list is there from the first time this is asked. An app that
    /// never does has no downloads, and nothing of theirs on its disk.
    fn changes_downloads(&self, what: &str, with: &With, server: &Server) -> Answer {
        let (pages, desk, all): (_, _, &Downloads) = (&self.parts.pages, &self.parts.desk, &self.downloads);
        match what {
            "downloads" => {}
            "download_add" => all.add(desk, server, pages, with.get("kind")?, &self.album_now(with.text("id")?), &with.text("name")?)?,
            "download_remove" => all.remove(desk, server, pages, with.get("kind")?, &self.album_now(with.text("id")?))?,
            // Whether songs come as they are ("raw") or made small ("small"), and whether downloads may be fetched now.
            "download_way" => {
                desk.come_small(self.parts.server().ok().as_ref(), with.text("way")? == "small");
                all.may_fetch(with.get("fetches")?);
            }
            // All of it, as "opus" or "whole". What is there already stays in the form it has.
            "library_download" => all.library_download(desk, server, pages, with.get("form")?)?,
            "library_pause" => all.library_pause(with.get("on")?),
            "library_keep" => all.library_keep(with.get("on")?),
            "library_retry" => all.library_retry(),
            // Whether the songs that came stay.
            "library_stop" => all.library_stop(desk, server, pages, with.get("keep")?)?,
            _ => return Err(format!("Nothing here is called \"{what}\".")),
        }
        if matches!(what, "download_remove" | "library_stop") {
            self.catalogue.forget_here();
        }
        self.fetch_downloads();
        let told = all.told(desk, server);
        let is_same = with.0["turn"].as_str().is_some_and(|turn| told["turn"] == turn);
        Ok(if is_same { json!({"turn": told["turn"], "same": true}) } else { told })
    }
}
