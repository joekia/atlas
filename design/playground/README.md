# ATLAS desktop playground

Open [index.html](index.html) in a current browser. The portable file opens directly from Finder or Explorer. There is no install, server or sign-in. Everything here is a desktop design study. The player uses a silent clock, sample tracks and an in-memory queue. No action reaches Navidrome, the NAS or the music library.

The goal is one ATLAS experience on Mac and Windows. The website can keep serving iPhone and iPad independently. Use the web feature list to check that desktop covers the same work. Use the original moodboard to design the screens. The name **ATLAS** appears in plain capitals, without a logo.

## First review

1. Start on **Orbits**. Four bands run from the 1990s near the spindle to the 2020s at the rim. Each groove represents a year. The stars suggest a larger library. Select a marked song and click its label to play it, or click the track count to browse the whole mix.
2. Try **Play mix** and drag the disc to turn it. Under **Adjust**, change **Viewing angle** from 16° to 90° or turn off **Spin during playback**. The default angle is 28°. The disc pauses while you hover over a song, focus it with the keyboard or compare designs. Reduce Motion disables automatic rotation.
3. Switch between **Rings** and **Genres**. Genre groups use the same tracks, selection and player. Pick a genre at the bottom to filter, then pick it again to clear. The three scales are Silver, Graphite and Glacier.
4. Open **Albums**. Choose among nine sample releases on the left. The list changes in place. The image button highlights the current cover while keeping all the others within reach. The grid button restores the shelf.
5. Under **Artists**, switch between Radiohead and Balu Brigada. **Artwork & type** accepts an image or a local WOFF, WOFF2, TTF or OTF file. Change the name treatment independently of body text. Test short and long names with the built-in posters before choosing permanent artist art.
6. In **History**, each mark is a song and its height represents duration. Choose a day, open a session and replay it. Search for a song, artist, day or time such as `21:07`. **Weekly stats** links the most played releases back to the shelf.
7. Open **Playlists** to test the proposed December controls. Play, Play Next and Play Last act on the shared queue. Edit holds Rename, New cover, Cover off and Move to folder. Delete can be undone. Portal is a sample cover. Check the plays, resolution, bitrate and heart at the right of each row.
8. Click the current track in the player for **Now playing**. The menu opens all destinations. Command-K or Control-K focuses library search. Search results can take a song back to Orbits. The expand icon hides the design tools. Escape returns to the studio.

## The two starting points

Find these under **Saved**. The original version 1 files can also be imported unchanged.

| Saved direction | Main reference | Settings carried over |
| --- | --- | --- |
| Orbits · 1 | 10, Orbits and dials | Density 100%, glow 57%, heading 95%, spacing 100% |
| Cover and track list · 2 | 1, Art as light | Glow 17%, heading 85%, spacing 105%, highlighted cover with a strip of other releases |

Orbits views now save the angle and spin preference. Older files use the defaults. Former globe views open on the disc. The genre palette key now means silver tones. The legacy `paper` field stays false for file compatibility. Old Star map and Paper studies open in Orbits and Albums. The standalone single-release screen is retired. Its cover and track list live in the collection.

**Adjust** changes the current screen. Swap the inspiration or alter the controls. **Compare** pins the starting point, another treatment or a saved view on the left. Move the divider by dragging or using the arrow keys. **Save view** keeps adjustments and notes in this browser. Use the download icon in Saved to export JSON. Save important views before changing browsers or moving files.

JSON contains settings and notes only. Uploaded artist art, font files, playlist edits, queue and playback state stay in this session. A custom artist name falls back to its sample lettering when the file is unavailable. Moodboard additions use separate local storage. A reference marked temporary lasts until reload.

## What comes across from web

**Moodboard → Feature map** opens all 13 destinations from the web menu inside this prototype. The table describes the intended desktop workflow. Production support needs to be checked separately, including features already present in the desktop client.

| Web destinations | Try now in desktop | Work to verify in the real app |
| --- | --- | --- |
| Home, Explore | Daily Mix, decade rings, genre groups and song location | Releases, alerts, full library, plays, tempo and similarity layers |
| Library, Playlists | Album grid, shared list, folder and cover actions, search, loves and queue | Release types, filters, playlist imports, missing tracks, folder and cover sync |
| People, Connections | Artist posters, lettering, roles and band members | Artist metadata, custom media, full credits and shared recordings |
| Lyrics | Original timing sample within Now playing | Track-specific words, timing and device playback position |
| History, Stats | Seven days, session search and replay, ranked albums | Full history, flexible date queries, listening trends and breakdowns |
| Wishlist, Soulseek, Inbox, Doctor | Linked read-only sample panels under Manage | Real search, transfers, matching, review, import, corrections and undo |

Review the listening path and navigation first. Then validate artist identity, history detail and the management flows against actual desktop data. Keep the player and queue alive across these transitions. Real changes to the library and testing with the audio engine belong to implementation after design review.

## References and new directions

The desktop selection keeps A1b for tone and genre, A2 for orbits, A3 for small readouts, A5 for cover and list, and A9d for the top rule. Composition comes from the 11 original inspiration groups. **Web archive** preserves the original nine web sheets for comparison. The [picture codes](../themes/README.md) still identify all 71 references.

Open a picture, use the arrow keys to step through its group and **Pin to preview** to keep it beside the controls. **Add reference** accepts a picture, a note and an optional group. Choose **New direction** for an unrelated idea. Keep the original files for future rounds.

For permanent additions, preserve the IDs in `catalog.js`. Picture coordinates use the 1600 px sheets under `../themes/`. The active desktop treatments are in `directions.js`. When adding an interactive screen, include its renderer in `scenes.js`, new options in `saved.js` and round-trip checks in `check.mjs`.

## Portable review copy

Python 3 bundles the scripts, styles, local fonts, licences and reference sheets. The optional `--pictures PATH` points at the extracted `pictures` directory of the original theme ZIP for higher-resolution zooming. Keep the generated file out of Git. It includes the supplied private screenshots and covers.

```sh
python3 pack.py ~/ATLAS-Desktop.html
```

The playground uses Manrope and DM Mono for interface text. Doto and Bodoni Moda are sample artist faces. The Latin WOFF2 files come from [Fontsource](https://fontsource.org/). The SIL Open Font Licences in `fonts/` are also embedded in the portable copy. The prototype loads no hosted fonts and shares no styles with the shipping app.

## Checks

- Run `node check.mjs` for the starting points, disc projection, saved-view compatibility, references, desktop destinations and shared sample tracks.
- Run the desktop page check and engine tests in the parent project's instructions.
- In Chromium and WebKit, open the source and portable versions. Check the review path above, including fresh imports, save and reload, the comparison divider, a pinned picture, a custom artist font and both playlist queue orders. Inspect the layout at laptop size and in expanded mode. Check that the standalone file makes no network requests.
