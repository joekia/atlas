# The ideas, one at a time: a week for a small one, two for a medium one

Written Dec 23, 2026. The ideas are in [IDEAS.md](IDEAS.md). This says in which order they come, what each one needs, how a release shows itself and how the work goes on by itself.

Joey, Dec 23: "Let's do all of the ideas.md after we get the main roadmap down, on a rolling release one every two weeks. This will be scheduled, and I want a Update splash screen that show's each individual update. Out of mind, something you quietly work on and perfect over the two weeks, persistently."

## Where it stands

- **Switch: OFF.** Nothing here is built, scheduled or published until the main roadmap is done.
- The main roadmap is the numbered steps on the Roadmap tab (`STEPS` in `app/ui/roadmap.js`), and Across the room, wherever it is put among them.
- Release under way: none. First release day: none yet.
- **One idea in each release.** Joey, Dec 23, asked whether a release has a few ideas in it or one: "One at a time".
- **A small idea has one week, a medium one two.** Joey, Dec 23, after asking whether once a week would be better: "Small 1, medium 2 weeks". The lengths are a guess until the first three are out. Then look whether a week is enough.

## The order

Two of the 20 went to the main roadmap: idea 2, "How are these two connected?", its step 5, and idea 11, "Across the room" (Joey, Dec 23: "I'm pushing Release 15 to main branch to be something done within the timeline"). That leaves 18.

| Release | What it brings | Idea | Size | Weeks |
| --- | --- | --- | --- | --- |
| 1 | You and this song | 1 | small | 1 |
| 2 | On this day | 15 | small | 2 |
| 3 | Playlists with a memory | 19 | small | 3 |
| 4 | One field for everything | 16 | medium | 4 and 5 |
| 5 | Keep tonight | 17 | small | 6 |
| 6 | Front to back | 9 | small | 7 |
| 7 | The booklet | 4 | medium | 8 and 9 |
| 8 | Moments | 6 | small | 10 |
| 9 | The unheard half | 3 | small | 11 |
| 10 | From here to there | 7 | medium | 12 and 13 |
| 11 | Is it really hi-res? | 5 | medium | 14 and 15 |
| 12 | Can you hear it? | 10 | medium | 16 and 17 |
| 13 | A poster of your month | 13 | small | 18 |
| 14 | Your year, whenever you want it | 14 | medium | 19 and 20 |
| 15 | The shape of a night | 8 | medium | 21 and 22 |
| 16 | Links into ATLAS | 18 | small | 23 |
| 17 | The family tree | 20 | medium | 24 and 25 |
| 18 | How it sounds, under how it is written | 12 | medium | 26 and 27 |

**18 releases, 27 weeks.** Nine are small and nine are medium.

Why this order:

- **The first two are nearly free** once History and stats is there. They show soon whether a week is enough for a small one.
- **Playlists with a memory is third** because it can only bring back what it has kept: the sooner it starts, the further back it goes.
- **One field comes early** because later ideas give it more to do. Links into ATLAS comes after it because a link and the field say the same things ("play this", "open that") and use one list of them.
- **The poster comes before the year,** which is drawn with the same hand.
- **How it sounds is last:** it is the hardest, and it needs dictionaries that have to be found first.

An idea can move. A swap costs nothing until its release has started.

## What each idea needs

**Engine** is the Rust side. Every release has some, so every release needs a new app built. GitHub's Mac does that, not Joey (see "Hands off"). **Page** is `app/ui`. **Atlas** is a release of the web app on the NAS, by its own loop. All of them come after the main roadmap; "leans on" names the part of it, or the idea, that it stands on.

### Release 1: You and this song

Idea 1, small.

- Needs: engine (the facts of one song, out of the listens), page (a fourth key beside Queue, Lyrics and Credits). No Atlas release: `GET api/listens?by=nd` has been on the NAS since `listens1`.
- Leans on: History and stats.
- Done when: for the song that plays it shows the first day, how often since, the week with the most, a bar for each stretch of time, and what usually comes right after. The numbers are the same as in History. A song never played before says so in one line. It works with no connection.

### Release 2: On this day

Idea 15, small.

- Needs: engine (this date in other years), page (a card on Explore).
- Leans on: History and stats.
- Done when: the card has a row for each year with listens, its covers and who it was mostly. A press plays that day in its order. A date with nothing has no card. February 29 and the hours after midnight are right.

### Release 3: Playlists with a memory

Idea 19, small.

- Needs: Atlas (reads every playlist from Navidrome each night and keeps it when it has changed), engine and page ("Earlier versions" under the pencil).
- Leans on: nothing.
- Done when: a playlist changed here or in Narjo can be seen as it was and brought back with one press, which can itself be undone. A playlist that was deleted can come back too. Reading never changes a playlist. The size of what is kept is known and has a limit.

### Release 4: One field for everything

Idea 16, medium.

- Needs: engine (what the typed words mean, so the NAS can test it), page (the list under the field).
- Leans on: the search field at the top right, and Command-K, which goes there today.
- Done when: "sleep 30", "queue Deftones" and "December" do what they say, and a plain name still searches as now. The list opens under the field along the window's right edge, and the page stays where it is. Nothing opens in the middle of the window. Each row says what Enter will do. Nothing that deletes can be done from it.

### Release 5: Keep tonight

Idea 17, small.

- Needs: engine (where a run of songs began and ended), page (a key in History and on the queue).
- Leans on: History and stats, which finds sessions.
- Done when: one press makes a playlist of the run in the order it was heard, without the songs that were skipped, named by its date, with an Undo. It only offers itself quietly when a long run is over.

### Release 6: Front to back

Idea 9, small.

- Needs: engine (no shuffle and no autoplay for this one album, and the pause), page (a key on the album).
- Leans on: nothing.
- Done when: the album plays whole and in order, stops where the record would be turned over and goes on by itself or with a press, and ends in silence. Shuffle and autoplay are afterwards as they were. Where the side ends comes from the disc numbers, or else from the gap between songs nearest to the middle.

### Release 7: The booklet

Idea 4, medium, mostly design.

- Needs: page. Engine only to ask for a whole album's words and credits in one go.
- Leans on: the story, the lyrics, the credits and the photos, which are all there.
- Done when: an album opens as pages with its cover across them, what there is to read, and each song with its words and who made it. It turns to the song that plays, and stops turning while Joey reads on by hand. An album with no story and no words still looks finished.

### Release 8: Moments

Idea 6, small.

- Needs: engine, page (marks on the waveform, a page that plays them), Atlas (keeps them beside the playlist folders, so they are the same on every computer and outlive the app).
- Leans on: the waveform.
- Done when: a key keeps the second, the mark shows on the waveform at once, and the page plays the moments one after the other, each from a little before. Kept with no connection, sent later. The sound is not touched.

### Release 9: The unheard half

Idea 3, small.

- Needs: engine (never played here nor on ListenBrainz, nearest to what is loved first), page (a mix with its count).
- Leans on: History and stats for what was heard, and the places on the sound map, which the app has for Orbits.
- Done when: no song in it has one listen anywhere Atlas knows of, a song leaves once it counts as heard, and the count goes down.

### Release 10: From here to there

Idea 7, medium.

- Needs: Atlas (the way through AudioMuse's fingerprints; the app only has three numbers of each), engine, page (a first song, a last song, how long).
- Leans on: Talk a vibe, which brings the fingerprints within reach.
- Done when: the first and the last song are the ones picked, no song comes twice, no artist twice in a row, and ten ways tried by ear sound like one road each. It can be kept as a playlist.

### Release 11: Is it really hi-res?

Idea 5, medium.

- Needs: engine (a song's frequencies, and the road from file to Scarlett), page (what opens from the format in the player bar). Atlas or Doctor later, for the whole library at night.
- Leans on: the engine, which decodes every song already.
- Done when: a real 24/96 file and one made from a CD are told apart on songs where the answer is known. It says "most likely" and never "is". Playing stays bit-perfect while it measures.

### Release 12: Can you hear it?

Idea 10, medium.

- Needs: engine (two songs open at the same second, at the same loudness), page (the switch, the blind round, the score).
- Leans on: Songs that mix into each other, which opens a second song.
- Done when: the switch has no gap and no click, both are equally loud, the page cannot give away which is which, and ten rounds give a score with what chance alone would give. The bar says that this is not bit-perfect.

### Release 13: A poster of your month

Idea 13, small.

- Needs: page (the drawing), engine and app (saving it as a file, setting it as the wallpaper).
- Leans on: the monthly playlists.
- Done when: it is sharp at the size of Joey's screen, each cover is as large as it was played, and it is saved where Joey says. The wallpaper is only set on a press.

### Release 14: Your year, whenever you want it

Idea 14, medium.

- Needs: engine (a year in numbers), page (full window, with the music).
- Leans on: History and stats, and the poster.
- Done when: every year from 2018 works, a year with few listens too. It can be stopped, gone back in and left at any time. A song that plays goes on until Joey starts the year's own music.

### Release 15: The shape of a night

Idea 8, medium.

- Needs: Atlas (each song's energy, which AudioMuse has and Atlas does not pass on yet), engine (songs sorted to a line), page (the line to pull).
- Leans on: Songs that mix into each other. The order must please both.
- Done when: the queue is drawn as a line, pulling it sorts the songs to fit, the one that plays is never moved, and Undo brings the old order back. Songs with nothing known stand where they do no harm.

### Release 16: Links into ATLAS

Idea 18, small.

- Needs: app (a kind of address of its own, such as `atlas-player://`), Atlas ("Open in ATLAS" on the web).
- Leans on: One field, for the list of what can be asked.
- Done when: a link opens the album or starts the playlist, also when the app was closed, and Apple's Shortcuts can use it. A link can open and play. It can never change or delete anything.

### Release 17: The family tree

Idea 20, medium.

- Needs: page and a little engine. Atlas asks MusicBrainz already, one artist at a time (`GET api/lineage/<id>`: members, years, what they play, their other bands).
- Leans on: How are these two connected?
- Done when: an artist's page shows who was in the band and when, what else they play in, and lights up the ones in the library. A solo artist shows the bands they were in. Nobody known: no empty box.

### Release 18: How it sounds, under how it is written

Idea 12, medium.

- Needs: Atlas (reads the words once and keeps how they sound), engine and page (the small line under each lyric).
- Leans on: the lyrics.
- To find out first: a free dictionary for Japanese and one for Chinese that may be used this way and fit on the NAS.
- Done when: Cyrillic, Korean, Japanese and Chinese songs have the line, it moves with the words, and it can be switched off. It says that readings can be wrong. Words that came with a reading keep their own.

## Built with the main roadmap

Not a release of its own any more. What it needs and what done looks like stay here for the session that builds it.

### Across the room

Idea 11, small.

- Needs: page (the picture), app (the whole screen, and the Mac kept awake while music plays).
- Leans on: covers that move, artists' videos, the lyrics.
- Done when: it comes softly after a few minutes with nobody at it and only while music plays, the words can be read from the couch, and moving the mouse brings the page back where it was. Can be switched off. Nothing stands still long enough to burn into a TV.

## The screen after an update

Draft: [design/splash/index.html](../design/splash/index.html). Open it in a browser. The pictures beside it show it as well. The music in it is made up.

**What it is.** The whole window but the player bar. The new thing: its name large at the left, a line or two on what it does, where to find it, and **Show me**, which goes there. At the right a drawing of it. Along the bottom, in small, what was put right since the last release. The colours come from covers, as everywhere.

**After missing some.** Whoever was away for two releases gets both, one by one, the newest first. Then the names of all of them stand along the bottom, the one on show marked, with Next and Back.

**When it opens.**
- Once for each release. It is counted as shown when it opens, so it cannot come back in a loop.
- By itself in two cases only: ATLAS is opened with a new release in it, or a release goes in while nothing plays.
- While a song plays it does not open. The bar says for a few seconds that the release is in, with a **What's new** key, and a small square stays on the Settings key until it was seen. It then opens the next time ATLAS is opened.
- Never while something is typed, dragged or asked (`isQuiet` in `updates.js` knows).
- Small fixes between two releases do not open it.

**The song.** The player bar stays in sight and works. Space still plays and pauses. Opening, closing and turning never touch the sound.

**How it is closed.** The cross at the top right, Escape, **Done**, or **Show me**. It fades. The page under it is where it was.

**How it is turned,** when there is more than one: Next and Back, the arrow keys, or a press on a name. It never turns by itself.

**How it is opened again.** Settings, Updates, **What's new**, with every release since the first in a list.

**Where its words and pictures come from.**
- The words: a new file, `app/ui/news.js`, with one entry for each release: its number, its date, its name, what it does, where it is, where **Show me** goes, and the small things that went in with it. The list itself is plain JSON, so that Python can read it. It goes with the pages, so it is signed like them. The update's own format does not change, and older apps are not in the way.
- The drawings: in code, as on the Roadmap tab, made with covers Joey loves. They are sharp at every size and weigh nothing. A real picture can go in `app/ui/news/` where a drawing falls short (up to 8 MB each). The window's rules let the page show pictures of its own, but not videos of its own.
- It goes by the release's number in `news.js` and not by the update's number. After a build on the Mac the app starts with the pages it was built with, and then there is no update number to go by.
- `publish.py --release 3` takes its line from the entry ("Release 3: Playlists with a memory") and refuses when the newest entry is another one. `--title` stays for small fixes.
- `check-pages.py` refuses an entry that is not whole: a name, a line, a place, a drawing and a page that exists.
- What was seen is kept by the page (`localStorage`), as other choices are.

**It is built before the first week starts,** so that release 1 has its whole week for itself.

## The weeks

Release day is always a **Friday**. The days after are the weekend, when there is time to try it and say what is wrong. On the Friday in the middle of a medium idea nothing goes out.

**A small idea, one week**

| Day | What happens |
| --- | --- |
| Monday | What Joey said about the last release is put right first. Then the plan of this one: `docs/ideas/release-N.md`, with its steps as boxes to tick, and the words of its screen |
| Tuesday | Building. If Atlas needs a release, it goes out today, so that it has run for three nights |
| Wednesday | The rest. **The evening is the end of new things.** What does not work by then is left out, or the idea waits |
| Thursday | Polish: every screen drawn at three window sizes, with nothing in it, with too much in it and with no connection. A second reader goes over the code. Everything is run once as on release day, with `publish.py --try` |
| **Friday** | **The release goes out.** Joey gets one message: what is in it and where it is. Nothing is asked of them |

**A medium idea, two weeks**

| Day | What happens |
| --- | --- |
| Monday, week 1 | As above: first what Joey said, then the plan of this one |
| Tuesday to Friday, week 1 | Building. If Atlas needs a release, it goes out this week, so that it has run for a week before the app counts on it. |
| Monday and Tuesday, week 2 | The rest. **Tuesday evening is the end of new things** |
| Wednesday, week 2 | Polish, as above |
| Thursday, week 2 | The second reader, and everything run once as on release day |
| **Friday, week 2** | **The release goes out,** as above |

**When it is done early,** the days left over go to the next idea. Only one goes out each time, on its own Friday.

**When it is not good enough,** it waits. If the next one is ready, the two change places and the day holds. If not, nothing goes out that Friday, everything after it moves by one week, and Joey is told why in a line. Polish is never what is cut to make the day.

### How it goes on by itself

One scheduled task in the Claude app, **Monday to Friday at 10:00**, on the NAS, in `/mnt/Main/documents/code/atlas_app`. Each run is a new session that knows nothing of the ones before. So all it has to know is in two files: this one, and `docs/ideas/release-N.md`. A run:

1. reads "Where it stands" above, and stops at once if the switch is off;
2. works out which idea is under way, whether it has one week or two, and which day of it this is;
3. does what the table says for that day, in small steps, each one tested, committed and ticked;
4. writes two lines on what it did and what comes next, and ends.

It says nothing to Joey but the message on release day.

**The work stays apart.** Each idea has a branch of its own, such as `ideas/3-playlists-with-a-memory`, in a worktree outside this folder, for `atlas` too when that has a part in it. `main` gets it on release day, that one branch and no other. So half-built things never go to GitHub, never get into a small fix somebody publishes in between, and never meet another session's loose files.

**One publisher at a time.** Before release 1, `publish.py` gets a lock, so that two sessions cannot publish at once. Before it merges, a run looks whether `main` has loose changes of another session. If so it waits, and says so.

**What a run may not do:** publish on another day than release day, build on the Mac, restart the app, press anything on Soulseek, change a music file, bring in a pull request, or write in the files of another session.

**What it costs and needs.** Five runs a week, on Joey's Claude plan. The Claude app has to be open and the Mac awake at that hour. What the app does about a run it missed is not tried yet. The plan does not count on it: the next run does first what the missed one left.

### Hands off

Joey, Dec 23: "I want this hands off from me". So:

- **No builds for Joey.** A release goes out with `publish.py --github`: GitHub's Mac builds the app, the NAS checks and signs it, and ATLAS takes it the next time it is closed. Six versions went out that way on Dec 21 and 22 (updates 2 to 17), each between 1 and 50 minutes after it was asked for. On the evening of Dec 22 Joey went back to building on the Mac, "until we start spacing out development". These releases are spaced out.
- **No drafts to approve and no checks to run.** What is a matter of taste is decided by the design rules and what Joey has said before, and written down in the release's file.
- **What Joey says after using it** is put right first in the next run. They need not say anything.
- **Going back is there.** A new app that does not get as far as its first page gives way to the one before it.
- If GitHub has no Mac free, the release waits and is tried again the next day. The line for Joey's own Mac is not the way out.

What is left for Joey: making the scheduled task once.

### To set it up

Checked Dec 23: a session on the NAS cannot make a scheduled task. The app refuses it there. So Joey makes this one, once, on the day the main roadmap is done:

1. In the Claude app, open **Scheduled** and make a new task.
2. Choose the NAS and the folder `/mnt/Main/documents/code/atlas_app`.
3. Weekdays, 10:00.
4. Paste this:

> Work on the ATLAS ideas releases. Read `atlas_desktop_client/docs/IDEAS-PLAN.md` first, then both repos' `CLAUDE.md`. If "Where it stands" says the switch is off, end there. Otherwise find out which idea is under way, whether it has one week or two, and which day of it this is. Open its file in `docs/ideas/` and do what the table under "The weeks" says for that day, in small steps: in the worktree of that idea, each one tested, committed and ticked. Then end. Keep to "What a run may not do". Only on release day: merge, run every check, publish with the release's screen, and with `--github` so that GitHub's Mac builds the app. Then tell Joey in short plain sentences what is out and where it is. Ask nothing of them.

If the app does not offer the NAS there, the other way is a repeating job inside one session on the NAS. It is weaker: it stops when the NAS restarts, and its sign-in can run out while the Claude app is closed.

### On the day the main roadmap is done

1. Look at the Roadmap tab and ask the session that built it whether all its steps are out and well, and Across the room with them.
2. Go through this plan again: what those steps have changed, and what they already brought.
3. Build the screen after an update, and put the lock in `publish.py`. This is done before the first week starts.
4. Then set the first release day, the Friday of the next whole week, and write it under "Where it stands". Switch: ON. Make the first branch and its worktree.
5. Give the Roadmap tab the releases in place of the finished steps.
6. Joey makes the scheduled task.
