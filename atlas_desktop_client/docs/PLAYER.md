# The player bar and Now playing, for every version of ATLAS

What the player does and what it says is decided in the engine, once, and is the same on every device. A version of ATLAS shows it and passes presses on. This page is for whoever builds one: how it is joined up, and what is still each version's own.

## Where it is

| File in `engine/src/` | What it holds |
|---|---|
| `player.rs` | The rules: which song plays, who plays it, what each key does, what is counted as heard, what is said. It does nothing itself, so all of it is tested without a sound or a window |
| `playing.rs` | Carries the rules out: the engine, the queue, the store, Navidrome. Looks at the engine four times a second while that plays |
| `bar.rs` | The words and the names of the signs on the bar |
| `queue.rs` | The order of the songs, shuffle, repeat, the sleep timer |
| `lyrics.rs` | The lyrics as rows with their times (`shown`) |
| `sounds.rs` | How a line in another script sounds: `sound`, and `sounds` for its words, in the same rows |
| `system.rs` | The keyboard's play key and the system's own panel |

The tests are in `engine/tests/player.rs`, `playing.rs`, `queue.rs`, `lyrics.rs` and `system.rs`. They read as the list of what the player does.

## Joining it up

1. Give `playing.rs` a `House`: where the queue, the store, the songs and the connection are, what to do when the queue changed, and where news goes. The one all versions have is `Here` in `shared/src/home.rs`.
2. `Playing::new(house, deck, heard)`, then `start()`.
3. A press goes to `key` by its name, or to `press`. `shuffle_on`, `love` and `love_song` wait for the network: call them off the main thread. Every change of the queue goes through `change`.
4. After signing in with a queue of the last run: `brought_back()`. When nobody is signed in any more: `quiet()`.
5. The system's own controls call `pressed`, on a thread that may wait.

Every call answers, and what changes by itself is told (`House::tell`), in one shape:

- `player`: everything there is to show. `Player::shown` lists it field by field.
- With it the queue's own fields (`Queue::told`), only when the queue changed.
- `player.turn` goes up. **Drop a `player` with a smaller turn than the last one, and a queue with a smaller turn than the last queue.** The two are checked apart: an answer with a queue can arrive after newer news without one.

A page that has just come asks `told()` once and has everything.

## The second player

The engine does not play every file, and a sound device can go away. Those songs go to a second player that the version brings: on today's Mac and Windows app that is the web view's. A Swift version can use Apple's.

What it is to do stands in `player.other`, and is null when it has nothing to do. Compare it with what it did last:

| What changed | What to do |
|---|---|
| `number` | Another song, or the same once more. Load `song`, start at `player.at` |
| `jumps` | Go to `to`. Before the song is loaded: start there |
| `on` | Play, or pause |
| null | Stop, and let go of the song |

It says how it stands with `other_says` (`Said`): "plays" or "waits" a few times a second while it goes, and "paused" when somebody else paused it, "jumped", "ended", "failed" and "refused" when they happen. A pause that was asked for is not said. What comes of all this, the next song and Navidrome's count with it, is the engine's.

## What a version does itself

These go with each picture on the screen, or with the hand, so they can't wait for an answer. The numbers are the ones to use.

**The time while a press is on its way.** A jump shows at once. Until its answer is here, `at` from the news is left out, unless `serial` changed.

**The cover** is fetched when `serial` changes, and not while `settles` is true: whoever skips through ten songs fetches one cover.

**The line on the bar** (`says`) is shown when its `number` changes. With `stays` it goes after that many ms. Without words it clears the bar, also of what the version wrote there itself: that is how each song starts with an empty bar. A version that has just started leaves out both of these.

**The record** (`lines`). Ask for the lines after the last one seen when `upto` is higher. A line that begins with four dashes starts a song, and its count of seconds.

**The dial.** Sideways only: 240 points are the whole range, and 1200 with Shift. A double press goes to 100.

**The waveform** (`waveform.rs`). Ask when the song changes. While it is not "here" ask again: after 120 ms the first time, after 250 ms when more had come, and else each time after 1.5 times as long, up to 2 s. One bar for every 3 points. A bar is the root of the mean square of the slices in it, measured against the loudest bar. What has not arrived is a plain line. New bars grow for 280 ms.

**The lyrics' rows.** At a time `ms` the row to look at is the last whose `from` is at or before `ms`. That one is lit, and so is every row before it whose `end` is still to come. The light on a word goes evenly from its `at` to its `end`. A word held for 1100 ms or more glows. The rows stand so that the one to look at is 30% down.

**How a line sounds.** A row in another script has `sound`, and `sounds` when its words are timed: pieces like the ones of `words`, lit the same way. The whole has `sound: true` when a row has one: then the page shows the key for it. It starts switched on, and the page keeps the switch. For somebody who has the page read out, the row is `text` only.

**The lyrics' clock.** `at` comes four times a second, and the light moves with every picture:

- Light what is 60 ms ahead of the sound.
- Between two answers a clock runs on, for 0.7 s at most.
- An answer that is more than 0.3 s ahead of the clock, or more than 1.2 s behind it, is a jump. Any other difference is taken up by a fifth at each answer, and never by going back.
- Paused, the light rests where it was, when that is less than 1.2 s ahead of the answer.
- The words move only while `sound` is the song on show.

**Asking for lyrics ahead.** While the words are on show and the music goes, the next song's are asked for too.

## Still in the pages

Not of the bar or of Now playing itself, and to be moved when their screen is built in Swift:

- the queue's headings and what its foot says (`queue.js`)
- which panel stands at the right: queue, lyrics, credits, you and this song (`side.js`)
- what an artist's look does to Now playing, and the colours of a cover (`dressed.js`, `artist.js`, `colours.js`)
- which song has a video, and how that is played (`watch.js`)
- which covers move, and when (`moving.js`)
