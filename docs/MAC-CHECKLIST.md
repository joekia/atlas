# ATLAS desktop · Mac test tally

Dec 21 · **21 passed · 2 new** · M26, M27

Joey, Dec 21: "All Tests work." That is M16 and M22 to M25.

M15 and M17–M21 belong to Astra's 0.2.0, which is not in this repo yet. The `ATLAS-0.1.0-mac-arm64.zip` of Dec 21 is not it: it is this app as of `a151626`, packaged. Space, H, the icons and the waveform came after that.

**NAS verification** · 605 engine tests and 154 WebKit checks passed. Mac and Windows engine code and the Mac app passed type-checking. None of this ran on a Mac.

Update once while online. Keep headphone volume low on the device before trying full output.

```sh
cd ~/Code/atlas_desktop_client && git pull --ff-only && cd app && cargo run
```

## New desktop checks

- [ ] **M26 · Fog.** Open Orbits, then Genres. There should be soft colour where the songs are, thinner as you zoom in and gone from the empty parts. It goes on under the player bar, and no dots do. Turn and zoom the map: it should stay smooth. Say if the fog is too strong or too weak.
- [ ] **M27 · Waveform while a song arrives.** Play a song without a ↓. The waveform should start at the left within a moment and grow to the right as the song comes in, with a plain line for the rest. Skip to another song halfway: the new one starts empty. A song with a ↓ should have its waveform almost at once.

## Confirmed on the Mac

- [x] **M00 · Offline sign-in.** The app opens with a saved account and Navidrome unreachable. This result covers startup. M09 covers the cached content.
- [x] **M01 · Dial and output.** Play a supported FLAC. Drag left and right, then straight up. Only horizontal movement changes volume. Shift gives fine control. Half volume reads −18.1 dB through the engine. With the device turned down, double-click to reset. Open the format label and check the device and verdict.
- [x] **M02 · Player and queue.** Scrub halfway through a song. Hide and reopen the queue at full width and at the smallest window size. Verify the current track, time and queue order survive. Check that the dial, Loved and transport stay reachable.
- [x] **M02a · Seek during loading.** Pick a song without a ↓ while online. Click halfway along the time scale immediately, then click farther along before it starts. On a seekable track the first sound should be at the last place you chose. Try skipping to another song during loading too. It should start at the beginning.
- [x] **M03 · Albums.** Try a long album title. Hover a track and Tab to it. Next inserts one song after the current one. Add to queue appends it. Neither starts playback. Check Play Next and Play Last on the album itself.
- [x] **M04 · Now playing.** Click the small sleeve. Check the large artwork, background and lyrics. Click a line to seek, scroll and press Follow. Click the small sleeve to go back, or the large one to open the album. Try one song without lyrics too.
- [x] **M05 · MP3, AAC and Opus.** Play one of each. AAC may appear as M4A before playback. Check the codec in the player, listen for glitches, jump to the middle and let the next track start. All three should say Not bit-perfect. A device must offer the file's rate to use the engine.
- [x] **M06 · Autoplay.** Turn it on and let a short queue run low. Watch for the added songs. Turn it off and verify it stops extending the queue.
- [x] **M07 · Smart shuffle.** Try two Fit values on a mixed queue. Confirm the current song stays put, then turn shuffle off and check the original order.
- [x] **M08 · Saved queue.** With repeat and shuffle on, pause midway and quit normally. Reopen. Check the track, paused position and modes, then press Play and turn shuffle off.
- [x] **M09 · Offline library.** Open an album, artist, playlist and lyrics online. Wait for ↓ on a track and quit. Disconnect and use the command below. Check saved pages, art, lyrics and playback from the saved time. Reconnect and try search without interrupting playback.

```sh
cd ~/Code/atlas_desktop_client/app && cargo run --offline
```

- [x] **M10 · Rate change.** Play consecutive 44.1 and 96 kHz files. Compare the signal path and Audio MIDI Setup at each rate. Listen for gaps or pitch changes.
- [x] **M11 · Disconnect.** At safe listening volume, disconnect the selected Scarlett during playback. Check the notice, fallback output and playback position. Reconnect and select it again.
- [x] **M12 · Navigation and count.** Open ATLAS online. Compare the total on Orbits with Songs. Try ⌘K for search and switch between Albums, Artists, Playlists and Explore. Use Back. The current song, queue and position should stay intact.
- [x] **M13 · Map and playback.** Pick a dot while music plays. The selection alone should leave playback alone. Switch between Rings, Genres and Years. Drag to rotate, Shift-drag to pan, scroll or pinch to zoom and reset. Filter by genre. Try Next, Add to queue and Play song on a selected recording. Check the title matches each time.
- [x] **M14 · Small window and offline map.** At the smallest window size, toggle the queue over the map. Check all controls are reachable. After the map loads online, quit normally, disconnect and reopen with the offline command under M09. Try a downloaded song, then reconnect. The queue should stay put.
- [x] **M16 · The map alone.** Press H on Orbits. The header, labels, keys, queue and player go, and the map stays where it was. Drag, Shift-drag and scroll. Try G, R and Y. H or Esc brings everything back, with the same song, camera and filter. A double-click beside the dots does the same as H. Play goes on throughout.
- [x] **M22 · Space.** Click a dot, then press Space twice while a song plays. It should pause, then go on from the same place. No white frame should show round the window.
- [x] **M23 · Waveform.** Play a song you know with a quiet opening or a break. Once it has arrived (↓) the plain line should become its waveform. Check that the quiet part sits where you hear it. Click in it to seek. Skip through a few songs: each has its own, and nothing should stutter while one is drawn. Say how long it takes to appear.
- [x] **M24 · Zoomed out.** Zoom all the way out in Rings and Genres. The dots should be fine and even, with no glow. No two decade names should touch. Zoom in: the names and colours come back.
- [x] **M25 · Icons.** Find Rings, Genres, Years, Next and Add to queue without words, on the map and in an album, Songs and a playlist. Rest the pointer on one to read its name. Say which one is not clear.

The longer procedures are in [MAC-APP.md](MAC-APP.md).
