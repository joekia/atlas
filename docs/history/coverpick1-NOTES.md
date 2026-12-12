# coverpick1 and covercmd1: fixcover and fixanimcover ask which album and which edition (Dec 12, 2026)

Two packages. `coverpick1` is a normal release (three scripts in the beets folder; Doctor restarts because that is
the container the release tools check Python files in). `covercmd1` is a one-off for the two small command files in
`/mnt/Main/apps/navidrome`, which releases don't reach. Atlas, Doctor and the app are unchanged.

## What Joey asked

"help me modify the fixanimcover and fixcover to have it select the option i want to check. I have a deluxe and
regular version but they have nearly identical names and have different covers."

## What was wrong

His two Balu Brigada albums, "Portal" (12 songs) and "Portal (The Otherside)" (16 songs), had the same animated
cover: two `cover.webp` files of 16,258,932 bytes, both written Dec 12 00:30.

1. `fixanimcover portal` ran `cover_upgrade.py --only portal`, which does every album whose name contains the
   text, and `fixcover portal` ran `beet ls -a portal`, which does the same. Both albums were done.
2. `cover_upgrade.py`'s Apple lookup (`find_album`) dropped the text in brackets and words like "deluxe" before
   comparing, so "Portal" and "Portal (The Otherside)" tied, and the first one Apple listed won for both.
3. Neither command could ask anything: `fixcover.sh` ran its scripts with no input, so there was nowhere to type.

## What changed

- `scripts/fixcover.py` (new) is both commands. `fixcover.sh` and `fixanimcover.sh` hand it what was typed
  (`--animated` in front for the second), with the terminal attached, and have Navidrome redo its artwork only when
  a cover changed.
  - A name that matches several albums lists them (artist, album, year, songs, the covers each has, beets' number)
    and asks: a number, `a` for all of them one after the other, Enter to cancel.
  - Then, per album, Apple Music's editions are listed with year, songs and a link to look at. The one named exactly
    like the album comes first and is what Enter takes; a number takes another; `s` skips. For a still cover,
    MusicBrainz's cover for the exact release (Cover Art Archive) is in the list too.
  - One album and one edition: no questions, as before. `-c` shows what every match has and stops. `-f` as before.
  - No terminal (a script, a pipe): several matches are listed and nothing changes; `id:403` names one album; an
    edition is taken unasked only when Apple names it exactly like the album.
  - For an animated cover, editions without one are named but can't be picked, and when the album's own edition
    has none, Enter doesn't take another edition's: that needs its number.
- `scripts/cover_upgrade.py` (adopted from the NAS unchanged first, commit 8535ddc): `--path DIR` (that folder only)
  and `--apple-id ID` (that Apple album, no search), which is how `fixcover.py` starts it. Its own lookup, used by
  the library-wide run, now breaks a tie between editions by the name as written.
- `scripts/animated_cover.py`: `find_album_id` is split into `album_matches` (the candidates, ranked) and `sure`
  (may the best be taken unasked), so `fixcover.py` lists what the import hook would rank. The hook answers exactly
  as before: 4,000 made-up albums against made-up Apple results, the old and the new function agreed on every one
  (2,460 matched, 1,286 skipped as ambiguous, 254 nothing), log lines included.

## Found on the way, not changed

The import hook (`find_album_id`) adds 0.3 for a matching year and takes 0.3 off for another year, which outweighs a
name that matches in full. beets gives "Portal (The Otherside)" the year 2025; on Apple Music that edition is 2026
and the plain "Portal" is 2025. When Apple's search returns both, the hook takes the plain one for the deluxe
album. On Dec 12 Apple's search for the deluxe name returned only the deluxe, so the hook was right that day.
`fixcover.py` orders by the full name first for this reason. Changing the hook changes what imports do, so it is
left for Joey to decide.

## Files

`scripts/fixcover.py` (new), `scripts/cover_upgrade.py`, `scripts/animated_cover.py`, `scripts/fixcover.sh` and
`scripts/fixanimcover.sh` (new: the source of the two files in `/mnt/Main/apps/navidrome`),
`docs/examples/covercmd1-install.sh` and `covercmd1-rollback.sh`, `deploy/targets.json` (the two scripts),
`tests/test_fixcover.py`, `tests/beets/fixcover.sh`, `tests/run.py`, `tools/nas-check.sh`.

`static_cover.py` and `cover_check.py` in the beets folder are no longer run by anything. They stay, because
covercmd1's rollback puts back the commands that call them (TODO 9).

## Checked before installing

- `tests/test_fixcover.py`, 42 checks: which album, which edition, cancel, skip, wrong answers, no terminal,
  `id:N`, `-c`, `-f`, the Cover Art Archive, animated covers, the hook's matching, `cover_upgrade.py`'s new options
  and tie-break, and how the two command files call docker.
- `tests/beets/fixcover.sh`, 7 checks in a throwaway copy of Doctor's container with real beets and a real
  pseudo-terminal: the listing, the questions, and `cover_upgrade.py`'s own swap putting each edition's file in its
  own folder. Apple Music and the encoder are stood in for.
- `covercmd1` on a fake copy of the two folders, 14 checks: it stops with nothing changed when a command file was
  changed by hand, when the release isn't in yet, when the beets container isn't running, and when `fixcover.py`
  doesn't run there; a clean install keeps owner and permissions; rollback is byte for byte and refuses after a
  later change.
- Read-only, on the real library and the real Apple Music: `fixcover.py -c portal` lists both albums, and each is
  offered both editions with its own first (Portal: 1816613278, 2025, 12 songs; Portal (The Otherside): 6832484725,
  2026, 16 songs; both have an animated cover and 4000 px artwork).
- `tests/run.py`: all checks passed.

## Checked after installing (Dec 12)

- `coverpick1` through the release path (`Done: coverpick1`): the three scripts on the NAS are byte for byte the
  repo's; Atlas 0.6.25 and Doctor 2.19.2 answer; `animated_cover.py` loads in the beets container and in Doctor;
  the old `cover_check.py` still ran, so the old commands kept working until the second package.
- `covercmd1` (`Done: covercmd1`): both files in `/mnt/Main/apps/navidrome` are byte for byte the repo's and are
  still `771 root:root`; its own read-back ran both through docker.
- As the alias runs them (`sudo /mnt/Main/apps/navidrome/...`), on the real library:
  - no terminal, `fixcover -c portal`: both albums listed with their covers, exit 3;
  - in a pseudo-terminal, `fixanimcover portal` then Enter: the question appears, "Cancelled, nothing changed.";
  - in a pseudo-terminal, `fixanimcover portal`, `2`, `s`: Apple's two editions are listed for the deluxe album
    with "Portal (The Otherside) · 2026 · 16 songs" first, then it is skipped.
- The four cover files of the two Portal albums have the same sizes and dates as before. Picking and encoding
  on the real albums is Joey's to run; it was not run.

To undo both, in this order: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-covercmd1.sh`, then
`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-coverpick1.sh`.
