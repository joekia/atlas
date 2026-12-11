# The Phase 0 test on the Mac

What to run on Joey's Mac, in order, and what to paste back. Written Dec 11 on the NAS.

**None of this has been run on a Mac yet.** The Mac code was type-checked on the NAS, and its logic was tested against a pretend device (`docs/PROJECT.md`, section 8). Whether it makes the right sound is what this test finds out. Expect something to need fixing.

If a step fails, stop there and paste what it printed. Don't work around it.

## Before starting: tell Claude three things

1. Which Scarlett Solo: 2nd, 3rd or 4th generation? (The 4th has Loopback, which allows the strongest proof: step 10.)
2. The Mac: Apple silicon or Intel, and the macOS version (Apple menu, About This Mac).
3. What these two print in Terminal:

```bash
cargo --version
```

```bash
xcode-select -p
```

## 1. Tools (once)

**Apple's command line tools** (a C compiler and git). If `xcode-select -p` printed a folder, they are there. If not:

```bash
xcode-select --install
```

**Rust.** If `cargo --version` printed a version, it is there. If not, install rustup, Rust's own installer. It is free, goes into your home folder (`~/.cargo` and `~/.rustup`) and asks for no admin password:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Take the default choice, then open a new Terminal window.

The repo pins Rust 1.100.1 (`engine/rust-toolchain.toml`). The first `cargo` command in `engine/` fetches that version by itself.

## 2. Get the code (once)

The repo has no remote yet, so the Mac takes it from the NAS share. Mount the share: Finder, Cmd+K, `smb://100.100.152.72/documents`. Check that it is where this page expects:

```bash
ls /Volumes/documents/code/atlas_app/atlas_desktop_client
```

Then make a copy on the Mac's own disk. Building on a network share is slow, and Mac build files should not land on the NAS.

```bash
mkdir -p ~/Code && git clone /Volumes/documents/code/atlas_app/atlas_desktop_client ~/Code/atlas_desktop_client
```

Later, to get new changes from the NAS (the share must be mounted):

```bash
git -C ~/Code/atlas_desktop_client pull
```

## 3. Build and run the tests

```bash
cd ~/Code/atlas_desktop_client/engine && cargo test
```

The first run downloads the libraries from crates.io and takes a few minutes. It should end with several lines that start `test result: ok` and none that say `FAILED`. Paste the `test result` lines.

Then build the tool itself:

```bash
cargo build --release
```

Every command below is run from `~/Code/atlas_desktop_client/engine`, in the same Terminal window.

## 4. List the devices (no sound yet)

Plug in the Scarlett.

```bash
./target/release/audio-probe devices
```

Paste all of it. It should name the Scarlett, the rate it is running at now, and the rates it offers.

## 5. Check a file (no sound yet)

Mount the music: Finder, Cmd+K, `smb://100.100.152.72/Music`. Pick any FLAC under `/Volumes/Music/library/` and put its path in place of the one here:

```bash
./target/release/audio-probe verify "/Volumes/Music/library/ARTIST/ALBUM/SONG.flac"
```

It should print `Decode: exact.` That is the same check the NAS ran on the whole library, now on the Mac.

## 6. Sign in to Navidrome

```bash
export ND_URL=https://music.tail37e969.ts.net
```

Put your Navidrome user name in place of `NAME`:

```bash
export ND_USER=NAME
```

This one asks for the password without showing it, and keeps it out of the shell's history:

```bash
read -s "ND_PASS?Navidrome password: " && export ND_PASS
```

The three settings last until that Terminal window is closed. Nothing is written to disk.

```bash
./target/release/audio-probe ping
```

It should print `Signed in to navidrome` and a version. This is the first time the tool meets the real Navidrome, and the first time it uses HTTPS.

**Does Navidrome send the file untouched?** Take one song both ways: its id in Navidrome, and the same song's file on the share.

```bash
./target/release/audio-probe verify SONG-ID "/Volumes/Music/library/ARTIST/ALBUM/SONG.flac"
```

The two `Bytes:` lines must be the same, count and md5. Paste the output.

To find a song's id: start the song in Feishin, then open `https://music.tail37e969.ts.net/doctor/api/playing` in a browser. The song's `"id"` is in the answer.

## 7. The first sound

**Turn the Scarlett's monitor knob and headphone knob down first.** The tool has no volume control. It sends the file at full level, as bit-perfect playback must. Bring the knob up once it is playing.

Open Audio MIDI Setup (Spotlight, "Audio MIDI Setup") and click the Scarlett in the list on the left, so its Format line is in view.

Pick a 16/44.1 FLAC and a 24/96 FLAC. `verify` tells which is which. Short songs are best: each plays to its end, and there is no skipping yet. Ctrl+C stops it at any time.

```bash
./target/release/audio-probe play "/Volumes/Music/library/PATH/TO/A-16-44.flac" "/Volumes/Music/library/PATH/TO/A-24-96.flac"
```

What it should print, with the Scarlett's own name:

```
  FLAC 16/44.1 -> Scarlett Solo USB 44100 Hz, bit-perfect
  FLAC 24/96 -> Scarlett Solo USB 96000 Hz, bit-perfect
The device was never left waiting for samples: no gaps.
```

What to tell Claude:

- Everything it printed.
- What Audio MIDI Setup showed as the Format during each song: the rate, and the bits (for example "2 ch 24-bit Integer 96.0 kHz").
- Did each song sound right: the right speed and pitch, no crackle?
- Was there a click, or anything missing, at the very start, at the change from one song to the next, or at the very end?

If the Scarlett is not found, the tool says so and plays to the Mac's default output. To choose a device yourself, name it with part of its name:

```bash
./target/release/audio-probe play --device "Scarlett" "/Volumes/Music/library/PATH/TO/SONG.flac"
```

When the tool ends, the Scarlett stays at the last song's rate. Other apps keep working: macOS converts their sound to that rate.

## 8. Other sound while it plays

While a song plays through the tool:

- Press the Mac's volume keys. Does the level change? (It should not: the Scarlett has no software volume.)
- Play something in another app, a video in a browser will do. It will be heard on top. That is expected: without hog mode macOS mixes other apps in, so playback is untouched only while nothing else plays.
- In System Settings, Sound, set "Play sound effects through" to the Mac's own speakers. Alert sounds then never reach the Scarlett.

## 9. Two songs with no gap

Pick two songs at the same rate that run into each other: two tracks in a row from a live album or a mix. Short ones, because the first plays to its end.

```bash
./target/release/audio-probe play "/Volumes/Music/library/PATH/TO/TRACK-1.flac" "/Volumes/Music/library/PATH/TO/TRACK-2.flac"
```

Listen at the join: no silence and no click. The last line should say `no gaps`.

Then the same two songs from Navidrome, by their ids:

```bash
./target/release/audio-probe play SONG-ID-1 SONG-ID-2
```

## 10. The proof by recording (4th-generation Scarlett only, optional)

Loopback lets the Mac record exactly what the Scarlett was sent. If that recording matches the file sample for sample, bit-perfect is proven, not just likely. The steps depend on Focusrite Control 2, so they are not written yet. Say when you want to do it.

## What this test can and can't show

- The tool's `bit-perfect` means: every sample of the file was handed to the device unchanged, and the device said it was running at the file's rate. That much the tool can vouch for.
- What macOS does between the tool and the Scarlett can't be seen from inside the tool. Audio MIDI Setup shows the rate. Only step 10 shows the samples.
- There is no hog mode in this build (`docs/PROJECT.md`, section 8). So `--hog` from `docs/PHASE0.md` is not offered yet.
