# soulseek1 and slskdkey1: slskd in Atlas (Dec 14, 2026)

Joey asked "Can I put slskd into ATLAS? via some sort of interface?". Given two ways (a page built in Atlas on slskd's
API, or slskd's own screen inside Atlas), he answered "1.": the page built in Atlas. Choosing it was also his yes to
the one change outside the releases it needs: a key for Atlas in slskd.yml.

Two parts:

- **slskdkey1**, a one-off (`docs/examples/slskdkey1-install.sh`, `slskdkey1-rollback.sh`): Atlas's own slskd key.
- **soulseek1**, a normal release: Atlas server 0.6.26 (`server/atlas.py`), app 0.6.48 (`app/js/soulseek.js` and
  small changes in `core.js`, `pages.js`, `doctor.js`, `real.js`, `index.html`, `atlas.css`).

## What was there before

- Atlas followed slskd only indirectly: through deepcrate's task states on the Wishlist, and by reading slskd's
  complete folder (`/music/slskd/complete`) for downloads that never reached Doctor. Doctor's "Stuck in slskd" list
  told Joey to get another copy "in slskd", which meant leaving Atlas.
- slskd 0.26.2 (`ix-slskd-slskd-1`) publishes its web port, 5030, on the NAS. Its web UI isn't on the tailnet address.
  Its API needs a key or a sign-in. slskd.yml had one key, deepcrate's, inside a block deepcrate's install added
  (`# >>> deepcrate API key …` to `# <<< deepcrate`, which also holds the `web:` section). deepcrate's rollback
  (`deepcrate_setup.py slskd-remove`) cuts that whole block out.
- Atlas's container isn't on slskd's Docker network. It reaches slskd's published port through its own network's
  gateway (the NAS): checked from inside the container, `/health` answered 200 and the API answered 401 without a key.
  slskd sees those calls as coming from 172.16.12.1 (its own network's gateway).

## slskdkey1: Atlas's key

- A new random 64-character key, written twice and never printed:
  - `atlas/slskd.json` in the beets folder (`{"key": …, "note": …}`), mode 600, owner 568 (Atlas);
  - slskd.yml as `web.authentication.api_keys.atlas`, role `readwrite`, `cidr: 172.16.0.0/12` (usable only from the
    NAS's Docker networks), between `# >>> atlas (slskdkey1 …` and `# <<< atlas`, just before `# <<< deepcrate`.
- Inside deepcrate's block on purpose: outside it, deepcrate's rollback would leave Atlas's indented lines behind
  with no `web:` above them and slskd.yml would no longer read. Inside, that rollback takes Atlas's key with it and the
  file stays valid; Atlas's page then says "slskd refused Atlas's key."
- slskd reads slskd.yml again by itself: no restart, nothing interrupted.
- Read back by the install: slskd's log said "Options updated successfully", and Atlas's container reached
  `/api/v0/application` with the new key (slskd 0.26.2.0).
- Tested first on a throwaway slskd (same image, an internal Docker network, no Soulseek connection) with a copy of
  the real slskd.yml whose keys were swapped for dummies, plus a throwaway "Atlas" container: 15 checks. They covered
  a changed slskd.yml (stops, nothing changed), a key slskd takes but Atlas can't use (everything put back), the
  install, running it twice, deepcrate's own rollback on the result, this rollback, and installing again.
- Found on the way: slskd matches a key's `cidr` against the caller's address, and an IPv6 caller doesn't match
  `172.16.0.0/12`. Atlas calls slskd over IPv4, so it does.
- Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-slskdkey1.sh` takes the marked lines out
  (the rest of slskd.yml stays as it is) and deletes `atlas/slskd.json`. Backup: `slskd.yml.before-slskdkey1` beside
  slskd.yml.

## soulseek1: the page

- **Server** (`server/atlas.py`, "slskd: the Soulseek page"). Atlas reads the key from `slskd.json`; a `url` there or
  `ATLAS_SLSKD_URL` would override the gateway. The key never goes to the browser.
  - `GET api/slskd`: whether slskd is signed in to Soulseek, what it shares, how many uploads are going or waiting
    (counted, never named), and every download as one row per folder (`slskd_downloads`): the busy ones first, then
    the ones with failed files, then the finished ones. Each file says why it failed (refused, timed out,
    cancelled…).
  - `GET api/slskd/search/<id>`: how a search is going and its answers as folders (`slskd_folders`). Only folders
    with songs count. They're ordered by a free upload slot first, then the format (hi-res FLAC, FLAC, MP3 320, VBR,
    lower), then the shorter queue and the faster upload. At most 120 folders, and 60 songs listed per folder.
  - `POST api/slskd` (`slskd_action`):
    - `search` starts a search with an id Atlas makes.
    - `get` asks slskd for a whole folder from a search. The server takes the folder's files from slskd's own record
      of the answers, never from the browser.
    - `cancel` stops what's still going in a folder.
    - `retry` asks again for a folder's failed files: slskd keeps one record per file, so the old record goes
      first.
    - `forget` takes a finished folder off the list.
    - `clear` takes every finished download off the list.
    - Nothing here deletes a file.
  - slskd 0.26: a `readwrite` key may read `/application`, transfers and searches, search and queue downloads.
    `/server` needs an administrator key (403), so Atlas reads the sign-in state from `/application`. Queuing uses
    `POST /transfers/downloads/batches` (the old per-user one is marked obsolete).
  - When slskd isn't signed in, it refuses with "The server connection must be connected and logged in…". Atlas
    says "slskd isn't signed in to Soulseek right now, so it can't do that. Try again in a minute."
- **Page** (`#soulseek`, `#soulseek-search`): a white page in the menu after the Inbox ("Search and downloads").
  - The status: signed in or not, files shared, uploads.
  - The Downloads tab:
    - each folder with its progress, speed and place in the queue, and its files under "Files";
    - Stop, Try again, Remove from the list and Clear finished from the list;
    - an Inbox link on a finished folder.
  - The Search tab: Get on each folder; "Songs" lists what's in it.
  - It checks for new downloads every 3 s while something is moving, otherwise every 15 s, and only while the page is
    on screen.
  - The last search comes back when you return to the page (kept for the browser tab only).
- **Links into it:** `A.slsk.find(words)` opens the search with those words and starts it.
  - On the Wishlist, each item you look for yourself ("I'll find it", or every item when deepcrate isn't set up) has
    **Find on Soulseek** next to Copy.
  - In Doctor's "Stuck in slskd" list, each stuck folder has **Find another copy**, which searches the album's artist
    and name (or the folder's name).
  - The words are tidied first: brackets and punctuation go, so no word starts with a dash (on Soulseek that leaves
    results out).

## Checked

- `tests/test_soulseek.py`: 48 checks against a fake slskd shaped like the real answers (read from the real one,
  structure only), on the Mac's Python and on 3.12 (`tools/nas-check.sh`). They cover:
  - no key, a wrong key, and slskd not there;
  - the status, and Joey's own Soulseek name not being passed on;
  - download rows, states and why files failed;
  - search ordering and formats;
  - each action, including a user name with a slash in it;
  - the routes, an action from another site being refused, and the key never reaching the browser.
- `tests/test_lab.py`: the page's address, menu tile and loading heading. The page talks to Atlas only (no key, port
  or address of slskd's in it). The Wishlist and Doctor buttons use `A.slsk.find`.
- `python3 tests/run.py` and `bash tools/nas-check.sh`: everything passed.
- Read-only on the real slskd, before the release, from inside Atlas's container:
  - `slskd_view` gave signed in, 4,752 files in 447 folders, 0 uploads going and 3 waiting, and 6 finished download
    folders;
  - a saved search grouped into one FLAC 24/96 folder.
- After the install (Atlas 0.6.26, app 0.6.48), `GET /atlas/api/slskd` through the installed Atlas gave the same
  answer, and `js/soulseek.js` is served.

## Not checked

- The page in a browser: the browser link from this session wasn't answering.
- A real search, Get, Stop or Try again on the NAS: those reach other people on Soulseek, so they're Joey's to press.
  They're tested against the fake slskd only.

## Undo

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-soulseek1.sh
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-slskdkey1.sh
```

The first takes the page out (Atlas 0.6.25, app 0.6.47). The second takes Atlas's key out of slskd.yml. Either can
go alone: without the key, the page says Atlas has no key for slskd.
