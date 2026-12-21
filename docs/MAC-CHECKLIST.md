# ATLAS desktop · Mac test tally

Dec 21 · **11 open** · 5 new, 4 earlier feature checks, 2 with the Scarlett.
One confirmed check is recorded below. This list tracks the current handoff.
The previous offline build was reported working. M08 and M09 cover the detailed behaviour with the new controls. Keep the automatic checks separate from hands-on results.

**NAS verification** · 584 engine tests and 111 WebKit checks passed. Mac and Windows engine code and the Mac app passed type-checking. A separate read-only run decoded and sought through all 59 compressed tracks. These checks used a simulated output device or no audio device.

Update once while online. Keep headphone volume low on the device before trying full output.

```sh
cd ~/Code/atlas_desktop_client && git pull --ff-only && cd app && cargo run
```

## New in this build

- [ ] **M01 · Dial and output.** Play a supported FLAC. Drag left and right, then straight up. Only horizontal movement changes volume. Shift gives fine control. Half volume reads −18.1 dB through the engine. With the device turned down, double-click to reset. Open the format label and check the device and verdict.
- [ ] **M02 · Player and queue.** Scrub halfway through a song. Hide and reopen the queue at full width and at the smallest window size. Verify the current track, time and queue order survive. Check that the dial, Loved and transport stay reachable.
- [ ] **M03 · Albums.** Try a long album title. Hover a track and Tab to it. Next inserts one song after the current one. Add to queue appends it. Neither starts playback. Check Play Next and Play Last on the album itself.
- [ ] **M04 · Now playing.** Click the small sleeve. Check the large artwork, background and lyrics. Click a line to seek, scroll and press Follow. Click the small sleeve to go back, or the large one to open the album. Try one song without lyrics too.
- [ ] **M05 · MP3, AAC and Opus.** Play one of each. AAC may appear as M4A before playback. Check the codec in the player, listen for glitches, jump to the middle and let the next track start. All three should say Not bit-perfect. A device must offer the file's rate to use the engine.

## Earlier checks awaiting an explicit result

- [ ] **M06 · Autoplay.** Turn it on and let a short queue run low. Watch for the added songs. Turn it off and verify it stops extending the queue.
- [ ] **M07 · Smart shuffle.** Try two Fit values on a mixed queue. Confirm the current song stays put, then turn shuffle off and check the original order.
- [ ] **M08 · Saved queue.** With repeat and shuffle on, pause midway and quit normally. Reopen. Check the track, paused position and modes, then press Play and turn shuffle off.
- [ ] **M09 · Offline library.** Open an album, artist, playlist and lyrics online. Wait for ↓ on a track and quit. Disconnect and use the command below. Check saved pages, art, lyrics and playback from the saved time. Reconnect and try search without interrupting playback.

```sh
cd ~/Code/atlas_desktop_client/app && cargo run --offline
```

## When the Scarlett is available

- [ ] **M10 · Rate change.** Play consecutive 44.1 and 96 kHz files. Compare the signal path and Audio MIDI Setup at each rate. Listen for gaps or pitch changes.
- [ ] **M11 · Disconnect.** At safe listening volume, disconnect the selected Scarlett during playback. Check the notice, fallback output and playback position. Reconnect and select it again.

## Confirmed

- [x] **M00 · Offline sign-in.** The app opens with a saved account and Navidrome unreachable. This result covers startup. M09 covers the cached content.

Report IDs and results, for example “M01–M04 pass, M05 Opus stutters after seek”.
Keep IDs stable when moving a result here. The longer procedures are in [MAC-APP.md](MAC-APP.md).
