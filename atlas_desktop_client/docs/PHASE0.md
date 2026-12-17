# Phase 0: the audio test

Goal: prove on Joey's Mac that a small Rust program can play FLACs from Navidrome to the Focusrite Scarlett Solo bit-perfectly, without CoreAudio hog mode (mpv's hog mode fails with the Scarlett). A command-line tool, not the app.

## Build

A Rust binary `audio-probe` in `engine/` (it becomes the engine crate later):

1. `audio-probe devices`: list CoreAudio output devices with their current nominal sample rate and the rates they support.
2. `audio-probe play <file-or-navidrome-song-id>`:
   - Read a local FLAC, or stream from Navidrome `rest/stream?id=…&format=raw` (Subsonic token auth; server URL, user and password from env vars `ND_URL`, `ND_USER`, `ND_PASS`, never hard-coded or printed).
   - Decode with Symphonia.
   - Find the Scarlett, set its nominal sample rate (`kAudioDevicePropertyNominalSampleRate`) to the file's rate, wait for the change to land, then open the output at exactly that rate.
   - No resampling, no volume scaling, no dither. Samples go out as 32-bit float (24-bit integers convert to float losslessly).
   - Print one line: `FLAC 24/96 -> Scarlett Solo 96000 Hz, bit-perfect` (or what went wrong).
3. A flag `--hog` to try hog mode, off by default, for comparison only.

As built on Dec 11: `devices` and `play` are there, with `play` taking more than one song. `--hog` is not, because the sound library in use (cpal) has no hog mode. `docs/PROJECT.md` section 8 has the details, and `docs/MAC-TEST.md` has the steps for the test below.

## Test with Joey

1. A 16/44.1 FLAC, then a 24/96 FLAC, back to back. Joey watches Audio MIDI Setup (Audio Devices → Scarlett): the Format should change to 44,100 Hz, then 96,000 Hz.
2. System volume and other apps: confirm nothing else changes the stream (no system sounds mixed in while testing).
3. If his Scarlett has Loopback (Focusrite Control 2, 4th gen): record the loopback while playing a test file and compare the samples with the source. Matching samples = proven bit-perfect. Optional.
4. Gapless: two tracks at the same rate play with no gap; a rate change between tracks is allowed a short gap.

## Windows (later in Phase 0, if Windows is wanted early)

Same probe with WASAPI exclusive mode at the file's rate, shared mode as fallback. Focusrite's ASIO driver only if WASAPI misbehaves.

## Done when

Joey has heard both files, seen the rate follow the file in Audio MIDI Setup, and the probe's code is committed. Then write down in `docs/PLAN.md` what worked and start Phase 1.
