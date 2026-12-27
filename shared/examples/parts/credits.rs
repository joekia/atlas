//! Who made the pretend songs: each band sings and writes its own, and a few people go from one band to another.

use serde_json::{Value as Json, json};

/// Made as Atlas makes them: "ph" and "dz", sixteen hex digits. Both are the square photo of nobody.
pub const FACES: [&str; 2] = ["ph00000000000000a1.webp", "dz00000000000000a2.webp"];

/// Who goes from band to band, and what each plays: a place in `WHAT`.
const CREW: [(&str, &str, bool, usize); 7] =
    [("kit", "Kit Moran", true, 2), ("jo", "Jo Brandt", false, 3), ("sam", "Sam Oduya", true, 4), ("ana", "Ana Lenz-Hartmann", false, 5), ("wren", "Wren Castellanos", false, 6), ("theo", "Theo Marsh", true, 2), ("ines", "Inês Duarte", false, 3)];
const WHAT: [[&str; 2]; 12] = [
    ["Vocals", "lead vocals"], ["Writer", ""], ["Performer", "drums (drum set)"], ["Performer", "bass guitar"], ["Performer", "keyboard, sampler"], ["Performer", "violin"], ["Performer", "guitar"],
    ["Producer", ""], ["Mixer", ""], ["Mastering", ""], ["Vocals", "background vocals"], ["Performer", "guitar"],
];

/// Nobody is named on what these made, so nothing links them with anybody.
const ALONE: &str = "Saltwater Radio";

/// `songs` are id, whose and album, `albums` id and whose.
/// MusicBrainz's id for an artist. One has a real one, so that it can be asked what else they made.
pub fn id(name: &str) -> String {
    if name == "Fathom" { "0000fa70-1111-4111-8111-00000000fa70".to_string() } else { format!("mb-{}", name.to_lowercase().replace(' ', "-")) }
}

pub fn list(songs: &[(&str, &str, &str)], albums: &[(&str, &str)]) -> Json {
    let mut bands: Vec<&str> = albums.iter().map(|album| album.1).collect();
    bands.sort_unstable();
    bands.dedup();
    let band = |name: &str| bands.iter().position(|one| *one == name);
    let people: Vec<Json> = bands
        .iter()
        .map(|name| json!([id(name), name, if *name == "Mira Vale" { FACES[1] } else { "" }]))
        .chain(CREW.iter().map(|(id, name, seen, _)| json!([id, name, if *seen { FACES[0] } else { "" }])))
        .collect();
    let crew = |nth: usize| (bands.len() + nth % CREW.len(), CREW[nth % CREW.len()].3);
    let told = songs.iter().enumerate().filter(|(_, song)| song.0 != "s-6" && song.1 != ALONE && !albums.iter().any(|one| one.0 == song.2 && one.1 == ALONE)).map(|(nth, (song, who, album))| {
        let of = albums.iter().position(|one| one.0 == *album).unwrap_or(0);
        let own = band(albums[of].1).unwrap_or(0);
        let mut named = vec![(own, 0), (own, 1), (own, 11)];
        // Somebody else's voice on this one.
        if let Some(guest) = band(who).filter(|guest| *guest != own) {
            named.push((guest, 10));
        }
        let (player, plays) = crew(of);
        named.push((player, plays));
        if nth % 2 == 0 {
            let (other, plays) = crew(of + 3);
            named.push((other, plays));
        }
        named.extend([(crew(of / 3 + 1).0, 7), (crew(of / 5 + 2).0, 8), (crew(4).0, 9)]);
        (song.to_string(), json!([of, named]))
    });
    let songs: serde_json::Map<String, Json> = told.collect();
    let of = |name: &str| albums.iter().filter(|album| album.1 == name).map(|album| album.0).collect::<Vec<_>>();
    json!({
        "v": 1, "at": 5, "people": people, "what": WHAT, "songs": songs,
        "albums": albums.iter().map(|(album, who)| json!([album, [id(who)]])).collect::<Vec<_>>(),
        "artists": bands.iter().map(|name| json!({"id": id(name), "name": name, "albums": of(name)})).collect::<Vec<_>>(),
    })
}
