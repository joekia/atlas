# The app on the Mac

The app (`app/`) can only be built and run on the Mac. The NAS type-checks it and no more. These are the steps for the Mac, kept in step with the app. Run every command in Terminal on the Mac.

The audio test tool has its own steps: `docs/MAC-TEST.md`.

## Step 1: an app that opens. Done Dec 11

It ran on Joey's Mac: the window opened and `[ ASK AGAIN ]` answered every time (he pressed it 26 times). Whether the fonts and the layout looked as described was not said.

## Step 2: a cover and a song (Dec 11)

**First run, Dec 11: the sound works, the cover did not load.** The player was ready in 0.7 s, played, and both jumps landed in under a second. So the Mac's web view lets a player take its sound from the app's Rust side, and Navidrome sends a song in parts. The cover failed 0.02 s after it was asked for, with no reason given: a page is not told why a picture fails. The app now writes the cover's id into the record, and when a cover fails it asks the Rust side what it answers for that address and writes that down too. It also lets through any id Navidrome can give, where before it took only letters, digits and `-_.~`. **Run it again and paste the record.**

This tries the one thing in Phase 1 that might not work: a picture and a player in the page getting their bytes from the app's Rust side, which gets them from Navidrome. The page is never given a sign-in.

**1. The sign-in, for now, is the three settings from the audio test.** In the Terminal window you will start the app from:

```bash
export ND_URL=https://music.tail37e969.ts.net
```

```bash
export ND_USER="NAME"
```

```bash
IFS= read -rs "ND_PASS?Navidrome password: " && export ND_PASS; echo
```

If that window still has them from the audio test, skip this. The sign-in screen and the keychain are step 3.

**2. Get the code and run the app** in that same window:

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**3. Get a song's id,** as for the audio test: start the song in Feishin, open `https://music.tail37e969.ts.net/doctor/api/playing` in a browser, copy the song's `"id"`, then stop Feishin. Any song will do, at any sample rate: here macOS plays the sound, and it converts.

**4. In the app's second box, `A COVER AND A SONG`,** paste the id and press `[ LOAD ]`.

**What you should see:**

- The song's cover in a square, its title, its artist and album, and a line such as `FLAC 24/48  //  3:07`.
- A player with a play button and a time bar.
- Under `WHAT HAPPENED`, lines such as `song: found "..."`, `cover: loaded, 400 x 400`, `sound: ready, the player says it is 3:07 long`.

**5. Try the sound:**

- Press play. It should start within a second or two.
- Press `[ JUMP TO THE MIDDLE ]`. It should carry on from the middle.
- Press `[ JUMP TO 10 S BEFORE THE END ]`. It should play out and stop, and the record should end with `sound: played to its end`.
- Drag the time bar back to the start and play again.

**6. Tell Claude.** Click in the `WHAT HAPPENED` box, select all of it (Cmd+A), copy, and paste it. Say what you heard at each of the four tries. If the cover is missing, or the player stays grey, or a line says `FAILED` or `did NOT load`, that is the finding: paste it as it is.

**What this decides.** If the cover shows and the song plays and jumps, the app will give every page its pictures and sound this way. If the cover works and the sound does not, the sound gets another way in (a small server inside the app that only the app can reach), and the pictures stay as they are.

**Not to worry about:** the player is the Mac's own plain one, not the app's design. This screen is a test, not the app. Plays here are not counted in Navidrome or sent to ListenBrainz: the app does not report them yet. Navidrome's Players list shows these calls under the audio test's name, `audio-probe`.

**Known to be placeholders:** the icon in the Dock (a plain square), and the name `Atlas` (section 11 of `docs/PROJECT.md`, question 4).
