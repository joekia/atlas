# Atlas desktop playground

Open [index.html](index.html) in a browser to try desktop layouts. The playground lives in the desktop design folder and reads its fonts, tokens and player styles from the desktop project. It has no Tauri commands, network calls, real audio or access to the music library. The song names, listening figures, queue and device readouts are sample content.

## First review

Start in **Moodboard**. The original collage, 11 inspiration themes and nine Atlas themes share the picture codes in [the reference index](../themes/README.md). Choose a theme to see where it could fit. Open a picture, use the arrow keys to move within the group, then **Pin to preview** to keep it beside the controls.

The strongest thread across the two sets is a quiet frame around something expressive. The cover, the constellation or the listening history gets the colour. A single display face and small mono labels tie the screens together.

| Study | What to look for |
| --- | --- |
| A1 + 7, A2 + 10 or 6 | Compare a discovery map with the same mix on decade rings or a globe. Try 9 for stacked contours. |
| A3 + 2 or 3 | Compare a strong nameplate with a quieter format readout. A cover glow from 1 is a third option. |
| A4 + 2 or 5 | Test how large the artist name can get before the records lose their place. |
| A5 + 1 or 3, A6 + 5 | Compare a cover-lit album, a ruled track list and the same hierarchy on warm paper. |
| A7 + 8 or 11 | Inspect listening by day and hour, then try the denser chart. |
| A8 + 7 | Trace a band's credits through a small network of faces. |
| A9 + 3 or 4 | Search the sample tracks and compare square menu tiles with softer controls. |

These pairings are proposals. The playground keeps the supplied suggestions on the source pages.

## Try a direction

- On **Explore**, drag the stars to rotate. Select a bright point and click the song label to start its silent demo clock. The smaller particles illustrate a larger library. Click a genre twice to filter and clear it.
- Choose a theme in the bottom strip. Switch between Dark and Paper, change the type size, then try a different source under **Paired with**. **Reset** restores that study. The expand icon hides the design tools. Escape brings them back.
- **Playlists** opens December with the proposed Play, Play Next, Play Last, Edit and Delete icons. Edit groups Rename, New cover, Cover off and Move to folder. Each track ends with plays, sample details and a heart. All playlist changes are temporary. The supplied Portal artwork stands in for the playlist cover.
- **Compare** pins a baseline on the left. Drag the divider or use its arrow keys. Adjustments apply to the right. **Save view** keeps the layout, settings and notes. A saved view can also be the baseline.
- Use the download icon in **Saved** to export JSON. Send the JSON with your feedback or import it on another computer. It excludes pictures, playback state and playlist edits.

## Bring more references

**Moodboard → Add reference** accepts an image, a note and an optional theme. Choose **New direction** for an unrelated idea. Open the added picture to pin it while exploring a design. Added images and saved views live in the current browser profile. An image is marked temporary if storage is unavailable or full. Keep the originals and export important views before changing files or browsers.

For permanent additions, keep the existing IDs stable. Add a sheet under `../themes/` and an entry to `catalog.js`. Each picture has a code, a caption and its left, top, width and height on a 1600-pixel sheet. For a new interactive theme, add its renderer to `screens` in `scenes.js` and its default pairing in `studio.js`. Add any new adjustments to the saved-view validation too.

## One-file copy

From this folder, Python 3 can make a portable copy for private review.

```sh
python3 pack.py ~/Atlas-Playground.html
```

An optional `--pictures PATH` takes the extracted `pictures` directory from the theme ZIP. This includes the individual originals for zooming. The default build crops the existing sheets. Both builds work offline. Keep generated copies out of Git. They contain personal reference screenshots, album art and the desktop fonts.

## Check a change

1. Open both the source and bundled file. Check the full set of theme buttons, all source groups and a tall picture such as 7a.
2. Filter the mix, select a song, adjust a slider and compare with a second layout.
3. Exercise Play Next and Play Last in December. Check the queue order, edit menu and hearts.
4. Save a view with a note, export, reload and import it. Add a picture, pin it and remove it.
5. Check for network requests outside the local files and check the desktop layout at 1280 × 800.
