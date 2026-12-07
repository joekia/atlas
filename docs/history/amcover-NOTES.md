# cover1 + amcover2: animated covers on import work again (Dec 4, 2026)

Inbox 2.8.3 → 2.8.4 (cover1); `animated_cover.py` adopted into the repo and fixed (amcover2).

## What Joey asked

"imported el camino, and the animated cover didnt carry over. can you confirm the script works?" (The 600 px
`cover.webp` in El Camino's folder from 20:06 EST is one Joey made himself.)

## What was found (read-only first)

El Camino's clean copy came in from the Inbox at 13:36 EST, replacing album 210. The old copy's `cover.webp` (960 px,
610 frames, 17,059,156 bytes, made Dec 1) went to the trash with it; the new copy got none. Two faults, either enough:

1. **The hook never ran the script properly from the Inbox.** beets' hook runs
   `python3 /config/beets/scripts/animated_cover.py ...` after each album import. Doctor's container has `/venv/bin`
   off its PATH, so `python3` is the system Python, which has no `requests`: `ModuleNotFoundError`, exit 1, on every
   Inbox import. (It used to work when imports ran in the old beets container.)
2. **The script couldn't get Apple Music's web token.** It scrapes the token from music.apple.com's scripts with the
   pattern `eyJh...`. Apple reordered the JWT header (`{"typ": "JWT", "alg": "ES256", ...}`, so `eyJ0...`), the
   pattern found nothing, and once the cached token (`.am_token.json`, Nov 17) was 7 days old, every run failed:
   "could not find Apple Music web token", logged as "no confident Apple Music match". `am_hunt.py` and
   `static_cover.py` reuse that code, so they were broken too.

Of the 151 albums imported since Nov 24, 131 have no `cover.webp` (many would have none anyway: Apple has motion art
for only some albums; 34 are jippy's Bandcamp tapes).

## What changed

- cover1 (`doctor/doctor_inbox.py`): the beets helper runs with its own Python's folder first on PATH, so hooks get
  `/venv/bin/python3`. An import that replaces a copy now copies that copy's `cover.webp` from the trash batch into
  the new album when it has none (same folder first; otherwise one album and one cover). The toast says "Kept the
  animated cover from the copy you had."
- amcover2: `scripts/animated_cover.py` in the repo (adopted byte-identical, then fixed). The token pattern takes any
  JWT; `pick_token` keeps only ES256 tokens good for another hour.

## Checks

- `tests/beets/inbox_import.sh` (real beets in Doctor's image, PATH as Doctor's): the hook runs with
  `/venv/bin/python` and imports requests; a replace import keeps the old copy's cover; the trash keeps its copy; an
  album with a cover keeps it; no guessing between albums. 10 checks. Against the old Inbox code it fails on the hook
  and the cover, as El Camino did.
- `tests/test_amtoken.py`: 8 checks (new and old header, expired and non-ES256 tokens passed over, following the page
  to the chunk).
- Live, before installing (throwaway container): El Camino matched (Apple id 1052966287) and encoded at 960 px,
  17,059,156 bytes: the same file the old copy had.
- Live, after installing (Doctor's container, as the hook runs): token found, Kid A matched; Apple has no motion art
  for it.

## Packages

- `cover1.tgz` sha256 `ecb8d3089075cc5b3c3ff946096aac9f1ff97da708624b40c2accb8b68fb0b87`. Undo:
  `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-cover1.sh`
- `amcover2.tgz` sha256 `78fa7b5391b7d7b145cf9ff54a6f9c8d4bb3df8fa9669e72f988c79cb216a34f`. Undo:
  `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-amcover2.sh`
  (`amcover1` was built before cover1 was recorded as installed, so it carried the Inbox file too; it was deleted
  unused.)

Both installed Dec 4, 2026 by Claude Code: `Done`.

## Filling in the albums that missed out (Dec 6, on Joey's "Yes, fill them in")

`docs/examples/amcover-fill.py` ran `animated_cover.py` (as the hook does: Doctor's user, `/venv/bin` first, no
`--force`) over every album imported since Nov 24 without a `cover.webp`: 144 by then.

- 7 got an animated cover: Gorillaz – Demon Days (1080 px), The Black Keys – Peaches! (864), Ohio Players (960),
  Magic Potion (768), Dropout Boogie (768), Delta Kream (1080), Aphex Twin – Blackbox Life Recorder 21f / in a room7
  F760 (512). All animated WebP under 25 MB, owned by Doctor's user.
- 109: Apple Music has the album but no animated cover.
- 28: not found on Apple Music (12 are jippy's Bandcamp tapes; the rest odd names, singles and collaborations).
  `am_hunt.py` can look harder for any that matter.
- No errors, no ambiguous matches. Navidrome's watcher listed each new `cover.webp` in its folder record about 10 s
  after it was written.
