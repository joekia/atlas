# v5off1: the 0.5 app is gone, and one focus ring (Dec 8, 2026)

Joey, after the cleanup pass found it: "Remove .5". And, with a picture of the home page's quick add wearing two
boxes: "two selection boxes?"

Server 0.6.18, app 0.6.37.

## The 0.5 app

`server/atlas.py` no longer serves the Atlas before 0.6. Gone, 180 lines:

- the page at `/atlas/v5/` (it answers Atlas's 404 page now) and the fallback to its folder when `app6` is missing;
- `/api/ego` and `/api/path` (its Connections) with the graph they read, and the nightly build step that wrote
  `graph.json` (the build's next run leaves the file out);
- `/api/preview` (30-second Deezer previews) and the page's permission to play from Deezer's servers: nothing
  plays from outside now (`media-src 'self'`).

Not touched: `/api/settings` (the only way to set the ListenBrainz name without editing `settings.json`), and the
files the nightly build still writes in the 0.5 shape, because `build_lib` assembles the 0.6 library from them.
The 0.5 app's own files (`atlas/app`, `atlas/app.prev`, 320 KB) stay on the NAS until a one-off takes them away:
the rollback below needs them.

## Two boxes

The home page gives everything that takes the keyboard a ring (`.lab :focus-visible`), and that rule outweighed
the one that keeps a ring off an input inside a field, whose border is already the ring. So the quick add and the
people search showed two boxes. One rule after it takes the inner ring off. It had been there since the home page
was redone; the cleanup did not cause it.

## Checks

`python3 tests/run.py`; `tests/test_serve.py` now asks for the 0.5 page, its connections and its previews and
expects 404 for each. After installing: a rebuild from the home page's footer, watched to the end.

## Undo

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-v5off1.sh
```
