//! The rules of smart playlists against a real Navidrome: what is tried here has to be what Navidrome finds, song by
//! song. `tools/nas-navidrome.sh` starts one with 60 small songs and runs this. Left out otherwise.

#![cfg(feature = "navidrome")]

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use audio_probe::rules::{self, Shelf};
use audio_probe::subsonic::{Server, SongOrder, Starry};
use serde_json::{Value, json};

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

/// What Navidrome puts into a playlist with these rules.
fn navidromes(server: &Server, raw: &Value) -> Vec<String> {
    let id = server.new_ruled("Being tried", raw).unwrap_or_else(|why| panic!("{raw}: {why}"));
    let songs = server.playlist_songs(&id).unwrap().into_iter().map(|(_, song)| song.id).collect();
    server.delete_playlist(&id).unwrap();
    songs
}

#[test]
#[ignore = "needs a real Navidrome: tools/nas-navidrome.sh"]
fn what_is_tried_is_what_navidrome_finds() {
    let server = Server::new("http://127.0.0.1:4533", "admin", "testpass").unwrap();
    let all = server.songs(SongOrder::ByTitle, 500, 0).unwrap().songs;
    assert_eq!(all.len(), 60);
    let ms = |days: u64| (now() as u64 - days * 86_400) * 1000;
    // Some were played, some long ago, some are loved, and so are an album and an artist.
    for (at, song) in all.iter().enumerate() {
        for time in 0..at % 4 {
            server.listened(&song.id, ms([1, 20, 200, 700][at % 4] + time as u64)).unwrap();
        }
        if at % 5 == 0 {
            server.star(Starry::Song, &song.id, true).unwrap();
        }
    }
    server.star(Starry::Album, all[3].album_id.as_deref().unwrap(), true).unwrap();
    server.star(Starry::Artist, all[8].artist_id.as_deref().unwrap(), true).unwrap();
    let list = server.new_playlist("An ordinary one").unwrap();
    server.playlist_add(&list.id, &all.iter().step_by(3).map(|song| song.id.clone()).collect::<Vec<_>>()).unwrap();

    let row = |field: &str, way: &str, values: &[&str]| json!({"field": field, "way": way, "values": values});
    let rows = [
        row("genre", "is", &["Rock"]),
        row("genre", "is", &["Rock", "Pop"]),
        row("genre", "is", &["rock"]),
        row("genre", "isnot", &["Rock"]),
        row("genre", "isnot", &["Rock", "Pop", "House"]),
        row("genre", "contains", &["rock"]),
        row("genre", "notcontains", &["ROCK", "hop"]),
        row("artist", "is", &["Sigur Rós", "beabadoobee"]),
        row("artist", "isnot", &["Blur"]),
        row("artist", "contains", &["o"]),
        row("artist", "contains", &["RÓS"]),
        row("artist", "notcontains", &["the"]),
        row("album", "is", &["Album 3"]),
        row("album", "isnot", &["Album 3", "Album 4"]),
        row("album", "contains", &["album 1"]),
        row("title", "contains", &["100%"]),
        row("title", "contains", &["w_m"]),
        row("title", "contains", &["o_"]),
        row("title", "contains", &["1%"]),
        row("title", "contains", &["'s"]),
        row("title", "contains", &["æ"]),
        row("title", "notcontains", &["night", "e"]),
        row("title", "startswith", &["night"]),
        row("title", "endswith", &["5", "7"]),
        row("year", "is", &["1994"]),
        row("year", "gt", &["2010"]),
        row("year", "lt", &["1990"]),
        row("year", "intherange", &["1990", "1999"]),
        row("bpm", "gt", &["120"]),
        row("bpm", "lt", &["90"]),
        row("bpm", "intherange", &["120", "150"]),
        row("key", "is", &["Am", "C"]),
        row("key", "isnot", &["Am"]),
        row("duration", "gt", &["0:05"]),
        row("duration", "lt", &["0:04"]),
        row("duration", "intherange", &["0:03", "0:05"]),
        row("loved", "yes", &[]),
        row("loved", "no", &[]),
        row("albumloved", "yes", &[]),
        row("albumloved", "no", &[]),
        row("artistloved", "yes", &[]),
        row("artistloved", "no", &[]),
        row("playcount", "is", &["0"]),
        row("playcount", "is", &["2"]),
        row("playcount", "gt", &["1"]),
        row("playcount", "lt", &["2"]),
        row("playcount", "intherange", &["1", "2"]),
        row("lastplayed", "inthelast", &["2", "months"]),
        row("lastplayed", "notinthelast", &["2", "months"]),
        row("lastplayed", "inthelast", &["2", "years"]),
        row("lastplayed", "after", &["2026"]),
        row("lastplayed", "before", &["2026-06"]),
        row("dateloved", "inthelast", &["1", "days"]),
        row("dateloved", "before", &["2020"]),
        row("dateadded", "inthelast", &["1", "weeks"]),
        row("dateadded", "notinthelast", &["1", "weeks"]),
        row("dateadded", "after", &["2026-01-01"]),
        row("playlist", "inplaylist", &[&list.id]),
        row("playlist", "notinplaylist", &[&list.id]),
        row("releasetype", "is", &["album", "ep"]),
        row("releasetype", "isnot", &["album"]),
        row("samplerate", "is", &["96000", "48000"]),
        row("samplerate", "isnot", &["44100"]),
        row("bitdepth", "is", &["24"]),
        row("bitdepth", "isnot", &["24"]),
        row("filetype", "is", &["mp3"]),
        row("filetype", "isnot", &["mp3"]),
    ];
    let shelf = Shelf::default();
    let mut raws: Vec<Value> = Vec::new();
    for (at, one) in rows.iter().enumerate() {
        // Each by itself, and with others, for both ways of joining them.
        raws.push(rules::written(&json!({"any": false, "rules": [one], "sort": "title", "limit": ""})).unwrap());
        let others = [one.clone(), rows[(at + 7) % rows.len()].clone(), rows[(at + 19) % rows.len()].clone()];
        raws.push(rules::written(&json!({"any": false, "rules": others[..2], "sort": "title", "limit": "20"})).unwrap());
        raws.push(rules::written(&json!({"any": true, "rules": others, "sort": "-year,title", "limit": "7"})).unwrap());
    }
    // Orders, with the title last so that no two songs are alike.
    for sort in ["-dateadded", "-playcount", "playcount", "lastplayed", "-lastplayed", "-dateloved", "sortartist", "album,discnumber,tracknumber", "year", "bpm", "-bpm", "genre", "key", "-loved", "duration", "samplerate"] {
        for limit in ["", "9"] {
            raws.push(rules::written(&json!({"any": false, "rules": [row("year", "gt", &["1900"])], "sort": format!("{sort},title"), "limit": limit})).unwrap());
        }
    }
    // As they are made elsewhere: Joey's own three, and some more.
    raws.extend([
        json!({"any": [{"contains": {"genre": "Dream Pop"}}, {"contains": {"genre": "Shoegaze"}}, {"contains": {"genre": "Hop"}}], "sort": "+title", "limitPercent": 100}),
        json!({"all": [{"is": {"samplerate": 96000}}, {"is": {"bitdepth": 24}}], "sort": "+album,+title", "limit": 2000}),
        json!({"all": [{"inTheRange": {"bpm": [120, 150]}}], "sort": "title", "order": "desc", "limitPercent": 25}),
        json!({"all": [{"any": [{"is": {"loved": "true"}}, {"all": [{"gt": {"playCount": 1}}, {"lt": {"year": 2000}}]}]}, {"isNot": {"genre": "Pop"}}], "sort": "title"}),
        json!({"all": [{"lt": {"year": 1990}}], "sort": "title", "limit": 5, "offset": 3}),
        json!({"all": [{"isNot": {"year": 1994}}, {"gt": {"bitrate": 100}}], "sort": "title"}),
        json!({"all": [{"isNot": {"bpm": 72}}], "sort": "title"}),
        json!({"all": [{"after": {"lastplayed": "2026"}}], "sort": "title"}),
        json!({"all": [{"before": {"lastplayed": "2026"}}], "sort": "title"}),
    ]);
    // A date in every way Navidrome reads one, around the songs that were played 20 days ago.
    let (year, month, day) = audio_probe::days::date(now() / 86_400 - 20);
    let day = format!("{year:04}-{:02}-{day:02}", month + 1);
    for when in [json!(day[..7]), json!(day), json!(format!("{day} 12:30:00")), json!(format!("{day}T12:30:00")), json!(format!("{day}T12:30:00Z")), json!(format!("{day}T12:30:00-05:00")), json!(format!("{day} 12:30:00+05:30")), json!(2026)] {
        raws.extend(["after", "before"].map(|way| json!({"all": [{way: {"lastplayed": when}}], "sort": "title"})));
    }
    let (mut told, mut wrong) = (0, Vec::new());
    for raw in &raws {
        let theirs = navidromes(&server, raw);
        match rules::found(&server, &shelf, raw, now()).unwrap() {
            Some(ours) if ours == theirs => told += 1,
            ours => wrong.push(format!("{raw}\n   Navidrome {} songs, here {:?}", theirs.len(), ours.map(|ours| (ours.len(), ours.iter().collect::<HashSet<_>>() == theirs.iter().collect())))),
        }
    }
    println!("{told} of {} sets of rules find the same songs in the same order", raws.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    // Making one, and changing it.
    let draft = json!({"any": false, "rules": [row("genre", "is", &["Rock"]), row("loved", "yes", &[])], "sort": "random", "limit": "5"});
    let made = rules::save(&server, None, "  Loved   rock ", &draft, &Value::Null).unwrap();
    let id = made["id"].as_str().unwrap();
    assert_eq!(made["name"], "Loved rock");
    let opened = rules::open(&server, Some(id)).unwrap();
    assert_eq!((&opened["draft"]["rules"][0]["values"], &opened["draft"]["sort"], &opened["draft"]["limit"]), (&json!(["Rock"]), &json!("random"), &json!("5")));
    let songs = |id: &str| server.playlists().unwrap().into_iter().find(|list| list.id == id).map(|list| (list.name, list.song_count, list.readonly));
    assert!(songs(id).is_some_and(|(name, count, readonly)| name == "Loved rock" && count > 0 && readonly));
    let mut other = opened["draft"].clone();
    other["rules"] = json!([row("artist", "is", &["Blur"])]);
    other["limit"] = json!("");
    rules::save(&server, Some(id), "Blur", &other, &opened["was"]).unwrap();
    assert_eq!(songs(id), Some(("Blur".to_string(), 10, true)));
    assert_eq!(rules::save(&server, Some(id), "Blur", &other, &opened["was"]).unwrap_err(), "Its rules were changed from somewhere else meanwhile. Nothing was saved. Go back and open them again.");
    assert_eq!(rules::open(&server, Some(&list.id)).unwrap_err(), "That one is an ordinary playlist. It has no rules.");
    server.delete_playlist(id).unwrap();
    assert_eq!(rules::open(&server, Some(id)).unwrap_err(), "That playlist isn't there any more.");
}
