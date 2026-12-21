# The app on the Mac

Start with the [current Mac test tally](MAC-CHECKLIST.md). The dated steps below describe earlier builds. The player now has a horizontal volume dial, a seek scale and a clickable format label for the signal path.

The app (`app/`) can only be built and run on the Mac. The NAS type-checks it and no more. These are the steps for the Mac, kept in step with the app. Run every command in Terminal on the Mac.

The audio test tool has its own steps: `docs/MAC-TEST.md`.

## Desktop navigation and Orbits · Dec 21

The app opens on Orbits. It reads the signed-in library from Navidrome and adds sound positions from ATLAS when available. The count comes from the active library. Missing sound analysis does not remove a song from the map. A first load needs all the library pages. Revisit Orbits to reuse the map, or press ⌘R to fetch changes.

- Select a dot to see the song. Click its title or Play song to start it. Next and Add to queue work on the selection without changing the current song.
- Rings groups by decade, Years lines up release years, and Genres shows positions in three dimensions. The camera stays still until you move it. Drag to turn, Shift-drag or right-drag to pan, and scroll or pinch to zoom. With the canvas focused, use arrows, Shift-arrows, plus, minus and Home. Enter plays the selected song.
- Explore still holds the daily mix. ⌘K and ⌘F focus search. The queue can open beside Orbits independently of the list pages.
- The app saves the full map for this account. If the map has never loaded on this Mac, an offline start falls back to Explore. Only tracks stored in full can play offline.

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

## Step 3: sign in (Dec 11). Done: Joey ran it and said "everything works".

The app now asks for the Navidrome sign-in itself and keeps the password in the Mac's keychain.

**1. Start the app from a Terminal window that does not have the three `ND_` settings.** While they are set the app uses them and never shows the sign-in screen. A new Terminal window has none. Or clear them in the window you have:

```bash
unset ND_URL ND_USER ND_PASS
```

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. What you should see:** a box `STARTING` for a moment, then a box `SIGN IN TO NAVIDROME` with three fields: address, user name, password.

**3. Try a wrong password first.** Type `music.tail37e969.ts.net` as the address (no `https://` needed), your user name, and a wrong password. Press `[ SIGN IN ]`. It should say, in red: `Navidrome refused that user name and password.`

**4. Then the right password.** The box should change to `SIGNED IN`, with a line such as `joey on music.tail37e969.ts.net, which is navidrome 0.65.0.` The cover-and-song box from step 2 appears under it.

**The Mac may ask about the keychain.** The app is rebuilt each time the code changes, and to the keychain a rebuilt app is a new app. So after a `git pull` the Mac can show a window saying that `atlas-desktop` wants to use what is stored under `local.atlas.desktop`, and ask for your Mac password. That is the Mac guarding the Navidrome password. Type your Mac password and choose `Always Allow`. It asks again after the next rebuild. A finished, signed app is asked once.

**5. Close the app and start it again** (`cargo run`). It should go from `STARTING` straight to `SIGNED IN`, with nothing typed.

**6. Press `[ SIGN OUT ]`.** The sign-in box comes back with the address and user name filled in and the password empty. Start the app again: it should ask, not sign in.

**7. To see where things are kept** (optional). The address and user name, and no password:

```bash
cat ~/Library/Application\ Support/local.atlas.desktop/sign-in.json
```

The password is in the Keychain Access app, under the name `local.atlas.desktop`, while you are signed in.

**Wrong tries, Dec 11.** After five wrong passwords inside 20 seconds, Navidrome turns every try away for up to 20 seconds, the right password too, and answers as if the password were wrong. Joey met this: the right password after many wrong ones "still says incorrect". The app now says so from the sixth refusal on: `Navidrome refused that. After 5 wrong tries it turns every try away for up to 20 seconds, the right password too. Wait 20 seconds, then try once.` To check it: sign out, press `[ SIGN IN ]` with a wrong password seven times quickly, read the message, wait 20 seconds, then type the right password and press once. It should sign in.

**Tell Claude:** what each of steps 3 to 6 did, and the words of any message in red. If the Mac asked about the keychain, say when.

**With the `ND_` settings set,** the app signs in from them, says so in the `SIGNED IN` box, and reads and writes nothing. `[ SIGN OUT ]` then says to start the app without them.

## Step 4: browse (Dec 11)

The app now shows the library: artists, albums, and an album's songs.

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**What you should see once signed in:** a narrow column on the left (who is signed in, and the test player), and the library on the right. The library starts at `ALBUMS`, the ones added last first, 60 at a time.

**Try each of these:**

1. **Covers.** Do the album covers show? Scroll down: covers further down load as they come near.
2. **`[ MORE ]`** at the bottom of the grid adds the next 60.
3. **`[ A TO Z ]` and `[ BY ARTIST ]`** list the albums in another order.
4. **Press an album.** You should see its cover, name, artist, year, and its songs with their numbers, file kind (such as `FLAC 24/44.1`) and length. An album on more than one disc has a `DISC 2` line.
5. **Press a song.** It should start playing in the test player on the left.
6. **Press the artist's name** under the album's name. You should see that artist's albums.
7. **`[ BACK ]`** should put back what you saw before, at the place you had scrolled to.
8. **`[ ARTISTS ]`** lists every artist by letter, with how many albums each has. Press one.

**Tell Claude:** which of the eight worked, and the words of any message in red. If covers do not show, a red line above the grid says what the Rust side answers for one: paste it. Also say how it feels: is anything slow, and about how many artists and albums are there?

**First run, Dec 11, on a line of 6.7 Mbit/s: it works, and it was laggy.** The grid, an album, its songs and playing a song all worked. Covers came slowly, with many squares still empty, the cover in the test player stayed empty, and a song took 7.5 s to start and did not play smoothly. Why: a grid asks for dozens of covers, six were fetched at a time, and each took a share of the line from the song, which was left with about a seventh. Changed since:

- Sound goes first. While a part of a song is on its way, covers go one at a time. Otherwise three at a time.
- The covers asked for last go first, so what is on screen now comes before a page that was left.
- A cover that was fetched is kept until the app closes. Going back to a page costs nothing.
- A song's first answer is 256 KB, where it was 1 MB, so it starts sooner.
- When changing songs the record said `could not start, AbortError` though the song played. That is the web view's answer to every change of song. The record now says `changing songs, it starts when enough has arrived`.

**Second run, Dec 11: a song starts in 0.3 s, and then stops to wait about 24 s in. The cover in the test player took 31 s.** Why is not known. The first 256 KB came at about 7 Mbit/s, so the line was not the limit at that moment. Something held a request for a long time. To find out what, both sides now keep time:

- **The Terminal window** the app was started from gets a line for each thing asked of Navidrome: what, how long it waited for its turn, how long Navidrome took, how fast it came, and what else was on its way. The lines hold ids and no sign-in.
- **The `WHAT HAPPENED` box** says every ten seconds where the song is and how far ahead it has arrived, and says `STOPPED TO WAIT` when a song that should be playing has not moved for a second.

**Run it again.** Press a song and let it play for a minute, or until it stops to wait and for ten seconds more. Then paste two things: the `WHAT HAPPENED` box, and the lines in the Terminal window from the moment you pressed the song (they start with a number of seconds and ` s`).

**Third run, Dec 12, with the Scarlett Solo as the output. Joey: "everything works fine".** He pasted no record. So what made the song stop to wait in the second run is still not known, and neither is what was different this time (the output, the line, the song). The timing lines stay in. **If a song stops to wait again,** paste the two things above.

This is the app playing through the web view. It is not the bit-perfect test: that one is `docs/MAC-TEST.md`, with `audio-probe`, and it is still to do on the Scarlett.

## Step 5: search (Dec 12)

The library has a search box, under `[ BACK ] [ ARTISTS ] [ ALBUMS ]`.

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**Try each of these:**

1. **Type an artist's name and stop.** A moment after the last key, what Navidrome found shows: artists, then albums, then songs. `[ SEARCH ]` or the Return key does the same at once.
2. **Press an artist that was found.** You should see the artist's albums. `[ BACK ]` should put the search back, with your words in the box again.
3. **Press an album that was found,** then `[ BACK ]`.
4. **Press a song that was found.** It should play in the test player.
5. **Type one letter, such as `a`.** A list that has more than it shows says so: `ALBUMS · THE FIRST 24. MORE WORDS FIND FEWER.` It shows 12 artists, 24 albums and 50 songs at most.
6. **Type something that is not in the library, such as `zzzzqq`.** It should say `Navidrome found nothing for "zzzzqq".`, in the usual colour and not in red.
7. **Type a name with other letters or marks in it** (an accent, `&`, a name not in Latin letters), if the library has one.
8. **Search for a few things one after another, then press `[ BACK ]`.** It should go to where you were before the first search, not through each thing you typed.

**Tell Claude:** which of the eight worked, the words of any message in red, and whether typing feels quick or slow.

**Ran on the Mac, Dec 12.** Joey tried four of these (1, 2 to 4 together, 5 and 6) and said: "all 4 requests come back clean". Not said in his words: 7, 8, and how quick typing feels.

**Added Dec 12, asked for by Joey: a key to refresh.** `Ctrl+R`, or `Command+R`, asks Navidrome again for what is on show. A song that is playing plays on. Try it on an album, on the album grid and on a search. Not yet run on the Mac.

**Changed Dec 12, asked for by Joey: asking again draws nothing unless something is new.** Joey: "I can refresh Albums as many times as I want, which I don't see with other platforms". Before, each `Ctrl+R` and each press on `ALBUMS` drew the whole page again, covers and all. Now the app asks Navidrome, and when the answer is the one on show it says `Nothing new.` and leaves the page as it is. When something has changed, the page is drawn again where it was scrolled to, and a list of albums goes back to its first 60. Pressing `ALBUMS` or `ARTISTS` while that is what is on show goes to its top and does the same, and `[ BACK ]` does not come back to it. Pressing over and over asks once at a time. Not yet run on the Mac.

## Step 6: the queue and the player bar (Dec 12)

The test player is gone. Songs now line up in a queue, and a player bar floats along the bottom of the window.

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**What you should see once signed in:** on the left, `SIGNED IN`, then `QUEUE` (empty at first), then `WHAT HAPPENED`, folded shut: press it to open the record. Along the bottom, a rounded bar that says `Nothing is playing`, with `[ PREVIOUS ] [ PLAY ] [ NEXT ] [ REPEAT OFF ]`, a slider for the place in the song, and a volume slider.

**Try each of these:**

1. **Press a song in an album.** The whole album should line up in the queue, with that song marked and playing. The bar shows its cover, title, artist and file kind. `[ PLAY ]` now reads `[ PAUSE ]`.
2. **Let a song play to its end.** To get there quickly, drag the slider close to the end. **The next song should start by itself.** This is the thing most in doubt: nothing on the NAS can show whether the web view lets a song start with no press.
3. **`[ NEXT ]` and `[ PREVIOUS ]`.** `[ PREVIOUS ]` in the first three seconds of a song goes to the song before. Later than that, it starts the same song again.
4. **Drag the slider.** The song should jump there when you let go. Try the volume slider too.
5. **`[ PAUSE ]`, then `[ PLAY ]`.**
6. **In the queue, press another song.** It should play. **Press the `x` beside a song** that is not playing: it goes, and the sound carries on. Press the `x` beside the one that is playing: the next one plays.
7. **`+ NEXT` and `+ QUEUE`** at the end of a song's row add that song after the current one, or at the end. On an album, `[ PLAY NEXT ]` and `[ ADD TO QUEUE ]` do the same with the whole album, and `[ PLAY ]` plays it from its first song.
8. **`[ REPEAT OFF ]`** becomes `[ REPEAT ALL ]`, then `[ REPEAT ONE ]`, then off again. With `ALL`, the queue starts over after its last song. With `ONE`, the same song plays again when it ends.
9. **The last song, with repeat off:** the sound should stop at its end. `[ PLAY ]` plays that song again.
10. **`[ CLEAR ]`** empties the queue and stops the sound.
11. **Search for a song and press it.** It plays alone: it takes the queue's place.
12. **Sign out.** After signing in again the queue should be empty.

13. **Press the song's title, the artist or the album in the bar.** The title and the album go to the album in the library, the artist to the artist.
14. **Let a song play past its half.** Then open `WHAT HAPPENED`: it should say `listen: Navidrome was told this is playing` near the top and, once half the song or four minutes have been heard, `listen: counted. Navidrome was told this song was listened to`. The song's play count in Navidrome should go up by one, and the listen should show in Atlas's History after its next build.
15. **Press `[ NEXT ]` many times, quickly.** The sound should stop while you press, and the song you land on should start a moment after the last press.

**Tell Claude:** which of the fifteen worked, the words of any message in red, and how the bar looks. If a song stops to wait, open `WHAT HAPPENED` and paste it, with the lines from the Terminal window.

**First run, Dec 12. Joey: "Spamming buttons breaks and causes freezing".** Which buttons, and what broke, is not known. What is known from the code: each press on `[ NEXT ]` put a song in the player, and each song put there was asked of Navidrome, also the ones passed over at once. Twenty quick presses were twenty songs fetched at the same time, and the one wanted waited behind the rest. Changed: a song asked for by itself still starts at once. When another follows within 0.3 s, the sound stops and only the song landed on is put in the player, 0.3 s after the last press. **If it still freezes,** say which button, and paste the lines from the Terminal window.

**Plays are reported since Dec 12 (Joey said yes).** A song counts as a listen once half of it, or four minutes, has been heard. Jumping forward is not listening. Every song played in the app from now on counts in Navidrome and goes on to ListenBrainz, test plays too.

**Not built yet:** shuffle; moving songs up and down in the queue; keys on the keyboard for play and pause; the Mac's own media keys. The queue is forgotten when the app closes.

## Step 7: the tidied look and the keys (Dec 12)

The boxes from the first steps are gone. The steps above describe the screen as it was. This is how it is now.

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**What you should see once signed in:**

- **Along the top,** a line that stays while you scroll: `ATLAS`, `[ BACK ] [ ALBUMS ] [ ARTISTS ]`, the search box, your name and the server, `[ SIGN OUT ]`.
- **Under it, on the left,** the library.
- **On the right,** the queue, which stays put. Under it `KEYS` and `WHAT HAPPENED`, both folded shut, and a line of small print about the sign-in.
- **Along the bottom,** the player bar: the song at the left, `[ PREVIOUS ] [ PLAY ] [ NEXT ]` and the slider in the middle, `[ REPEAT OFF ]` and the volume at the right.

**Try each of these:**

1. **Make the window wider and narrower.** The three keys should stay in the middle of the window, and the slider should grow and shrink with it. Under about 900 px wide, the queue goes under the library, and repeat and volume leave the bar.
2. **Space** plays or pauses. Try it right after pressing a key on screen with the mouse, too.
3. **Command with Right or Left:** the next or the previous song. **Shift with Right or Left:** 5 seconds on or back. **Command with Up or Down:** louder or quieter.
4. **Command with F, or `/`,** puts you in the search box. **Esc** leaves it. While you type there, Space is a space.
5. **Command with `[`** goes back.
6. **The keyboard's own play, next and previous keys** (F7, F8, F9). Open Control Centre: Now Playing should show the song, perhaps with its cover. If you have headphones with buttons, try those.
7. **Open an album while one of its songs plays.** That song should be marked: its number in red and its title bold.
8. **Move the pointer over a song's row.** `+ NEXT` and `+ QUEUE` should show on that row only.

**Tell Claude:** which of the eight worked, anything that looks off (a screenshot helps most), and the words of any message in red.

**First run, Dec 12. Three things went wrong.** Joey's words:

- "\"Back\" stutters the app for about 2 seconds."
- "App is stuttering when tabbing in and out. The audio has just stopped completely when tabbed out. I have a youtube video playing as well, and it takes about 2 seconds to restart playing after I come back in".
- A screenshot of the bar: `Oblivion`, Tame Impala, Deadbeat, `FLAC 24/96`, and in red "This song did not play: this kind of file or address is not supported."

**Second run, Dec 12, with the record.** Joey: "Loading albums page cause stuttering in music, then completely stops the music. can't load more albums under \"MORE\" Tab." "Page is unresponsive and does not want to load. I can't adjust volume or manipulate buttons. Audio cuts out more and more." He pasted `WHAT HAPPENED` and the Terminal lines.

**The cause, read from those lines: covers that move.**

- 68 albums have Apple Music's moving cover (`cover.webp`, saved by Atlas), and one has a moving GIF. They are 1.5 to 79 MB each.
- Navidrome scales a still cover down to the size asked for. A moving one it hands over whole. The Terminal lines show a dozen covers of 10 to 19 MB for one grid. Their sizes match the files in the library to the byte.
- The page then showed a dozen moving pictures at once. The record says `STOOD STILL` for up to 6.5 s, over and over, for as long as the grid was on show. A page that stands still asks for no more of the song, so the sound broke up and stopped. Buttons and the volume are the page too.
- This fits Back (the grid is put back and the covers start moving again) and coming back to the app.

**Changed:** the Rust side now takes only the first picture out of a moving cover, and stops fetching there. Checked on the NAS against all 69 real files: each comes out as one still picture of the cover's own size, 7 to 161 KB. 5 MB is read where 1,048 MB was.

**Not known until it runs:** whether that is all of the stutter. And these:

- **`[ MORE ]`:** most likely pressed while the page stood still. The record now has a line for each press.
- **The sound stopping in the background:** probably the same cause. The web view is also told not to hold the page back (`backgroundThrottling`), which was a guess and is not proven to matter.
- **`Oblivion` (24/96):** cause not known, and not tried again in the second run. Checked and ruled out: the file's layout is like most of the library's. The library has 654 songs at 24/96 and 93 at 24/192.
- **Quick presses on `[ NEXT ]`:** the record shows twenty songs skipped through in a row, each one loaded and started. No freeze shows in it.

**Run it again and try these five:**

1. **Albums.** Open Albums. Scroll. Is it smooth? Does the song keep playing? Covers that used to move stand still now.
2. **More.** Press `[ MORE ]` at the bottom.
3. **Back.** Open an album, press `[ BACK ]`.
4. **The background.** Switch to another app for a minute while a song plays. Does the sound go on?
5. **24/96.** Play `Oblivion`, then one song from Aphex Twin's Syro (24/96) and one from Daft Punk's Random Access Memories (24/192).
6. **Asking again.** With the albums on show and a song playing, press `Command+R` ten times fast, then press `ALBUMS` a few times. The page should say `Nothing new.`, nothing should flicker, and the song should play on. `WHAT HAPPENED` gets a line for each: "page: asked again for albums: nothing new, answered in ... ms. Nothing drawn again".
7. **A network drop.** See "When the network drops" below.

In the Terminal window a moving cover's line now ends "the first picture of a cover that moves", and its size is thousands of bytes, not millions.

**Look at these covers:** a first picture is where the movement starts, which is not always the usual cover. Weezer (1994) comes out as the plain blue with no band on it. Say which ones look wrong.

**Then paste two things:** all of `WHAT HAPPENED` (press it to open, under the queue), and the lines in the Terminal window.

### When the network drops (Dec 12)

Joey: "On network connectivity issues, the app drops the song instantly and doesn't do any caching of the song file". His record of a 24/192 song the same day: 2.9 s to start, then `STOPPED TO WAIT at 0:00` for 7 s.

**The cause:** the player asks for a song in small pieces, about 64 KB each. Every piece was fetched from Navidrome at that moment, and nothing was kept. So the first piece asked for after the line dropped failed, and a player gives a song up on one failed piece. A 24/192 song needs about a dozen of those round trips every second, which is why it stood still at the start.

**What the app does now:**

- The first time the player asks for a song, the app starts fetching the whole file, 1 MB at a time, and keeps it in memory. The player's pieces are answered from what has arrived.
- When Navidrome can't be reached, the fetch tries again by itself: after 1 s, 2 s, 4 s, then every 8 s. The player waits for its piece for up to 30 s before it is told the song failed.
- Songs stay kept, up to 512 MB, the oldest going first. A song that is all here plays, jumps and plays again with no network at all.
- Only the song asked for last is fetched ahead, and once all of it is here, the song that plays after it in the queue (added after the first run, below).
- Nothing is written to disk. Closing the app forgets every song.

**Try these:**

1. **Play a song and watch the Terminal window.** Lines like `/song/<id> ahead: bytes 262144-1310719/31000000, 0.21 s, 39.9 Mbit/s. 4 % of it is here.` and, at the end, `ahead: all of it is here`.
2. **Once it says all of it is here, turn Wi-Fi off.** The song should play on to its end. Jump about in it with the slider: that should work too.
3. **Turn Wi-Fi off a few seconds into a long song,** before all of it is here. It should play what it has, stand still, and go on by itself when Wi-Fi is back within 30 s. The Terminal says `did not come (...). Trying again in 1.0 s.`
4. **Leave Wi-Fi off for a minute.** After 30 s the bar should say the song did not play. Turn Wi-Fi on and press `[ PLAY ]`. Not known: whether it goes on from where it was or from the start.
5. **Play `Sweater Weather` (24/192) again.** Does it start sooner, and without standing still at 0:00?

**Not known until it runs:** how the Mac's player takes a piece that is 30 s in coming. It may give up sooner by itself.

**First run, Dec 12.** Joey pasted `WHAT HAPPENED`, with no words and no Terminal lines. What it shows:

- **Albums:** "go to albums: answered in 71 ms, put in place in 10 ms, on screen 33 ms after. 246 things, 60 covers". No `STOOD STILL` line anywhere. Before the moving covers were made still, the same page took 3.9 s and stood still for seconds at a time.
- **A song with no line:** `When Everything Was Lost` (24/44.1) played from 0:00 past 2:30 without a break while the record says "Navidrome could not be told this is playing. Couldn't reach Navidrome: it took too long to answer."
- **No failure:** no red line and no `FAILED` in the record.
- **Jumps while the line was down, most likely before all of the song was here:** "jumping to 1:23" took 3 s and never said "jumped". When the same song was started again, the player said "jumping to 1:23" and "jumped to 1:23", where the page had asked for 0:00. It reads as the Mac's player finishing the earlier jump late. It came right on the next press. Not looked into further: the Terminal lines would say whether the song was all here.
- **Not in the record:** `Command+R` (no "asked again" line), a 24/192 song, and Wi-Fi off for more than 30 s.

**Added after that run: the next song is fetched ahead too.** Once the song that is playing is all here, the app fetches the one that plays after it in the queue, so a drop does not stop the sound at a song's end. The queue says which song that is, and says so again whenever the queue changes. With repeat on one song, nothing more is fetched. A next song that would not fit in the 512 MB beside the one playing is left until it is played.

6. **Play an album and watch the Terminal window.** After `ahead: all of it is here` for the first song, lines for the second song's id should follow by themselves.
7. **Turn Wi-Fi off once the second song is all here.** The first song should end and the second should play. The third will not start until Wi-Fi is back.

**Second run, Dec 12.** Joey tried the five things he was given and answered each: the next song fetched by itself ("all good on this end"), across a song's end with Wi-Fi off ("song loads"), 24/192 ("plays fine"), `Command+R` ("nothing new"), a long drop and `[ PLAY ]` ("yeah it works"). No record was pasted. He asked for one thing more: "add a \"No Connection\" to the top to detail the connection drop".

**Added after that run: `NO CONNECTION` in the top line.** While Navidrome can't be reached, the top line says `NO CONNECTION` in red beside the name, with how long under it ("for 0:42"). Under the queue, small print says why, and that songs already here play on. `WHAT HAPPENED` gets `line: NO CONNECTION. ...` and `line: connected again, after 0:42`.

8. **Turn Wi-Fi off.** The notice should show within about 12 s, sooner if a song or a cover is on its way. The count under it should go up.
9. **Turn Wi-Fi on.** The notice should go within about 5 s.
10. **Does it ever show when the line is fine?** Say so if it does.

**Third run, Dec 12.** Joey: "all 3 work, do Oblivion next".

### `Oblivion` (24/96), looked into Dec 12

In the first run of step 7 the bar said: "This song did not play: this kind of file or address is not supported."

The file was looked at on the NAS, read-only, Dec 12. It decodes from its first sample to its last with nothing wrong (`audio-probe verify`, 268.97 s). Its layout is the same as the other eleven songs of the album: FLAC 24/96, two channels, blocks of 4,608 samples, a 63 KB picture, sound from byte 263,373. So the file is not the cause. What the message meant: by the HTML standard a player says "not supported" (error 4) whenever the first fetch of a song fails, whatever the reason, and "the network failed" (error 2) only once a song has started to load. The failure was in the first run of step 7, when the album grid had stopped the page and every piece of a song was fetched as it was asked for. Most likely the first fetch failed. That can't be proven now: the record of that run did not hold what the Rust side answered.

**What changed:** when a song fails, the app now asks for the song's start itself and puts the bar right. Either "This song could not be fetched." with the reason, or "The song is here, but the player would not play it". The record gets a line too: `sound: the app asked for the song's start itself: it arrived. 206, audio/flac, 4 bytes, the start of a FLAC file`. Before, the app fetched the whole song again after a failure, just to describe it: up to 250 MB. Now it takes four bytes, from what is kept when the song is kept.

11. **Play `Oblivion`.** It should play. If it does not, the bar now says which of the two it is: paste the record.
12. **Play the rest of Deadbeat** if you like: all twelve songs are laid out the same way.

**Fourth run, Dec 12.** Joey: "everything works". `Oblivion` plays.

**Two things about the look, Dec 12.** Joey: "When scrolling all the way down the entire UI bounces back up, which the media player itself shouldn't. The only thing that should is the album view." And: "When the window is small, the separate brackets in [ REPEAT ] move onto another line."

- **The bounce.** The whole window was what scrolled, so pulling it past its end took the top line and the player bar along. Now the window does not scroll at all. The library scrolls in its own box, and only that springs back. The queue column scrolls by itself and does not spring. Since the window no longer scrolls, the keys that scroll a page (Up, Down, Page Up, Page Down, Home, End) are passed to the library.
- **The brackets.** A bracket button is no longer squeezed and its words stay on one line. Where the right part of the bar is too narrow for everything (a window under 1100 px wide), the word `VOLUME` goes and the key and the slider stay.

13. **Scroll the albums to the bottom and pull further.** Only the library should spring back. The top line, the queue and the player bar should stay still. Try the top too.
14. **Is the last row of albums clear of the player bar** when scrolled all the way down? Does `[ BACK ]` still put you where you were scrolled to?
15. **Make the window as narrow as it goes.** `[ REPEAT OFF ]` should stay on one line. At the narrowest, the queue goes under the library and the two scroll together.
16. **Press Page Down and the Down arrow** with nothing selected. The library should scroll.

Not known until it runs: all of it. Nothing on the NAS can draw a page, and the layout changed more than a little.

### Songs on disk (Dec 12)

Joey chose this as the next thing: "we can do songs on disk next".

**What the app does now:**

- A song that has arrived whole is written to the app's cache folder, `~/Library/Caches/local.atlas.desktop/songs`, and leaves the memory. From then on it is answered from that folder.
- It is still there after the app is closed and opened again. Playing it again asks Navidrome for nothing but its length, once, to see that the file there has not been changed. A kept song whose file was changed or removed on the server is deleted.
- The folder holds up to 4 GB: about three albums at 24/96, or thirteen at CD quality. When it is full, the songs played longest ago go first. Say so if you want another size.
- Signing out deletes every kept song.
- Each kept song is one file with a name of 32 letters and digits that says nothing about the song. The file is the song as it is on the server, after one line of text.

**Offline browsing is still pending.** The saved queue and fully cached songs are available after restart. See “Offline startup” below.

17. **Play two or three songs, each to where the Terminal says `kept on disk`.** The line looks like `/song/<id> kept on disk. 3 songs there, 212.4 MB`.
18. **Close the app and start it again.** The Terminal should say `songs on disk: 3 kept, ...` near the top. Play one of those songs: it should start at once, and the Terminal should say `from disk`.
19. **Turn Wi-Fi off and play a kept song** from an album that is already on show. It should play.
20. **Look in the folder** if you like: Finder, Go, Go to Folder, `~/Library/Caches/local.atlas.desktop/songs`.

**Joey ran items 13 to 20, Dec 12:** "everything good". He chose to go on to Phase 2 without the Scarlett test.

**Where step 7 stands:** everything Joey was given to try has run. The last two things, the keyboard's play, next and previous keys with the Mac's Now Playing panel, and the three keys of the bar staying in the middle when the window is made wider and narrower: Joey, Dec 12, "yes, this works".

**Known to be a placeholder:** the icon in the Dock (a plain square).

## Phase 2, step 1: what the Mac plays through (Dec 12)

Phase 2 puts the Rust engine in the place of the web view's player. Its steps are in `docs/PROJECT.md`, section 6, "Phase 2, as planned". This is the first, and it makes no sound.

**What the app does now:** when you are signed in, it asks the Mac for its sound output devices. A box in the right column, `SOUND OUT`, shows one line for each: its name, whether it is the Mac's default output, the rate it runs at now, its channels and the rates it offers. Above them it says which one the engine would play to: the first device with "Scarlett" in its name, or else the Mac's default output. Nothing is opened, and no device's rate is changed. The song still plays through the web view, as before.

This is the first time the engine's device code runs inside the app. Until now it ran from the Terminal only (`audio-probe devices`).

**1. Get the code and run the app:**

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Look at `SOUND OUT`,** in the right column under `KEYS`. Have connected what you usually listen through.

**3. Open Audio MIDI Setup** and click the device the box says the engine would play to. Is the rate in its Format line the same as the rate in the box?

**4. If the Scarlett is at hand:** plug it in, or unplug it, and press `[ ASK AGAIN ]`. The list and the choice should follow.

**5. Tell Claude.** Open `WHAT HAPPENED`, and copy the lines that start `sound out:`. Paste them as they are. Say whether the rate matched Audio MIDI Setup, and whether anything in the app changed for the worse: a song should play as it did.

**Not known until it runs:** all of it. Whether the list comes at all inside the app, how long it takes, what the Scarlett is called, and whether the rate the sound library gives for a device is the one Audio MIDI Setup shows. If the box says the devices could not be listed, or stays on `Asking the system.`, that is the finding: paste what it says.

**Ran on the Mac, Dec 12.** Joey pasted the record. Three output devices, all running at 48,000 Hz:

| Device | Rates it offers | |
| --- | --- | --- |
| `V423` | 32,000, 44,100, 48,000 Hz | |
| `Joey’s AirPods Max` | 24,000, 48,000 Hz | The Mac's default output. The engine would play to this one |
| `MacBook Pro Speakers` | 44,100, 48,000, 88,200, 96,000 Hz | |

- **The device code works inside the app.** The list came, with every rate and every offer read.
- **No Scarlett was connected,** so what it is called is still not known.
- **Not said:** whether the rates match Audio MIDI Setup, whether `[ ASK AGAIN ]` was tried, how long the list took, and whether a song still plays as it did. What `V423` is was not said either.
- **What it means for the steps that make sound.** On the AirPods Max the engine can play 48 kHz songs only: 585 of the library's 4,266 lossless songs. The rest would go to the web player. The Mac's own speakers offer four of the library's five rates (not 192 kHz). So with the speakers as the Mac's default output, the engine can be heard on nearly every song, and a change of rate can be tried without the Scarlett.

## Phase 2, step 2: the engine reads a song from the store (Dec 12)

Still no sound from the engine. This step shows that the engine can take a song from the same store the page's player uses, without fetching it a second time, and decode it.

**What the app does now:** each time a song is put in the player, the engine also reads that song from the store and decodes all of it, in the background, playing nothing. The web view plays the sound as before. When the engine is done, `WHAT HAPPENED` gets a line that starts `engine:`. For a song that is passed over, the reading is stopped and no line is written.

The line looks like this:

```
engine: read the song from the store, 31207113 bytes. FLAC 24/96, 2 channels, 4:29. Decode: exact. It took 9.4 s, 7.9 s of it waiting for the song's bytes.
```

- `Decode: exact` means the samples match the checksum the FLAC file carries. A file with no checksum says `Nothing wrong found` and that nothing proves it. A file with trouble says `NOT clean:` and what.
- The two times: the first is from start to end. The second is how long the engine waited for bytes that had not arrived. The difference is the decoding itself. This is a debug build, which is slow: the difference tells whether it is quick enough to play from in step 3.
- An MP3 or AAC song says the decoder does not read it and that it stays with the web player. That is as planned.

**1. Get the code and run the app.** The first build takes longer than usual: one library is built again with other settings.

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Play a song you have not played before,** to its `engine:` line. Then one that is kept on disk already (played earlier today). Then a 24/96 or 24/192 one.

**3. Play an MP3 or AAC song,** if one is at hand.

**4. Press Next quickly a few times.** Only the song you land on should get an `engine:` line.

**5. Listen while the engine reads:** does the song play as it did, with no stutter at its start?

**6. Tell Claude.** Copy the `engine:` lines from `WHAT HAPPENED` and paste them. Say what you heard at item 5.

**Not known until it runs:** all of it. How long a debug build takes to decode a song. Whether the engine's reading disturbs the web view's sound. Whether a line ever says `FAILED`: that would be the decoder giving up, and is the finding.

**This line is temporary.** When the engine plays the sound itself (step 3), it reads the song for that, and the extra reading goes. (It went with step 3.)

**Ran on the Mac, Dec 12.** Joey pasted the record, without words. Two songs got a line, both `Decode: exact`:

| Song | Bytes | Length | All of it | Waiting for bytes | Decoding |
| --- | --- | --- | --- | --- | --- |
| "Ms. Wrong", FLAC 16/44.1 | 18,930,015 | 2:25 | 9.8 s | 7.6 s | 2.2 s |
| "Anymore", FLAC 16/44.1 | 14,880,717 | 2:42 | 7.6 s | 5.5 s | 2.1 s |

- **The engine reads from the store inside the app, and decodes exact.** Nothing said `FAILED`.
- **A debug build decodes a 16/44.1 song about 70 times faster than it plays.** That is quick enough to play from. A 24/192 song has more than four times the samples a second, and bigger ones: not tried, and by this it would still be several times faster than it plays.
- **Three songs passed over with Next got no line,** as meant.
- **One thing to keep an eye on.** The first song's record says `STOPPED TO WAIT at 0:00` at 0.73 s, then `playing from 0:00` at 0.74 s and `going again` at 1.74 s. The check that writes that line looks once a second, and it looked in the hundredth of a second before the song started. So it reads as that check's timing, not as a stall. The other songs do not show it. Joey did not say what he heard.
- **The Mac's default output was the MacBook Pro Speakers this time** (two devices: `V423` and the speakers, both at 48,000 Hz). The engine would play to the speakers.
- **Not tried, or not said:** a song kept on disk, a 24/96 or 24/192 song, an MP3 or AAC song, and whether the song sounded as it did.

## Phase 2, step 3: the first sound from the engine (Dec 12)

The engine can now play a song itself: from the store, to the Mac's sound device, at the file's own rate, with no sample changed. A switch says who plays. It starts on the web view, so the app is as it was until the switch is pressed.

**The switch** is in the box `SOUND OUT`, in the right column: `[ PLAY THROUGH THE ENGINE ]`. Pressed, it reads `[ PLAY THROUGH THE WEB VIEW ]`, and one more press goes back. A song that is going is started again, from its start, by the other player.

**What the engine does in this step, and what it does not yet:**

- It plays one song from its start to its end. When the song ends, the next one in the queue starts, with a short silence between them. No gap between songs is step 6.
- **It plays at full level.** The app's volume slider does not reach the engine. The Mac's own volume sets how loud. Turn it down first.
- **Pause stops the song.** Play then starts it again from its start. A real pause is step 4.
- The time in the bar stays at 0:00 and the slider can't be moved. Steps 4 and 5.
- Previous always goes to the song before, as the time is not known.
- A song played by the engine is not counted as a play in Navidrome. Step 7.
- A song the engine can't play goes to the web view's player, and the bar and the record say why: an MP3 or AAC song, or a rate the device does not offer. The AirPods Max offer 48,000 Hz only, so on them every 44.1 kHz song goes to the web view. The MacBook's own speakers offer 44.1, 48, 88.2 and 96 kHz.
- Starting a song takes about a third of a second longer than it will later, and stopping one about half a second: the device is opened for each song and given a moment to settle.

**What the record says for a song the engine plays.** Three lines, each starting `engine:`.

```
engine: FLAC 16/44.1 -> MacBook Pro Speakers 44100 Hz, bit-perfect
engine: the device was at 48000 Hz before, was asked for 44100 Hz, and reports 44100 Hz now.
engine: played to its end. The device was never left waiting for samples: no gaps.
```

- The first line is also shown on the bar. `NOT bit-perfect:` and a reason is said when the device does not run at the file's rate.
- The second line is the one that only a real device can show: whether the Mac changes the device's rate when asked.
- The third comes at the song's end. A stopped song says `engine: stopped.` A song that breaks off says `engine: playing broke off:` and why.
- When no device has "Scarlett" in its name, a line says so before these, and names the device played to.

**1. Turn the Mac's volume down,** to a quarter or so. Take the AirPods off or out of the way, so the Mac plays through its own speakers.

**2. Get the code and run the app.**

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**3. Play a song as before,** with the switch untouched. It should play as it did (the web view).

**4. Press `[ PLAY THROUGH THE ENGINE ]`.** The song starts again from its start, now from the engine. Listen: is it the song, at the right speed, clean, with no clicks or stutter?

**5. Let a song play to its end,** or press a short one. The next song should start by itself.

**6. Press Pause, then Play.** The song stops, then starts from its start.

**7. Press another song while one plays.** Then press Next quickly a few times. Only the song landed on should sound.

**8. Play a 24/96 song** ("Oblivion" is one). The second line should say `asked for 96000 Hz`. If Audio MIDI Setup is open on the speakers, its rate should change too.

**9. Play an MP3 or AAC song,** if one is at hand. The web view should play it, and the bar says why.

**10. Press `[ PLAY THROUGH THE WEB VIEW ]`** and play a song. It should be as it was before this step.

**11. Tell Claude.** Say what you heard at items 4 to 10. Copy the `engine:` lines from `WHAT HAPPENED` and paste them.

**Not known until it runs. Nothing here has made a sound yet:**

- Whether the device opens at all from inside the app. The device code has run on the Mac from the command line only, and there it ran on the program's first thread. In the app it runs on a thread of the engine's own.
- Whether the Mac changes the device's rate when asked. That has never been tried on any device. If it does not, the song still plays, the first line says `NOT bit-perfect`, and the second line shows the two rates.
- Whether the device goes back to its old rate afterwards. The engine does not put it back. Other sound on the Mac still plays: the Mac converts it.
- Whether the keyboard's media keys still reach the app while the engine plays. The Mac sends them to the app that plays sound through the web view, and the web view is silent then. That is step 8.
- Whether a debug build keeps up at 24/96. By step 2's times it should, many times over.

**Ran on the Mac, Dec 12.** Joey sent a picture of the bar and three sentences. He did not paste the record.

- **The engine makes sound inside the app.** "Audio is playing". The device opened from the engine's own thread, which had not been tried.
- **The Mac's speakers took the file's rate.** The bar in the picture reads `FLAC 24/44.1 -> MacBook Pro Speakers 44100 Hz, bit-perfect` for "Let You Down". In steps 1 and 2 the speakers were at 48,000 Hz. So the rate was changed, unless something else had changed it first: the record's second line would say, and it was not pasted.
- **"The UI isn't working, none of the engine playing is actually reflecting on the web UI."** The picture shows the time at 0:00 and the slider at its start while the song plays. That is how step 3 was built, and it reads as broken. Step 4 is the answer.
- **"Keys work, but starting and stopping restarts the song completely."** As built: no pause yet. Step 4.
- **"Media keys other than space doesn't work."** So the Mac does not send the keyboard's media keys to the app while the web view is silent. That was the guess, and it is now known. Step 8.
- **Not said:** how it sounded (clean, right speed, clicks), whether the next song started by itself, a 24/96 song, an MP3 or AAC song, the switch back to the web view, and the `engine:` lines.

## Phase 2, step 4: pause, go on, and the time (Dec 12)

Joey's words on step 3: "none of the engine playing is actually reflecting on the web UI", and "starting and stopping restarts the song completely". This step is the answer to both.

**What is new while the engine plays:**

- **Pause pauses.** The Play key, Space and the bar's key pause the engine's song and go on with it from the same place. The device stays open and is given silence meanwhile.
- **The time and the slider follow the song.** The engine says where the song is, from the samples the device has taken. The page asks four times a second.
- **Previous** starts the same song again once it is a few seconds in, as with the web view's player.
- The record says `sound: paused at 1:23` and `sound: going on from 1:23`.

**Still not there:**

- **The slider can't be moved,** and Shift with Left or Right does nothing. A jump is step 5.
- **The media keys** other than Space. Step 8.
- The volume slider, plays counted, and no gap between songs.

**1. Turn the Mac's volume down. Get the code and run the app.**

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Press `[ PLAY THROUGH THE ENGINE ]` and play a song.** Watch the time and the slider: do they move with the song?

**3. Pause and go on a few times,** with the key on the bar and with Space. Does the song go on from where it stopped? Is there a click at the pause or at the going on?

**4. Pause for a minute or more, then go on.**

**5. Pause, then press Next.** The next song should play, not paused.

**6. Let a song run to its end.** The time should reach the song's length, and the next song should start.

**7. Press Previous** in the first seconds of a song, and again later in it.

**8. Tell Claude** what you saw and heard. Paste the lines of `WHAT HAPPENED` for one song with a pause in it.

**Not known until it runs:**

- **Whether a pause clicks.** The sound is cut to silence between two samples, with no fade: a fade would change samples. If it clicks, that is the thing to decide.
- Whether the time is in step with the sound. It counts what the device has taken, so it can be ahead by the device's own buffer: a few hundredths of a second.
- Whether the Mac does anything to a device that is given silence for a long pause.

**Ran on the Mac, Dec 12.** Joey: "all good on step 4." Nothing was pasted and nothing more was said. So: pause, going on, and the time in the bar work for him. He did not name a click at a pause, and was not asked again. Not said one by one: a long pause, the next song after a pause, Previous.

## Phase 2, step 5: a jump within the song (Dec 12)

**What is new while the engine plays:**

- **The slider can be moved.** Let go, and the song jumps there.
- **Shift with Left or Right** moves a few seconds back or on, as with the web view's player.
- The sound of the old place stops at once, and the time shows the new place at once. The song goes on from the exact sample.
- A jump works in a pause too: the song stays paused, at the new place.
- A jump to the very end ends the song, and the next one starts.
- The record says `sound: jumping to 2:10`.

**Still not there:** the media keys other than Space (step 8), the volume slider, plays counted, and no gap between songs.

**1. Turn the Mac's volume down. Get the code and run the app.**

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Press `[ PLAY THROUGH THE ENGINE ]` and play a song.** Drag the slider forward and let go. Then back. Does the song go on from there, quickly, with no burst of the old place?

**3. Jump right after a song starts, far forward,** before the whole song has arrived. How long is the silence?

**4. Press Shift with Right a few times quickly,** then Shift with Left.

**5. Pause, move the slider, then press Play.**

**6. Drag the slider to the very end.** The next song should start.

**7. Jump in a 24/96 song.**

**8. Switch Wi-Fi off, jump to a part that has arrived, then to a part far on that has not.** Switch Wi-Fi on again.

**9. Tell Claude** what you heard. Paste the `engine:` and `sound:` lines if anything was odd.

**Not known until it runs:**

- **How long a jump takes.** In a song that has all arrived it should be at once. In a part that has not arrived, the decoder looks for the place by halving, and each look is a fetch from Navidrome: maybe a second in all.
- **A jump with the line off, to a part that has not arrived, waits for the line.** Until it is back, another jump is not taken. Next, Previous, another song and Pause still work. That is a known limit of this step.
- Whether a jump clicks. As with a pause, the sound is cut and started between two samples, with no fade.

**On the Scarlett, Dec 12.** Joey, after step 5 was sent: "plays on scarlett solo and adjusts the scarlet to proper format." So the engine finds the Scarlett Solo by its name, plays to it, and the Scarlett changes to the file's rate when asked. That is the first time the rate change was seen on the device the app is for. Not said: which rates were tried, whether it was read off Audio MIDI Setup or off the record's lines, how it sounded, and whether the jumps of step 5 were tried. Which Scarlett Solo is still not known.

**Step 5 ran on the Mac, Dec 12.** Joey: "jumps worked, and it downsample and upsamples". So the slider and the keys jump in the engine's song. The second half is taken to mean that the Scarlett's rate goes down and up with the files, as he said before ("adjusts the scarlet to proper format"). The engine has no code that changes samples to fit a rate. Asked, he confirmed it the same day: "Scarlett's rate changed". Nothing is resampled. Not said: how long a jump takes, a jump with Wi-Fi off, whether a jump clicks.

## Phase 2, step 6: song after song with no gap (Dec 12)

**What is new while the engine plays:**

- **When a song ends, the engine goes on to the next one in the queue by itself.** The page no longer has to ask for it.
- **Two songs with the same rate and the same number of channels meet with nothing between them.** The first sample of the next song comes right after the last one of this song. An album that runs through plays as it was made.
- **A song with another rate** starts when this one has played out. The device is opened again at the new rate. There is a short silence. That can't be helped, and the plan accepts it.
- **Repeat one** and **repeat all** go round with no gap too.
- The bar, the cover and the queue change to the new song when its first sample goes to the device, not before.
- The record says `engine: played to its end.` and then the next song's readout. The device line (`the device was at ...`) comes only when the device was opened again.

**Still not there:** the media keys other than Space (step 8), the volume slider, plays counted.

**1. Turn the volume down. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Press `[ PLAY THROUGH THE ENGINE ]`. Play an album whose songs run into each other** (a live album, a mix, a classical work). Jump to ten seconds before a song's end with the slider and listen across the join. Is there any silence or click?

**3. Watch the bar across the join.** Does the name, the cover, the time and the marked song in the queue change at the right moment?

**4. Queue a 44.1 kHz song and then a 96 kHz one.** Listen across the join. How long is the silence? Does the Scarlett change rate?

**5. Repeat one:** jump near the end. The song should start again with no gap. **Repeat all** on the last song of the queue: the first song should follow.

**6. Near a song's end, in its last two seconds, press `PLAY NEXT` on another song.** The queue's song should be the one you hear, perhaps after a short burst of the wrong one.

**7. Pause in the last second of a song, then go on.** Next, Previous, and a press in the queue should work as before.

**8. Let the last song of the queue end** with repeat off. The sound should stop, and the bar should show the song at its end.

**9. Tell Claude** what you heard. Paste the `engine:` and `sound:` lines around a join if anything was odd.

**Not known until it runs:**

- **Whether the join can be heard on a real device.** On the NAS the pretend device gets the two songs sample to sample. No real device has been tried.
- **How long the silence is at a change of rate.**
- **A change to the queue in a song's last two seconds** comes after the engine has taken the next song. The page then asks for the queue's song in its place. Up to a quarter of a second of the wrong song may be heard. That is a known limit of this step.
- **A listen is still counted by the page.** That moves to Rust in step 7.

**Step 6 ran on the Mac, Dec 12.** Joey: "All of the requests pass!" Taken to mean that every numbered step above went as it should: the join at one rate, the change of rate, repeat, a change to the queue near a song's end, the pause, the last song. Not said: how long the silence at a change of rate is, and which album was used for the join.

## Phase 2, step 7: plays counted by the Rust side (Dec 12)

**What is new while the engine plays:**

- **Navidrome is told what the engine plays.** When a song starts, it is told the song is playing now. When half of it, or four minutes, has gone to the device, it is told the song was listened to. Once for each play.
- **The seconds come from the samples the device took.** A jump forward counts for nothing. A pause counts for nothing.
- **A song that follows by itself is a play of its own,** and so is each round of repeat one.
- The record says `engine: listen: Navidrome was told this is playing` and `engine: listen: counted. Navidrome was told this song was listened to`.
- The page no longer counts a song the engine plays. It still counts a song the web player plays, as before.

**Still not there:** the media keys other than Space (step 8), the volume slider.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. In Navidrome's own web page, look up a song and note its play count.**

**3. Press `[ PLAY THROUGH THE ENGINE ]` and play that song past its half.** `WHAT HAPPENED` should show the two `engine: listen:` lines, the second one at about the half. Look at the play count in Navidrome: it should be one higher.

**4. Play another song and jump to near its end at once.** It should not be counted: no `counted` line, and the same play count in Navidrome.

**5. Let two songs of an album play through, one after the other.** Each should get its own two lines, and each count goes up by one.

**6. Switch back to the web player and play a song past its half.** It should be counted as before, with `listen:` lines that do not start with `engine:`.

**7. Tell Claude** what the counts did. Paste the `listen:` lines if a count was wrong.

**Not known until it runs:**

- **Whether Navidrome's count goes up by exactly one.** On the NAS a pretend Navidrome gets one call for each listen. The real one has not been tried with the engine.
- **A listen in a song's last five seconds can be lost when you press another song right then.** What was heard is said every five seconds and once more when the song is over. If the new song is a web player song, its start can reach the Rust side before that last word. A song that plays to its end, or is followed by an engine song, does not have this.
- **ListenBrainz:** Navidrome passes a listen on by itself, where you have that set up. Not checked from here.

**Step 7 ran on the Mac, Dec 13.** Joey: "listens does work. Listen count goes up by one half way through". So the real Navidrome counts one play for an engine song, at its half. Not said: whether a song jumped through stayed uncounted, and whether two songs in a row each counted.

## Phase 2, step 8: Now Playing and the media keys (Dec 13)

**What is new while the engine plays:**

- **The Mac is told what the engine plays:** title, artist, album, cover, length and place. It shows in the Now Playing panel (Control Centre and the menu bar), and Alcove should pick it up from there.
- **The keyboard's play, next and previous keys work,** and so should headphone buttons.
- **The panel's slider jumps** in the song.
- Play and pause go straight to the engine. Next and Previous go to the page, which does what its own buttons do. The record says `keys: the system's controls, next`.
- While the web player has the song, all is as before: the web view tells the Mac itself.

**Still not there:** the volume slider, and the favourite (step 9).

**The first build takes longer:** a new library (`playwire`) is fetched and built.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Press `[ PLAY THROUGH THE ENGINE ]` and play a song.** Open Control Centre. Does Now Playing show the song, the artist, the album, the cover, and a slider that moves?

**3. Press the keyboard's play key (F8).** The song should pause, and the app's bar should show it within a moment. Press it again.

**4. Press the next key (F9) and the previous key (F7).**

**5. Drag the slider in the Now Playing panel.** The song should jump, and the app's bar should follow.

**6. Look at Alcove's notch.** Does it show the song and the cover? Do its buttons work?

**7. Let one song run into the next.** Does the panel change to the new song?

**8. Pause and leave it for a minute.** Is the song still in the panel, shown as paused? Does the play key start it again?

**9. Switch back to the web player and play a song.** Do the keys and the panel still work, as they did before this step?

**10. If you have headphones with buttons,** try them.

**11. Tell Claude** what worked. Paste the Terminal window's lines if it says `The system's media controls could not be had` or `could not be told`.

**Not known until it runs:**

- **Whether any of it shows.** The NAS can only check that the Mac code fits together. Nothing here can show a panel or press a key.
- **Whether the web view gets in the way.** It also speaks to Now Playing for its own player. While the engine plays, the page tells it that nothing plays there. Whether the Mac then listens to the app alone is not known.
- **Whether the keys reach the app at once,** or only after it has played a song.
- **The cover:** it is written to a file in the app's cache folder and the Mac is given that file's address. Whether the panel shows it is not known.
- **Windows:** the code for it is written but has never been type-checked or run. No cover is shown there.

**Step 8 ran on the Mac, Dec 13.** Joey, with two pictures: "All fn keys work. dynamic island thing works. the notch doesnt appear on screen shots but it is 1 to 1 replication of iOS dynamic island. Web view works." The pictures show the Now Playing panel in the menu bar and in Control Centre with the song ("Levitate", twenty one pilots), its cover, the place (0:07, 2:19 left), and previous, pause and next. So: the song, the cover and the place show; the keyboard's keys work; Alcove's notch shows it; the web player still works. Not said: dragging the panel's slider, headphone buttons, the panel after a long pause. Neither panel shows a favourite button, which is as expected: none is registered yet.

## The "like" test, before step 9 (Dec 13)

**What it is for:** to see whether the Mac's Now Playing panel, or Alcove's notch, shows a favourite button for this app at all. Apple's interface has three such commands: like, dislike and bookmark. The test switches all three on. Nothing is starred in Navidrome. The test runs only when the app is started with `ATLAS_LIKE_TEST` set.

**1. Get the code and run the app with the test on.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && ATLAS_LIKE_TEST=1 cargo run
```

The Terminal window should say `like test: like, dislike and bookmark are switched on.`

**2. Press `[ PLAY THROUGH THE ENGINE ]` and play a song.**

**3. Look at the Now Playing panel** in the menu bar and in Control Centre. Is there any new button: a heart, a star, a thumb, a menu with three dots?

**4. Look at Alcove's notch,** opened up. Any new button there?

**5. If there is a button, press it.** The Terminal window should say `like test: the system's like button was pressed`.

**6. Tell Claude** what you saw in each of the three places. A picture helps.

**What each answer leads to:**

- **A button shows and its press arrives:** step 9 puts the favourite on it.
- **No button anywhere:** the Mac's button is dropped, as agreed. The heart lives in the app, with a keyboard shortcut.

**The like test ran on the Mac, Dec 13.** Joey: "no like button". Then: "What the empty sapce is, is actually the shuffle button. I resubscribed to apple music to test it on a native app and that is what is shown." So the Now Playing panel shows no favourite button for this app, and not for Apple's own Music app either: the free place in the panel is where Apple's app has shuffle. The Mac's button is dropped, as agreed. The test's code was taken out again. Not asked yet: whether Joey wants shuffle, which the panel has a place for and the app does not have.

## Phase 2, step 9: the favourite (Dec 13)

**What is new:**

- **A `Love` button on the player bar,** beside `Repeat`. Press it and the song that plays gets Navidrome's star. The button then reads `Loved`. Press it again and the star is taken off.
- **Command with L** does the same.
- It works whoever plays the song, the engine or the web player.
- A song that already has a star in Navidrome shows `Loved` when it plays.
- The record says `love: "Levitate" is loved now. Navidrome was told`.
- The Mac's Now Playing panel has no such button, for any app. So there is none there.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Play a song and press `Love`.** The button should read `Loved`. Open Navidrome's own web page: the song should have its heart.

**3. Press `Loved`.** It should read `Love` again, and the heart in Navidrome should be gone after a reload there.

**4. Press Command with L** a few times, slowly. Each press should switch it.

**5. Give a song a heart in Navidrome's web page.** In the app, press Command with R on its album, then play it. The button should read `Loved`.

**6. Go to the next song and back.** The button should follow the song.

**7. Tell Claude** what happened. Say also what you would like the button to be called, and whether you want a sign in place of the word.

**Not known until it runs:**

- **Whether the real Navidrome takes the calls.** On the NAS a pretend one does.
- **The word on the button** is a first choice: `Love` and `Loved`. It is one line to change.

**Known limit:** a list of songs that is on show keeps what it knew when it was fetched. If you love a song and then start it again from its album's page without a refresh, the button reads `Love` though Navidrome has the star. The next press then stars it again, which changes nothing, and the button is right from there. Command with R on the page puts it right too.

## Shuffle, built with step 9 (Dec 13)

Joey, asked whether he wants shuffle since the Mac's panel has a place for it: "Yes, add shuffle".

**What is new:**

- **A `Shuffle off` button on the player bar,** beside `Love` and `Repeat`. Press it: it reads `Shuffle on`, the song that plays goes on playing, and every other song in the queue is put in a new order after it. The queue shows the order they will play in.
- **Press it again:** the songs go back to the order they were lined up in, and the same song is still the one playing.
- **With shuffle on, an album you press** starts with the song you pressed, and the rest follows shuffled.
- **Songs added while it is on** are not mixed in: `PLAY NEXT` goes right after the song that plays, and added songs go to the end.
- **The Mac is told** whether shuffle is on and how the queue repeats, and a press on shuffle or repeat in the system's controls reaches the app.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Play an album from its third song and open the queue.** Press `Shuffle off`. The song should play on with no break, stand first in the queue, and the others should be in a new order.

**3. Press Next a few times.** The songs should come in the order the queue shows.

**4. Press `Shuffle on`.** The queue should be the album in its own order again, with the song that plays marked.

**5. With shuffle on, press a song on another album.** That song should start, with the rest of the album shuffled after it.

**6. Play through the engine and look at the Now Playing panel.** Is there a shuffle button now? Does it show on or off rightly, and does a press on it switch the app's button?

**7. Tell Claude** what happened. This run also covers step 9: the `Love` button.

**Not known until it runs:**

- **Whether the panel shows its shuffle button for this app,** and whether a press arrives. Apple's own app has it there. The library hands it on, by its source.
- **Known limit:** shuffle turned on or off in a song's last two seconds comes after the engine has taken the next song. The page then asks for the right one, as with any change to the queue that late.

**The bar did not fit, Dec 13.** Joey ran it and sent a picture of the window at its first size: the `Love` key lay over `Next`, because six worded keys do not fit beside the song. "We are going to need some icons for this. Base window size has broken tiling." So the bar's six keys are signs now, in the design system's own round icon keys (`ma-icon`): previous, play or pause, next, a heart (filled when the song is loved), shuffle, repeat (with a 1 when one song repeats). Shuffle and repeat have a line round them when on. Each key says what it is when the pointer rests on it, and to a screen reader. Previous, pause and next are the design system's drawings; play, the heart, shuffle and repeat are new, drawn the same way. The NAS drew them roughly to a picture to check their shapes; how they look in the app is for Joey to say.

**To look at:** the bar at the window's first size and at its narrowest, each key's sign, the heart filled and empty, the line round shuffle and repeat when on, and the play key (the one filled key).

**Step 9, shuffle and the icon keys ran on the Mac, Dec 13.** Joey: "Looks good. Love button works, shuffle does work." So the icon keys fit and look right, the favourite sets Navidrome's star, and shuffle works. Not said: whether the Mac's Now Playing panel shows a shuffle button for the app, Command with L, and the bar at the window's narrowest. He also asked for a new feature: "a stronger, more algorithmic version of shuffle that fits spotify's 'Smart Shuffle' as default". It is in `docs/PLAN.md`'s feature list, for Phase 6.

**Shuffle does not show in Alcove, Dec 13.** Joey: "Shuffle is not being read in Alcove though." Read in the library's source after that: on the Mac, playwire takes a press on shuffle or repeat, but it never tells the Mac whether they are on. Its own table says it does. So the Mac had no word of shuffle from the app. Fixed in the app, outside the library: when shuffle or repeat changes, the app sets Apple's two commands itself (`mac_modes` in `app/src/main.rs`, on `objc2-media-player`). Type-checked for the Mac on the NAS, not run.

**To look at:** with a song playing through the engine, press shuffle in the app. Does Alcove show shuffle as on? Does a press on Alcove's shuffle switch the app's key? The same for repeat, if Alcove shows it.

**Not known:** whether that is what Alcove reads. It may get shuffle from Apple's Music app and from Spotify by a way of its own that no other app can offer. If Alcove still shows nothing after this, that is the likely reason, and there is nothing more for the app to tell the Mac.

**Alcove still shows no shuffle, Dec 13.** Joey, after the app began telling the Mac of shuffle and repeat: "Still nothing for Alcove." So Alcove does not take shuffle from what an app tells the Mac. It most likely gets it from Apple's Music app and from Spotify by a way of its own. The app has nothing more to tell. The fix stays in: the Mac is told the truth, for whatever does read it. Not said: whether the Mac's own Now Playing panel shows shuffle for the app.

## Phase 2, step 10: the readout, choosing a device, a device that goes away (Dec 13)

**What is new while the engine plays:**

- **The bar shows what the engine does with the song,** in the design system's readout: a cyan dot, `BIT-PERFECT`, then `FLAC 24/96 → SCARLETT SOLO USB 96 KHZ`. When the song is not bit-perfect, there is no dot and no cyan: a sentence in red says so and why.
- **You can choose the device.** In `SOUND OUT`, each device has a key, `[ PLAY TO THIS ONE ]`. The choice holds from the next song on, and is kept when the app is closed. `[ BACK TO THE SCARLETT, OR THE DEFAULT ]` undoes it.
- **A chosen device that is not connected** is no failure: the song plays to the Scarlett, or else the default, and the record says so.
- **A device that goes away while a song plays,** or whose rate something else changes: the bar says so in red, and the web player plays the song on from the same place. The next song goes to the engine again.

**Still not there:** the volume slider (step 11).

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Play a song through the engine.** Does the bar show the cyan dot, `BIT-PERFECT`, and a line like `FLAC 24/44.1 → SCARLETT SOLO USB 44.1 KHZ`? Is it readable, and does it fit?

**3. Open `SOUND OUT`. Press `[ PLAY TO THIS ONE ]` beside the MacBook's speakers.** Play the next song. It should come out of the speakers, and the readout should name them.

**4. Close the app and run it again.** `SOUND OUT` should still say the speakers are the one you chose.

**5. Press `[ BACK TO THE SCARLETT, OR THE DEFAULT ]`** and play a song. It should go to the Scarlett.

**6. Choose the Scarlett, start a long song, and pull the Scarlett's cable.** The bar should say in red that the device went away, and the song should go on from the same place through the web player, on the Mac's speakers. Plug it in again and play the next song: it should go to the Scarlett.

**7. With a song playing to the Scarlett, change its rate in Audio MIDI Setup.** The same should happen: said in red, and the song goes on through the web player.

**8. Tell Claude** what happened at each step. Paste the `engine:` and `sound:` lines around steps 6 and 7.

**Not known until it runs:**

- **What the Mac does when the cable is pulled.** The engine acts on what the system reports. If the system reports nothing, the engine gives the device up after ten seconds of it taking nothing, and then does the same.
- **How the readout looks,** and whether a long device name fits. It is cut with three dots when it does not.
- **A song the engine was not bit-perfect on** has not been seen on a real device yet, so the red sentence has only been seen in tests.

**Known limit:** when the web player takes a song over part way, the part it plays is not counted towards a listen. What the engine played of it is.

**Love did not hold, Dec 13.** Joey, on the Love key: "This wasn't working as in works to pull that to navidrome's love, right? just a test? Replaying the song resets the love and also nothing carries over." And on step 10: "I see the UI changes but I am not able to test scarlett testing as I'm not home."

- **It is meant to be real,** not a test: a press tells Navidrome to star the song.
- **Why a replay reset it:** the song list on a page keeps what it knew when it was fetched. Pressed again from there, the song came into the queue as not loved. This was the step's "known limit", and it showed at once.
- **Fixed:** each time a song starts, Navidrome is asked whether it is loved (`loved::refresh`, the command `love_check`), and the key shows what Navidrome says. A heart set in Navidrome's own page or in another player shows too.
- **Not known:** whether the real Navidrome took the star at all. "Nothing carries over" may mean it did not. The NAS has only tried a pretend Navidrome. The fix makes this easy to see: if the key reads loved again after a replay, Navidrome has the star.

**To look at, once the code is pulled:**

1. Play a song and press the heart. The record should say `love: "..." is loved now. Navidrome was told`. If it says `love: Navidrome could not be told`, paste that line.
2. Press the same song again in its album. The heart should fill again within a moment.
3. Open Navidrome's own web page and look at the song. Does it have its heart?
4. Close the app, run it again, and play the song. Is the heart filled?

**Step 10's device steps (6 and 7 there) wait until Joey is home with the Scarlett.** The readout and the device keys were seen: "I see the UI changes".

**Love reaches Navidrome, and the heart flickered, Dec 13.** Joey: "It communicates to navidrome but the UI flickers when I re-play the song". So the real Navidrome takes the star. The flicker: a song pressed again from its page came in as not loved, the heart was drawn empty, and a moment later Navidrome's answer filled it. Fixed two ways. The queue now remembers what it learnt of a song while the app runs (from a press on the heart, and from asking Navidrome), and a song that comes in from a page is marked by that, so the heart is right from the first drawing. And when Navidrome's answer says what the heart shows already, nothing is drawn again.

**To look at:** love a song, press it again in its album, and watch the heart. It should be filled from the start, with no flicker.

## Phase 2, step 11: the volume (Dec 13)

Joey chose: "Slider, marked below full".

**What is new while the engine plays:**

- **The volume slider works.** So do the volume keys.
- **At full, nothing is touched.** The readout stays `BIT-PERFECT`.
- **Below full, the engine turns the sound down itself,** and the readout says so in red: `NOT BIT-PERFECT: THE VOLUME HERE IS AT 50 PERCENT (-18.1 DB)`. Back at full, the cyan dot and `BIT-PERFECT` come back.
- **A change makes no click:** it moves over a few hundredths of a second.

**Turn the Scarlett's knob down before the first try.** Half the slider is 18 dB down, which is a good deal quieter than half was in the web player.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Play a song through the engine.** The readout should say `BIT-PERFECT`.

**3. Drag the volume down slowly, then up again to full.** Does the sound follow with no clicks or steps? Does the readout turn red below full and cyan again at full?

**4. Set the volume to about half and press Next.** The next song should start quiet, not loud for a moment first.

**5. Tell Claude:** how the slider feels (too quiet too soon, or about right), and whether anything clicked.

**Known limits:** the volume starts at full each time the app is opened. The dB reading above the slider is not there yet.

**Ran on the Mac, Dec 13.** Joey: "all good on 11". He did not say which device it played to, or how the slider's curve feels.

## Phase 2, step 12: the engine by default (Dec 13)

Joey: "ive heard the engine on scarlett, do Step 13 and Step 12."

**What changed:** the app starts with the engine playing. Nothing needs pressing in `SOUND OUT` first. The key there now reads `[ PLAY THROUGH THE WEB VIEW ]`, and is the way back. The app starts on the engine each time it is opened.

**To look at:** run the app, press a song, and see the cyan `BIT-PERFECT` readout on the bar without having opened `SOUND OUT`.

## Phase 2, step 13: release types on an artist's page (Dec 13)

**What is new:** an artist's page is set out by kind of release, each under its own label with a count: `ALBUMS`, `EPS`, `SINGLES`, `MIXTAPES`, `LIVE`, `COMPILATIONS`, `SOUNDTRACKS`, `REMIXES`, `DJ MIXES`, `DEMOS`, `OTHER RELEASES`. A kind the artist has nothing of is left out. A live album is under `LIVE`, not among the albums.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Open an artist who has albums, EPs and singles.** Are they under separate labels, and is each release under the right one?

**3. Open an artist with a live album, a mixtape or a compilation,** if you have one in mind.

**4. Tell Claude** what you see. If an artist's page is one list with no labels at all, say so: that means Navidrome does not pass the types on the way the engine asks for them, which the NAS could not check.

**Ran on the Mac, Dec 13.** Joey: "Heart doesn't flicker. Live versions are separate. Proper grouping, I want be to able to sort by year." He also asked when the large UI overhaul comes, a mix of Atlas and the new system: it is Phase 3's design pass, prototype first.

**Sorting, added Dec 13:** an artist's page has three keys under the count: `[ NEWEST FIRST ]`, `[ OLDEST FIRST ]`, `[ A TO Z ]`. Each kind of release is sorted by itself. A release with no year is last. It starts on newest first, and the choice holds from artist to artist until the app is closed.

**To look at:** open an artist, press each of the three keys, and see that the years run the right way under each label.

**Ran on the Mac, Dec 13.** Joey: "it works" (the sorting keys) and "Step 12 is good by the way". Phase 2 is done but for step 10's two checks with the Scarlett. Phase 3 started the same day with the rule for how well songs fit (`engine/src/smart.rs`), which has nothing to run on the Mac yet.

## Phase 3, the window tidied, icons, Songs and the Show menu (Dec 16)

Joey: "Remove Keys", "move "Sound Out" and "What Happened" into a settings tab, with it being able to be pulled via macos menu bar", "Remove the sign-in/sign-out thing in the UI", "Iconize "Search"", and a dropdown for what lists show.

**What changed:**

- The `KEYS` box is gone. The keys themselves still work.
- `SOUND OUT` and `WHAT HAPPENED` are in the settings. Three ways in: the sliders sign at the right end of the top line, `Settings...` under the app's name in the Mac's menu bar, or `Command` with a comma. `Esc`, Back or the sign again closes them, and the library is where you left it. **Where older steps on this page say `WHAT HAPPENED` or `SOUND OUT`, look there.**
- Your name, the address and `[ SIGN OUT ]` are gone. The sign-in box comes up only when the app has no sign-in that works.
- Back, Albums, Songs, Artists, Search and Settings are signs. Resting the pointer on one says what it is.
- Songs is new: every song, a hundred at a time, in four orders. Pressing one lines up the songs on show and starts there.
- `[ SHOW ]` above a list opens a menu of what songs and albums show. The choice is kept for next time.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. In the Mac's menu bar, press the app's name, then `Settings...`.** Do the settings open? Close them with `Esc` and try `Command` with a comma.

**3. With the app's window put away or behind another one, do the same.** It should come to the front.

**4. Check that copy and paste still work** in the search box, and that `Command` with Q still quits.

**5. Press the note sign.** Do your songs come, with how many there are? Try the four orders and `[ MORE ]`.

**6. Press `[ SHOW ]` and switch things on and off.** `BPM and key` should show a tempo and a key such as `F#m 11A`. Close the app and run it again: is your choice still there?

**7. Tell Claude** what happened at each step.

## Phase 3, playlists and their covers (Dec 16)

**What is new:** the fourth sign in the top line is Playlists. They are Navidrome's own, so your phone shows the same ones. You can make one, rename it, delete it, put songs in and take them out, move songs, and give it a cover.

**1. Get the code and run the app.**

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**2. Press the Playlists sign.** Are all your playlists there, with covers? Open one and press `[ PLAY ]`.

**3. Make a new one to try things on:** `[ NEW PLAYLIST ]`, and give it a name.

**4. Put songs in.** Rest the pointer on a song anywhere and press `+ LIST`, or open an album and press `[ ADD TO PLAYLIST ]`. Type part of the playlist's name and press Return. A song that is in it already is not put in twice.

**5. Move a song:** in the playlist, hold the number at the front of a row and pull it up or down. A line shows where it will go. `X` at the end of a row takes the song out.

**6. Give it a cover:** `[ NEW COVER ]`, and pick a picture. Does it show at once? Does your phone show it too, after a refresh there? `[ COVER OFF ]` goes back to the one Navidrome makes.

**7. Delete it.** The app asks first.

**8. Tell Claude** what happened at each step, above all 5 and 6: the NAS can't try the Mac's own file window.

**Good to know:** a playlist Atlas imported from Spotify stays in step with Doctor until you change it. After that Doctor only adds new songs to it and leaves your order alone.

## Phase 3, folders for playlists (Dec 16)

**What is new:** folders on the Playlists page. Navidrome has none, so Atlas keeps them: Atlas 0.6.30, on the NAS since Dec 16. Your phone shows the same playlists, without the folders.

**1. Press the Playlists sign, then `[ NEW FOLDER ]`.** Give it a name. Make a second one.

**2. Drag a playlist by its cover onto a folder.** The folder's frame lights up when it will go in. Let go: is it inside?

**3. Drag one folder onto the other.** Open it, and drag something onto `Playlists` at the top of the page: it goes back out.

**4. Open a playlist and press `[ MOVE TO FOLDER ]`.** The same without dragging.

**5. Delete a folder.** What was in it should move up one, and no playlist should be gone.

**6. Close the app and run it again.** Are the folders as you left them?

**7. Tell Claude** what happened, above all how the dragging feels.

## Phase 3, Explore and the daily mix (Dec 16)

**What is new:** the app opens on Explore, the compass sign. The daily mix is up front, with albums under it: picked for today, played last, added last, played most.

**How the mix is made:** thirty songs. It starts with one of the ten songs you played last. After that, songs you know (played or loved) and songs you have hardly played take turns. Each is picked by how well it follows the ones before: tempo, genres and key, the same rule autoplay will use. At most two songs of one artist. It stays the same all day.

**1. Run the app.** Does Explore come up by itself? How long does it take the first time of the day?

**2. Press `[ PLAY ]` and listen to a few songs in a row.** Do they follow each other well?

**3. `[ SEE THE SONGS ]`, then `[ ANOTHER MIX ]`.** Do other songs come?

**4. Close the app and run it again.** The mix should be the same one.

**5. Tell Claude** how the mix is. Too much you know, too little, too much of one kind? Each of those is one number to change.

## Phase 3, autoplay (Dec 19)

**What is new:** under the queue there is an `[ AUTOPLAY ]` key and a slider, `FIT`. With autoplay on, the music goes on when the queue is about to run out: five songs are lined up after the last one, and five more each time it gets near the end again. It starts on.

**How the songs are picked:** from 300 songs Navidrome hands over at random, each by how well it follows the ones before it: tempo, genres and key, the rule the daily mix uses. Never a song that is in the queue already, one song of an artist in each five, nothing under a minute or over fifteen. `FIT` says how much the fit counts: at 0 any song comes, at 100 almost always the closest. A change to the slider counts from the next five on. The songs lined up stay.

**When it holds back:** while repeat is on (the queue never runs out), and while nobody is signed in. Songs autoplay lined up say `autoplay` under their name.

Get the newest code and run it:

```
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

**1. Play one song by itself,** from a search. Within a second or two five more should appear under it in the queue, each marked `autoplay`.

**2. Let the song play to its end.** Does the next one start with no gap? Then let it run on. When one song is left, five more should come.

**3. Move `FIT` to 100 and press `[ CLEAR ]`, then play a song with a clear style.** Are the five close to it? Do the same at 0. Are they from all over?

**4. Press `[ AUTOPLAY ]` off and play an album.** At its last song nothing should be added, and the music should stop at the end.

**5. Switch repeat on with autoplay on.** Nothing should be added.

**6. Close the app and run it again.** The key and the slider should be as you left them.

**7. Tell Claude** how the picks are: too alike, too far off, too much of one artist. Each is one number to change. If nothing is lined up, the reason is in Settings under "What happened", on a line that starts `autoplay:`.

## Phase 3, smart shuffle (Dec 19)

**What is new:** Shuffle no longer goes by chance alone. With the `FIT` slider above 0, it puts songs that go together near each other, by tempo, genre and key, and keeps one artist from playing twice running where it can. It is still a shuffle: each press gives another order. With `FIT` at 0 it is the old shuffle, by chance alone.

**How the order is made:** the song that plays stays first. For each place after it, 24 of the songs not yet placed are drawn by chance, and one of them is picked by how well it follows the last three. `FIT` is the same slider autoplay uses. It works with autoplay off too.

**What you won't see change:** an order already made stays when you move the slider. Switch shuffle off and on for a new one.

**1. Play a playlist or a long album list with mixed styles, then press Shuffle.** Read down the queue. Do like songs sit together in runs? Does one artist come twice in a row?

**2. Move `FIT` to 0, switch Shuffle off and on.** The order should look random, artists side by side now and then.

**3. Move `FIT` to 100, off and on again.** The runs should be longer.

**4. Switch Shuffle off.** The songs should be back in the order they were lined up in.

**5. Shuffle a big list** (every song, from Songs, as far as it has loaded). Does the press feel instant?

**6. Tell Claude** how the order is: too clumped, too random, runs too long. Each is one number to change.

## Phase 3, lyrics and the Now playing view (Dec 19)

**What is new:** the cover on the player bar is a key. Press it and the library gives way to the song that plays: its cover, its name, and its lyrics. Press it again, or Esc, or Back, and the library is back where you left it.

**The lyrics** come from Navidrome, which takes them from the nd-lyrics plugin or from the file's own tags. Where each line has its moment in the song, the line being sung is bright, the ones before it are dimmer, and the list keeps it in view. A press on a line jumps the song there. Scroll the words by hand and they stop following; `[ FOLLOW ]` brings them back.

**Not yet:** word by word. Where Navidrome times every word, the app still goes by the line. Translations and a second voice's own lines are left out too.

**1. Play a song you know has timed lyrics, and press the cover on the bar.** Do the words come? Is the bright line the one being sung, or early or late? By how much?

**2. Press a line further down.** Does the song jump there? Then drag the slider on the bar back. Does the bright line follow?

**3. Scroll the words by hand.** `[ FOLLOW ]` should appear, and the words should stay put until you press it.

**4. Let the song end.** The next song's words should take their place by themselves.

**5. Try a song with plain lyrics and one with none.** Each should say which it is.

**6. Pause, then play.** The bright line should hold still and go on.

**7. Tell Claude** what you see, and above all whether the lines are in time. If they are off by the same amount every time, that is one number.

## Offline startup

1. **While online**, update your local copy and build the app. Sign in once through the app so the Mac keychain has the password. Using only the temporary shell settings skips the saved account.

   ```sh
   cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
   ```

2. Open an album, its artist, Songs and a playlist. Play a song and click its cover to see the lyrics. When the song shows ↓, pause about 25 seconds in. Quit with Command+Q and disconnect from the NAS.
3. **While offline**, run the existing build from your local Mac drive.

   ```sh
   cd ~/Code/atlas_desktop_client/app && cargo run --offline
   ```

4. The saved sign-in checks the connection for up to two seconds. Look for **No connection**, the saved queue, and the current song paused on the bar. Press Play on the song from step 2. A song listed in the queue might only be partly downloaded, and only complete files can play offline.
5. Check that playback resumes near the saved second. Revisit the pages from step 2 and check the covers and lyrics. Tracks marked ↓ have a complete local file. Playing an album or mix offline queues only its available tracks. Pages you never opened can be missing.
6. Reconnect. The visible page should refresh and search and playlist editing should return without restarting playback. A rejected password should bring back the sign-in form.

The Cargo flag only affects build downloads. The player still uses Navidrome whenever it can reach it. ATLAS saves the pages and lyrics you open (64 MiB) and cover images it loads (256 MiB). These caches are separate from the 4 GiB audio cache. The least recently used entries can be evicted. Each key includes the server and account.

## Phase 3, the queue kept between runs (Dec 19)

The app restores the songs, current track, repeat, shuffle and original order on startup. Press Play to resume the current track from the saved position. Selecting a row starts a fresh play.

Each server and user has a separate file in the settings folder under `queues/`. On the first run after upgrading, the app can still read your original `queue.json`. It leaves that file untouched. Clearing the queue and waiting for the save keeps the old songs from coming back.

If the account's file is damaged, the queue starts empty. When you change the queue, the app keeps the damaged file beside its replacement with a numbered `.damaged-1` suffix. A failed save is retried on the next one-second check.

A normal quit saves the latest reported whole second and pending queue edits. During playback, position alone triggers a save every 30 seconds. A forced quit may lose recent progress. Tracks without a known duration or seek support can start at the beginning.

**1. Line up an album, skip to its third song, and quit the app** as soon as it appears. **Run it again.** Is the queue there, with the third song on the bar and its cover?

**2. Press Play.** Does that song start, and the next follow it?

**3. Switch Shuffle and Repeat on, quit, run again.** Are both still on? Switch Shuffle off: are the songs back in album order?

**4. Press `[ CLEAR ]`, quit immediately and run again.** The queue should be empty. If you upgraded with an existing queue, check that the old songs stay gone.

**5. If you use a second account**, line up different albums on each account, waiting two seconds before quitting each time. Reopen each in turn and check that it has its own album.

**6. Repeat with the same song twice.** The second copy should start at the beginning.
