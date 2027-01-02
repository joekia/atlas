# ATLAS Connect, the protocol (version 1)

Every ATLAS says what it plays, sees what the others play, controls them, and takes over from them: "play here". Joey, Dec 27, 2026:
"being able to see what device is playing what, then being able to control that device from another".

Atlas on the NAS keeps the list and passes the commands on (`server/atlas_connect.py`). It never plays, and it has no opinion: each
device decides for itself what it does with a command. The devices reach only Atlas, never each other.

All of it is under Atlas's own address (`.../atlas/api/connect`), in JSON, with no sign-in, like the rest of Atlas: whoever can open Atlas
can control the devices. **Never send a sign-in or an address of Navidrome's.** Songs are Navidrome's ids, and each device fetches
songs and covers with its own sign-in.

## A device

- `device`: an id it makes once and keeps: 8 to 64 letters, digits or `-`. A UUID is fine. ATLAS and ATLAS Canary on one computer are two.
- `name`: what Joey calls it, up to 60 characters. Start with the computer's own name.
- `kind`: `mac`, `windows`, `iphone` or `ipad`.
- `takes`: the commands it does at the moment, out of the table below. Leave out `volume` where ATLAS has no volume of its own.

A device is here while it listens (the next part). 45 seconds after its last question it is away, and its commands are dropped. It
stays on the list for a week, with its name only, or until Atlas is started again. An iPhone or iPad that sleeps is away, and cannot be
woken: that needs Apple's push messages.

## Listening: `GET /api/connect`

    /api/connect?device=ID&boot=BOOT&since=REV&after=N&wait=25

One question at a time, always open while the app runs. It is answered as soon as something is new, and else after `wait` seconds (25 at
most; give the request 40). Then ask again at once. After an error wait 2 seconds, then 5, then 15.

    {"boot": "5f0c…", "rev": 41, "wants": [], "devices": [DEVICE, …], "commands": [{"n": 12, "do": "pause", "from": "ID"}]}

- `boot`, `rev`: give them back with the next question, as `boot` and `since`. Another `boot` means that Atlas was started again.
  Leave them out the first time.
- `after`: the number of the last command it has seen, 0 at first. The numbers are large and only ever go up, also when Atlas was started
  again, so nothing has to begin anew. A command can be in two answers; do each number once.
- `wants`: `now` means that Atlas does not know this device, or took it for away. Send `now` with everything, `songs` too, before asking again.
- `devices`: all of them, the asking one too.
- `mix` (Atlas 0.6.86 on): the mark of the Daily mix that was kept last, whichever day it is for, and left out while there is none. Another
  one than before: ask `GET /api/daily-mix?day=…` for the mix of this device's own day (`server/atlas_mix.py`). It is no more than a
  sign that there is something to ask for.

`DEVICE` is what that device last said (below), without its songs, with `"here": true` and `age`: how many milliseconds ago it said so.
Where the song is by now is `at + age / 1000` while `playing`, and it goes on from there by the clock of whoever shows it. No clock of one
device is ever held against another's. One that is away is only `{"device", "here": false, "name", "kind", "away"}`, with the milliseconds since
it was last heard from ("2 h ago"), and its `app` when it said one (below).

## Saying what plays: `POST /api/connect/now`

    {"device": "ID", "name": "Joey's PC", "kind": "windows", "takes": ["play", "pause", …],
     "playing": true, "at": 83.2, "volume": 80, "repeat": "off", "shuffle": false, "sound": "FLAC 24/96",
     "song": {"id": "…", "title": "…", "artist": "…", "album": "…", "albumId": "…", "cover": "…", "length": 245.0},
     "queue": {"stamp": "17", "index": 3, "of": 12}, "songs": ["id", …], "from": {"kind": "album", "id": "…", "name": "…"},
     "did": 12, "said": ""}

Send it at the start, and whenever one of these changes: another song, play, pause, a jump, the volume, the queue. **Not** as the song goes
on, and not more than four times a second (a slider). One at a time: wait for the answer before the next.

- `song` is `null` when nothing is loaded. `cover` is Navidrome's id for the cover (`al-…`, `mf-…`, or `dc-<album>:<disc>_…` for a disc of
  several). Every field but `id` may be left out. A `cover` or `albumId` that is no id is left out by Atlas, and the rest counts.
- `sound` is what the player bar says about the file. `from` is where the queue comes from, as the queue has it (`Queue::told`): up to
  eight words or whole numbers, no lists.
- `queue.stamp` is any word that changes when the songs in the queue or their order change. `songs` are the ids of the whole queue in the
  order they play, 5,000 at most, sent when the stamp is new. `index` is the one that plays.
- `did` is the number of the last command it did or refused, 0 before the first. `said` belongs to that one command: a sentence for the screen
  when it could not be done, and empty when it was. The next command that works empties it.

- `app` (Atlas 0.6.80 on, may be left out) is what the device says about the ATLAS on it, for the Mac that keeps the phones up to date.
  Atlas passes it on and never reads it: an object of 1 KB at most. Anything else is left out, and the rest counts.
  - An iPhone or iPad: `{"commit", "written", "until", "model", "front", "busy"}`: the commit it was built from, when that was written and when the
    signature ends (seconds since 1970), Apple's name for the model, whether ATLAS is on its screen, and `busy`: true while it plays
    or has ATLAS on its screen. For a phone that is away `busy` is the last that is known, and a Mac installs nothing by itself while
    it is true.
  - A Mac that can install on them: `{"brings": {"commit", "written", "version", "number"}, "phones": {"<device>": {"state": "waits" |
    "installs" | "failed", "why": "…"}}}`.
  - Never a serial number, an address or a name of the network: everybody who can open Atlas can read it.

  Atlas forgets a device after a week away, and all of them when it is started again. A Mac that has to know when a signature ends
  keeps that itself.

A 400 means that nothing of it was taken: the others still see what was said before. Never count it as said.

The answer is `{"ok": true, "boot": …, "wants": []}`. With `songs` in `wants`, Atlas does not have the songs of this stamp: send the same
again with them.

`POST /api/connect/bye` with `{"device": "ID"}` when the app closes. It is away at once.

## Commands: `POST /api/connect/do`

    {"from": "ID", "to": "ID", "do": "seek", "at": 62.5}      ->  {"ok": true, "n": 12}

| `do` | with | what it does |
|---|---|---|
| `play`, `pause` | | Never a toggle: two presses that cross do no harm |
| `next`, `previous` | | As its own keys do |
| `seek` | `at`, seconds | In the song that plays |
| `volume` | `percent`, 0 to 100 | ATLAS's own volume, not the computer's |
| `repeat` | `mode`: `off`, `all`, `one` | |
| `shuffle` | `on`, true or false | |
| `jump` | `index`, `stamp` | Plays that song of the queue. Refuse it when the stamp is not the queue's any more |
| `load` | `songs`, `index`, `at`, `playing`, `repeat`, `place`, `beside` | Takes this queue in place of its own. `place` is the queue's `from`. `beside` is for "Play there" of something picked (below) |
| `add` | `songs`, 1 to 5,000 ids, `next`, `play`, `at` | Puts these songs into its queue, and what was lined up stays: right after the song that plays with `next`, at the end without. With `play` (only with `next`) the first of them plays at once, from `at` in seconds (Atlas 0.6.87 on, below) |
| `name` | `name`, one line of 60 characters at most | It is called that from now on, and keeps it, as if it had been typed there. Empty: the computer's own name again (Atlas 0.6.86 on) |
| `bring` | | From a phone to a Mac: install the version you have on me. `did` says that it was heard; how it goes is in the Mac's `app` |

Refusals have an `error`, a sentence for the screen: 404, the device is not here any more; 409, it does not take this command; 400, the
command is not written as above. A command that waited 15 seconds is dropped, so nothing starts to play long after a press. Of
`seek` and `volume` only the newest waits.

`ok` means that it is on its way. That it was done shows in the device's next `now`: `did` reaches `n`. The controller shows the
press at once, and goes back to what the device says when nothing came after 5 seconds.

## Play here, hand over, and play there

**Play here** (this device takes over from another):

1. `GET /api/connect/queue?device=ID` → `{"device", "songs", "stamp", "index", "at", "age", "playing", "repeat", "from"}`. 404: it is not here, or has no queue.
2. Load that queue here and go to `at`, plus `age` while it plays there. Keep this device's own volume.
3. As soon as sound comes out here, send the other one `pause`. When it can't be played here, send nothing: the music goes on where it was.

**Hand over** (this device's queue goes on over there): send `load` to the other one, and pause here as soon as its `now` has `did` at that number, no
`said`, and `playing`. When that has not come after 10 seconds, go on playing here and say so.

**Play there** (an album, a playlist, a song picked on this device begins on the other one, and nothing changes here): send `load` with those
songs, `at` 0, `playing` true, the other one's own `repeat`, and `"beside": true`. Nothing is handed over then, so the one that gets it starts at `at`
and not where the sender is by now, and it never sends the sender a `pause`. An ATLAS or an Atlas from before `beside` (0.6.86) plays
it all the same.

**Under a device** (the bar of this device stands for another one; Joey, Jan 2, 2027: "once you are under a device you are controlling the media of that
device"): whatever is played on this device is sent there as `load` with `"beside": true`, and begins at `at`. Play Next and Add to queue are `add`. A line of
lyrics or a moment in a song is `add` with `next`, `play` and `at`: is that song the one that plays, it only goes to `at`. Nothing changes here. Only
"Play here" moves music.

A device that takes `add` has it in `takes`, also with nothing loaded. An Atlas from before 0.6.87 drops it from there, so a device without it is an older
ATLAS or has an older Atlas: say "<name> needs a newer ATLAS for that.", and send a moment of a song as `load` of that one song, with `at`.

The songs of a queue are in the order they play. A shuffled queue arrives in its shuffled order, with shuffle off. Devices do not stop each
other in any other way: two may play at once.

## Version 1 leaves out

- The other device's volume: a device leaves `volume` out of `takes` until Joey has said what the volume wheel should do. The command is there.
- Hearts: a heart is set in Navidrome, and each device finds it there.

## What a device must see to

- Do nothing with a command that is not in the table, and don't take the app down over a field it does not know: a later version may have more.
- A press on the device itself always counts, whatever comes from Atlas.
- Without Atlas everything plays as before. Connect never holds a song up, and never shows an error on its own.

Nothing is written to disk, and nothing about songs or devices goes into Atlas's log. What was played is counted by the device that played it.
