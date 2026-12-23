# ndhistory1: old listens into Navidrome for albums added later

Joey, Dec 23, 2026: "Can we push a new import of listen history to albums added since the last one? [...] Maybe
automate? I just know these albums I'm adding I've listened to before but I 1) don't want overlap in listening history
2) don't wish to keep asking when I add an album." Then: "Yes, do both".

Atlas server 0.6.54 (new `server/atlas_plays.py`), Doctor 2.22.0 (new `doctor/doctor_plays.py`), app 0.6.66.

## How it runs now

By itself. After each Atlas build (two minutes after the library changes, and nightly) Atlas looks for listens Navidrome
is missing and hands them to Doctor, Doctor gives them to Navidrome, Atlas reads them back. Navidrome keeps running. The
switch and what it did last are on Atlas's History page.

- What is missing right now, writing nothing: `sudo python3 tools/nd_history.py` in the repo on the NAS.
- To have it look at once: Rebuild in Atlas.
- What it did: `docker logs ix-navidrome-atlas-1 | grep "old plays"`, and `atlas/nd-plays/state.json`.
- A song Navidrome hasn't scanned at that build waits for the next one.
- It stops by itself when the read-back doesn't add up (a play in twice, a sent play not there, a count too low) and
  says so on the History page. Off and on again starts it once more. After a failure (Navidrome away) it waits half an
  hour and plans again from what is really there.
- Undo one batch: the switch off, Navidrome stopped (a TrueNAS app: ask Joey first), then
  `sudo python3 tools/nd_history.py --undo RECORD` to look and with `--apply` to do it. Switched on again, Atlas puts the
  plays back.

## What was imported when

| When | How | What |
| --- | --- | --- |
| Nov 29, 2026, 22:41 | old script | the database had 439 plays before it |
| Dec 8, 2026, 23:41 | old script | the database had 6,305 plays before it; 24,449 on Dec 23, with what was played since |
| Dec 23, 2026, 01:47 | this tool, by hand | 6,941 plays on 463 songs of 77 albums. Navidrome's plays went from 24,252 to 31,193. Record `library-doctor/nd-history/20261223-014750.json`, backup `navidrome.db.pre-history-20261223-014749` |
| after that | by itself | see `atlas/nd-plays/` |

The two old dates come from the backups' names and contents, not from a log.

## What was found on Dec 23

- The old script (`scripts/nd_history.py` on the NAS) no longer finds anything: it read song ids from `atlas/data/album`,
  which went away in Atlas 0.6.24. Don't repair it: it also counted plays again when an album brought a second copy of a
  song (*Surfer Rosa* and *Death to the Pixies* share "Where Is My Mind?": 363 plays).
- Navidrome does not have to stop. Its `scrobble` call takes an old date and adds one to the song, the album and the
  artists, plus the history row; "last played" only moves forward. By default it also sends the play to ListenBrainz.
  Each client has its own switch for that (`scrobbleEnabled` in `/api/player`), so this is a client of its own,
  `atlas-history`, with the switch off. A client is known by its name and its User-Agent together: change either and
  Navidrome makes a new one with the switch on.
- `scrobbles.submission_time` equals ListenBrainz's `listened_at` to the second (23,713 of 23,713), so the same play is
  easy to recognise.

## The proof before the first run (throwaway Navidrome 0.65.0, copy of the database, no way out to the internet)

- First run: 6,941 plays in, 16 seconds. Second run: 0 to add. The same on the real one.
- No song above the higher of Navidrome's and ListenBrainz's counts; no count lowered; no "last played" moved back; no
  star or rating changed; every album's count is the sum of its songs.
- The pretend ListenBrainz got nothing. (With the switch on, in a test before it, it got the play.)
- The undo gave back the same counts, dates and history as before.
- 386 listens were left out because another copy of the song has them.

## Left as it is

99 plays (98 moments, 31 songs, mostly Pixies songs on *Death to the Pixies* and *Doolittle 25*) are in Navidrome's
history twice, from before this. It adds no more of those and doesn't take them out.
