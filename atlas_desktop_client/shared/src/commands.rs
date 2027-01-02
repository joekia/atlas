//! Everything a screen can ask, by the names the pages of the Tauri app use. What comes back is described in the engine, at the
//! function that is called for it.
//!
//! What a page puts on show comes as `{mark, page}`. A page that has something on show sends that mark back as `have` when it asks
//! again, and is told `{same: true}` when the answer has not changed.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use audio_probe::autoplay::Setting;
use audio_probe::catalogue::{Beside, Known};
use audio_probe::player::Said;
use audio_probe::queue::{Queue, Then};
use audio_probe::subsonic::Server;
use audio_probe::system::Press;
use audio_probe::{
    absent, airplay, atlas, awake, browse, catalogue, credits, daily, days, fixes, folders, history, imports, inbox, library, lines, loved, lyrics, media, mixing, months, notices, photos, picks, pins, playlists,
    radio, room, rules, sound, vibe, wishes,
};
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::home::{Home, listed, lock, now, seed};

/// Every name `Home::ask` answers to.
pub const NAMES: &[&str] = &[
    "about", "airplay_volume", "album", "album_set", "album_set_changes", "album_set_cover", "album_set_covers", "album_set_folder", "album_set_jobs", "album_set_name", "album_set_release", "album_set_releases", "album_set_undo", "album_songs", "album_story", "albums", "albums_again", "artist", "artist_look", "artist_missing", "artist_most", "artist_photos", "artist_pick", "artist_story", "artist_top", "artist_videos", "artists", "autoplay",
    "autoplay_set", "available", "backup", "backup_folder", "backup_later", "backup_remind", "backup_start", "backup_stop", "backup_videos", "chain", "chain_ends", "connect", "connect_again", "connect_app", "connect_here", "connect_name", "connect_play", "connect_send", "connect_there", "connected", "download_add", "download_remove", "download_way", "downloads", "downloads_give", "downloads_give_back", "downloads_given", "downloads_missed", "downloads_room", "downloads_take", "explore", "favorites", "fixes", "fixes_count", "fixes_song", "fixes_tell", "folder_delete", "folder_make", "folder_move",
    "folder_rename", "headphones", "headphones_pick", "history", "history_look", "history_more", "history_songs", "imports", "imports_back", "imports_bring", "imports_delete", "imports_one", "inbox", "inbox_count", "inbox_review",
    "inbox_tell", "library", "library_download", "library_keep", "library_pause", "library_retry", "library_sizes", "library_stop", "line", "list_again", "look", "look_bring", "love", "love_mark", "love_song", "lyrics", "month_make", "month_played", "moving_albums", "moving_anew", "moving_cover", "moving_far",
    "moving_small", "notices", "notices_tell", "orbit_library", "person", "pick_font_drop", "pick_fonts", "player_lines", "player_other", "player_press", "player_shuffle", "player_switch", "playlist", "playlist_add", "playlist_back",
    "playlist_cover", "playlist_delete", "playlist_make", "playlist_move", "playlist_pin", "playlist_places", "playlist_put", "playlist_rename", "playlist_take", "playlists", "queue", "queue_add",
    "queue_clear_rest", "queue_ended", "queue_hear", "queue_jump", "queue_mix", "queue_move", "queue_play", "queue_put_back", "queue_remove", "queue_sleep", "queue_undo_clear", "release_ignore", "releases_look",
    "room", "room_ask", "room_set", "rules_offer", "rules_open", "rules_save", "rules_try", "search", "search_lines", "session", "sign_in", "song", "song_keys", "song_past", "song_radio", "songs", "sound_alone",
    "soulseek_change", "soulseek_clear", "soulseek_folder", "soulseek_found", "soulseek_search", "soulseek_take", "sound_out", "sound_pick", "this_day", "this_day_songs", "vibe", "vibe_ready", "video_beside", "video_of", "video_songs",
    "video_trouble", "video_wrong", "wanted_songs", "want_add", "want_again", "want_all", "want_hand_over", "want_none", "want_remove", "waveform", "who_made", "wishes",
];

/// What the Tauri app answers itself: a window's own affair, or bytes, which go another way.
pub const ELSEWHERE: &[(&str, &str)] = &[
    ("badge", "the number on the Dock's icon is the version's to set"),
    ("backup_pick", "the system's own panel for a folder, which the version opens"),
    ("cover_bytes", "`Home::media` gives the bytes"),
    ("first_run", "the Swift app knows the number of the computer's start itself"),
    ("pick_bytes", "`Home::media` gives the bytes"),
    ("pick_file", "`Home::keep_pick` takes the bytes"),
    ("mini", "a window"),
    ("mini_back", "a window"),
    ("mini_pin", "a window"),
    ("mini_pinned", "a window"),
    ("mini_toggle", "a window"),
    ("mini_turn", "a window"),
    ("room_whole", "a window"),
    ("video_shown", "a window; `Home::video_over` is the engine's part of it"),
    ("window_drag", "a window"),
    ("window_row", "a window"),
    ("window_key", "a window, on Windows"),
    ("window_keys", "a window, on Windows"),
    ("window_snaps", "a window, on Windows"),
    ("window_twice", "a window"),
    ("update_alive", "`Home::update_alive`"),
    ("update_restart", "`Home::update_close`, when the app has closed what it has open"),
    ("update_show", "pages, which only the Tauri app has"),
];

/// Answered here too, for the Swift app. The Tauri app brings its pages up to date as well, and answers these itself (`app/src/update.rs`).
pub const UPDATES: [&str; 3] = ["update", "update_check", "update_key"];

/// What changes something of the listener's outside this computer. Refused until `Home::report` is on, as plays are not
/// told either: a version that is being built or tried leaves the library as it is.
pub const WRITES: &[&str] = &[
    "album_set_cover", "album_set_name", "album_set_release", "album_set_undo", "fixes_tell", "folder_delete", "folder_make", "folder_move", "folder_rename", "history_look", "imports_back", "imports_bring", "imports_delete", "inbox_tell", "love", "love_mark", "love_song",
    "month_make", "playlist_add", "playlist_back", "playlist_cover", "playlist_delete", "playlist_make", "playlist_move", "playlist_places", "playlist_put", "playlist_rename", "playlist_take", "release_ignore", "releases_look",
    "rules_save", "soulseek_change", "soulseek_clear", "soulseek_search", "soulseek_take", "video_wrong", "want_add", "want_again", "want_all", "want_hand_over", "want_none", "want_remove",
];

/// What comes after the songs a page has of all songs (`queue_play`).
#[derive(serde::Deserialize)]
struct Rest {
    order: String,
    from: usize,
}

/// What is asked for of the `form` of a search.
#[derive(serde::Deserialize)]
struct More {
    list: String,
    #[serde(default)]
    from: usize,
    #[serde(default)]
    all: bool,
}

const LEAVES_IT: &str = "This version is being tried, and changes nothing in your library yet.";

const NOT_KNOWN: &str = "What is in your library is not known on this device yet. ATLAS reads it by itself when there is a connection.";

pub(crate) type Answer = Result<Json, String>;

/// What came with a question, by name.
pub(crate) struct With(pub Json);

impl With {
    /// Left out and null are the same.
    pub fn get<T: DeserializeOwned>(&self, name: &str) -> Result<T, String> {
        serde_json::from_value(self.0[name].clone()).map_err(|why| format!("\"{name}\" is not what was expected: {why}."))
    }

    pub fn text(&self, name: &str) -> Result<String, String> {
        self.get(name)
    }
}

fn yes(done: Result<(), String>) -> Answer {
    done.map(|()| Json::Null)
}

impl Home {
    /// Answers what a screen asks. An error is a sentence to show. It may wait for the network.
    pub fn ask(self: &Arc<Self>, what: &str, with: Json) -> Answer {
        if WRITES.contains(&what) && !self.parts.reports.load(Ordering::SeqCst) {
            return Err(LEAVES_IT.to_string());
        }
        if !NAMES.contains(&what) && !UPDATES.contains(&what) {
            return Err(format!("Nothing here is called \"{what}\"."));
        }
        let with = With(with);
        let answer = self.of_the_downloads(what, &with).unwrap_or_else(|| self.of_the_player(what, &with));
        // What is downloaded of a playlist goes by what is in it.
        if answer.is_ok() && (what.starts_with("playlist_") || what == "rules_save") && let Ok(id) = with.text("id") {
            self.downloads.changed(&id);
        }
        answer
    }

    /// The queue and the player's keys.
    fn of_the_player(self: &Arc<Self>, what: &str, with: &With) -> Answer {
        let change = |what: &dyn Fn(&mut Queue) -> Result<Then, String>| self.playing.change(what);
        match what {
            // Whoever is signed in, or nobody.
            "update" => Ok(self.update_told()),
            "update_check" => Ok(self.update_check()),
            "update_key" => self.update_key(&with.text("key")?),
            "queue" => Ok(self.playing.told()),
            // These songs take the queue's place, and the one at `at` plays. `from` says where they come from: `{kind, id, name, cover}`.
            // With `rest` they are the beginning of all songs: `{order, from}`, as `songs` has it, for the ones that follow them.
            "queue_play" => {
                let (songs, at, from) = (with.get::<Json>("songs")?, with.get("at")?, with.get::<Json>("from")?);
                let told = change(&|queue| {
                    let then = queue.play(&songs, at)?;
                    queue.come_from(&from);
                    Ok(then)
                })?;
                if let Some(Rest { order, from }) = with.get("rest")? {
                    self.parts.line_up_after(order, from);
                }
                Ok(told)
            }
            // Song Radio: the song plays, or plays on, and songs like it take the place of what was lined up.
            "song_radio" => {
                let songs = radio::songs(&*self.parts.server()?, &with.text("id")?, seed())?;
                let from = with.get::<Option<Json>>("from")?.unwrap_or_default();
                change(&|queue| {
                    let then = queue.radio(&songs)?;
                    queue.come_from(&from);
                    Ok(then)
                })
            }
            // The song at `at` then stands at `to`, counted with it taken out.
            "queue_move" => {
                let (at, to) = (with.get("at")?, with.get("to")?);
                change(&|queue| queue.shift(at, to))
            }
            // Every song after the current one. `queue_undo_clear` brings them back.
            "queue_clear_rest" => change(&Queue::clear_rest),
            "queue_undo_clear" => change(&Queue::undo_clear),
            // The sound stops at the end of the song that plays `minutes` from now, or of this one with 0. Null switches it off.
            "queue_sleep" => {
                let minutes = with.get("minutes")?;
                change(&|queue| queue.sleep(minutes, now().as_secs()))
            }
            // Right after the current one (`next`), or at the end.
            "queue_add" => {
                let (songs, next) = (with.get::<Json>("songs")?, with.get("next")?);
                change(&|queue| queue.add(&songs, next))
            }
            "queue_jump" => {
                let at = with.get("at")?;
                change(&|queue| queue.jump(at))
            }
            "queue_remove" => {
                let at = with.get("at")?;
                change(&|queue| queue.remove(at))
            }
            "queue_put_back" => {
                let (song, serial, at) = (with.get::<Json>("song")?, with.get("serial")?, with.get("at")?);
                change(&|queue| queue.put_back(&song, serial, at))
            }
            // The song counts as played to its end: its video was.
            "queue_ended" => change(&|queue| Ok(queue.ended())),
            "queue_hear" => self.playing.hear(&with.get("song")?, with.get("seconds")?),
            // Songs go over into each other, or no longer, from the one that plays now on.
            "queue_mix" => {
                let on = with.get("on")?;
                self.keep("mix.json", &mixing::keep(on));
                change(&|queue| {
                    queue.set_mixed(on);
                    Ok(Then::Stay)
                })
            }
            "player_press" => self.playing.key(&with.text("what")?, with.get("to")?),
            // Without `on` it is the other of the two. The first time it asks Atlas for the songs' keys.
            "player_shuffle" => match with.get("on")? {
                Some(on) => self.playing.press(Press::Shuffle(on)),
                None => self.playing.shuffle_on(),
            },
            "player_other" => Ok(self.playing.other_says(&with.get::<Said>("said")?)),
            // With `at` the song goes on there. Without it, it begins anew.
            "player_switch" => Ok(match with.get::<Option<f64>>("at")? {
                Some(at) => self.playing.switch_at(with.get("engine")?, at),
                None => self.playing.switch(with.get("engine")?),
            }),
            "player_lines" => Ok(self.playing.lines(with.get("since")?)),
            "love" => self.playing.love(),
            "love_song" => self.playing.love_song(&with.text("id")?, with.get("on")?),
            _ => self.of_this_computer(what, with),
        }
    }

    /// The sound output devices, and which one the engine would play to.
    fn devices(&self) -> Json {
        let chosen = lock(&self.parts.chosen).0.clone();
        sound::devices(listed(), chosen.as_deref())
    }

    /// The same for a screen, with what only Windows has.
    fn sound_out(&self) -> Json {
        #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
        let mut told = self.devices();
        #[cfg(target_os = "windows")]
        {
            told["alone"] = lock(&self.parts.chosen).1.into();
            // The speakers of the house take a second to answer. A page that is told so asks once more.
            let due = airplay::air().is_due();
            told["looks"] = due.into();
            if due {
                std::thread::spawn(|| airplay::air().look(std::time::Duration::from_millis(1500)));
            }
            if let Some(name) = told["plays_to"].as_str().filter(|name| name.ends_with(airplay::MARK)) {
                told["speaker"]["volume"] = airplay::air().volume(name).into();
            }
        }
        told
    }

    fn keep_chosen(&self) {
        let (name, alone) = lock(&self.parts.chosen).clone();
        self.keep("sound-out.json", &sound::keep(name.as_deref(), alone));
    }

    /// The output the engine plays to, or would.
    fn plays_to(&self) -> Option<String> {
        self.devices()["plays_to"].as_str().map(str::to_string)
    }

    fn backup_after(&self, done: Result<(), String>) -> Answer {
        done.map(|()| self.backup.told())
    }

    fn headphones(&self) -> Json {
        lock(&self.headphones).told(self.plays_to().as_deref())
    }

    /// Signing in, the settings, and what is known without asking Navidrome.
    fn of_this_computer(self: &Arc<Self>, what: &str, with: &With) -> Answer {
        let places = &self.parts.places;
        match what {
            "about" => Ok(json!({"name": places.client, "version": places.version, "system": std::env::consts::OS})),
            "session" => Ok(self.session()),
            "sign_in" => self.sign_in(&with.text("address")?, &with.text("user")?, &with.text("password")?),
            "autoplay" => Ok(lock(&self.parts.auto).told()),
            // `strength` is how much the fit counts, from 0 (any song) to 100 (a close fit). It is shuffle's too, from the next time.
            "autoplay_set" => {
                let setting = Setting::new(with.get("on")?, with.get("strength")?);
                *lock(&self.parts.auto) = setting;
                lock(&self.parts.queue).set_fit(setting.strength);
                self.keep("autoplay.json", &setting.keep());
                self.parts.top_up();
                Ok(setting.told())
            }
            "connect" => Ok(self.connected()?.list()),
            // The network changed: what is asked of Atlas is asked anew.
            "connect_again" => {
                self.connected()?.again();
                Ok(Json::Null)
            }
            "connect_app" => {
                self.connected()?.says(with.get("app")?);
                Ok(Json::Null)
            }
            // `place` is where it stands among the other presses (`Home::connect_joins`). Without it, it is the last to have come.
            "connect_send" => {
                let connect = self.connected()?;
                let place = with.get::<Option<u64>>("place")?.unwrap_or_else(|| connect.joins());
                yes(connect.send_as(place, &with.get("what")?))
            }
            "connect_here" => yes(self.connected()?.here(&with.text("device")?)),
            "connect_there" => yes(self.connected()?.there(&with.text("device")?)),
            // Another device plays these, and everything stays as it is here. `songs`, `at` and `from` are as "queue_play" has them.
            "connect_play" => yes(self.connected()?.plays(&with.text("device")?, &with.get("songs")?, with.get("at")?, &with.get::<Option<Json>>("from")?.unwrap_or_default())),
            // This device, or the one with the id `device`.
            "connect_name" => match with.get::<Option<String>>("device")? {
                Some(device) => self.connected()?.rename_there(&device, &with.text("name")?),
                None => self.connected()?.rename(&with.text("name")?),
            },
            "sound_out" => Ok(self.sound_out()),
            // Without a name it is the usual rule again.
            "sound_pick" => {
                let name = with.get::<Option<String>>("name")?.filter(|name| !name.is_empty() && name.len() <= 500);
                // A speaker of the house is reached first: when it can't be, nothing changes, and the error says why.
                #[cfg(target_os = "windows")]
                if let Some(speaker) = name.as_deref().filter(|name| name.ends_with(airplay::MARK)) {
                    airplay::air().reach(speaker)?;
                }
                lock(&self.parts.chosen).0 = name;
                // The song that plays goes on there from its place, without a gap.
                self.deck.move_there();
                self.keep_chosen();
                Ok(self.sound_out())
            }
            // Windows' exclusive mode, from the next song on.
            "sound_alone" => {
                let on = with.get("on")?;
                {
                    let mut chosen = lock(&self.parts.chosen);
                    chosen.1 = chosen.1.map(|_| on);
                }
                self.deck.chosen_anew();
                self.keep_chosen();
                Ok(self.sound_out())
            }
            // How loud the speaker of the house is that is played to, out of 100. It is kept for each one by its name.
            "airplay_volume" => {
                let chosen = lock(&self.parts.chosen).0.clone().filter(|name| name.ends_with(airplay::MARK)).ok_or("No speaker is chosen.")?;
                airplay::air().set_volume(&chosen, with.get("percent")?);
                self.keep("airplay.json", &airplay::air().volumes());
                Ok(Json::Null)
            }
            "headphones" => Ok(self.headphones()),
            // For the output it plays to now. `output` is the one the page shows: another is refused.
            "headphones_pick" => {
                let to = with.get::<Option<String>>("to")?;
                let output = audio_probe::correct::output_for(with.get("output")?, self.plays_to())?;
                let kept = {
                    let mut chosen = lock(&self.headphones);
                    chosen.pick(&output, to.as_deref())?;
                    chosen.clone()
                };
                self.keep("headphones.json", &kept.text());
                self.deck.correct(kept);
                Ok(self.headphones())
            }
            // A copy of everything in a folder: `audio_probe::backup` says what is told.
            "backup" => Ok(self.backup.told()),
            "backup_folder" => self.backup_after(self.backup.choose(with.get::<Option<std::path::PathBuf>>("path")?.as_deref())),
            "backup_videos" => self.backup_after(self.backup.with_videos(with.get("on")?)),
            "backup_remind" => self.backup_after(self.backup.remind(with.get("on")?)),
            "backup_later" => self.backup_after(self.backup.later()),
            "backup_stop" => {
                self.backup.stop();
                Ok(self.backup.told())
            }
            // `checks`: every copy that is there is read again.
            "backup_start" => {
                let signed = self.parts.clone();
                self.backup_after(self.backup.start(self.parts.desk.clone(), move || signed.server().ok(), with.get::<Option<bool>>("checks")?.unwrap_or_default()))
            }
            "room" => Ok(lock(&self.room).setting.told()),
            "room_set" => {
                let setting = room::Setting::new(with.get("on")?, with.get("minutes")?, &with.text("shows")?);
                lock(&self.room).setting = setting;
                self.keep("room.json", &setting.keep());
                Ok(setting.told())
            }
            // Whether the picture for the whole screen is to "come", to "go" or to "stay" as it is. It keeps the screen on meanwhile.
            "room_ask" => {
                // Whether the window is in front is the version's to know.
                let machine = room::Machine { still: awake::still(), front: with.get("front")?, plugged: awake::plugged() };
                let (does, keeps) = lock(&self.room).ask(std::time::Instant::now(), &with.get::<room::Page>("told")?, &machine);
                self.awake.keep(keeps);
                Ok(does.word().into())
            }
            "notices_tell" => self.notices.tell(&with.text("act")?, &with.get::<Option<Vec<String>>>("ids")?.unwrap_or_default()),
            "playlist_pin" => yes(pins::set(&self.pins_file(), &with.text("id")?, with.get("on")?)),
            "artist_pick" => yes(self.picks.set(&with.text("id")?, &with.get("pick")?)),
            "pick_fonts" => self.picks.fonts(),
            "pick_font_drop" => yes(self.picks.drop_font(&with.text("file")?)),
            "video_trouble" => Ok(self.videos.trouble().into()),
            "moving_far" => Ok(json!(self.moving.far())),
            _ => {
                let server = self.parts.server()?;
                self.of_the_library(what, with, &server)
            }
        }
    }

    /// What the list of the library says, while there is no connection.
    fn offline<T>(&self, server: &Server, what: impl FnOnce(&Known) -> Option<T>) -> Option<T> {
        if server.line().up {
            return None;
        }
        what(&*self.catalogue.known(server)?)
    }

    /// A page from Navidrome, else what was kept of it, else the same made from the list of the library.
    fn or_known(&self, server: &Server, page: &str, load: impl FnOnce() -> Answer, known: impl FnOnce(&Known) -> Option<Json>) -> Answer {
        self.parts.pages.page(server, page, load).or_else(|why| self.offline(server, known).ok_or(why))
    }

    /// What `album_page` (album.rs) goes by.
    pub(crate) fn album(&self, server: &Server, id: &str) -> Answer {
        self.or_known(server, &format!("album/{id}"), || browse::album(server, id), |all| all.album(&self.album_now(id.to_string())))
    }

    fn albums(&self, server: &Server, order: &str, from: usize) -> Answer {
        self.or_known(server, &format!("albums/{order}/{from}"), || browse::albums(server, order, from), |all| all.albums(order, from, self.last_before(server, "albums", order, from, browse::PAGE).as_deref()))
    }

    fn songs(&self, server: &Server, order: &str, from: usize) -> Answer {
        self.or_known(server, &format!("songs/{order}/{from}"), || browse::songs(server, order, from), |all| all.songs(order, from, self.last_before(server, "songs", order, from, browse::SONGS_PAGE).as_deref()))
    }

    /// The last one on the page before the one that leaves out the first `from`, when that page was kept: the list goes on behind it.
    fn last_before(&self, server: &Server, kind: &str, order: &str, from: usize, most: usize) -> Option<String> {
        let page = self.parts.pages.page(server, &format!("{kind}/{order}/{}", from.checked_sub(most)?), || Err(String::new())).ok()?;
        Some(page[kind].as_array()?.last()?["id"].as_str()?.to_string())
    }

    fn search(&self, server: &Server, words: &str) -> Answer {
        let here = || (!server.line().up).then(|| self.catalogue.known(server).ok_or(NOT_KNOWN)?.search(&self.parts.desk, server, words));
        // It can turn out only now that there is no connection.
        here().unwrap_or_else(|| self.search_there(server, words).or_else(|why| here().unwrap_or(Err(why))))
    }

    /// What Navidrome finds by name, and with "24/96" in it what the list of the library has of that.
    fn search_there(&self, server: &Server, words: &str) -> Answer {
        if catalogue::asks_for(words).is_none() {
            return browse::search(server, words);
        }
        let (found, loved) = std::thread::scope(|scope| {
            let loved = scope.spawn(|| loved::ids(server));
            (browse::search(server, words), loved.join().ok().flatten())
        });
        let mut found = found?;
        match self.catalogue.known(server) {
            Some(known) => known.add_form(&mut found, words, &Beside::loved(loved.as_ref())),
            None => found["form"] = catalogue::not_yet(words).unwrap_or_default(),
        }
        Ok(found)
    }

    /// More of what `search` has in its `form`.
    fn search_more(&self, server: &Server, words: &str, more: &More) -> Answer {
        let known = self.catalogue.known(server).ok_or(NOT_KNOWN)?;
        if !server.line().up {
            return known.form_part(words, &more.list, more.from, more.all, &known.beside(&self.parts.desk, server));
        }
        known.form_part(words, &more.list, more.from, more.all, &Beside::loved(loved::ids(server).as_ref()))
    }

    /// What Navidrome and Atlas are asked for.
    fn of_the_library(self: &Arc<Self>, what: &str, with: &With, server: &Arc<Server>) -> Answer {
        let (pages, desk) = (&self.parts.pages, &self.parts.desk);
        let have = with.0["have"].as_str();
        // A page that has something on show sends its mark, and is told `{same: true}` when nothing has changed.
        let page = |key: &str, load: &dyn Fn() -> Answer| browse::unless_had(pages.page(server, key, load), have);
        // The same for what can be made from the list of the library when nothing was kept of it.
        let listed = |key: &str, load: &dyn Fn() -> Answer, known: &dyn Fn(&Known) -> Option<Json>| browse::unless_had(self.or_known(server, key, load, known), have);
        // With `saved` only what is kept is told, for a page that is opened for the first time since the start (`Snapshots::at_hand`).
        let album = |id: &str| self.album_page(server, id);
        let artists = || pages.page(server, "artists", || browse::artists(server));
        match what {
            "artists" => listed("artists", &|| browse::artists(server), &|all| Some(all.artists())),
            "artist" => {
                let id = with.text("id")?;
                listed(&format!("artist/{id}"), &|| browse::artist(server, &id), &|all| all.artist(&id))
            }
            "library" => {
                if with.get::<Option<bool>>("saved")? == Some(true) {
                    return Ok(pages.at_hand(server, "library", Some));
                }
                page("library", &|| library::page(server))
            }
            // The next ones, leaving out the first `from`. `order` is "newest", "name" or "artist".
            "albums" => {
                let (order, from) = (with.text("order")?, with.get("from")?);
                browse::unless_had(self.albums(server, &order, from), None)
            }
            // `have` is the marks of the pages it has, in order. When one has changed it is told the first page, to start again from.
            "albums_again" => {
                let (order, have) = (with.text("order")?, with.get::<Vec<String>>("have")?);
                browse::check_albums(&have, |from| self.albums(server, &order, from))
            }
            // All songs or all albums (`list`, as the command for a part of them is called) for a page that has some parts of them: it is
            // told as many again (`browse::check_parts`).
            "list_again" => {
                let (list, order, have) = (with.text("list")?, with.text("order")?, with.get::<Vec<String>>("have")?);
                let load = match list.as_str() {
                    "albums" => Self::albums,
                    "songs" => Self::songs,
                    _ => return Err("That is not a whole list.".to_string()),
                };
                browse::check_parts(&have, |from| load(self, server, &order, from))
            }
            "album" => {
                let id = with.text("id")?;
                browse::unless_had(album(&id), have)
            }
            // Every song of its release, for a page that is drawn already. `songs` are the numbers of those it has.
            "album_songs" => {
                let (id, songs) = (self.album_now(with.text("id")?), with.get::<Vec<String>>("songs")?);
                browse::unless_had(Ok(if server.line().up { absent::on_album(server, &id, &songs) } else { absent::as_it_is("unsure") }), have)
            }
            // `order` is "title", "artist", "newest" or "plays".
            "songs" => {
                let (order, from) = (with.text("order")?, with.get("from")?);
                browse::unless_had(self.songs(server, &order, from), have)
            }
            "song" => {
                let id = with.text("id")?;
                self.offline(server, |all| all.song(&id)).map_or_else(|| browse::song(server, &id), Ok)
            }
            "song_keys" => atlas::keys(server).map(|keys| keys.into_iter().map(|(id, key)| (id, Json::from(key))).collect()),
            // Without a connection the answer has `offline`, and `here` for each song, album and artist: whether it can be played now.
            // With "24/96" and the like among the words the answer has a `form` too: the songs and the albums that are so, out of the
            // list of the library. `more` asks for the next ones of it, `{list, from}` with the list "songs" or "albums", or with `all`
            // for every one.
            "search" => {
                let words = with.text("words")?;
                browse::unless_had(match with.get::<Option<More>>("more")? { Some(more) => self.search_more(server, &words, &more), None => self.search(server, &words) }, have)
            }
            "search_lines" => {
                let (words, list) = (with.text("words")?, with.get::<Option<String>>("all")?);
                Ok(self.offline(server, |all| Some(all.lines(desk, server, pages, &words, list.as_deref()))).unwrap_or_else(|| lines::found(server, &words, list.as_deref())))
            }
            "line" => Ok(browse::line(server)),
            // Why a picture did not load: what an address is answered with, in a line.
            "look" => Ok(media::describe(&media::answer(server, &with.text("path")?, None)).into()),
            // The ones that are here whole. Nothing is fetched to answer this.
            "available" => Ok(with.get::<Vec<String>>("ids")?.into_iter().filter(|id| desk.song_on_disk(server, id)).collect()),
            "lyrics" => {
                lyrics::kept(pages, server, &with.text("id")?).map(|read| lyrics::shown(&read))
            }
            "waveform" => Ok(self.waveforms.of(desk, server, &with.text("id")?)),
            "orbit_library" => audio_probe::orbits::answer(pages, server, have, with.get("saved")?),
            // `day` is today where the person is, like "2026-12-16". With `again` another mix is made for it.
            "explore" => {
                let (day, again) = (with.text("day")?, with.get("again")?);
                if with.get::<Option<bool>>("saved")? == Some(true) {
                    return Ok(pages.at_hand(server, "explore", |page| (page["day"] == day.as_str()).then(|| daily::with_dots(page))));
                }
                let kept = self.parts.places.settings.join("daily-mix.json");
                let told = pages.page(server, "explore", || daily::page(server, &kept, &day, again, self.parts.reports.load(Ordering::SeqCst), seed()));
                browse::unless_had(told.map(daily::with_dots), have)
            }
            // The songs played most since `since` (seconds since 1970), when `month` ("2026-12") began where the person is.
            "month_played" => {
                let (month, since) = (with.text("month")?, with.get("since")?);
                browse::unless_had(pages.page(server, &format!("month/{month}"), || months::played(server, since)), None)
            }
            "month_make" => months::make(server, &with.text("month")?, &with.get::<Vec<String>>("songs")?),
            "vibe_ready" => vibe::ready(server),
            // The songs that fit these words, without the parts in `off` and the songs in `seen`.
            "vibe" => vibe::songs(server, &with.text("words")?, &with.get::<Vec<String>>("off")?, &with.get::<Vec<String>>("seen")?),
            "favorites" => {
                if with.get::<Option<bool>>("saved")? == Some(true) {
                    return Ok(pages.at_hand(server, "favorites", Some));
                }
                page("favorites", &|| loved::page(server))
            }
            "love_mark" => loved::mark(server, &with.text("kind")?, &self.album_now(with.text("id")?), with.get("on")?),
            "video_songs" => self.videos.songs(server),
            "video_of" => self.videos.of(server, &with.text("id")?),
            // Where a song's video stands when the song is at `seconds`, or with `back` the other way round.
            "video_beside" => self.videos.beside(server, &with.text("id")?, with.get("seconds")?, with.get("back")?),
            "artist_videos" => self.videos.of_artist(server, &with.text("id")?),
            "video_wrong" => self.videos.wrong(server, &with.text("id")?, &with.text("name")?, with.get("wrong")?),
            "moving_albums" => self.moving.albums(server),
            "moving_small" => self.moving.small(server, desk, &self.album_now(with.text("id")?)).map(Json::from),
            "moving_cover" => self.moving.of(server, desk, &self.album_now(with.text("id")?)).map(Json::from),
            "moving_anew" => self.moving.anew(server, desk, &with.text("file")?).map(Json::from),
            // An artist's video. The answer comes once all of it is here to be played.
            "look_bring" => yes(self.looks.bring(server, desk, &with.text("file")?)),
            "artist_look" => self.artist_look(server, with),
            "artist_photos" => self.artist_photos(server),
            "album_story" => self.stories.album(server, &self.album_now(with.text("id")?)),
            "artist_story" => self.stories.artist(server, &with.text("name")?, &with.get::<Vec<String>>("albums")?),
            "who_made" => self.credits.song(server, &with.text("id")?),
            "person" => {
                let id = with.text("id")?;
                page(&format!("person/{id}"), &|| self.credits.person(server, &id))
            }
            "chain" => {
                let ask = credits::Ask { from: with.get("from")?, to: with.get("to")?, seen: with.get("seen")?, luck: with.get("luck")?, whole: with.get("whole")? };
                self.credits.chain(server, &artists()?, &ask, &album)
            }
            "chain_ends" => self.credits.chain_ends(server, &artists()?, with.get::<Option<String>>("other")?.as_deref()),
            "connected" => {
                let (id, name, albums) = (with.text("id")?, with.text("name")?, with.get::<Vec<String>>("albums")?);
                pages.page(server, &format!("connected/{id}"), || self.credits.connected(server, &name, &albums))
            }
            _ => self.of_the_lists(what, with, server),
        }
    }

    /// Playlists, what was listened to, and new music.
    fn of_the_lists(self: &Arc<Self>, what: &str, with: &With, server: &Arc<Server>) -> Answer {
        let pages = &self.parts.pages;
        let have = with.0["have"].as_str();
        let ids = || with.get::<Vec<String>>("ids");
        let songs = || with.get::<Vec<String>>("songs");
        // Having Doctor look elsewhere for covers or releases is something that is done (`WRITES`), and hearing what it found is not.
        let looks = |again: bool| if again && !self.parts.reports.load(Ordering::SeqCst) { Err(LEAVES_IT.to_string()) } else { Ok(again) };
        let day = || Ok::<_, String>(wishes::Now { time: with.get("now")?, ahead: with.get("ahead")? });
        match what {
            // Without `audiomuse` the ones AudioMuse made are left out.
            "playlists" => {
                let (audiomuse, pins) = (with.get("audiomuse")?, self.pinned());
                if with.get::<Option<bool>>("saved")? == Some(true) {
                    return Ok(pages.at_hand(server, "playlists", |shelf| Some(playlists::shown(shelf, audiomuse, &pins))));
                }
                let shelf = pages.page(server, "playlists", || playlists::shelf(server));
                browse::unless_had(shelf.map(|shelf| playlists::shown(shelf, audiomuse, &pins)), have)
            }
            // Without a connection it is the copy that was kept, and has `offline`.
            "playlist" => {
                let id = with.text("id")?;
                let page = format!("playlist/{id}");
                let told = |mut list: Json| {
                    list["pinned"] = self.pinned().contains(&id).into();
                    list
                };
                if with.get::<Option<bool>>("saved")? == Some(true) {
                    return Ok(pages.at_hand(server, &page, |list| Some(told(list))));
                }
                browse::unless_had(pages.page_that_says(server, &page, || playlists::one(server, pages, &id)).map(told), have)
            }
            // With a `folder` it goes into that one.
            "playlist_make" => Ok(playlists::into_folder(server, playlists::make(server, &with.text("name")?, &songs()?)?, with.get::<Option<String>>("folder")?.as_deref())),
            "playlist_rename" => playlists::rename(server, &with.text("id")?, &with.text("name")?),
            "playlist_delete" => {
                let id = with.text("id")?;
                let done = playlists::delete(server, &id)?;
                // Its pin goes with it. One that stays shows nowhere.
                let _ = pins::set(&self.pins_file(), &id, false);
                Ok(done)
            }
            "playlist_add" => playlists::add(server, &with.text("id")?, &songs()?),
            "playlist_take" => playlists::take(server, &with.text("id")?, &with.get::<Vec<playlists::Placed>>("songs")?),
            "playlist_back" => playlists::back(server, &with.text("id")?, &with.get::<Vec<playlists::Placed>>("songs")?, with.get("left")?),
            "playlist_places" => playlists::places(server, &with.text("id")?, &with.get::<Vec<playlists::Moved>>("songs")?),
            "playlist_move" => playlists::shift(server, &with.text("id")?, with.get("at")?, &with.text("song")?, with.get("to")?),
            "playlist_cover" => playlists::cover(server, &with.text("id")?, with.get::<Option<Vec<u8>>>("picture")?.as_deref()),
            "playlist_put" => folders::put(server, &with.text("id")?, with.get::<Option<String>>("folder")?.as_deref()),
            "folder_make" => folders::make(server, &with.text("name")?, with.get::<Option<String>>("parent")?.as_deref()),
            "folder_rename" => folders::rename(server, &with.text("id")?, &with.text("name")?),
            "folder_move" => folders::shift(server, &with.text("id")?, with.get::<Option<String>>("parent")?.as_deref()),
            "folder_delete" => folders::delete(server, &with.text("id")?),
            "imports" => browse::unless_had(imports::waiting(server), have),
            "imports_one" => imports::one(server, &with.text("id")?),
            "imports_bring" => imports::bring(server, &ids()?),
            "imports_delete" => imports::delete(server, &ids()?),
            "imports_back" => imports::put_back(server, &ids()?),
            // With no id, what a new one starts from. The library is read meanwhile, for `rules_try`.
            "rules_open" => {
                self.shelf.forget();
                let (shelf, warm) = (self.shelf.clone(), server.clone());
                std::thread::spawn(move || shelf.warm(&warm));
                rules::open(server, with.get::<Option<String>>("id")?.as_deref())
            }
            "rules_try" => rules::tried(server, &self.shelf, &with.get("draft")?, i64::try_from(now().as_secs()).unwrap_or(0)),
            "rules_offer" => rules::offers(server, &self.shelf, &with.text("about")?, &with.text("typed")?, with.get::<Option<String>>("but")?.as_deref()),
            "rules_save" => {
                let (id, folder) = (with.get::<Option<String>>("id")?, with.get::<Option<String>>("folder")?);
                let made = rules::save(server, id.as_deref(), &with.text("name")?, &with.get("draft")?, &with.get("was")?)?;
                Ok(playlists::into_folder(server, made, folder.as_deref().filter(|_| id.is_none())))
            }
            "history" => self.history.page(server, &question(with)?),
            "history_more" => self.history.more(server, &question(with)?, with.get::<Option<usize>>("from")?.unwrap_or_default(), with.get("before")?),
            "history_look" => self.history.look(server),
            "history_songs" => {
                let album = |id: &str| self.album_page(server, id);
                match with.get("at")? {
                    Some(at) => self.history.sitting(server, at, &album),
                    None => self.history.songs(server, &with.get::<Option<Vec<String>>>("ids")?.unwrap_or_default(), &album),
                }
            }
            "this_day" => self.history.this_day(server, with.get("now")?, &days::Zone::new(with.get("zone")?)),
            "this_day_songs" => {
                let album = |id: &str| self.album_page(server, id);
                let (once, missing) = (with.get::<Option<bool>>("once")? == Some(true), with.get::<Option<bool>>("missing")? == Some(true));
                self.history.day_again(server, with.get("day")?, &days::Zone::new(with.get("zone")?), once, missing, &album)
            }
            "song_past" => {
                let (id, [title, artist, album]) = (with.text("id")?, with.get::<[String; 3]>("names")?);
                let before = self.listens.before(&id);
                self.history.song(server, &history::Song { id, title, artist, album }, with.get("now")?, &days::Zone::new(with.get("zone")?), before)
            }
            "wishes" => {
                let day = day()?;
                // What is kept for when there is no connection is what Atlas said, not the words for the day it was.
                browse::unless_had(pages.page(server, "wishes", || wishes::ask(server, &self.credits)).map(|all| wishes::told(&all, day)), have)
            }
            "artist_missing" => {
                let (id, name, albums) = (with.text("id")?, with.text("name")?, with.get::<Vec<String>>("albums")?);
                pages.page(server, &format!("missing/{id}"), || wishes::missing(server, &self.credits, &name, &albums))
            }
            "artist_top" => {
                let (id, name, albums) = (with.text("id")?, with.text("name")?, with.get::<Vec<String>>("albums")?);
                pages.page(server, &format!("top/{id}"), || wishes::top(server, &self.credits, &name, &albums))
            }
            // And the ones that were played most here, for where `artist_top` is null.
            "artist_most" => {
                let id = with.text("id")?;
                pages.page(server, &format!("most/{id}"), || browse::most_played(server, &id))
            }
            "wanted_songs" => wishes::wanted(server, &with.get::<Vec<Json>>("songs")?),
            "want_add" => wishes::want(server, &with.get("what")?),
            "want_remove" => wishes::unwant(server, &with.text("id")?),
            // All songs of an imported playlist that are not here, by Atlas's id for it. `want_none` takes them off again.
            "want_all" => absent::want_all(server, &with.text("list")?),
            "want_none" => absent::unwant_all(server, &ids()?),
            // Kept from deepcrate, for somebody to find by hand, or given to it.
            "want_hand_over" => wishes::hand_over(server, &with.text("id")?, with.get("mine")?),
            "want_again" => wishes::try_again(server, &with.text("id")?),
            "release_ignore" => wishes::ignore(server, &with.get("what")?, with.get("on")?),
            "releases_look" => wishes::look_again(server),
            "inbox" => {
                let day = day()?;
                browse::unless_had(self.inbox.ask(server, &self.fixes).map(|all| inbox::told(&all, day)), have)
            }
            "inbox_count" => self.inbox.count(server),
            "inbox_review" => browse::unless_had(inbox::review(server, &with.text("key")?, || self.fixes.albums(server, fixes::ALBUMS_NOW)), have),
            "inbox_tell" => self.inbox.tell(server, &with.get("what")?),
            // What came in and what is new. It leaves out whoever does not answer, and has the list without a connection too.
            "notices" => {
                let asked = notices::Asked { ready: with.get("ready")?, running: with.get("running")?, open: with.get::<Option<_>>("open")?.unwrap_or_default(), kept: with.get::<Option<_>>("kept")?.unwrap_or_default() };
                let jobs = if asked.kept { None } else { self.album_jobs(server).ok() };
                Ok(self.notices.ask(server, &self.inbox, &self.credits, &self.fixes, jobs, &asked, day()?))
            }
            "fixes" => {
                let day = day()?;
                browse::unless_had(self.fixes.ask(server).map(|all| fixes::told(&all, day)), have)
            }
            "fixes_count" => self.fixes.count(server),
            "fixes_tell" => self.fixes.tell(server, &with.get("what")?).inspect(|answer| self.playing.swapped(&answer["swapped"])),
            "fixes_song" => fixes::hear(server, &with.get("song")?),
            // An album's own settings (`album`).
            "album_set" => {
                let day = day()?;
                self.of_album(server, &with.text("id")?, |id| self.albums.told(server, id, day))
            }
            "album_set_folder" => {
                let (title, disambig) = (with.text("title")?, with.text("disambig")?);
                self.of_album(server, &with.text("id")?, |id| self.albums.folder(server, id, &title, &disambig))
            }
            "album_set_covers" => {
                let (again, day) = (looks(with.get::<Option<_>>("again")?.unwrap_or_default())?, day()?);
                self.of_album(server, &with.text("id")?, |id| self.albums.covers(server, id, again, day))
            }
            "album_set_releases" => {
                // With words it looks, and without them it tells what was found.
                let words = with.get::<Option<String>>("words")?;
                let again = looks(words.is_some() || with.get::<Option<_>>("again")?.unwrap_or_default())?;
                self.of_album(server, &with.text("id")?, |id| self.albums.releases(server, id, words.as_deref(), again))
            }
            "album_set_changes" => {
                let key = with.text("key")?;
                self.of_album(server, &with.text("id")?, |id| self.albums.changes(server, id, &key))
            }
            "album_set_name" => {
                let (title, disambig) = (with.text("title")?, with.text("disambig")?);
                self.of_album(server, &with.text("id")?, |id| self.albums.press(server, "name", json!({"id": id, "title": title, "disambig": disambig})))
            }
            "album_set_cover" => {
                let (key, moving) = (with.text("key")?, with.get::<bool>("moving")?);
                self.of_album(server, &with.text("id")?, |id| self.albums.press(server, "cover", json!({"id": id, "key": key, "moving": moving})))
            }
            "album_set_release" => {
                let key = with.text("key")?;
                self.of_album(server, &with.text("id")?, |id| self.albums.press(server, "release", json!({"id": id, "key": key})))
            }
            "album_set_undo" => self.albums.press(server, "undo", json!({"job": with.text("job")?})),
            "album_set_jobs" => self.album_jobs(server),
            "soulseek_search" => inbox::search(server, &with.get("what")?),
            "soulseek_found" => browse::unless_had(inbox::found(server, &with.text("id")?), have),
            "soulseek_folder" => inbox::folder(server, &with.text("user")?, &with.text("dir")?),
            "soulseek_take" => inbox::take(server, &with.text("user")?, &with.text("dir")?, &with.text("search")?, with.get("whole")?),
            "soulseek_change" => inbox::change(server, &with.text("act")?, &with.text("user")?, &with.text("dir")?),
            "soulseek_clear" => inbox::clear(server, &with.text("what")?),
            _ => Err(format!("Nothing here answers to \"{what}\".")),
        }
    }

    fn pins_file(&self) -> std::path::PathBuf {
        self.parts.places.settings.join("pins.json")
    }

    /// The pinned playlists, for a page that is there without them too.
    fn pinned(&self) -> Vec<String> {
        pins::read(&self.pins_file()).unwrap_or_else(|why| {
            eprintln!("{why}");
            Vec::new()
        })
    }

    /// What Atlas found for an artist's page, and over it what is picked by hand.
    fn artist_look(&self, server: &Server, with: &With) -> Answer {
        let pick = self.picks.of(&with.text("id")?).unwrap_or_else(|why| {
            eprintln!("{why}");
            Json::Null
        });
        match self.looks.of(server, &with.text("name")?, &with.get::<Vec<String>>("albums")?) {
            Ok(look) => Ok(picks::dress(&look, &pick)),
            // The pick is here, whether Atlas can be asked or not.
            Err(why) if pick.as_object().is_some_and(|parts| !parts.is_empty()) => {
                eprintln!("{why}");
                Ok(picks::dress(&Json::Null, &pick))
            }
            Err(why) => Err(why),
        }
    }

    /// What stands for each artist on the Artists tab. The small photos are then brought in quietly, one after the other.
    fn artist_photos(&self, server: &Arc<Server>) -> Answer {
        static BRINGING: Mutex<()> = Mutex::new(());
        let mut all = self.parts.pages.page(server, "artist-photos", || photos::of_all(server, &self.looks))?;
        let files = photos::files(&all);
        let picks = self.picks.all().unwrap_or_else(|why| {
            eprintln!("{why}");
            Default::default()
        });
        photos::picked(&mut all, &picks);
        let (server, looks, desk) = (server.clone(), self.looks.clone(), self.parts.desk.clone());
        std::thread::spawn(move || {
            // One round at a time, and none without the line.
            let Ok(_mine) = BRINGING.try_lock() else { return };
            for file in files {
                if let Err(why) = looks.bring(&server, &desk, &file) {
                    eprintln!("Photos of the artists: {why}");
                    if !server.line().up {
                        return;
                    }
                }
            }
        });
        Ok(all)
    }

    /// Keeps a font or a picture that was chosen by hand, from its bytes.
    pub fn keep_pick(&self, font: bool, name: &str, bytes: &[u8]) -> Answer {
        self.picks.keep(font, name, bytes)
    }

    /// No music video is on show any more: nothing more of it is fetched.
    pub fn video_over(&self) {
        self.videos.over();
    }
}

/// `zone` says from when on the page's clock is how many minutes ahead of UTC.
fn question(with: &With) -> Result<history::Question, String> {
    Ok(history::Question { typed: with.text("typed")?, now: with.get("now")?, zone: days::Zone::new(with.get("zone")?), year: with.get("year")? })
}
