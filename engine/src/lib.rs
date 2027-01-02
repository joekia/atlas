//! The start of the Atlas desktop client's audio engine (Phase 0).
//!
//! Read a song from a file or from Navidrome, decode it, prove the decode is exact, and play it to a sound
//! device at the file's own rate.

/// Who is signed in to Navidrome, and how that is kept between runs. Needs the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod account;
/// What the app's pages are told about the library: artists, albums, songs. Needs the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod browse;
/// A song's file as far as it has arrived, for fetching a song ahead of the player.
pub mod ahead;
/// The engine's player, as the app drives it: one song at a time. Needs the JSON library, which comes with
/// the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod deck;
pub mod decode;
/// A device that ATLAS has to itself, or shares with other programs: the rules. Only Windows has the two ways.
pub mod alone;
pub mod correct;
/// The number on the icon in the taskbar, as a picture.
pub mod badge;
// The keys under its picture in the taskbar. Needs serde_json, which comes with the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod taskbar;
/// Songs kept on disk, so that they are still here after the app is closed and opened again.
pub mod kept;
#[cfg(feature = "navidrome")]
pub mod keys;
/// ATLAS Connect: which device plays what, controlling one from another, and "play here". Needs the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod connect;
/// Telling Navidrome what is playing and what was listened to. Needs the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod listens;
/// The favourite: Navidrome's star on a song.
#[cfg(feature = "navidrome")]
pub mod looks;
/// Who made a song, everything of theirs, and how artists are connected.
#[cfg(feature = "navidrome")]
pub mod credits;
/// The wishlist, and what the library's artists put out.
#[cfg(feature = "navidrome")]
pub mod wishes;
/// New music: what is found on Soulseek, what is on its way, and what waits in the Inbox.
#[cfg(feature = "navidrome")]
pub mod inbox;
/// An album's own settings: another cover, another name, or another release.
#[cfg(feature = "navidrome")]
pub mod album;
/// What Library Doctor found wrong in the library, and what can be done about it.
#[cfg(feature = "navidrome")]
pub mod fixes;
#[cfg(feature = "navidrome")]
pub mod repair;
#[cfg(feature = "navidrome")]
pub mod lines;
/// A photo for everyone on the Artists tab.
#[cfg(feature = "navidrome")]
pub mod photos;
#[cfg(feature = "navidrome")]
pub mod loved;
/// One song going over into the next: in time, in key, and with nothing silent between them.
pub mod mix;
/// Which songs are mixed into each other.
#[cfg(feature = "navidrome")]
pub mod mixing;
/// Covers and sound requested by the app through media URLs. Needs the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod media;
#[cfg(feature = "navidrome")]
pub mod offline;
/// The list of the whole library that is kept on the device, for when there is no connection.
#[cfg(feature = "navidrome")]
pub mod catalogue;
/// A song's lyrics, as a page shows them. Needs the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod lyrics;
/// How lyrics in another script sound, in our letters. Needs the Navidrome client.
#[cfg(feature = "navidrome")]
mod sounds;
#[cfg(feature = "navidrome")]
mod english;
/// A speaker in the house as a sound output, for Windows. Needs what the Navidrome client brings along.
#[cfg(feature = "navidrome")]
pub mod airplay;
/// A sound device that ATLAS has to itself. Only on Windows.
#[cfg(target_os = "windows")]
pub mod exclusive;
/// When a phone's sound rests, and when it is started again.
pub mod rests;
/// Talking to the sound of an iPhone or an iPad.
#[cfg(target_os = "ios")]
pub mod phone;
/// Talking to a real sound device. Only on the Mac and on Windows.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod output;
pub mod play;
/// Autoplay: songs that fit, lined up when the queue is about to run out. Needs the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod autoplay;
/// What the app asks of Atlas. Needs the Navidrome client's way of making calls.
#[cfg(feature = "navidrome")]
pub mod absent;
#[cfg(feature = "navidrome")]
pub mod atlas;
/// The Library page: the newest albums, who is played most, and which songs are.
#[cfg(feature = "navidrome")]
pub mod library;
/// Library-wide desktop Orbits.
#[cfg(feature = "navidrome")]
pub mod orbits;
/// The Explore page: the daily mix and albums to pick from.
#[cfg(feature = "navidrome")]
pub mod daily;
/// Folders for playlists, which Atlas keeps.
#[cfg(feature = "navidrome")]
pub mod folders;
/// What is picked by hand for an artist's page.
#[cfg(feature = "navidrome")]
pub mod picks;
/// Pinned playlists.
#[cfg(feature = "navidrome")]
pub mod pins;
/// Playlists: what pages are told of them, and the changes pages ask for.
#[cfg(feature = "navidrome")]
pub mod playlists;
/// A playlist for every month, and what was played most in one.
#[cfg(feature = "navidrome")]
pub mod imports;

#[cfg(feature = "navidrome")]
pub mod months;
/// The rules of a smart playlist, for the editor and for Navidrome.
#[cfg(feature = "navidrome")]
pub mod rules;
/// A playlist out of a few words.
#[cfg(feature = "navidrome")]
pub mod vibe;
/// How well one song fits after another: the rule under autoplay, smart shuffle and smart playlists.
pub mod smart;
/// A song read from the store, for a decoder. Needs the Navidrome client, as the store does.
#[cfg(feature = "navidrome")]
pub mod reader;
/// Song Radio: a song, and songs like it after it. Needs the Navidrome client, which asks for them.
#[cfg(feature = "navidrome")]
pub mod radio;
/// What is kept on this device because the listener asked for it. Needs the Navidrome client, which fetches it.
#[cfg(feature = "navidrome")]
pub mod downloads;
/// A copy of everything in a folder that was chosen. Needs the Navidrome client, which knows where Atlas is.
#[cfg(feature = "navidrome")]
pub mod backup;
/// The songs lined up to play. Needs the JSON library, which comes with the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod queue;
/// What the app's pages are told about sound: the output devices. Needs the JSON library, which comes with
/// the Navidrome client.
#[cfg(feature = "navidrome")]
pub mod sound;
pub mod source;
/// Covers that move, made still: the first picture of an animated WebP or GIF, lifted out.
pub mod still;
/// The Navidrome client. See the `navidrome` feature in Cargo.toml for the one case where it is left out.
#[cfg(feature = "navidrome")]
pub mod subsonic;
/// What the player bar says. Needs the JSON library.
#[cfg(feature = "navidrome")]
pub mod bar;
/// How loud it was when ATLAS was last open. Needs the JSON library.
#[cfg(feature = "navidrome")]
pub mod loud;
/// The player: which song plays, who plays it, and what each key does.
#[cfg(feature = "navidrome")]
pub mod player;
/// What carries out what the player decides: the engine, the queue and Navidrome, joined.
#[cfg(feature = "navidrome")]
pub mod playing;
/// The rule for the system's own media controls: what they are told and what their presses do.
#[cfg(feature = "navidrome")]
pub mod system;
/// A song's waveform, measured from its own samples. Needs the song store.
#[cfg(feature = "navidrome")]
pub mod waveform;
/// Updates from GitHub: the app's pages, and the app itself.
#[cfg(feature = "navidrome")]
pub mod updates;
/// Music videos, from the files Atlas has.
#[cfg(feature = "navidrome")]
pub mod videos;
/// Covers that move, from the videos Atlas keeps.
#[cfg(feature = "navidrome")]
pub mod moving;
#[cfg(feature = "navidrome")]
pub mod stories;
/// Everything that was listened to, from Atlas.
#[cfg(feature = "navidrome")]
pub mod history;
/// The picture for the whole screen, when ATLAS is left alone: when it comes and when it goes.
#[cfg(feature = "navidrome")]
pub mod room;
/// The mini player: its forms, and where it stands on the screens.
#[cfg(feature = "navidrome")]
pub mod mini;
/// Where the large window stands on Windows, from one run to the next.
#[cfg(feature = "navidrome")]
pub mod place;
/// The top of the window: where the Mac's buttons stand in ATLAS's own row.
pub mod window;
/// Who is at the computer, and what keeps its screen on.
pub mod awake;
/// What came in and what is new: the notes at the bottom left, and the list behind the bell.
#[cfg(feature = "navidrome")]
pub mod notices;
/// Whether ATLAS runs for the first time since the computer was started.
pub mod started;
#[cfg(feature = "navidrome")]
pub mod shelf;
#[cfg(feature = "navidrome")]
mod asking;
mod bounds;
pub mod days;
pub mod when;

/// A count with thousands separators: 1234567 is "1,234,567".
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
