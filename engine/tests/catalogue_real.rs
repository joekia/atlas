//! The list of the library against a real Navidrome: the pages out of it have to be the ones Navidrome tells, and a search in
//! it has to find what Navidrome's own finds. `tools/nas-navidrome.sh` starts one with 60 small songs and runs this. Left out
//! otherwise.

#![cfg(feature = "navidrome")]

use std::collections::BTreeSet;

use audio_probe::browse::{self, Json};
use audio_probe::catalogue::Catalogue;
use audio_probe::media::Desk;
use audio_probe::subsonic::{Server, SongOrder};
use serde_json::json;

fn ids(all: &Json) -> Vec<String> {
    all.as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap().to_string()).collect()
}

/// A page without what may differ: the cover of a song, and of an album the mark behind its cover's id.
fn plain(mut page: Json) -> Json {
    match &mut page {
        Json::Array(all) => all.iter_mut().for_each(|one| *one = plain(one.take())),
        Json::Object(all) => {
            all.remove("cover");
            all.values_mut().for_each(|one| *one = plain(one.take()));
        }
        _ => {}
    }
    page
}

fn same(what: &str, ours: Json, theirs: Json) {
    for kind in ["albums", "songs", "tracks"].into_iter().filter(|kind| theirs[kind].is_array()) {
        assert_eq!(ids(&ours[kind]), ids(&theirs[kind]), "{what}: {kind}");
        for (ours, theirs) in ours[kind].as_array().unwrap().iter().zip(theirs[kind].as_array().unwrap()) {
            assert_eq!(plain(ours.clone()), plain(theirs.clone()), "{what}");
        }
    }
    assert_eq!(plain(ours), plain(theirs), "{what}");
}

#[test]
#[ignore = "needs a real Navidrome: tools/nas-navidrome.sh"]
fn the_list_is_what_navidrome_has() {
    let folder = std::env::temp_dir().join(format!("atlas-catalogue-real-{}", std::process::id()));
    let server = Server::new("http://127.0.0.1:4533", "admin", "testpass").unwrap();
    let (catalogue, desk) = (Catalogue::default(), Desk::new(2));
    catalogue.open(folder.clone());
    assert_eq!(catalogue.look(&server, || {}), Ok(true));
    assert_eq!(catalogue.look(&server, || {}), Ok(false), "nothing has changed");
    let known = catalogue.known(&server).unwrap();
    assert_eq!(known.count(), 60);

    for order in ["name", "artist"] {
        same(order, known.albums(order, 0, None).unwrap(), browse::albums(&server, order, 0).unwrap());
    }
    for order in ["title", "artist"] {
        same(order, known.songs(order, 0, None).unwrap(), browse::songs(&server, order, 0).unwrap());
    }
    let letters = browse::artists(&server).unwrap();
    assert_eq!(known.artists(), letters);
    for artist in letters.as_array().unwrap().iter().flat_map(|letter| ids(&letter["artists"])) {
        same(&artist, known.artist(&artist).unwrap(), browse::artist(&server, &artist).unwrap());
    }
    for album in ids(&browse::albums(&server, "name", 0).unwrap()["albums"]) {
        same(&album, known.album(&album).unwrap(), browse::album(&server, &album).unwrap());
    }

    // What is said of files: the songs that Navidrome's own list says are so, whatever its search makes of the words.
    let every = server.songs(SongOrder::ByTitle, 500, 0).unwrap().songs;
    for (words, readout) in [("24/96", "FLAC 24/96"), ("24 bit 48 khz", "FLAC 24/48"), ("16/44", "FLAC 16/44.1"), ("mp3 44.1", "MP3 44.1"), ("128 kbps", "128")] {
        // (a file of a few seconds can have a little more than it was made with)
        let so: BTreeSet<String> = every.iter().filter(|song| song.readout() == readout || song.bit_rate.is_some_and(|rate| rate.to_string() == readout)).map(|song| song.id.clone()).collect();
        let found = known.search(&desk, &server, words).unwrap();
        assert_eq!(ids(&found["form"]["songs"]["songs"]).into_iter().collect::<BTreeSet<_>>(), so, "{words}");
        assert!(!so.is_empty(), "{words}");
        println!("{words}: {}, by its name Navidrome finds {}", found["form"]["line"], ids(&browse::search(&server, words).unwrap()["songs"]).len());
    }

    // Every name as it is, in small letters, without its last letter, by its last word, and two names together.
    let all = server.songs(SongOrder::ByTitle, 500, 0).unwrap().songs;
    let mut asked: BTreeSet<String> = ["the", "ae", "ros", "agaetis", "betas", "beta s", "snow man", "snowman", "100", "%", "live", "smiths the", "bea", "n"].map(str::to_string).into();
    for song in &all {
        let (title, artist) = (&song.title, &song.artist);
        let short: String = title.chars().take(title.chars().count() - 1).collect();
        asked.extend([title.clone(), title.to_lowercase(), short, title.split(' ').next_back().unwrap().to_string(), artist.clone(), format!("{artist} {title}"), format!("{} {artist}", song.album.as_deref().unwrap())]);
    }
    let mut more = 0;
    for words in &asked {
        let (theirs, ours) = (browse::search(&server, words).unwrap(), known.search(&desk, &server, words).unwrap());
        // To Navidrome every album has a "1" in it: the number of its first disc.
        let discs = words.split(' ').any(|word| word.starts_with('1'));
        for kind in ["artists", "albums", "songs"].into_iter().filter(|kind| *kind != "albums" || !discs) {
            // A list that is cut shows other ones of the many.
            let (theirs, ours) = (ids(&theirs[kind]), if ours["more"][kind] == json!(true) { continue } else { ids(&ours[kind]) });
            let missed: Vec<&String> = theirs.iter().filter(|id| !ours.contains(id)).collect();
            assert!(missed.is_empty(), "\"{words}\" does not find {missed:?} of {kind}");
            more += ours.len() - theirs.len();
        }
    }
    println!("{} searches find all that Navidrome finds, and {more} more", asked.len());
    let _ = std::fs::remove_dir_all(folder);
}
