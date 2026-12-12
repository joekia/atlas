# The Phase 0 test on the Mac

What to run on Joey's Mac, in order, and what to paste back. Written Dec 11 on the NAS.

**None of this has been run on a Mac yet.** The Mac code was type-checked on the NAS, and its logic was tested against a pretend device (`docs/PROJECT.md`, section 8). Whether it makes the right sound is what this test finds out. Expect something to need fixing.

If a step fails, stop there and paste what it printed. Don't work around it.

## What is known about the Mac (Dec 11)

- Apple silicon (M5), macOS 27.3 RC1.
- **No Scarlett today.** The output is AirPods Max on USB-C. Audio MIDI Setup shows them as 48 kHz, 2 channels, 32-bit float.
- **It builds, plays and signs in.** `play` made sound on the AirPods Max, and `ping` signed in to Navidrome.
- **Songs played from the music share cut out now and then. From the Mac's own disk they did not.** Since then `play` reads each song's bytes well ahead of the music. A run from the share on that build had no gaps, though the share once took 7.5 seconds and once 15.2 seconds to answer.
- **Two songs played from Navidrome by their ids,** with 1.13 seconds of silence where they met: the second was opened too late. Since then `play` opens the next song 20 seconds before the one before it ends, and the same two songs played with no gaps.

What that means for today:

- **Steps 1 to 6 need no sound device.** They work as written.
- **Steps 7 to 9 have two versions:** one for the AirPods Max, one for the Scarlett.
- **The AirPods Max offer 24,000 and 48,000 Hz and nothing else.** The tool said so on Dec 11 when it was given two 44.1 kHz songs: `the device can't run at the file's rate, 44100 Hz. It offers: 24000, 48000 Hz. Not played.` That is the tool working as meant: it never changes the samples to fit a device. So on the AirPods Max only 48 kHz songs play, and today can't show the device changing its rate from one song to the next. That is the main thing the Scarlett is for.
- **On the AirPods Max, `bit-perfect` covers the tool's half only.** The headphones do their own processing after that.

Still to tell Claude:

1. Which Scarlett Solo: 2nd, 3rd or 4th generation? (The 4th has Loopback, which allows the strongest proof: step 10.) Only needed once the Scarlett is used.
2. What these three print in Terminal. "command not found" is an answer too:

```bash
cargo --version
```

```bash
rustup --version
```

```bash
xcode-select -p
```

## 1. Tools (once)

**Apple's command line tools** (a C compiler and git). If `xcode-select -p` printed a folder, they are there. If not:

```bash
xcode-select --install
```

After a macOS upgrade the folder can be there while the tools are broken. A later step then says `xcrun: error: invalid active developer path`. The same command fixes it.

**Rust.** If `cargo --version` and `rustup --version` both printed a version, it is there. If neither did, install rustup, Rust's own installer. It is free, goes into your home folder (`~/.cargo` and `~/.rustup`) and asks for no admin password:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Take the default choice, then open a new Terminal window.

If `cargo` is there and `rustup` is not, Rust came from somewhere else (Homebrew, for one). Say so before going on: the repo pins a Rust version, and only rustup follows the pin.

## 2. Get the code (once)

The repo has no remote yet, so the Mac takes it from the NAS share. Tailscale must be on. Mount the share: Finder, Cmd+K, `smb://100.100.152.72/documents`. Check that it is where this page expects:

```bash
ls /Volumes/documents/code/atlas_app/atlas_desktop_client
```

The first time, macOS may ask whether Terminal may access files on a network volume. Click Allow. If it was refused, every later command that names `/Volumes/...` fails with `Operation not permitted`.

Then make a copy on the Mac's own disk. Building on a network share is slow, and Mac build files should not land on the NAS.

```bash
mkdir -p ~/Code && git clone /Volumes/documents/code/atlas_app/atlas_desktop_client ~/Code/atlas_desktop_client
```

**Later, when Claude says there is a fix:** this gets it and builds the tool again (the share must be mounted). Without the build, `./target/release/audio-probe` is still the old one.

```bash
cd ~/Code/atlas_desktop_client/engine && git pull && cargo build --release
```

The copy on the Mac holds this page too. After a pull, read the new one.

## 3. Build and run the tests

```bash
cd ~/Code/atlas_desktop_client/engine && cargo test
```

The first lines are rustup fetching Rust 1.100.1, the version the repo pins (a few hundred MB). Then the libraries download from crates.io and build. That takes a few minutes.

It should end with eight lines that start `test result: ok`, and none that say `FAILED`. Two of the eight say `0 passed`, and one of those says `1 ignored`. That is as it should be. Paste the eight lines.

Then build the tool itself. This builds everything a second time, and takes a few minutes more:

```bash
cargo build --release
```

Every command below is run from `~/Code/atlas_desktop_client/engine`, in the same Terminal window.

**Run this once in that window.** It lets a `!` in a file's name sit inside quotes. Without it, a path such as `"…/sell, sell, sell!.flac"` fails with `event not found`.

```bash
setopt no_bang_hist
```

**The easy way to get a path right:** type the command up to the path, then drag the file from Finder into the Terminal window.

## 4. List the devices (no sound yet)

Plug in the sound device: the Scarlett, or today the AirPods Max on USB-C.

```bash
./target/release/audio-probe devices
```

Paste all of it. Each device should look like this:

```
AirPods Max  (the system's default output)
  Now running at 48000 Hz.
  Channels: 2. Rates: 48000 Hz.
```

Look at the exact name of your device and its `Rates:` line. If the AirPods Max are listed twice (once for USB-C, once for Bluetooth), say so before going on.

## 5. Check a file (no sound yet)

Mount the music: Finder, Cmd+K, `smb://100.100.152.72/Music`.

```bash
./target/release/audio-probe verify "/Volumes/Music/library/Architecture in Tokyo/(2013) Summer Paradise/01 INTRO.flac"
```

It should print exactly what the NAS printed for that file, but for the first line's `/Volumes/Music/library`:

```
/Volumes/Music/library/Architecture in Tokyo/(2013) Summer Paradise/01 INTRO.flac
  FLAC 16/48, 2 channels
  Length: 1,230,054 frames (25.63 s)
  Decode: exact. The samples match the checksum in the file's header.
  Bytes: 2,407,363, md5 27714dda5e78efc6e79df1d91aeea942
```

That is the same check the NAS ran on the whole library, now on the Mac.

Any other FLAC under `/Volumes/Music/library/` can be checked the same way. About one file in five carries no checksum, and prints `Decode: nothing wrong found, but it can't be proven exact.` That is not a failure.

## 6. Sign in to Navidrome

```bash
export ND_URL=https://music.tail37e969.ts.net
```

Put your Navidrome user name in place of `NAME`:

```bash
export ND_USER="NAME"
```

This one asks for the password without showing it, and keeps it out of the shell's history. Type the password only while `Navidrome password:` is waiting.

```bash
IFS= read -rs "ND_PASS?Navidrome password: " && export ND_PASS; echo
```

To check it was taken, this prints only its length:

```bash
echo ${#ND_PASS}
```

The three settings last until that Terminal window is closed. Nothing is written to disk. Never paste the output of `env` or `export` from this window anywhere, to Claude included: it holds the password.

```bash
./target/release/audio-probe ping
```

It should print `Signed in to navidrome` and a version. This is the first time the tool meets the real Navidrome, and the first time it uses HTTPS.

**Does Navidrome send the file untouched?** Take one song both ways: its id in Navidrome, and the same song's file on the share.

To find a song's id: start the song in Feishin, then open `https://music.tail37e969.ts.net/doctor/api/playing` in a browser. Use the song's `"id"`, not `"albumId"` or `"key"`. Then stop Feishin.

```bash
./target/release/audio-probe verify SONG-ID "/Volumes/Music/library/ARTIST/ALBUM/SONG.flac"
```

For the song id it prints a few lines more than for a file. The first is not an error:

```
SONG-ID
  There is no file by that name here, so it is taken as a Navidrome song id.
  Navidrome: "TITLE" by ARTIST
  ...
  Bytes: ...
  The size matches what Navidrome lists for the file.
```

The two `Bytes:` lines, the song's and the file's, must be the same: count and md5. Paste the output.

## 7. The first sound

The tool has no volume control. It sends the file at full level, as bit-perfect playback must. A music app may even out levels, so the same song can be louder here.

Quit Feishin and anything else that plays sound. Each song plays to its end, and there is no skipping yet. Ctrl+C stops it at any time.

### With the AirPods Max

**Turn the Mac's volume down to about a quarter, and hold the headphones off your ears for the first seconds.** Bring the volume up once it is playing.

Open Audio MIDI Setup (Spotlight, "Audio MIDI Setup") and click the AirPods Max in the list on the left, so their Format line is in view.

Name the device, with part of the name that `devices` printed. Without `--device` the tool plays to the Mac's default output, which may be the Mac's own speakers.

```bash
./target/release/audio-probe play --device "AirPods" "/Volumes/Music/library/Architecture in Tokyo/(2013) Summer Paradise/01 INTRO.flac" "/Volumes/Music/library/Architecture in Tokyo/(2013) Summer Paradise/02 OCEAN BREEZE.flac"
```

Both are 16-bit, 48 kHz: 26 seconds, then 2 minutes. What it should print, with the AirPods' own name and its own number in the last line:

```
/Volumes/Music/library/Architecture in Tokyo/(2013) Summer Paradise/01 INTRO.flac
  FLAC 16/48 -> Joey’s AirPods Max 48000 Hz, bit-perfect
/Volumes/Music/library/Architecture in Tokyo/(2013) Summer Paradise/02 OCEAN BREEZE.flac
  FLAC 16/48 -> Joey’s AirPods Max 48000 Hz, bit-perfect
The device was never left waiting for samples: no gaps.
Note: the device was answered within 0.08 ms each time it asked for music.
```

The second song's lines appear about two seconds before you hear it: that much sound is queued ahead.

The AirPods Max can be in the list twice under one name, by wire and by Bluetooth. The tool then plays to the one that is the Mac's output, and says so. If neither is, it asks you to make one the Mac's output (System Settings, Sound) and to run the command again.

**A song at another rate is not played on the AirPods Max,** and the tool says so:

```
  Problem: FLAC 16/44.1: the device can't run at the file's rate, 44100 Hz. It offers: 48000 Hz. Not played.
```

That is the tool working: it never changes a song's rate to fit a device. 574 of the library's songs are stereo at 48 kHz. `verify` tells a file's rate.

### With the Scarlett

**Turn the Scarlett's monitor knob and headphone knob down first.** Bring the knob up once it is playing.

Open Audio MIDI Setup and click the Scarlett in the list on the left, so its Format line is in view.

Pick a 16/44.1 FLAC and a 24/96 FLAC. `verify` tells which is which. Short songs are best.

```bash
./target/release/audio-probe play "/Volumes/Music/library/PATH/TO/A-16-44.flac" "/Volumes/Music/library/PATH/TO/A-24-96.flac"
```

What it should print, with the Scarlett's own name:

```
/Volumes/Music/library/PATH/TO/A-16-44.flac
  FLAC 16/44.1 -> Scarlett Solo USB 44100 Hz, bit-perfect
/Volumes/Music/library/PATH/TO/A-24-96.flac
  FLAC 24/96 -> Scarlett Solo USB 96000 Hz, bit-perfect
The device was never left waiting for samples: no gaps.
Note: the device was answered within 0.08 ms each time it asked for music.
```

If the Scarlett is not found, the tool says so and plays to the Mac's default output. To choose a device yourself, name it with part of its name: `--device "Scarlett"`, right after `play`.

**If the second song stops at once** with a line about the device's rate being changed, paste that line. It says what rate the device is at, and that tells whether something else changed the rate or the sound library tripped over the tool's own change. Then run the same command twice more and say whether it happens each time.

When the tool ends, the Scarlett stays at the last song's rate. Other apps keep working: macOS converts their sound to that rate.

### What to tell Claude, either way

- Everything it printed.
- What Audio MIDI Setup showed as the Format during each song: the rate, and the bits (for example "2 ch 24-bit Integer 96.0 kHz").
- Did each song sound right: the right speed and pitch, no crackle?
- Was there a click, or anything missing, at the very start, at the change from one song to the next, or at the very end?
- If the last line says the device fell behind, or was left waiting: did you hear it?

The tool ends with status 0 only when every song played whole, bit-perfect and with no gap. Any `Problem:` line, or a `NOT bit-perfect`, makes it 1.

## If you hear a cut or a click

Paste the whole output, and say when you heard it: at the very start, where one song meets the next, in the middle, or at the very end. The last lines of a run say what the tool itself saw:

- **`the device was left waiting for samples`**, with a line for each time, such as `0:47 into song 2: 1.30 s of silence`. The tool did not have the samples ready. Look for a `Note:` under that song saying `the decoder once waited ... s for this song's bytes`: that is the network share, or the stream.
- **`Note: the place this song's bytes come from once took ... s to answer. They had been read ahead`**, under a song. The share or the stream stalled, and it was covered: `play` reads each song's bytes well ahead of the music. This line with no cut in the sound is the tool doing its job.
- **`the device said ... that it fell behind`.** The Mac's own report that the device was not served in time.
- **`the device stopped asking for samples`**, and for how long. The device was paused or held up. Taking the headphones half off may do this.
- **`Note: the device was answered within ... ms`.** Always there. It is the longest this tool kept the device waiting for music. A device asks every 10 ms or so, so a number near that or above it is the tool's own fault.

If none of those lines is there and you still heard something, say so: that is worth knowing too.

**To tell the share from the player,** play the same songs from the Mac's own disk. Copy them once:

```bash
mkdir -p ~/Code/probe-test && cp "/Volumes/Music/library/flipturn/(2025) Live from Orlando/01 Intro - Live from Orlando.flac" "/Volumes/Music/library/flipturn/(2025) Live from Orlando/02 Juno - Live from Orlando.flac" ~/Code/probe-test/
```

```bash
./target/release/audio-probe play --device "AirPods" "$HOME/Code/probe-test/01 Intro - Live from Orlando.flac" "$HOME/Code/probe-test/02 Juno - Live from Orlando.flac"
```

Then the same two from the share, as in step 9. Keep the headphones on for both, and leave the Terminal window in front.

**Which build is this?** This prints the last change the Mac's copy has. Paste it with the output:

```bash
git -C ~/Code/atlas_desktop_client log --oneline -1
```

## 8. Other sound while it plays

While a song plays through the tool:

- Press the Mac's volume keys. With the AirPods Max the level changes: they have a volume control that macOS drives. With the Scarlett it should not: the Scarlett has no software volume.
- Play something in another app, a video in a browser will do. It will be heard on top. That is expected: without hog mode macOS mixes other apps in, so playback is untouched only while nothing else plays.
- In System Settings, Sound, set "Play sound effects through" to the Mac's own speakers. Alert sounds then never reach the device.

## 9. Two songs with no gap

Two songs at the same rate that run into each other: two tracks in a row from a live album or a mix. The first plays to its end.

**With the AirPods Max,** two tracks from a live album at 48 kHz. The join comes at 1:38:

```bash
./target/release/audio-probe play --device "AirPods" "/Volumes/Music/library/flipturn/(2025) Live from Orlando/01 Intro - Live from Orlando.flac" "/Volumes/Music/library/flipturn/(2025) Live from Orlando/02 Juno - Live from Orlando.flac"
```

**With the Scarlett,** any two such tracks:

```bash
./target/release/audio-probe play "/Volumes/Music/library/PATH/TO/TRACK-1.flac" "/Volumes/Music/library/PATH/TO/TRACK-2.flac"
```

Listen at the join: no silence and no click. The last line but one should say `no gaps`.

If it says `0:00 into song 2: ... s of silence` instead, the second song was not ready when the first ended. A `Note: this took ... s to open` under the second song says how long its opening took.

Then the same two songs from Navidrome, by their ids (with `--device "AirPods"` after `play` for the AirPods Max). Get both ids from Feishin first, as in step 6, then stop Feishin, or both play at once.

```bash
./target/release/audio-probe play SONG-ID-1 SONG-ID-2
```

## 10. The proof by recording (4th-generation Scarlett only, optional)

Loopback lets the Mac record exactly what the Scarlett was sent. If that recording matches the file sample for sample, bit-perfect is proven, not just likely. The steps depend on Focusrite Control 2, so they are not written yet. Say when you want to do it.

## What this test can and can't show

- The tool's `bit-perfect` means: every sample of the file was handed to the device unchanged, and the device said it was running at the file's rate. That much the tool can vouch for.
- It does not look at the device's bit depth, which the tool can't read or set. Audio MIDI Setup shows it.
- What macOS does between the tool and the device can't be seen from inside the tool. Audio MIDI Setup shows the rate. Only step 10 shows the samples.
- On the AirPods Max, on the Mac's own speakers, or over Bluetooth, the word says nothing about what reaches your ears: those devices process the sound themselves. It is meant for the Scarlett.
- A run on the AirPods Max proves the build, the decoding, Navidrome, and that sound comes out whole and in order. It does not prove the change of rate, which goes another way through the sound library for a device like the Scarlett.
- There is no hog mode in this build (`docs/PROJECT.md`, section 8). So `--hog` from `docs/PHASE0.md` is not offered yet.
