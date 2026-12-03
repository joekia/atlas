# Atlas 0.6.8 (server 0.6.6): sprawling tree, roomier Everyone, Inbox library link, lyrics search (Dec 2, 2026)

## What Joey asked (22:47)
- Tree: "one to one just like how Everyone is set up, where a single point will open up the tree, not just folded nicely but sprawling out and spreading out to be able to actually explore. Make the individual bubbles larger but show less."
- Everyone: "more spread out. They overlap way too much and cause a confusing web of things. Also, photos aren't loading."
- Inbox: link "In your library" to where the album actually is.
- (Lyrics search follows from his lyrics request; see claude/lyrics1/NOTES.md for the beets side.)

## Changes
- **Tree** (`connections.js` renderTree): a pan/zoom canvas like Everyone. The artist is a 168 px bubble in the middle; the groups (Members and guests, Producers, Writers, Engineers and mixers, Their albums, and from MusicBrainz/Wikidata Bands they were in, Members went on to, Inspired by, Inspired) sit around it as purple serif pills. Tapping a group fans its people out away from the middle (112 px bubbles, six at a time plus a "+N" bubble); tapping a person fans their albums out further and opens a card (Open their page, Start from them). Every fan points away from where it came from; a short settle pushes apart anything that overlaps. Curved grey lines with open arrowheads, purple along the path to whoever is selected. Names go above a bubble when its line arrives from below. Desktop starts with the first group open, phones with just the groups. Zoom buttons, back-to-the-middle, drag, pinch, wheel, arrow keys, Escape; every bubble is a button or link (album bubbles open the album page).
- **Everyone**: each person's three strongest ties form the layout's springs and the lines drawn by default; tapping someone draws all of theirs. Room between faces up from +54 to +118, springs 1.5x room, repulsion 3.4e6, wider gaps between groups; starts zoomed so a face is about 40 px.
- **Photos**: tested both Chromium and WebKit (the iPad's engine) with photos on every face: all load. The initials Joey sees are people Atlas has no photo for (its photo step only uses Wikimedia Commons by MusicBrainz id for people, so producers and engineers often have none). Read-only check sent to Joey to see what Atlas found for the people in his screenshot.
- **Inbox**: "In your library" on a candidate is a link to the album page (`#album-a<id>`); if Atlas hasn't built since the album arrived it shows the folder on hover, and the duplicate block always shows "Library / <folder>" and links the album name.
- **Lyrics** (needs lyrics1): `atlas.py` 0.6.6 (`patch_atlas_0_6_6.py`, sha `621eeff7fe8b`) adds `/api/lyrics` (track keys with lyrics), `/api/lyrics/search?q=` (whole phrase first, then all words; accents, case, punctuation and apostrophes ignored; up to 40) and `/api/lyrics/t<id>` (lines with LRC times). Reads a snapshot of beets' library.db, refreshed at most once a minute when it changed. Search (the magnifier) shows "In the lyrics" under the library results with the matching line marked; tapping one opens the album and the lyrics with that line highlighted. Album pages get a Lyrics button on songs that have lyrics.
- `#qres` lost its list role (axe aria-required-children).

## Tests
- Browser (live test server with a beets-like DB holding lyrics, plus Doctor 2.8 through a /atlas + /doctor proxy): 25/25. Covers the tree at 1440, 1158 (iPad) and 390 px (opens, tapping someone fans their albums and opens the card, a group, +N, back to the middle, no bubbles on top of each other, no page errors), Everyone at each size, lyrics search with marked lines, the lyrics sheet with the hit highlighted, Lyrics buttons, synced times, the Inbox link and folder.
- axe (WCAG A/AA serious+critical): tree, Everyone, album, search with lyric results, desktop and phone: clean.
- Prototype smoke test (sample data): tree, Inbox link, no errors.
- Fake NAS (with atlas067b and lyrics1 installed first): 12/12. Install shows server 0.6.6, app 0.6.8 and "Songs with lyrics Atlas can search: 2"; live lyrics search; reinstall refused; rollback to 0.6.5 with the 0.6.7 app; reinstall; refusals without atlas067b, with Atlas down, and a tampered package.

## Package
- `atlas068.tgz`, sha256 `a374a102ca306b14916eff084bf5b9d9ba859d374ff55b43e500c5a812598a3d`. Guard: atlas.py 0.6.5 `cd9dcd288493` (from atlas067b).
- Install: `sudo mv /mnt/Main/media/atlas068.tgz /tmp/ && echo "a374a102ca306b14916eff084bf5b9d9ba859d374ff55b43e500c5a812598a3d  /tmp/atlas068.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/atlas068 && sudo tar xzf /tmp/atlas068.tgz -C /tmp && sudo bash /tmp/atlas068/install.sh`
- Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-atlas068.sh`
- Prototype artifact at version `1796271964-ef9d`.
