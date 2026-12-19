# ATLAS desktop playground

Open [index.html](index.html) in a current browser. The portable file opens directly from Finder or Explorer. There is no install, server or sign-in. Everything here is a desktop design study. The player uses a silent clock, sample tracks and an in-memory queue. No action reaches Navidrome, the NAS or the music library.

The goal is one ATLAS experience on Mac and Windows. The website can keep serving iPhone and iPad independently. Use the web feature list to check that desktop covers the same work. Use the original moodboard to design the screens. The name **ATLAS** appears in plain capitals, without a logo.

## First review

1. **Orbits** opens on 4,348 songs. Hover to read a title, click a dot to select it, then click its label to start the silent player. Choose **Sample library** beside the count to search the collection and locate any song. The 24-song Daily Mix has its own play, shuffle and list controls.
2. Switch between **Rings** and **Genres** with the same selection. Drag to rotate and tilt, Shift-drag or right-drag to pan, and scroll or pinch to zoom. The target button resets the camera. Under **Adjust**, turn **Tilt** to 90° for a face-on record. Click a genre to filter and again to clear. Try ATLAS, Graphite and Glacier under **Genre tones**.
3. Click the **cover in the player** for **Now playing**. The large sleeve and timed lines appear together. Click a line to seek. Scroll ahead or use the arrow keys, then choose **Follow**. Click the player cover again to return. The upload icon accepts a local LRC or TTML file for the current song. The built-in lines are original timing samples.
4. Drag the **volume dial** in the player. Open **EQ** for the larger controls, presets and response graph. Drag left to decrease and right to increase. The face stays centred. Vertical movement has no effect, including at the rim. Shift gives finer control. The wheel and arrow keys work too. Double-click to reset. Try the same gestures on the design controls under **Adjust**.
5. Under **Artists**, compare Radiohead and Balu Brigada. The three-dot button opens **Artwork & type**. Change the portrait, background and wordmark separately. Switch to a typeface or try a local WOFF, WOFF2, TTF or OTF file. Use the heart beside Play to add or remove an artist in **Loved**. The menu shows loved artists and tracks together. Open **Credits** to follow band members.
6. **Albums** keeps the shelf visible as the track list changes. Browse all nine Radiohead studio albums and the 16-track *Portal (The Otherside)* study. Switch between the grid and a large sleeve with a strip of nearby releases.
7. In **History**, each mark is a song and its height represents duration. Choose a day, open a session and replay it. Search for a song, artist, day or time such as `21:07`. **Weekly stats** links the most played releases back to the shelf.
8. Under **Playlists**, try Play, Play Next and Play Last on December. Edit holds Rename, New cover, Cover off and Move to folder. Deleting the sample playlist can be undone. Check plays, resolution, bitrate and hearts on the right.
9. The menu opens all destinations. Command-K or Control-K focuses search. Search results can take a song back to Orbits. The expand icon hides the design tools. Escape returns to the studio.

## What each mark means

- **One dot represents one song** in both views, including the song inside the selection brackets. The player's clock never moves the map. Colour indicates genre. Only distance from the camera and zoom affect dot size. Plays appear in the label. They add no extra marks or glow.
- **Rings** uses IBM Plex Mono and one closed ring per decade. The oldest song sits at the centre. Within a band, year determines radial order and similar sound directions sit near each other. Busy decades get more space. Songs without a year sit in an outer Undated band.
- **Genres** projects three sound coordinates into the same perspective camera. A track without coordinates sits near analysed tracks on its album, or in its genre's region if none are analysed. These rules follow ATLAS web. Pins at identical coordinates spread slightly to keep them selectable. Filtering leaves positions intact.
- **Playback** marks 15 seconds and whole minutes for ordinary songs. Longer recordings use wider intervals. Lyrics follow the same clock. The study reads line starts from LRC timestamps or TTML `begin` values. Input stays local. It does not perform a lyrics lookup.
- **Sound** shows a calculated five-band response at the displayed sample rate. The master level is separate from that curve. At 0 dB with mute off and flat or bypassed EQ, the indicator reads **Bit-perfect**. Changing the signal switches it to **Audio Lab**. Both are simulated states. No audio device is controlled.

## Try your own library locally

In **Orbits → Adjust**, choose **Open ATLAS library** and select an existing ATLAS `lib.json` file or saved `/api/lib` response. This is optional. The study reads the web format's positional album and track rows, including years, genre families, durations, play counts and optional XYZ positions. Duplicate track IDs or invalid rows leave the current map intact. Use the sample button or reload to clear the file. No upload or server is involved.

The file replaces Orbits and song search for this session. It can drive the silent player and queue. Albums, artists, playlists and history remain review examples. The source checkout includes 132 named example tracks and fills the map with numbered test tracks. The private copy adds 4,216 distinct named catalog entries instead. Both samples use illustrative play counts and sound positions.

For keyboard control, focus the map. Arrows turn and tilt the camera, Shift with arrows pans, plus and minus zoom, and Home or zero resets. Enter plays the selection. The searchable list provides a keyboard path to every song.

## The two starting points

Find these under **Saved**. The original version 1 files can also be imported unchanged.

| Saved direction | Main reference | Settings carried over |
| --- | --- | --- |
| Orbits · 1 | 10, Orbits and dials | Heading 95%, 25° tilt, decade rings |
| Cover and track list · 2 | 1, Art as light | Glow 17%, heading 85%, spacing 105%, highlighted cover with a strip of other releases |

Saved Orbits studies keep rotation, tilt, zoom, pan, genre and the selected index. Legacy density, glow and automatic rotation settings have no effect on the map. Old globe and Star map studies open in Orbits. The legacy `paper` field stays false and old Paper studies open in Albums. The cover and track list share the collection view.

**Adjust** changes the current screen. Swap the inspiration or alter the controls. **Compare** pins the starting point, another treatment or a saved view on the left. Move the divider by dragging or using the arrow keys. **Save view** keeps adjustments and notes in this browser. Use the download icon in Saved to export JSON. Save important views before changing browsers or moving files.

Exported JSON contains settings and notes only. Local library data, artwork, fonts, timed text, playlist edits, hearts, volume, EQ, queue and playback state stay in this session. A custom artist name falls back to its sample lettering when the file is unavailable. Moodboard additions use separate local storage. A reference marked temporary lasts until reload.

## What comes across from web

**Moodboard → Feature map** opens all 13 destinations from the web menu inside this prototype. The table describes the intended desktop workflow. Production support needs to be checked separately, including features already present in the desktop client.

| Web destinations | Try now in desktop | Work to verify in the real app |
| --- | --- | --- |
| Home, Explore | Library map, decade rings, 3D genre groups, Daily Mix and song location | Live library sync, releases, alerts, tempo and similarity layers |
| Library, Playlists | Album grid, shared list, folder and cover actions, search, loves and queue | Release types, filters, playlist imports, missing tracks, folder and cover sync |
| People, Connections | Artist backdrops, logos, lettering, roles and band members | Artist metadata, custom media, full credits and shared recordings |
| Lyrics | Timed text inside Now playing, file import and line seeking | Track-specific words, timing and device playback position |
| History, Stats | Seven days, session search and replay, ranked albums | Full history, flexible date queries, listening trends and breakdowns |
| Wishlist, Soulseek, Inbox, Doctor | Linked read-only sample panels under Manage | Real search, transfers, matching, review, import, corrections and undo |

Review the listening path and navigation first. Then validate artist identity, history detail and the management flows against actual desktop data. Keep the player and queue alive across these transitions. Real changes to the library and testing with the audio engine belong to implementation after design review.

## References and new directions

The desktop selection keeps A1b for tone and genre, A2 for orbits, A3 for small readouts, A5 for cover and list, and A9d for the top rule. Composition comes from the 11 original inspiration groups. **Web archive** preserves the original nine web sheets for comparison. The [picture codes](../themes/README.md) still identify all 71 references.

Open a picture, use the arrow keys to step through its group and **Pin to preview** to keep it beside the controls. **Add reference** accepts a picture, a note and an optional group. Choose **New direction** for an unrelated idea. Keep the original files for future rounds.

For permanent additions, preserve the IDs in `catalog.js`. Picture coordinates use the 1600 px sheets under `../themes/`. The active desktop treatments are in `directions.js`. When adding an interactive screen, include its renderer in `scenes.js`, new options in `saved.js` and round-trip checks in `check.mjs`.

## Portable review copy

Run the following in the playground directory for a self-contained review file.

```sh
python3 pack.py ~/ATLAS-Desktop.html
```

The default build includes the sheets, a Radiohead concert photo, local fonts, licences and scripts. The repository uses the A5 reference sleeves, a typographic cover for *A Moon Shaped Pool* and sample lettering. The [artwork credits](artwork/README.md) are included in the portable file.

- `--pictures PATH` accepts the extracted `pictures` folder from the original reference ZIP. It checks for all 71 originals.
- `--artwork PATH` embeds JPG and PNG files from a dedicated local folder. Include only images meant for the review. Album files use the release keys in `samples.js`, for example `rainbows.jpg` and `moon.jpg`. Standalone tracks use their `sleeve` keys. Portraits use `radiohead.jpg` and `balu.jpg`. Optional transparent logos use `radiohead-logo.png` and `balu-logo.png`. With the current Radiohead portrait, the stacked lettering can be framed directly from that image.
- `--sample PATH` accepts a JSON list of additional demo rows, each shaped like `[title, artist, album, year, genre, seconds]`. Genre is a zero-based index in `map.js`. Use public sample metadata here. Local library snapshots are read only through the file picker.
- Keep private screenshots, catalog data and generated review files outside Git. The private copy uses Apple's public catalog artwork. The playground makes no network requests.

**Type** uses the desktop client's local IBM Plex Mono file for Orbits, levels and timing. Manrope and DM Mono handle the remaining interface. Doto and Bodoni Moda are sample artist faces. The four Latin WOFF2 files in `fonts/` come from [Fontsource](https://fontsource.org/). All five font licences are embedded.

## Desktop handoff

Keep the desktop client and web app independent during design review. When an implementation is approved, bind the map to library years, real listening times and sound coordinates. Bind timed text to the active song and the device clock. Confirm the actual signal path before displaying a bit-perfect state. Use artist-specific media when available and preserve readable fallbacks. The sample clock, volume and EQ model are for reviewing interactions only.

## Checks

- Run `node check.mjs` for the two starting points, one mark per song at multiple library sizes, camera and picking behaviour, local snapshot validation, filter response, timing parser, saved views, references and all desktop treatments.
- Run the desktop page check and engine tests in the parent project's instructions.
- In Chromium and WebKit, open the source and portable versions. Check the review path above, including fresh imports, save and reload, the comparison divider, a pinned picture, a custom artist font and both playlist queue orders. Inspect the layout at laptop size and in expanded mode. Check that the standalone file makes no network requests.
