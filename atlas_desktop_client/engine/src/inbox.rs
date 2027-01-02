//! New music: what is found on Soulseek, how far each download is, and what waits in the Inbox until it is in the library.
//!
//! Atlas does the asking on Soulseek, through slskd (`slskd_view`, `slskd_search` and `slskd_action` in its
//! `server/atlas.py`). Library Doctor looks through everything that comes in and has the Inbox, where beets says which album
//! each folder is (`doctor/doctor_inbox.py`). Here all of it is sorted and put in words. A search, a download and an import
//! only ever follow a press.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::atlas::Who;
use crate::browse::Json;
use crate::fixes::{self, Fixes};
use crate::subsonic::{AlbumOrder, Server};
use crate::when;
use crate::wishes::{Now, is_an_id};

const PATIENCE: Duration = Duration::from_secs(20);
/// For what Atlas has to ask of somebody on Soulseek first: they get 40 seconds, and slskd another 60 to line it up.
const LONG: Duration = Duration::from_secs(110);
/// For how long a finished download is still told of, in seconds: until Doctor has looked at it and it waits in the Inbox.
const DONE: i64 = 900;
/// How many imports, thrown out folders and searches are told of.
const CAME: usize = 12;
const OUT: usize = 20;
const SEARCHES: usize = 8;
/// How many of the albums Navidrome added last are looked through for the ones that were imported.
const NEWEST: usize = 80;
/// How long what seldom changes is used again: the imports, what was thrown out, and those albums.
const SLOW: Duration = Duration::from_secs(45);
/// What a copy without loss ends in.
const LOSSLESS: [&str; 8] = ["flac", "wav", "aif", "aiff", "alac", "ape", "wv", "dsf"];

/// What is kept between two askings.
#[derive(Default)]
pub struct Inbox {
    /// What Doctor gives a page to send back with everything it is to do. It has another one after each start.
    token: Mutex<Option<String>>,
    slow: Mutex<Kept>,
}

/// What seldom changes, and how often something was pressed: what was asked for before a press is old after it.
#[derive(Default)]
struct Kept {
    pressed: u64,
    slow: Option<Slow>,
    /// The bundles as Atlas told them last (`Bundle`). While it does not answer, a folder still belongs where it did.
    bundles: Json,
}

/// What seldom changes, with when it was asked for, and what the Inbox was like then.
struct Slow {
    asked: Instant,
    mark: String,
    past: Value,
    bin: Value,
    albums: Json,
}

impl Slow {
    fn tell(&self, all: &mut Json) {
        all["past"] = self.past["imports"].clone();
        all["bin"] = self.bin["batches"].clone();
        all["albums"] = self.albums.clone();
    }
}

impl Inbox {
    /// All there is for the Inbox page, for `told` to put in words. When only one of the two answers, the other's part is
    /// missing and `why` has the reason. When neither does, there is nothing to show. `fixes` keeps all of Navidrome's albums,
    /// for an import that went into an old one.
    pub fn ask(&self, server: &Server, fixes: &Fixes) -> Result<Json, String> {
        let of = |who: Who, path: &str| who.asked(server, path, PATIENCE).and_then(|(status, answer)| if status == 200 { Ok(answer) } else { Err(who.refused(status, &answer)) });
        let (inbox, soulseek, searches, wants) = thread::scope(|all| {
            let (inbox, soulseek, wants) = (all.spawn(|| of(Who::Doctor, "/api/inbox")), all.spawn(|| of(Who::Atlas, "/api/slskd")), all.spawn(|| of(Who::Atlas, "/api/wants")));
            let searches = of(Who::Atlas, "/api/slskd/searches");
            let stopped = |_| Err("Asking stopped part way.".to_string());
            (inbox.join().unwrap_or_else(stopped), soulseek.join().unwrap_or_else(stopped), searches, wants.join().unwrap_or_else(stopped))
        });
        if let (Err(why), Err(_)) = (&inbox, &soulseek) {
            return Err(why.clone());
        }
        let bundles = self.bundles(wants.as_ref().ok());
        let mut all = json!({"searches": searches.unwrap_or_default()["searches"], "wants": wants.unwrap_or_default()["items"], "bundles": bundles});
        match inbox {
            Ok(inbox) => {
                let mark = json!([inbox["recent"], inbox["counts"]]).to_string();
                self.slowly(server, fixes, mark, &of, &mut all);
                all["inbox"] = inbox;
            }
            Err(why) => all["inbox_why"] = why.into(),
        }
        match soulseek {
            Ok(soulseek) => all["soulseek"] = soulseek,
            Err(why) => all["soulseek_why"] = why.into(),
        }
        Ok(all)
    }

    /// The bundles in what Atlas answered, or the last it told when it did not or does not know yet. Null until it did.
    fn bundles(&self, wants: Option<&Value>) -> Json {
        let mut kept = self.kept();
        if let Some(wants) = wants {
            // An older Atlas says nothing of bundles: there are none then. One that has just started says null until it knows.
            match wants.get("bundles") {
                Some(Value::Null) => (),
                told => kept.bundles = told.and_then(Value::as_array).cloned().unwrap_or_default().into(),
            }
        }
        kept.bundles.clone()
    }

    /// How many albums wait in the Inbox for somebody to look: `{waiting, ready}`. What Doctor is still at does not count, and
    /// a bundle counts as one.
    pub fn count(&self, server: &Server) -> Result<Json, String> {
        self.short(server).map(|(inbox, bundles)| counted(&inbox, &Bundle::all(&bundles, &inbox)))
    }

    /// Doctor's Inbox, and the bundles as Atlas told them last.
    pub(crate) fn short(&self, server: &Server) -> Result<(Value, Json), String> {
        let (inbox, wants) = thread::scope(|all| {
            let wants = all.spawn(|| Who::Atlas.asked(server, "/api/wants", PATIENCE).ok().filter(|(status, _)| *status == 200).map(|(_, wants)| wants));
            (Who::Doctor.asked(server, "/api/inbox", PATIENCE), wants.join().ok().flatten())
        });
        let bundles = self.bundles(wants.as_ref());
        let (status, inbox) = inbox?;
        if status == 200 { Ok((inbox, bundles)) } else { Err(Who::Doctor.refused(status, &inbox)) }
    }

    /// Adds what was imported and what was thrown out.
    fn slowly(&self, server: &Server, fixes: &Fixes, mark: String, of: &dyn Fn(Who, &str) -> Result<Value, String>, all: &mut Json) {
        // Never held while somebody is asked: whatever is pressed meanwhile would wait for the answers.
        let mut kept = self.kept();
        if !kept.slow.as_ref().is_some_and(|slow| slow.mark == mark && slow.asked.elapsed() < SLOW) {
            let pressed = kept.pressed;
            drop(kept);
            let (past, bin) = (of(Who::Doctor, "/api/inbox/history"), of(Who::Doctor, "/api/bin"));
            let slow = Slow { asked: Instant::now(), mark, past: past.unwrap_or_default(), bin: bin.unwrap_or_default(), albums: albums_of_imports(server, fixes, fixes::ALBUMS) };
            slow.tell(all);
            kept = self.kept();
            if kept.pressed == pressed {
                kept.slow = Some(slow);
            }
        } else if let Some(slow) = &kept.slow {
            slow.tell(all);
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.slow.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The albums are others than they were: one has another number.
    pub fn anew(&self) {
        self.kept().slow = None;
    }

    /// Has Doctor do something. `what` says what under `act`:
    ///
    /// - `import`: `key`, `picks` (`{number of the album in the folder: id of the release, "asis" or "skip"}`), `dup` ("replace",
    ///   "keep", "merge" or "skip"), `replace`, the numbers of the albums that the page said would go, and with "merge" `same`, the
    ///   files that are the song that was asked about (`ask` of `review`)
    /// - `ready`: `keys`, folders that need no look
    /// - `bundle`: `keys`, folders of one bundle (`told`). Doctor takes those that can go in without a look, and says why it
    ///   left the others
    /// - `look`: `key`, and in `words` a link to the release, "Artist - Album", or nothing to look the same way again
    /// - `out`: `keys`, to the trash. `out-file`: `key` and `file`
    /// - `apart`: `key`, a folder Doctor put together from several downloads. Each song goes back to the folder it came in
    /// - `undo`: an import, by its `id`. `restore`: something in the trash, by its `id`
    ///
    /// Comes back with Doctor's own words, and for a bundle with what was left: `{said}`.
    pub fn tell(&self, server: &Server, what: &Json) -> Result<Json, String> {
        let mut body = match what["act"].as_str().unwrap_or_default() {
            "import" => {
                let picks = what["picks"].as_object().filter(|picks| !picks.is_empty()).ok_or("No release was picked.")?;
                let choice: Vec<String> = picks.iter().map(|(n, id)| format!("{n}={}", id.as_str().unwrap_or("skip"))).collect();
                let mut body = json!({"op": "inbox_import", "key": what["key"], "choice": choice, "dup": what["dup"].as_str().unwrap_or("skip"), "set": []});
                if body["dup"] == "replace" {
                    body["replace"] = what["replace"].as_array().cloned().unwrap_or_default().into();
                }
                if let Some(same) = what["same"].as_array().filter(|same| body["dup"] == "merge" && !same.is_empty()) {
                    body["same"] = same.clone().into();
                }
                body
            }
            "ready" => json!({"op": "inbox_import_best", "keys": what["keys"]}),
            "bundle" => json!({"op": "inbox_import_bundle", "keys": what["keys"]}),
            "look" => looked_for(what),
            "out" => json!({"op": "inbox_trash", "keys": what["keys"]}),
            "out-file" => json!({"op": "inbox_trash_file", "key": what["key"], "rel": what["file"]}),
            "apart" => json!({"op": "inbox_split", "key": what["key"]}),
            "undo" => json!({"op": "inbox_undo", "id": what["id"]}),
            "restore" => json!({"op": "bin_restore", "id": what["id"]}),
            _ => return Err("The Inbox does not know how to do that.".to_string()),
        };
        let answer = have_doctor(server, &self.token, &mut body);
        let mut kept = self.kept();
        kept.pressed += 1;
        kept.slow = None;
        drop(kept);
        answer.map(|answer| json!({"said": in_a_line([Some(text(&answer["msg"]).to_string()), what_was_left(&answer["left"])])}))
    }
}

/// The albums that what was imported can be in, for `in_navidrome`: those Navidrome added last, and all the others, which may
/// be as old as `good`. One that joined an older album, or took its place, is among those.
pub(crate) fn albums_of_imports(server: &Server, fixes: &Fixes, good: Duration) -> Json {
    let newest = server.albums(AlbumOrder::Newest, NEWEST, 0).unwrap_or_default();
    let mut albums: Vec<Json> = newest.iter().map(|album| json!({"id": album.id, "name": album.name, "artist": album.artist, "year": album.year})).collect();
    if let Json::Array(all) = fixes.albums(server, good) {
        albums.extend(all);
    }
    albums.into()
}

/// Why Doctor left folders of a bundle alone, when it did: "Left: 1 needs a look, 2 are in your library already".
fn what_was_left(left: &Value) -> Option<String> {
    let many = |whys: &[&str]| left.as_array().into_iter().flatten().filter(|one| one["why"].as_str().is_some_and(|why| whys.contains(&why))).count();
    let words = [(many(&["look"]), "needs a look", "need a look"), (many(&["here"]), "is in your library already", "are in your library already"), (many(&["waits"]), "is not checked yet", "are not checked yet"), (many(&["gone"]), "is not in the Inbox any more", "are not in the Inbox any more")];
    let words: Vec<String> = words.into_iter().filter(|(many, ..)| *many > 0).map(|(many, one, more)| format!("{many} {}", if many == 1 { one } else { more })).collect();
    (!words.is_empty()).then(|| format!("Left: {}", words.join(", ")))
}

/// Has Doctor do what is in `body`, and comes back with its answer. `token` is what it gives a page to send back with
/// everything it is to do: it is asked for when there is none, and it goes in the body here.
pub(crate) fn have_doctor(server: &Server, token: &Mutex<Option<String>>, body: &mut Json) -> Result<Value, String> {
    // Only read or written, never held while Doctor is at work: one thing that takes long would hold up all that is pressed after it.
    let kept = || token.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // It may have started again since it gave its token. Then it did nothing, and says so.
    for again in [true, false] {
        let had = kept().clone();
        let mine = match had {
            Some(mine) => mine,
            None => {
                let (status, state) = Who::Doctor.asked(server, "/api/state", LONG)?;
                let new = state["token"].as_str().filter(|_| status == 200).ok_or("Library Doctor answered, but not with what is needed to have it do something.")?.to_string();
                *kept() = Some(new.clone());
                new
            }
        };
        body["token"] = mine.as_str().into();
        let (status, answer) = Who::Doctor.sent(server, "/api/action", body, LONG)?;
        if status == 409 && answer["stale"] == true {
            // Another press may have been given the new one already.
            kept().take_if(|kept| *kept == mine);
            if again {
                continue;
            }
        }
        // What it could not do, it says in its own words, sometimes with "Error:" in front, and sometimes as if all were well.
        let said = text(&answer["msg"]);
        let no = said.strip_prefix("Error: ").or_else(|| said.strip_prefix("Refused: "));
        // A job begins with the name of the album, which may be anything: "Nothing Was the Same is being renamed."
        let begun = answer["job"].is_object() || answer["looking"] == true;
        return if status == 200 && (begun || no.is_none() && !is_a_no(said)) {
            Ok(answer)
        } else if said.is_empty() {
            Err(Who::Doctor.refused(status, &answer))
        } else {
            Err(capital(no.unwrap_or(said)))
        };
    }
    Err("Library Doctor keeps starting again. Try once more in a moment.".to_string())
}

/// Doctor's ways to say that nothing was done.
fn is_a_no(said: &str) -> bool {
    ["That ", "Nothing ", "The old file isn't", "Unknown action", "Atlas didn't take it", "This album", "Cover Art Archive has no", "Group already"].iter().any(|start| said.starts_with(start))
}

/// How to look a folder up: by a link or an id, by an artist and an album, or as before.
fn looked_for(what: &Json) -> Json {
    let words = what["words"].as_str().unwrap_or_default().trim();
    let mut body = json!({"op": "inbox_lookup", "key": what["key"]});
    let small = words.to_ascii_lowercase();
    let has_an_id = (0..small.len()).any(|at| small.get(at..at + 36).is_some_and(is_an_id));
    if words.is_empty() {
        return body;
    }
    if has_an_id || small.contains("spotify.") || small.starts_with("spotify:") {
        body["id"] = words.into();
    } else if let Some((artist, album)) = [" - ", " – ", " — "].iter().find_map(|dash| words.split_once(dash)) {
        body["artist"] = artist.trim().into();
        body["album"] = album.trim().into();
    } else {
        body["album"] = words.into();
    }
    body
}

/// A folder that waits for somebody to look. Doctor is done with it.
fn does_wait(one: &Value) -> bool {
    matches!(one["state"].as_str(), Some("ready" | "dupe" | "look" | "nomatch" | "error")) && !is_busy(&one["job"])
}

/// The folders that wait, one by one, and how many albums that is.
pub(crate) fn keys_that_wait(inbox: &Value) -> impl Iterator<Item = &str> {
    inbox["items"].as_array().into_iter().flatten().filter(|one| does_wait(one)).map(|one| text(&one["key"]))
}

pub(crate) fn that_wait(inbox: &Value, bundles: &Json) -> u64 {
    number(&counted(inbox, &Bundle::all(bundles, inbox))["waiting"])
}

/// Doctor puts something into the library, or has more in line.
pub(crate) fn is_importing(inbox: &Value) -> bool {
    let has_more = inbox["queued"].as_array().is_some_and(|queued| !queued.is_empty());
    has_more || !inbox["running"].is_null() || inbox["items"].as_array().into_iter().flatten().any(|one| one["job"]["op"] == "import" && is_busy(&one["job"]))
}

/// How the Inbox stands. It is another one after everything that Doctor did.
pub(crate) fn mark_of(inbox: &Value) -> String {
    let keys: Vec<&Value> = inbox["items"].as_array().into_iter().flatten().map(|one| &one["key"]).collect();
    json!([inbox["recent"], inbox["counts"], keys]).to_string()
}

fn counted(inbox: &Value, bundles: &[Bundle]) -> Json {
    let some: Vec<&Value> = inbox["items"].as_array().into_iter().flatten().filter(|one| does_wait(one) && whose_bundle(bundles, one).is_none()).collect();
    let bundled = bundles.iter().filter(|bundle| bundle.folders.iter().any(|one| does_wait(one)));
    let ready = bundles.iter().filter(|bundle| !bundle.can_go_in().is_empty()).count();
    json!({"waiting": some.len() + bundled.count(), "ready": some.iter().filter(|one| one["state"] == "ready").count() + ready})
}

/// What "Get all" of a playlist asked for, as Atlas tells it (`bundles` of `api/wants`), with the folders of it that wait in
/// the Inbox. Atlas and Doctor answer at different moments: a folder only one of them knows of is not in it.
struct Bundle<'a> {
    told: &'a Value,
    folders: Vec<&'a Value>,
}

impl<'a> Bundle<'a> {
    /// A folder that is in two of them belongs to the first. A bundle with no folder of its own and nothing on its way is
    /// left out. So is each one while Doctor is too old to say which folders can go in (`single`): they stand by themselves then.
    fn all(told: &'a Value, inbox: &'a Value) -> Vec<Bundle<'a>> {
        let items: Vec<&Value> = inbox["items"].as_array().into_iter().flatten().collect();
        if items.iter().any(|one| one.get("single").is_none()) {
            return Vec::new();
        }
        let mut taken: Vec<&Value> = Vec::new();
        let of_one = |told: &'a Value| {
            let keys: Vec<&Value> = told["keys"].as_array().into_iter().flatten().collect();
            let folders: Vec<&Value> = items.iter().copied().filter(|one| keys.contains(&&one["key"]) && !taken.contains(&&one["key"])).collect();
            taken.extend(folders.iter().map(|one| &one["key"]));
            Bundle { told, folders }
        };
        told.as_array().into_iter().flatten().filter(|one| one["id"].is_string()).map(of_one).filter(|one| !one.folders.is_empty() || number(&one.told["coming"]) > 0).collect()
    }

    fn many(&self, singles: &[&str]) -> usize {
        self.folders.iter().filter(|one| !is_busy(&one["job"]) && one["single"].as_str().is_some_and(|single| singles.contains(&single))).count()
    }

    /// The folders that need no look: the song comes in as it is, or joins the album that is there.
    fn can_go_in(&self) -> Vec<&'a Value> {
        self.folders.iter().filter(|one| !is_busy(&one["job"]) && matches!(one["single"].as_str(), Some("ready" | "merge"))).map(|one| &one["key"]).collect()
    }

    fn tell(&self) -> Json {
        let (of, coming, failed) = (number(&self.told["of"]), number(&self.told["coming"]), number(&self.told["failed"]));
        // In the library or in the Inbox: all that is neither on its way nor given up.
        let here = of.saturating_sub(coming + failed);
        let look = self.many(&["look", "here"]) as u64;
        let some = |many: u64, words: String| (many > 0).then_some(words);
        let words = in_a_line([Some(format!("{here} of {of} here")), some(coming, format!("{coming} on {} way", if coming == 1 { "its" } else { "their" })), some(look, format!("{look} {} a look", if look == 1 { "needs" } else { "need" })), some(failed, format!("{failed} not found"))]);
        let jobs = |state: fn(&Value) -> bool| self.folders.iter().filter(|one| state(&one["job"]) && one["job"]["op"] == "import").count();
        let (busy, failed) = (jobs(is_busy), jobs(|job| !is_busy(job) && !a_job(job).1.is_empty()));
        json!({
            "id": self.told["id"], "name": self.told["name"], "list": self.told["nd"], "words": words, "keys": self.can_go_in(), "folders": self.folders.iter().map(|one| &one["key"]).collect::<Vec<_>>(),
            "doing": if busy > 0 { format!("Importing {busy}") } else { String::new() }, "failed": if failed > 0 { format!("{} didn't go in", songs(failed as u64)) } else { String::new() },
        })
    }
}

fn whose_bundle<'b>(bundles: &'b [Bundle], folder: &Value) -> Option<&'b Bundle<'b>> {
    bundles.iter().find(|bundle| bundle.folders.iter().any(|one| one["key"] == folder["key"]))
}

fn is_busy(job: &Value) -> bool {
    matches!(job["state"].as_str(), Some("queued" | "running"))
}

/// The Inbox page, out of what `Inbox::ask` came back with:
/// `{waiting, ready, about, count, bundles, moving, came, out, days, searches, soulseek, inbox_why, busy}`.
///
/// `waiting` is each folder in the Inbox, the last one that came first: `{key, title, artist, folder, sleeve, state, words,
/// facts, percent, doing, failed}`. `state` is Doctor's, and `words` what it comes down to. Before them stand the downloads
/// that Doctor has not checked yet, with the state "coming": nothing can be done with those. `ready` has the keys of those
/// that need no look, `about` says how many there are of each kind, and `count` is the number for the tab.
///
/// `bundles` is what "Get all" of a playlist asked for, until all of it is in: `{id, name, list, words, keys, folders, doing,
/// failed}`. `list` is Navidrome's id of the playlist, for its cover, or null. `folders` are the keys of its folders in `waiting`, and
/// `keys` those of them that can go in now, all with one press (`bundle` of `Inbox::tell`). Each of its folders has the
/// bundle's id as `bundle`, and is neither in `ready` nor in `about`: its card says how it stands. `into` says which album its
/// song goes into, in words: "Into Low Orbit · 2019", or "Best match: …" where that is not settled. `bundles` is missing while Atlas
/// has not told of any since the start: then each folder stands by itself.
///
/// `moving` is what is on its way: `{user, dir, title, artist, sleeve, want, state, words, facts, percent, files}`,
/// and what came in the last minutes. When deepcrate gets it for the wishlist, `want` is its place there, and it goes
/// by the name it has on the wishlist. Else it goes by its folder's. `came` is what was imported last: `{id, title, artist, album, words, day, undo, doing}`, where `album`
/// is Navidrome's id once it has it. `out` is what was thrown out and can be put back, for `days`: `{id, title, words, doing}`.
/// Both have `failed` when the last try to bring one back came to nothing. `searches` are the last ones: `{id, words, line,
/// running}`. `soulseek` is `{on, words, gone}`. While `busy`, it is worth asking again soon.
///
/// When Doctor did not answer, `inbox_why` says why, and there is no `count` and no `days`: how many wait is not known then,
/// which is not the same as none. `soulseek.gone` says that Atlas did not, and `searches` is missing when it did not tell them.
pub fn told(all: &Json, now: Now) -> Json {
    let inbox = &all["inbox"];
    let mut items: Vec<&Value> = inbox["items"].as_array().into_iter().flatten().collect();
    items.sort_by_key(|one| Reverse(one["changed"].as_f64().unwrap_or(0.0) as i64));
    let bundles = Bundle::all(&all["bundles"], inbox);
    let alone: Vec<&Value> = items.iter().copied().filter(|one| whose_bundle(&bundles, one).is_none()).collect();
    let ready: Vec<&Value> = alone.iter().filter(|one| one["state"] == "ready" && !is_busy(&one["job"])).map(|one| &one["key"]).collect();

    let downloads = || all["soulseek"]["downloads"].as_array().into_iter().flatten();
    let is_done = |one: &&Value| one["state"] == "done";
    let wants = on_their_way(&all["wants"]);
    let moving: Vec<Json> = downloads().filter(|one| !is_done(one) || now.time - one["at"].as_i64().unwrap_or(0) < DONE).map(|one| a_download(one, &wants, now)).collect();

    // Doctor waits until nothing more comes into a folder, and checks it then. One that Soulseek still sends songs for is on
    // its way, and is told of there.
    let is_moving = |one: &Value| downloads().any(|other| other["folder"] == one["name"] && matches!(other["state"].as_str(), Some("active" | "queued")));
    let coming: Vec<&Value> = inbox["coming"].as_array().into_iter().flatten().filter(|one| !is_moving(one)).collect();
    let waiting: Vec<Json> = coming.iter().map(|one| a_coming(one, now)).chain(items.iter().map(|one| a_folder(one, whose_bundle(&bundles, one), now))).collect();
    let unchecked = coming.iter().filter(|one| one["state"] != "failed").count();
    let mut about = how_they_stand(&alone);
    if unchecked > 0 {
        about.push(format!("{unchecked} being checked"));
    }

    let back = Back::of(inbox);

    let past: Vec<&Value> = all["past"].as_array().into_iter().flatten().filter(|one| one["undone"].is_null()).collect();
    // Artists have more than one album of the same name. Then its year says which one it is.
    let is_one_of_two = |one: &Value| {
        let this = &one["albums"][0];
        past.iter().flat_map(|other| other["albums"].as_array().into_iter().flatten()).any(|other| other["album"] == this["album"] && other["albumartist"] == this["albumartist"] && other["year"] != this["year"])
    };
    let came: Vec<Json> = past.iter().take(CAME).map(|one| an_import(one, in_navidrome(&all["albums"], &one["albums"][0], is_one_of_two(one)), back.doing(&one["id"]), back.failed(&one["id"]), now)).collect();
    let out: Vec<Json> = (all["bin"].as_array().into_iter().flatten())
        .filter_map(|one| {
            let from = match one["origin"].as_str()? {
                "inbox" => "Thrown out",
                "file" => "Taken out of a folder",
                "leftovers" if number(&one["audio"]) > 0 => "Left over after an import",
                _ => return None,
            };
            let title = text(&one["label"]);
            Some(in_the_trash(one, title.strip_prefix("leftovers of ").unwrap_or(title), from, &back, now))
        })
        .take(OUT)
        .collect();

    let searches: Vec<Json> = (all["searches"].as_array().into_iter().flatten().take(SEARCHES))
        .map(|one| {
            let (running, people) = (one["done"] != true, number(&one["people"]));
            let line = if running { format!("Searching · {} so far", people_of(people)) } else { format!("{} · {}", people_of(people), in_words(&now.since(whole(&one["started"])))) };
            json!({"id": one["id"], "words": one["q"], "line": line, "running": running})
        })
        .collect();
    let status = &all["soulseek"]["status"];
    let on = status["loggedIn"] == true;
    let soulseek = match all["soulseek_why"].as_str() {
        Some(why) => why.to_string(),
        None if on => "Signed in to Soulseek".to_string(),
        None => "Not signed in to Soulseek just now".to_string(),
    };
    let busy = moving.iter().any(|one| matches!(one["state"].as_str(), Some("active" | "queued")))
        || items.iter().any(|one| one["state"] == "waiting" || one["looking"] == true || is_busy(&one["job"]))
        || unchecked > 0
        || !back.jobs.is_empty()
        || searches.iter().any(|one| one["running"] == true);
    json!({
        "waiting": waiting, "ready": ready, "about": about, "count": inbox.is_object().then(|| counted(inbox, &bundles)), "bundles": all["bundles"].is_array().then(|| bundles.iter().map(Bundle::tell).collect::<Vec<_>>()), "moving": moving, "came": came, "out": out,
        "days": inbox.is_object().then(|| whole(&inbox["trashDays"]).max(1)), "searches": all["searches"].is_array().then_some(searches), "soulseek": {"on": on, "words": soulseek, "gone": !all["soulseek"].is_object()},
        "inbox_why": all["inbox_why"], "busy": busy,
    })
}

/// What Doctor is at that has no folder in the Inbox of its own: something on its way back.
pub(crate) struct Back<'a> {
    inbox: &'a Value,
    pub(crate) jobs: Vec<&'a str>,
}

impl<'a> Back<'a> {
    pub(crate) fn of(inbox: &'a Value) -> Back<'a> {
        let jobs = std::iter::once(&inbox["running"]).chain(inbox["queued"].as_array().into_iter().flatten()).filter_map(|job| job["hid"].as_str().or(job["bid"].as_str())).collect();
        Back { inbox, jobs }
    }

    fn doing(&self, id: &Value) -> bool {
        self.jobs.iter().any(|job| id == job)
    }

    /// That it could not bring something back is only told among the last things it did.
    fn failed(&self, id: &Value) -> String {
        let last = self.inbox["recent"].as_array().into_iter().flatten().rfind(|job| !id.is_null() && (job["hid"] == *id || job["bid"] == *id));
        last.filter(|job| job["state"] == "failed" && !self.doing(id)).map(|job| text(&job["msg"]).trim_start_matches("Error: ").to_string()).unwrap_or_default()
    }
}

/// Something in Doctor's trash that can be put back. `from` says how it got there: "Thrown out".
pub(crate) fn in_the_trash(one: &Value, title: &str, from: &str, back: &Back, now: Now) -> Json {
    let left = one["daysLeft"].as_f64().unwrap_or(0.0).ceil() as i64;
    let words = [format!("{from} {}", in_words(&now.since(whole(&one["created"])))), songs(number(&one["audio"])), size(number(&one["size"])), if left < 1 { "goes today".to_string() } else { format!("{left} {} left", if left == 1 { "day" } else { "days" }) }];
    json!({"id": one["id"], "title": title, "words": in_a_line(words.map(Some)), "doing": if back.doing(&one["id"]) { "Putting it back" } else { "" }, "failed": back.failed(&one["id"])})
}

/// A download that is here and that Doctor has not checked yet. It has no key of Doctor's, only its folder's name.
fn a_coming(one: &Value, now: Now) -> Json {
    let (words, doing) = match one["state"].as_str() {
        Some("failed") => ("Doctor could not check it", ""),
        Some("checking") => ("", "Doctor is checking it"),
        _ => ("", "Doctor checks it soon"),
    };
    let facts = [Some(songs(number(&one["files"]))), Some(size(number(&one["size"]))), Some(in_words(&now.since(whole(&one["since"]))))];
    json!({
        "key": format!("coming/{}", text(&one["name"])), "title": one["name"], "artist": null, "folder": one["name"], "sleeve": null,
        "state": "coming", "words": words, "facts": in_a_line(facts), "percent": null, "doing": doing, "failed": "",
    })
}

/// A folder in the Inbox, with what beets makes of it. One of a bundle was asked for as a song: the rest of its album is not
/// missing, so how alike it is says nothing, and Doctor says how the song itself stands (`single`).
fn a_folder(one: &Value, bundle: Option<&Bundle>, now: Now) -> Json {
    let best: Vec<&Value> = one["best"].as_array().into_iter().flatten().collect();
    let first = best.first().filter(|first| first["none"] != true);
    let more = best.len().saturating_sub(1);
    let sum = |name: &str| best.iter().map(|one| number(&one[name])).sum::<u64>();
    let percent = best.iter().map(|one| number(&one["pct"])).min().filter(|_| first.is_some());
    let (missing, astray) = (sum("missing"), sum("misplaced"));
    let single = bundle.and_then(|_| one["single"].as_str());
    // Which album its song goes into is Doctor's to say. It is not always the one beets likes best.
    let goes = Some(&one["into"]).filter(|goes| bundle.is_some() && goes["album"].is_string());
    let words = match one["state"].as_str().unwrap_or_default() {
        _ if single.is_some() => match single.unwrap_or_default() {
            "ready" => "Ready",
            "merge" => "Joins the album you have",
            "here" => "In your library already",
            _ => "Needs a look",
        }
        .to_string(),
        "ready" => "Ready".to_string(),
        "dupe" => "You have this already".to_string(),
        "nomatch" => "Nobody knows this release".to_string(),
        "waiting" => "Being looked up".to_string(),
        "error" => "The lookup failed".to_string(),
        "empty" => "There is no music in it".to_string(),
        _ if missing > 0 => format!("{} missing", songs(missing)),
        _ if astray > 0 => format!("{astray} {} on the wrong track", if astray == 1 { "file is" } else { "files are" }),
        _ => "Needs a look".to_string(),
    };
    // In a bundle a folder goes by the song that was asked for, and says which album that goes into.
    let song = bundle.and_then(|_| one["song"].as_str());
    let title = match first {
        _ if song.is_some() => song.unwrap_or_default().to_string(),
        Some(first) if more > 0 => format!("{} and {more} more", text(&first["album"])),
        Some(first) => text(&first["album"]).to_string(),
        None => text(&one["name"]).to_string(),
    };
    let year_of = |album: &Value| Some(number(&album["year"])).filter(|year| *year > 0).map(|year| year.to_string());
    let of = goes.or(first.copied());
    let into = of.filter(|album| bundle.is_some() && album["album"].is_string()).map(|album| {
        let how = match goes {
            Some(_) if single == Some("here") => "On",
            Some(_) => "Into",
            None => "Best match:",
        };
        format!("{how} {}", in_a_line([Some(text(&album["album"]).to_string()), year_of(album)]))
    });
    let year = first.filter(|_| bundle.is_none()).and_then(|first| year_of(first));
    let together = Some(put_together(one)).filter(|many| *many > 1).map(|many| format!("{many} downloads in one"));
    let facts = [year, song.is_none().then(|| songs(number(&one["files"]))), together, quality(&one["quality"]), Some(size(number(&one["size"]))), Some(in_words(&now.since(whole(&one["changed"]))))];
    let (doing, failed) = a_job(&one["job"]);
    json!({
        "key": one["key"], "title": title, "artist": of.map(|album| album["artist"].clone()), "into": into, "folder": one["name"], "sleeve": of.and_then(|album| album["rg"].as_str()).filter(|id| is_an_id(id)),
        "state": one["state"], "words": words, "facts": in_a_line(facts), "percent": percent.filter(|_| bundle.is_none()), "doing": doing, "failed": failed,
        "bundle": bundle.map(|bundle| &bundle.told["id"]),
    })
}

/// How many downloads Doctor put together in a folder: songs of one album that came one by one.
fn put_together(one: &Value) -> u64 {
    number(&one["bundle"]["downloads"])
}

/// What Doctor is doing with a folder, and what it could not do. Each is empty when there is no such thing. An import that
/// is over has its folder still there when Doctor would not do it, which it calls done and gives its reason, or when a part
/// of it was left (`what_stayed`).
fn a_job(job: &Value) -> (String, String) {
    let what = match job["op"].as_str() {
        Some("import") => "Importing",
        Some("trash") => "Throwing it out",
        Some("undo" | "restore") => "Putting it back",
        _ => "Working on it",
    };
    match job["state"].as_str() {
        Some("queued") => (format!("{what} next"), String::new()),
        Some("running") => (what.to_string(), String::new()),
        Some("failed") => (String::new(), text(&job["msg"]).trim_start_matches("Error: ").to_string()),
        Some("done") if job["op"] == "import" => {
            let said = text(&job["msg"]);
            (String::new(), if ["Imported", "Added"].iter().any(|start| said.starts_with(start)) { what_stayed(said) } else { said.to_string() })
        }
        _ => (String::new(), String::new()),
    }
}

/// What an import that went well left in its folder, out of Doctor's words for it: "Added 3 songs to …: it now has 12. 1 stayed
/// in the Inbox, because it isn’t on the release you have: “Nanou2”.", or "Imported … (1 album(s) in the folder skipped)."
fn what_stayed(said: &str) -> String {
    let songs = said.find(" stayed in the Inbox, because ").map(|at| said[said[..at].rfind(' ').map_or(0, |space| space + 1)..].to_string());
    let albums = said.split_once(" album(s) in the folder skipped)").and_then(|(before, _)| before.rsplit_once('(')?.1.parse::<u64>().ok());
    songs.or_else(|| albums.map(|many| format!("{} in this folder {} still here.", plural(many, "album", "albums"), if many == 1 { "was skipped, and is" } else { "were skipped, and are" }))).unwrap_or_default()
}

/// Something on the wishlist that deepcrate is getting, with its title and its artist as `spaced` words.
struct Wanted<'a> {
    want: &'a Value,
    title: String,
    artist: String,
}

fn on_their_way(wants: &Value) -> Vec<Wanted<'_>> {
    let comes = |one: &&Value| one["have"].is_null() && one["hold"] != true && matches!(one["dl"]["state"].as_str(), Some("queued" | "downloading" | "checking"));
    let wanted = |want| Wanted { want, title: spaced(text(&want["title"])), artist: spaced(text(&want["artist"])) };
    wants.as_array().into_iter().flatten().filter(comes).map(wanted).filter(|one| !one.title.trim().is_empty() && !one.artist.trim().is_empty()).collect()
}

/// What on the wishlist a download is for. Nobody says so: it is an album when its folder has the names of both, and a song
/// when one of its files has the title. The longest title wins, for a folder with "Portal" in it and "Portal Live".
fn whose<'a>(one: &Value, files: &[&Value], wants: &[Wanted<'a>]) -> Option<&'a Value> {
    if wants.is_empty() {
        return None;
    }
    let dir = spaced(text(&one["dir"]));
    let names: Vec<String> = files.iter().map(|file| spaced(text(&file["name"]))).collect();
    let is_it = |wanted: &&Wanted| {
        let in_a_file = |words: &str| names.iter().any(|name| name.contains(words));
        let title = if wanted.want["kind"] == "song" { in_a_file(&wanted.title) } else { dir.contains(&wanted.title) };
        title && (dir.contains(&wanted.artist) || in_a_file(&wanted.artist))
    };
    wants.iter().filter(is_it).max_by_key(|wanted| wanted.title.len()).map(|wanted| wanted.want)
}

/// A name as plain words with a space on either side of each, so that "19" is not found in "2019".
fn spaced(name: &str) -> String {
    let words: String = when::plain(name).chars().map(|one| if one.is_alphanumeric() { one } else { ' ' }).collect();
    format!(" {} ", words.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// How many folders there are of each kind, in words: "2 ready", "1 you have already". What Doctor is moving says so itself.
fn how_they_stand(items: &[&Value]) -> Vec<String> {
    let many = |states: &[&str]| items.iter().filter(|one| !is_busy(&one["job"]) && one["state"].as_str().is_some_and(|state| states.contains(&state))).count();
    let (ready, have, look, unknown) = (many(&["ready"]), many(&["dupe"]), many(&["look", "nomatch", "error"]), many(&["waiting"]));
    let words = [(ready, "ready"), (have, "you have already"), (look, if look == 1 { "needs a look" } else { "need a look" }), (unknown, "being looked up")];
    words.into_iter().filter(|(many, _)| *many > 0).map(|(many, what)| format!("{many} {what}")).collect()
}

/// A folder that is asked for on Soulseek, and how far it is.
fn a_download(one: &Value, wants: &[Wanted], now: Now) -> Json {
    let files: Vec<&Value> = one["files"].as_array().into_iter().flatten().collect();
    let want = whose(one, &files, wants);
    let count = |state: &str| number(&one["count"][state]);
    let (done, failed, all) = (count("done"), count("failed"), files.len() as u64);
    let (got, whole_size, speed) = (number(&one["got"]), number(&one["size"]), number(&one["speed"]));
    let state = one["state"].as_str().unwrap_or_default();
    let place = files.iter().filter_map(|file| file["place"].as_u64()).min();
    let user = text(&one["user"]);
    let words = match state {
        "active" => {
            let left = whole_size.saturating_sub(got).checked_div(speed).map(time_left);
            in_a_line([Some(format!("{done} of {all} here")), left, (speed > 0).then(|| self::speed(speed))])
        }
        "queued" => place.filter(|place| *place > 0).map_or_else(|| format!("Waiting for {user}"), |place| format!("Number {place} in line at {user}")),
        "done" => format!("All here {}", in_words(&now.since(whole(&one["at"])))),
        _ => {
            let mut whys: Vec<&str> = files.iter().filter_map(|file| file["why"].as_str()).filter(|why| !why.is_empty()).collect();
            whys.sort_unstable();
            whys.dedup();
            let why = whys.join(", ");
            if done == 0 { format!("Nothing came: {why}") } else { format!("{done} of {all} here, {failed} not: {why}") }
        }
    };
    let rows: Vec<Json> = (files.iter())
        .map(|file| {
            let (got, whole_size) = (number(&file["got"]), number(&file["size"]));
            let words = match file["state"].as_str() {
                Some("done") => "Here".to_string(),
                Some("failed") => capital(text(&file["why"])),
                Some("active") => format!("{}%", percent(got, whole_size)),
                _ => file["place"].as_u64().filter(|place| *place > 0).map_or_else(|| "Waiting".to_string(), |place| format!("Number {place} in line")),
            };
            json!({"name": file["name"], "size": size(whole_size), "state": file["state"], "words": words, "percent": if file["state"] == "done" { 100 } else { percent(got, whole_size) }})
        })
        .collect();
    let kinds = files.iter().filter_map(|file| kind_of(text(&file["name"])));
    let facts = [most_common(kinds).map(|kind| kind.to_uppercase()), Some(plural(all, "file", "files")), Some(size(whole_size)), Some(format!("from {user}"))];
    json!({
        "user": user, "dir": one["dir"], "title": want.map_or(&one["folder"], |want| &want["title"]), "artist": want.map(|want| &want["artist"]), "want": want.map(|want| &want["id"]),
        "sleeve": want.filter(|want| want["kind"] == "album").and_then(|want| want["mbid"].as_str()).filter(|id| is_an_id(id)), "state": state, "words": words, "facts": in_a_line(facts),
        "percent": if state == "done" { 100 } else { percent(got, whole_size) }, "files": rows,
    })
}

/// An import: what came into the library with it, and whether it can still be undone.
pub(crate) fn an_import(one: &Value, album: Option<String>, doing: bool, failed: String, now: Now) -> Json {
    let all: Vec<&Value> = one["albums"].as_array().into_iter().flatten().collect();
    let first = all.first().copied().unwrap_or(&Value::Null);
    let (title, artist) = (text(&first["album"]), text(&first["albumartist"]));
    // What became of its songs when they were to join an album: a song that fits nowhere in it keeps both apart.
    let merged = one["merged"].as_array().filter(|merged| !merged.is_empty());
    let sum = |name: &str| merged.into_iter().flatten().map(|one| number(&one[name])).sum::<u64>();
    let words = match merged {
        Some(_) if sum("kept") > 0 => format!("Beside the copy you had: {} not fit into it", if sum("kept") == 1 { "1 song did".to_string() } else { format!("{} songs did", sum("kept")) }),
        Some(_) if sum("moved") > 0 => format!("{} joined the album you had", songs(sum("moved"))),
        Some(_) => "You had all of its songs already".to_string(),
        None if !one["replaced"].is_null() => "In place of the copy you had".to_string(),
        None if one["dup"] == "keep" => "Beside the copy you had".to_string(),
        None => String::new(),
    };
    let named = if title.is_empty() { text(&one["name"]).to_string() } else if all.len() > 1 { format!("{title} and {} more", all.len() - 1) } else { title.to_string() };
    json!({
        "id": one["id"], "title": named, "artist": artist, "album": album, "words": words, "day": now.since(whole(&one["at"])),
        "undo": one["undoable"] == true && !doing, "doing": if doing { "Putting it back in the Inbox" } else { "" }, "failed": failed,
    })
}

/// Navidrome's id for an album of the library, once it has it. It may add which edition it is behind the name. With
/// `strictly`, the year has to be the same too. Of two that are the same in all that, it is the one with as many songs, where
/// that is known.
pub(crate) fn in_navidrome(albums: &Value, this: &Value, strictly: bool) -> Option<String> {
    let (title, artist, year) = (text(&this["album"]).to_lowercase(), text(&this["albumartist"]).to_lowercase(), number(&this["year"]));
    let is_it = |name: &str| name == title || name.strip_prefix(&title).is_some_and(|rest| rest.starts_with(" (") || rest.starts_with(" ["));
    let as_many = |album: &Value| number(&this["tracks"]) == number(&album["songs"]);
    let mut same: Vec<(bool, bool, usize, &str)> = (albums.as_array()?.iter())
        .filter(|_| !title.is_empty())
        .filter(|album| text(&album["artist"]).to_lowercase() == artist)
        .filter_map(|album| Some((number(&album["year"]) != year, !as_many(album), album["name"].as_str()?.to_lowercase(), album["id"].as_str()?)))
        .filter(|(another_year, _, name, _)| is_it(name) && !(strictly && *another_year))
        .map(|(another_year, not_as_many, name, id)| (another_year, not_as_many, name.len(), id))
        .collect();
    same.sort_unstable();
    same.first().map(|(.., id)| id.to_string())
}

/// Starts a search on Soulseek, for `words` as they were typed, or for a `title` by an `artist`: `{id, words}`. The same
/// words asked again while they are still being looked for are followed, and not asked twice.
pub fn search(server: &Server, what: &Json) -> Result<Json, String> {
    let words = match what["words"].as_str() {
        Some(words) => words.split_whitespace().collect::<Vec<_>>().join(" "),
        None => words_of(&format!("{} {}", text(&what["artist"]), text(&what["title"]))),
    };
    let answer = atlas(server, &json!({"action": "search", "q": words}), PATIENCE)?;
    let id = answer["id"].as_str().filter(|id| is_an_id(id)).ok_or("Atlas did not say which search it is.")?;
    Ok(json!({"id": id, "words": words}))
}

/// A name as it is looked for: on Soulseek a word with a dash in front is one that must not be there, and what is between
/// two words may be anything.
fn words_of(name: &str) -> String {
    let plain: String = name.chars().map(|one| if one.is_alphanumeric() { one } else if matches!(one, '\'' | '’') { '\'' } else { ' ' }).collect();
    let words = plain.split_whitespace().filter(|word| *word != "'").collect::<Vec<_>>().join(" ");
    if words.chars().count() < 3 { name.split_whitespace().collect::<Vec<_>>().join(" ") } else { words }
}

/// What a search found so far:
/// `{id, words, line, running, lossless: [...], lossy: [...]}`, the best one first in both. Each is a folder of somebody's:
/// `{user, dir, title, parent, quality, fine, facts, line, free, state, songs, files, order, list}`. `fine` is true for more
/// than a CD holds. `order` has the place of each when they are sorted by `quality`, `size` and `speed`. `state` is how
/// far it is when it was asked for already. `list` has the songs that were found in it: `{name, size, time}`.
pub fn found(server: &Server, id: &str) -> Result<Json, String> {
    if !is_an_id(id) {
        return Err("That search isn't there any more.".to_string());
    }
    let (found, soulseek) = thread::scope(|both| {
        let found = both.spawn(|| Who::Atlas.asked(server, &format!("/api/slskd/search/{id}"), PATIENCE));
        let soulseek = Who::Atlas.asked(server, "/api/slskd", PATIENCE);
        (found.join().unwrap_or_else(|_| Err("Asking stopped part way.".to_string())), soulseek)
    });
    let (status, found) = found?;
    match status {
        200 => {}
        404 => return Err("Soulseek's answers to this search are gone. Search again.".to_string()),
        _ => return Err(Who::Atlas.refused(status, &found)),
    }
    let moving: HashMap<(String, String), String> = (soulseek.map(|(_, all)| all).unwrap_or_default()["downloads"].as_array().into_iter().flatten())
        .map(|one| ((text(&one["user"]).to_string(), text(&one["dir"]).to_string()), text(&one["state"]).to_string()))
        .collect();
    let all: Vec<&Value> = found["results"].as_array().into_iter().flatten().collect();
    // The place of each one when they stand in another order, the best of equals first.
    let places = |much: &dyn Fn(&Value) -> (u64, u64)| {
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by_key(|at| Reverse(much(all[*at])));
        let mut places = vec![0; all.len()];
        for (place, at) in order.into_iter().enumerate() {
            places[at] = place;
        }
        places
    };
    let by_quality = places(&|one| (number(&one["depth"]) * 1_000_000 + number(&one["rate"]), number(&one["kbps"])));
    let by_size = places(&|one| (number(&one["size"]), 0));
    let by_speed = places(&|one| (number(&one["speed"]), 0));
    let (mut lossless, mut lossy) = (Vec::new(), Vec::new());
    for (at, one) in all.iter().enumerate() {
        let rank = one["rank"].as_f64().unwrap_or(0.0);
        let (free, queue, speed) = (one["free"] == true, number(&one["queue"]), number(&one["speed"]));
        let line = in_a_line([Some(if free { "Free now".to_string() } else { plural(queue, "person in line", "people in line") }), (speed > 0).then(|| self::speed(speed))]);
        let facts = in_a_line([songs(number(&one["songs"])), time(number(&one["length"])), size(number(&one["size"]))].map(Some));
        let card = json!({
            "user": one["user"], "dir": one["dir"], "title": one["folder"], "parent": one["parent"], "quality": one["quality"], "fine": rank >= 5.0,
            "facts": facts, "line": line, "free": free, "songs": one["songs"], "files": one["files"],
            "state": moving.get(&(text(&one["user"]).to_string(), text(&one["dir"]).to_string())),
            "order": {"quality": by_quality[at], "size": by_size[at], "speed": by_speed[at]}, "list": some_files(&one["list"]),
        });
        if rank >= 4.0 { &mut lossless } else { &mut lossy }.push(card);
    }
    let (running, people) = (found["done"] != true, number(&found["people"]));
    let line = format!("{} answered{}", people_of(people), if running { " so far" } else { "" });
    Ok(json!({"id": id, "words": found["q"], "line": line, "running": running, "lossless": lossless, "lossy": lossy}))
}

/// Everything in a folder of somebody's, asked from them now: `{songs, files, facts, list, others}`.
pub fn folder(server: &Server, user: &str, dir: &str) -> Result<Json, String> {
    let all = atlas(server, &json!({"action": "browse", "user": user, "dir": dir}), LONG)?;
    let facts = in_a_line([songs(number(&all["songs"])), size(number(&all["size"]))].map(Some));
    Ok(json!({"songs": all["songs"], "files": all["files"], "facts": facts, "list": some_files(&all["list"]), "others": some_files(&all["other"])}))
}

/// Asks somebody for the files a search found in a folder of theirs, or for all of the folder: `{said}`.
pub fn take(server: &Server, user: &str, dir: &str, search: &str, all_of_it: bool) -> Result<Json, String> {
    said(atlas(server, &json!({"action": "get", "user": user, "dir": dir, "search": search, "whole": all_of_it}), LONG)?)
}

/// Stops a download ("stop"), asks again for what did not come ("again"), or takes it off the list ("off"): `{said}`.
pub fn change(server: &Server, act: &str, user: &str, dir: &str) -> Result<Json, String> {
    let action = match act {
        "stop" => "cancel",
        "again" => "retry",
        "off" => "forget",
        _ => return Err("A download can only be stopped, asked for again, or taken off the list.".to_string()),
    };
    said(atlas(server, &json!({"action": action, "user": user, "dir": dir}), LONG)?)
}

/// Takes every download that is done off the list ("done"), every search ("searches"), or one search, by its id. No file
/// is touched.
///
/// slskd's own way to clear its list also takes what failed, and the files that are here of an album that is still on its
/// way. So the ones that are done go one by one, unless there is nothing else.
pub fn clear(server: &Server, what: &str) -> Result<Json, String> {
    let body = match what {
        "done" => {
            let (status, all) = Who::Atlas.asked(server, "/api/slskd", PATIENCE)?;
            if status != 200 {
                return Err(Who::Atlas.refused(status, &all));
            }
            let all = all["downloads"].as_array().cloned().unwrap_or_default();
            let done: Vec<&Value> = all.iter().filter(|one| one["state"] == "done").collect();
            if done.len() < all.len() {
                let off: Vec<_> = done.iter().map(|one| atlas(server, &json!({"action": "forget", "user": one["user"], "dir": one["dir"]}), LONG)).collect();
                let said = format!("Took {} off the list. The files stay where they are.", plural(done.len() as u64, "download", "downloads"));
                return off.into_iter().collect::<Result<Vec<_>, _>>().map(|_| json!({"said": said}));
            }
            json!({"action": "clear"})
        }
        "searches" => json!({"action": "clear-searches"}),
        id if is_an_id(id) => json!({"action": "forget-search", "id": id}),
        _ => return Err("That search isn't there any more.".to_string()),
    };
    said(atlas(server, &body, LONG)?)
}

/// Has Atlas do something on Soulseek.
fn atlas(server: &Server, body: &Json, patience: Duration) -> Result<Value, String> {
    let (status, answer) = Who::Atlas.sent(server, "/api/slskd", body, patience)?;
    if status == 200 { Ok(answer) } else { Err(answer["error"].as_str().map_or_else(|| Who::Atlas.refused(status, &answer), str::to_string)) }
}

fn said(answer: Value) -> Result<Json, String> {
    Ok(json!({"said": answer["msg"]}))
}

/// A folder of the Inbox to look at closely:
/// `{key, folder, facts, doing, failed, ask, why, searched, waits, albums, files}`.
///
/// `albums` has one for each album in the folder: `{n, name, options, first, songs}`. An option is a release it may be:
/// `{id, title, artist, sleeve, percent, facts, notes, spotify, tracks, others, have, dup}`, and the last one, "asis", is the files
/// as they are. `tracks` are `{at, title, time, file, id, off, astray, gone}`: the song of the release, and the file that
/// stands for it, if there is one. `others` are the files that are on none. `have` is what the library has of it:
/// `{id, title, artist, facts, more, has, whole, album}`, where `more` is true for one with more songs than come in, `has` says what of
/// the folder is on it already ("" for nothing), `whole` is true when that is all of it, so that nothing is missing to add, `album` is
/// Navidrome's id for it, to open it (null while it has none), and `dup` what is best done with that (`in_the_library`): "here" when
/// it has it all, and the folder can go to the trash. `ask` is what Doctor wants to know since songs could not be added to the
/// album: `{id, says}` for each file that is as long as a track of it, under another name; the import is sent again with a yes (`same` in `tell`). `library` gives Navidrome's
/// albums, as `Fixes::albums` has them, and is only asked when something of it is here. While Doctor is still at it,
/// `waits` is true and nothing can be imported. `busy` is true while Doctor has the folder in hand or in line: only then can no file
/// of it, nor the folder, be thrown out. `together` is how many downloads Doctor put together in it, 0 when it came as it
/// is. `key` is the folder's own: one that went into another is answered for by that one. Once the folder is not there any more, all that comes back is `{gone: true}`.
pub fn review(server: &Server, key: &str, library: impl FnOnce() -> Json) -> Result<Json, String> {
    if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Ok(json!({"gone": true}));
    }
    let (status, one) = Who::Doctor.asked(server, &format!("/api/inbox/item/{key}"), LONG)?;
    if status == 404 || (status == 200 && one["key"].is_null()) {
        return Ok(json!({"gone": true}));
    }
    if status != 200 {
        return Err(Who::Doctor.refused(status, &one));
    }
    let looked_up: Vec<&Value> = one["lookup"]["albums"].as_array().into_iter().flatten().collect();
    let is_here = |of: &Value| of.as_array().is_some_and(|all| !all.is_empty());
    let some_are = looked_up.iter().any(|album| is_here(&album["asisDups"]) || album["candidates"].as_array().into_iter().flatten().any(|one| is_here(&one["dups"])));
    let library = if some_are { library() } else { Json::Null };
    let albums: Vec<Json> = looked_up.into_iter().map(|album| an_album(album, &library)).collect();
    let (doing, failed) = a_job(&one["job"]);
    let looking = one["looking"] == true || one["stale"] == true || (one["lookup"].is_null() && one["error"].is_null());
    let searched = &one["searched"];
    let words = searched["id"].as_str().map(str::to_string).or_else(|| Some([searched["artist"].as_str(), searched["album"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" - ")).filter(|words| !words.is_empty()));
    let first_file = one["lookup"]["albums"].as_array().into_iter().flatten().flat_map(|album| album["files"].as_array().into_iter().flatten()).find(|file| file["format"].is_string());
    let facts = [Some(songs(number(&one["files"]))), first_file.and_then(quality), Some(size(number(&one["size"])))];
    let files: Vec<Json> = one["all"].as_array().into_iter().flatten().map(|file| json!({"name": file["rel"], "size": size(number(&file["size"])), "song": file["audio"]})).collect();
    Ok(json!({
        "key": one["key"], "folder": one["name"], "facts": in_a_line(facts), "together": Some(put_together(&one)).filter(|many| *many > 1).unwrap_or(0),
        "doing": if doing.is_empty() && looking { "Being looked up".to_string() } else { doing }, "failed": failed, "why": one["error"], "searched": words,
        "ask": one["ask"].as_array().into_iter().flatten().map(a_question).collect::<Vec<_>>(), "waits": looking || is_busy(&one["job"]), "busy": is_busy(&one["job"]), "albums": albums, "files": files,
    }))
}

/// What Doctor could not tell when it was to add the folder's songs to the album: `{id, says}`. A yes sends the `id`s back.
fn a_question(one: &Value) -> Json {
    let like = &one["is"];
    let place = number(&like["medium_index"]).max(if like["medium_index"].is_null() { number(&like["index"]) } else { 0 });
    let there = if one["here"] == true { " Your album has that one, so this file would go to the trash." } else { "" };
    json!({"id": one["rel"], "says": format!("“{}” ({}) is as long as track {place}, “{}” ({}).{there}", text(&one["title"]), time(number(&one["length"])), text(&like["title"]), time(number(&like["length"])))})
}

fn an_album(album: &Value, library: &Json) -> Json {
    let tags = &album["tags"];
    let files: Vec<&Value> = album["files"].as_array().into_iter().flatten().collect();
    let mut options: Vec<Json> = album["candidates"].as_array().into_iter().flatten().map(|one| a_release(one, &files, library)).collect();
    let (have, dup) = in_the_library(&album["asisDups"], &files, library);
    let tracks: Vec<Json> = (files.iter())
        .map(|file| json!({"at": file["track"].as_u64().filter(|at| *at > 0).map(|at| at.to_string()), "title": file["title"], "time": time(number(&file["length"])), "file": file["file"], "id": file["rel"], "off": "", "astray": "", "gone": file["gone"] == true}))
        .collect();
    options.push(json!({
        "id": "asis", "title": tags["album"], "artist": tags["artist"], "sleeve": null, "percent": null, "facts": "Keep what the files say of themselves", "notes": [], "spotify": false,
        "tracks": tracks, "others": [], "have": have, "dup": dup,
    }));
    json!({"n": album["n"], "name": tags["album"].as_str().filter(|name| !name.is_empty()).or(album["dir"].as_str()), "options": options, "first": options[0]["id"], "songs": files.len()})
}

/// A release the files may be, track by track.
fn a_release(one: &Value, files: &[&Value], library: &Json) -> Json {
    let info = &one["info"];
    let discs = number(&info["mediums"]) > 1;
    let at = |track: &Value| {
        let (disc, place) = (number(&track["medium"]), number(&track["medium_index"]).max(if track["medium_index"].is_null() { number(&track["index"]) } else { 0 }));
        if discs || disc > 1 { format!("{disc}-{place}") } else { place.to_string() }
    };
    let tracks: Vec<Json> = (one["rows"].as_array().into_iter().flatten())
        .map(|row| {
            let (track, file) = (&row["track"], &row["file"]);
            let off = row["lengthDiff"].as_f64().unwrap_or(0.0).abs().round() as u64;
            let astray = match &row["looksLike"] {
                Value::Null => String::new(),
                like if like["copy"] == true => format!("A second copy of {}", at(like)),
                like => format!("Its title is that of {}", at(like)),
            };
            json!({
                "at": at(track), "title": track["title"], "time": time(number(&track["length"])), "file": file["file"], "id": file["rel"],
                "off": if off > 5 && file["gone"] != true && !file.is_null() { format!("{off} s off") } else { String::new() }, "astray": astray, "gone": file["gone"] == true,
            })
        })
        .collect();
    let others: Vec<Json> = one["extra"].as_array().into_iter().flatten().map(|file| json!({"file": file["file"], "id": file["rel"], "time": time(number(&file["length"])), "gone": file["gone"] == true})).collect();
    let spotify = info["source"] == "Spotify";
    let year = Some(number(&info["year"])).filter(|year| *year > 0).map(|year| year.to_string());
    let facts = in_a_line(std::iter::once(year).chain(["label", "country", "media", "albumdisambig"].map(|name| info[name].as_str().map(str::to_string))));
    let (missing, astray) = (number(&one["missing"]), number(&one["misplaced"]));
    let mut notes = Vec::new();
    if missing > 0 {
        notes.push(format!("{} missing", songs(missing)));
    }
    if !others.is_empty() {
        notes.push(format!("{} not on it", plural(others.len() as u64, "file", "files")));
    }
    if astray > 0 {
        notes.push(format!("{astray} on the wrong track"));
    }
    notes.extend(one["penalties"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|what| !what.contains("tracks")).take(3).map(|what| format!("{} differs", what.replace('_', " "))));
    let (have, dup) = in_the_library(&one["dups"], files, library);
    json!({
        "id": info["id"], "title": info["album"], "artist": info["artist"], "sleeve": info["releasegroup_id"].as_str().filter(|id| is_an_id(id)), "percent": number(&one["pct"]), "facts": facts, "notes": notes,
        "spotify": spotify, "tracks": tracks, "others": others, "have": have, "dup": dup,
    })
}

/// The copies that are in the library already, and what is best done with them when this many files come in. A part of an
/// album is to join it. Doctor can't have it join one of two copies, so then all of them stay.
fn in_the_library(all: &Value, files: &[&Value], library: &Json) -> (Vec<Json>, &'static str) {
    let all: Vec<&Value> = all.as_array().into_iter().flatten().collect();
    // Doctor says which of the files a copy has already, also where its titles are written in signs ("D ☰ ☰ P $ P Λ C E").
    let left = files.iter().filter(|file| file["gone"] != true).count();
    let of_them = |one: &Value| one["there"].as_array().map_or(0, Vec::len);
    let has_all = |one: &Value| left > 0 && of_them(one) >= left;
    let has = |one: &Value| match of_them(one) {
        0 => String::new(),
        _ if !has_all(one) => format!("It has {} of these {left} songs already", of_them(one)),
        1 => {
            let there = &one["there"][0];
            let (disc, place) = (number(&there["disc"]), number(&there["track"]));
            format!("It has this song already: {}", in_a_line([Some(if disc > 1 { format!("{disc}-{place}") } else { place.to_string() }), there["title"].as_str().map(str::to_string), Some(time(number(&there["length"])))]))
        }
        _ => "It has all of these songs already".to_string(),
    };
    let files = files.len() as u64;
    // With two of one name, the year says which is which.
    let is_one_of_two = |this: &Value| all.iter().filter(|one| one["album"] == this["album"] && one["albumartist"] == this["albumartist"]).count() > 1;
    let one = |one: &Value| {
        let year = Some(number(&one["year"])).filter(|year| *year > 0).map(|year| year.to_string());
        let facts = in_a_line([year, Some(songs(number(&one["tracks"]))), quality(one)]);
        json!({"id": one["id"], "title": one["album"], "artist": one["albumartist"], "facts": facts, "more": number(&one["tracks"]) > files, "has": has(one), "whole": has_all(one), "album": in_navidrome(library, one, is_one_of_two(one))})
    };
    let is_a_part = all.iter().any(|one| number(&one["tracks"]) > files);
    let dup = match all.len() {
        0 => "skip",
        _ if !is_a_part => "replace",
        _ if all.iter().any(|one| has_all(one)) => "here",
        1 => "merge",
        _ => "keep",
    };
    (all.iter().copied().map(one).collect(), dup)
}

// ---- Words for numbers

/// What there is of these, with a dot between two.
pub(crate) fn in_a_line(all: impl IntoIterator<Item = Option<String>>) -> String {
    all.into_iter().flatten().filter(|one| !one.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub(crate) fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// A number as Atlas and Doctor write them: some are whole, some are not, and a year may be a text.
pub(crate) fn number(value: &Value) -> u64 {
    value.as_u64().or_else(|| value.as_f64().map(|value| value.max(0.0).round() as u64)).or_else(|| value.as_str()?.parse().ok()).unwrap_or(0)
}

pub(crate) fn whole(value: &Value) -> i64 {
    value.as_f64().unwrap_or(0.0) as i64
}

pub(crate) fn plural(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub(crate) fn songs(count: u64) -> String {
    plural(count, "song", "songs")
}

fn people_of(count: u64) -> String {
    plural(count, "person", "people")
}

/// "412 MB" and "1.2 GB", counted as the Mac does. Nothing for nothing.
pub(crate) fn size(bytes: u64) -> String {
    match bytes {
        0 => String::new(),
        1..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        1_000_000..999_500_000 => format!("{:.0} MB", bytes as f64 / 1e6),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

fn speed(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB/s", (bytes / 1000).max(1)) } else { format!("{:.1} MB/s", bytes as f64 / 1e6) }
}

fn time_left(seconds: u64) -> String {
    match seconds.div_ceil(60) {
        0 | 1 => "under a minute left".to_string(),
        minutes @ 2..60 => format!("{minutes} min left"),
        minutes if minutes < 24 * 60 => format!("{} h {} min left", minutes / 60, minutes % 60),
        _ => "more than a day left".to_string(),
    }
}

/// "3:25" and "1:02:03". Nothing for nothing.
pub(crate) fn time(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, 0) => String::new(),
        (0, minutes, seconds) => format!("{minutes}:{seconds:02}"),
        (hours, minutes, seconds) => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

/// How much of it is here. All of it only when it is.
fn percent(got: u64, all: u64) -> u64 {
    (got * 100).checked_div(all).map_or(0, |part| part.min(if got < all { 99 } else { 100 }))
}

/// "FLAC 24/96", "MP3 320", from what the first file of a folder says.
pub(crate) fn quality(of: &Value) -> Option<String> {
    let format = of["format"].as_str()?;
    let (depth, rate, bits) = (number(&of["bitdepth"]), number(&of["samplerate"]), number(&of["bitrate"]));
    let is_lossless = LOSSLESS.contains(&format.to_lowercase().as_str());
    Some(match () {
        () if is_lossless && depth > 0 && rate > 0 => format!("{format} {depth}/{}", rate as f64 / 1000.0),
        () if !is_lossless && bits > 0 => format!("{format} {}", (bits + 500) / 1000),
        () => format.to_string(),
    })
}

fn some_files(files: &Value) -> Vec<Json> {
    files.as_array().into_iter().flatten().map(|file| json!({"name": file["name"], "size": size(number(&file["size"])), "time": time(number(&file["length"]))})).collect()
}

/// What a file's name ends in, when it is one of music.
fn kind_of(name: &str) -> Option<String> {
    let kind = name.rsplit_once('.')?.1.to_lowercase();
    (LOSSLESS.contains(&kind.as_str()) || matches!(kind.as_str(), "mp3" | "m4a" | "aac" | "ogg" | "opus")).then_some(kind)
}

fn most_common(all: impl Iterator<Item = String>) -> Option<String> {
    let mut count: HashMap<String, usize> = HashMap::new();
    for one in all {
        *count.entry(one).or_default() += 1;
    }
    count.into_iter().max_by(|one, other| one.1.cmp(&other.1).then(other.0.cmp(&one.0))).map(|(one, _)| one)
}

/// When something was, in the middle of a sentence: "yesterday", "an hour ago", but "December 3" and "Friday".
pub(crate) fn in_words(when: &str) -> String {
    let is_a_day = !when.ends_with("ago") && !matches!(when, "Just now" | "Yesterday" | "Today" | "Tomorrow");
    if is_a_day { when.to_string() } else { when.chars().take(1).flat_map(char::to_lowercase).chain(when.chars().skip(1)).collect() }
}

pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_words() {
        assert_eq!([0, 1, 1_500, 999_999, 82_277_429, 999_499_999, 999_500_000, 1_240_000_000].map(size), ["", "1 KB", "2 KB", "1000 KB", "82 MB", "999 MB", "1.0 GB", "1.2 GB"]);
        assert_eq!([10, 420_000, 2_440_000].map(speed), ["1 KB/s", "420 KB/s", "2.4 MB/s"]);
        assert_eq!([0, 60, 61, 3_599, 3_660, 200_000].map(time_left), ["under a minute left", "under a minute left", "2 min left", "1 h 0 min left", "1 h 1 min left", "more than a day left"]);
        assert_eq!([0, 9, 205, 3_723].map(time), ["", "0:09", "3:25", "1:02:03"]);
        assert_eq!([percent(0, 0), percent(1, 1000), percent(9_999, 10_000), percent(5, 5)], [0, 0, 99, 100]);
        assert_eq!(quality(&json!({"format": "FLAC", "bitdepth": 24, "samplerate": 96_000, "bitrate": 3_000_000})).unwrap(), "FLAC 24/96");
        assert_eq!(quality(&json!({"format": "FLAC", "bitdepth": 16, "samplerate": 44_100})).unwrap(), "FLAC 16/44.1");
        assert_eq!(quality(&json!({"format": "MP3", "bitdepth": 0, "samplerate": 44_100, "bitrate": 320_000})).unwrap(), "MP3 320");
        assert_eq!(quality(&json!({})), None);
        assert_eq!(["Yesterday", "An hour ago", "Just now", "December 3", "Friday"].map(in_words), ["yesterday", "an hour ago", "just now", "December 3", "Friday"]);
    }

    #[test]
    fn what_is_best_done_with_a_copy() {
        let best = |had: &[u64], files: usize| in_the_library(&had.iter().map(|tracks| json!({"id": 1, "tracks": tracks})).collect(), &vec![&Json::Null; files], &Json::Null).1;
        assert_eq!([best(&[], 10), best(&[10], 10), best(&[8], 10), best(&[12], 10)], ["skip", "replace", "replace", "merge"]);
        // It could be a part of either.
        assert_eq!([best(&[12, 12], 10), best(&[12, 3], 10), best(&[10, 9], 10)], ["keep", "keep", "replace"]);
    }

    #[test]
    fn nothing_is_added_to_a_copy_that_has_it_all() {
        let there = |many: usize| vec![json!({"title": "D ☰ ☰ P $ P Λ C E", "disc": 1, "track": 8, "length": 137.2, "rel": "a.flac"}); many];
        let says = |tracks: u64, many: usize, files: &[Json]| {
            let (have, dup) = in_the_library(&json!([{"id": 1, "tracks": tracks, "there": there(many)}]), &files.iter().collect::<Vec<_>>(), &Json::Null);
            (dup, have[0]["whole"] == true, have[0]["has"].as_str().unwrap().to_string())
        };
        let (file, gone) = (json!({"rel": "a.flac"}), json!({"rel": "b.flac", "gone": true}));
        assert_eq!(says(15, 1, &[file.clone()]), ("here", true, "It has this song already: 8 · D ☰ ☰ P $ P Λ C E · 2:17".to_string()));
        assert_eq!(says(15, 1, &[file.clone(), gone]), ("here", true, "It has this song already: 8 · D ☰ ☰ P $ P Λ C E · 2:17".to_string()));
        assert_eq!(says(15, 1, &[file.clone(), file.clone()]), ("merge", false, "It has 1 of these 2 songs already".to_string()));
        assert_eq!(says(15, 2, &[file.clone(), file.clone()]), ("here", true, "It has all of these songs already".to_string()));
        assert_eq!(says(15, 0, &[file.clone()]), ("merge", false, String::new()));
        // One that is no part of anything takes the other's place, as ever.
        assert_eq!(says(1, 1, &[file]).0, "replace");
        // A Doctor that says nothing of it yet.
        assert_eq!(in_the_library(&json!([{"id": 1, "tracks": 15}]), &[&json!({})], &Json::Null).1, "merge");
    }

    #[test]
    fn a_name_is_looked_for_by_its_words() {
        assert_eq!(words_of("AC/DC Back In Black (Deluxe) - EP"), "AC DC Back In Black Deluxe EP");
        assert_eq!(words_of("Guns N’ Roses  Don't Cry"), "Guns N' Roses Don't Cry");
        assert_eq!(words_of("草東沒有派對 醜奴兒"), "草東沒有派對 醜奴兒");
        // Nothing but signs is still what it is called.
        assert_eq!(words_of("!!! !!!"), "!!! !!!");
        assert_eq!(words_of("-dash -away"), "dash away");
    }

    #[test]
    fn a_copy_that_is_here_is_found_in_navidrome() {
        let album = |id: &str, name: &str, artist: &str, year: u64, songs: u64| json!({"id": id, "name": name, "artist": artist, "year": year, "songs": songs});
        let library = json!([
            album("k-12", "Isola", "Kent", 1997, 12), album("k-11", "Isola", "Kent", 1997, 11), album("w-94", "Weezer", "Weezer", 1994, 10), album("w-01", "Weezer", "Weezer", 2001, 10),
            album("signs", "( )", "Sigur Rós", 2002, 8), album("other", "Low Tide", "Somebody Else", 2021, 9), album("deluxe", "Low Tide (Deluxe)", "Mira Vale", 2021, 14), album("plain", "Low Tide", "Mira Vale", 2020, 9),
        ]);
        let had = |title: &str, artist: &str, year: u64, songs: u64| json!({"id": 1, "album": title, "albumartist": artist, "year": year, "tracks": songs});
        let opens = |all: &[Json]| in_the_library(&all.into(), &[&Json::Null], &library).0.iter().map(|one| one["album"].as_str().unwrap_or("none").to_string()).collect::<Vec<_>>();
        // Two of one name and one year are told apart by how many songs they have, and two of one name by the year.
        assert_eq!(opens(&[had("Isola", "Kent", 1997, 11), had("Isola", "Kent", 1997, 12)]), ["k-11", "k-12"]);
        assert_eq!(opens(&[had("Weezer", "Weezer", 2001, 10), had("Weezer", "Weezer", 1994, 10), had("Weezer", "Weezer", 2016, 10)]), ["w-01", "w-94", "none"]);
        assert_eq!(opens(&[had("( )", "Sigur Rós", 2002, 8)]), ["signs"]);
        // One that is alone in its name is found with another year too, but never one by somebody else.
        assert_eq!(opens(&[had("Low Tide", "Mira Vale", 2020, 9)]), ["plain"]);
        assert_eq!(opens(&[had("Low Tide", "Mira Vale", 1999, 9)]), ["plain"]);
        assert_eq!(opens(&[had("Low Tide", "Nobody", 2021, 9)]), ["none"]);
    }

    #[test]
    fn a_folder_is_looked_up_by_a_link_or_by_names() {
        let look = |words: &str| {
            let mut body = looked_for(&json!({"key": "k", "words": words}));
            body.as_object_mut().unwrap().retain(|name, _| !matches!(name.as_str(), "op" | "key"));
            body
        };
        let id = "3A8A6113-03dc-46a2-aa94-2b25e553fb64";
        assert_eq!(look(""), json!({}));
        assert_eq!(look(&format!("https://musicbrainz.org/release/{id}")), json!({"id": format!("https://musicbrainz.org/release/{id}")}));
        assert_eq!(look("https://open.spotify.com/album/2noRn2Aes5aoNVsU6iWThc"), json!({"id": "https://open.spotify.com/album/2noRn2Aes5aoNVsU6iWThc"}));
        assert_eq!(look(" Weezer - Weezer - Blue "), json!({"artist": "Weezer", "album": "Weezer - Blue"}));
        assert_eq!(look("Björk – Homogenic"), json!({"artist": "Björk", "album": "Homogenic"}));
        assert_eq!(look("OK Computer é"), json!({"album": "OK Computer é"}));
    }
}
