# "Get all" on a playlist: one bundle, one import button

Status: ready-for-human (the Swift apps are done, Dec 30; Atlas, Doctor and Windows are the app session's)

Joey, Dec 29: "If I request songs from the playlist feature, "Get all X", the songs/searches will hold a trigger that will
bundle them all under one import button."

Agreed with the app session. It makes Atlas, Doctor and Windows; this branch makes the engine's part (a commit of its own, with
tests, for both), a pretend bundle, then Mac, iPhone and iPad. Canary only. Without the new fields the page stays as it is.

## What the servers will say (only additions; the app session builds it, nothing of it is tried yet)

1. Atlas, `GET api/wants`: `bundles: [{id, name, nd, of, came, coming, failed, keys}]`
   - `id` "pl-" and Atlas's id of the playlist; `name`; `nd` Navidrome's id of the playlist, for its cover, or null
   - `of` songs asked for; `came` in the library; `coming` still searched for or on their way; `failed` not found
   - `keys` Doctor's keys of its folders that wait in the Inbox
   - Told as long as it has keys or something coming. No field, or []: as today.
2. Doctor, `GET /doctor/api/inbox`, each item: `single`: "ready" | "merge" | "here" | "look" | null
   - ready: comes in as it is; merge: the album is here and lacks the song; here: the song is in the library; look: not sure
     enough, or on a wrong track; null: not looked up yet, or being worked on
3. Doctor, `POST /doctor/api/action`, `inbox_import_bundle`, `keys` as in `inbox_import_best`:
   `{ok, msg, started: [key], left: [{key, why}]}`, why "here" | "look" | "waits" | "gone". Takes only ready and merge.

Why Doctor has a rule of its own: a perfect song alone in its folder scores 75% off 4 tracks, 50% off 10, 32% off 20 (measured by
the app session in beets). So neither "ready" nor the 90% can be used, and no page repeats the rule.

## The page

- One card per bundle on Waiting: the playlist's name and cover, "7 of 12 here, 4 on their way, 1 needs a look", one key
  "Import N". N counts ready and merge among its keys; "needs a look" counts here and look.
- Opened, it shows its folders, with the keys they have now. It can be pressed before all are here.
- Its folders do not stand singly below as well. One that is in two bundles is shown in the first only.
- The badge counts the bundle as one.

## Edge cases to work through before it goes out (Joey: "Before deploying, dig into some possible edge cases")

- Pressed while songs still come; pressed twice; a folder thrown out, imported by itself or gone between the look and the press.
- All of it "here" or "look": no "Import 0". Nothing here yet, only on its way. Some or all not found.
- "Get all" undone (`want_none`) while folders wait; "Get the other N" later; the playlist renamed or deleted since.
- Two playlists that share a song. Two songs of one album, which Doctor joins into one folder ("n of m" counts songs, keys folders).
- A folder that is in `keys` and not among Doctor's items, or the other way round (the two answers are of different moments).
- Only Atlas answers, or only Doctor. An older Atlas or Doctor without the fields, or only one of them new.
- What is left over after an import says why. Undo and trash of a single folder of it.
- 200 songs in one bundle: the card opened, its height, scrolling on an iPhone. The card stays open while the page asks again.
- From the app session, for both pretend servers: a live version or a remix; a folder with extra tracks; the song or the album arriving
  another way meanwhile; Import pressed while more arrive; an import that fails halfway; Doctor or the NAS starting anew in between.

`engine/src/inbox.rs` is left alone by the app session until this is in. Cuts in `engine/` and `shared/` are its part: findings go to it as a list.

## The app session's rules for them (Atlas and Doctor)

- Pressed twice: the same bundle (same id), no second wish for a song that has one.
- One song in two playlists: one wish that carries both bundles. It counts in `of` and `came` of both, its folder is in both
  `keys`, the page shows it in the first.
- Playlist renamed: `name` is the playlist's name at the time of asking.
- Playlist deleted: `nd` is null, `name` stays the last one known, and the bundle goes on to its end.
- Live, remix and the like, when they were not asked for: `single` is "look". A folder with tracks nobody asked for: "look".
- The song is in the library, whichever way it came: "here", and it counts in `came`.
- Import pressed while more arrive: only what is ready or merge at that moment. `left` has the others with why "waits".
- An import that fails: the others go on. The folder stays in `keys` with its own error, as a single folder does today, and can be
  pressed again.
- Doctor or the NAS starts anew: Atlas keeps the mark on the wish, on disk, so the bundle is there again. Doctor's queue lives in
  memory only, so what had not begun is ready again and nothing is imported twice (that last part it still has to check).
- Deleted from the Inbox: goes to "Do it myself" as today, and leaves the bundle's `coming`.
