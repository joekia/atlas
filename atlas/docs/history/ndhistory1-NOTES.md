# ndhistory1: old listens into Navidrome for albums added later

Joey, Dec 23, 2026: "Can we push a new import of listen history to albums added since the last one? [...] Maybe
automate? I just know these albums I'm adding I've listened to before but I 1) don't want overlap in listening history
2) don't wish to keep asking when I add an album."

## Run it again

On the NAS, in the Atlas repo. Navidrome keeps running.

    sudo python3 tools/nd_history.py            what it would add; writes nothing
    sudo python3 tools/nd_history.py --apply    backs up, adds, reads back

Adding needs Joey's yes until the automatic part is built. Undo one run: `--undo RECORD` (dry run), then
`--undo RECORD --apply` with Navidrome stopped (a TrueNAS app: ask Joey first). Records are in
`/mnt/Main/apps/beets/config/beets/library-doctor/nd-history/`, backups beside `navidrome.db` as
`navidrome.db.pre-history-<date>`.

## What was imported when

| When | How | What |
| --- | --- | --- |
| Nov 29, 2026, 22:41 | old script | the database had 439 plays before it |
| Dec 8, 2026, 23:41 | old script | the database had 6,305 plays before it; 24,449 on Dec 23, with what was played since |
| Dec 23, 2026 | this tool, dry run only | 6,941 plays on 463 songs of 77 albums, **not applied yet**, waiting for Joey's yes |

The two old dates come from the backups' names and contents, not from a log.

## What was found on Dec 23

- The old script (`scripts/nd_history.py` on the NAS) no longer finds anything: it read song ids from `atlas/data/album`,
  which went away in Atlas 0.6.24. They are in `match.json` (`nd`) now. Don't repair it, use this tool: it also counted
  plays again when an album brought a second copy of a song (*Surfer Rosa* and *Death to the Pixies* share "Where Is My
  Mind?": 363 plays).
- Navidrome does not have to stop. Its `scrobble` call takes an old date and adds one to the song, the album and the
  artists, plus the history row; "last played" only moves forward. By default it also sends the play to ListenBrainz.
  Each client has its own switch for that (`scrobbleEnabled` in `/api/player`), so the tool is a client of its own,
  `atlas-history`, with the switch off, and checks it before every 50 plays. The client is known by its name and its
  User-Agent together: change either and Navidrome makes a new one with the switch on.
- `scrobbles.submission_time` equals ListenBrainz's `listened_at` to the second (23,713 of 23,713), so the same play is
  easy to recognise.

## The proof (throwaway Navidrome 0.65.0, copy of the database, fake ListenBrainz, no way out to the internet)

- First run: 6,941 plays in, 16 seconds. Second run: 0 to add.
- No song above the higher of Navidrome's and ListenBrainz's counts; no count lowered; no "last played" moved back; no
  star or rating changed; every album's count is the sum of its songs.
- The fake ListenBrainz got nothing. (With the switch on, in a test before it, it got the play.)
- The undo gave back the same counts, dates and history as before.
- 386 listens were left out because another copy of the song has them.

## Left as it is

99 plays (98 moments, 31 songs, mostly Pixies songs on *Death to the Pixies* and *Doolittle 25*) are already in
Navidrome's history twice, from before this tool. It adds no more of those and doesn't take them out.

## The automatic part (proposed, not built)

The way spotplay1 does it: Atlas works out the plays to add, Doctor, which has the Navidrome login, sends them.

- When: after each Atlas build, which already runs two minutes after the library changes and nightly. Only songs
  Navidrome has scanned; the others wait for the next one.
- Rules: the ones in `tools/nd_history.py`, so any number of runs is safe.
- A backup before each run that adds something, keeping the last few; a record per run for the undo; a line in the log;
  an off switch in Atlas; it stops by itself when the read-back doesn't add up.
