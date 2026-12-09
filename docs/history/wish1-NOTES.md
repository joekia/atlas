# wish1 (Dec 8, 2026): the new design everywhere, Wanted first, deepcrate's off switch

What Joey asked for, in his words: "push the new format to ATLAS, the old theme is still pushing through", then
0) Wanted above "Albums need a fix", with a MusicBrainz link when a search finds nothing, 1) covers and coloured
actions on the fix rows, 2) centre "Your listening", 3) a kill switch for deepcrate and a default-off toggle for
"songs you're missing", 4) incomplete albums in the wishlist, draggable.

## What changed

- **Design**: every page wears the two greys. The switch bottom right is gone (`data-skin='mono'` is set in
  `index.html` and `core.js`). The old page colours are still in the CSS, unused; the cleanup after this removes them.
- **Home**: the order is now song, Wanted, fixes, people, listening. A fix row shows the album's cover (44 px);
  Fix is blue, It's fine green, Clean copy red. "Your listening" and its calendar sit in the middle of the page.
- **Search (home and Wishlist)**: when Albums, Songs or Artists finds nothing, or MusicBrainz doesn't answer, the
  message carries "Look it up on MusicBrainz": the same words searched on musicbrainz.org (release groups,
  recordings or artists), in a new tab.
- **Wishlist**:
  - a switch **deepcrate On/Off** (server: `settings.json` `deepcrate_off`). Off: nothing is sent, and on its next
    pass Atlas stops the downloads deepcrate hasn't finished and deletes its entries for them (`dc_take_back`). A
    download that already finished is still followed through Doctor and the Inbox. On again: everything not held is
    sent again.
  - each item has **I'll find it** / **Send to deepcrate** (`hold` on the item). With deepcrate set up, To get is
    two lists, "deepcrate looks for these" and "You look for these"; a row can be dragged from one to the other.
  - **Incomplete albums** (Doctor's list) show under To get. "Get the album", or dragging one onto either list,
    puts a fresh copy of the whole album on the wishlist (`why: replace`, the same item as a clean copy).
    Doctor's own "Add the missing songs to the wishlist" button did an album want by name, which Atlas read as
    already in the library the moment it was added; it now does the same as here ("Get the whole album").
  - **Top songs you're missing** is hidden unless its switch is on (kept in this browser, `atlas-wl-miss`).

## Checks

`tests/test_wishlist.py` (17 new: the switch, the hold, what is taken back and what is left), `tests/test_lab.py`
(the new order, no switch). Looked at in a headless browser on the real library through a read-only proxy: the
Wishlist, the home's three changed sections, Doctor and Library; the dragging and both switches on the sample library.

## Undo

`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-wish1.sh` puts the app and the server back. The
switch's state (`deepcrate_off` in `atlas/settings.json`) and any `hold` marks stay in the files; the older server
ignores both, so everything on the list goes to deepcrate again.
