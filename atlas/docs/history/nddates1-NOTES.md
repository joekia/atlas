# nddates1: Navidrome's dates since 0.66 (Dec 28, 2026)

Atlas 0.6.77. Installed on Joey's "Fix and install it".

**What was wrong.** Navidrome 0.66.0 keeps its dates in the database as milliseconds; before, they were text. (Its update cut the
fractions to the millisecond, compared on 2,504 dates with the copy from just before.) Atlas read them as text in three places:
- Old listens into Navidrome (`settle` in `server/atlas_plays.py`) compared a number with a text and failed, 99 times from Dec 27, 5:14 PM.
  The batch of 135 plays that was out stayed open, and no new one was made. Nothing was sent twice and nothing was lost.
- Talk a vibe (`heard` in `server/atlas_vibe.py`) got no date at all, so "songs I haven't heard in a while" took every song played more than once.
- `read_navidrome` in `server/atlas.py` read a last played date that nothing used. It is gone.

The undo (`tools/nd_history.py`) would have written text into the new database, from a record made before the update. Nobody ran it.
`server/atlas_words.py` only asks whether a date changed, and needed nothing.

**What it does now.** `atlas_plays.when` reads both kinds. The records in `atlas/nd-plays/` stay as they are.

**Checked.** `tests/test_nd_history.py` runs all of it with text, with milliseconds, and with an update of Navidrome while a batch is out;
`tests/vibe_sound.py` mixes both; `tests/navidrome/plays.sh` does it with the real Navidrome 0.66.0.

**Live (Dec 28).** The batch that was out closed by itself (135 of 135 were in Navidrome), the next one of 14 went in within a minute, and
nothing halted. All 1,749 songs played more than once have a date again; 599 were not heard for 120 days.

**Undo.** `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-nddates1.sh`, then `python3 deploy/mark_installed.py nddates1 --rolled-back`.
