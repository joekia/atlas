# The ideas, one every week

Written Dec 23, 2026. The ideas are in [IDEAS.md](IDEAS.md). This says in which order they come, what each one needs, how a release shows itself and how the work goes on by itself.

Joey, Dec 23: "Let's do all of the ideas.md after we get the main roadmap down, on a rolling release one every two weeks. This will be scheduled, and I want a Update splash screen that show's each individual update. Out of mind, something you quietly work on and perfect over the two weeks, persistently."

## Where it stands

- **Releasing: ON since Dec 24, 2026.** The main roadmap is done (update 36). The timer on the NAS looks every hour and puts out the next ready release on a Friday from 10:00, but not on a month's last Friday from Jan 29, 2027 on. Off with `python3 tools/release.py --off`, on again with `--on`, how it stands with `--state`.
- **Building: started Dec 23.** Joey: "You can start the ideas here while we continue the roadmap. The roadmap should be finished before friday, with the way things are going." It is all in worktrees under `~/atlas-ideas/`, on branches named `ideas/...`. This folder and its `main` get nothing but this plan.
- The Roadmap tab has 17 ideas, releases 1 to 17. One that is in leaves the list by itself (`STEPS` in `app/ui/roadmap.js`).
- **Out:** release 1, You and this song, on Friday, Dec 25, 2026 (updates 44 and 45). The timer did it by itself, in 20 minutes. Not seen on a Mac by the session that built it.
- **Ready:** releases 2 to 11, each on its branch under `ideas/`. Each was looked at by agents that did not build it, and passed every check on the NAS on the `main` of its day. None of 2 to 11 was seen on a Mac. Their Atlas parts are on the NAS: `plmemory1` (release 3, keeps earlier versions since Dec 23), `moments1` (8) and `way1` (10). `tools/release.py --state` has the list and the next day.
- **To do before their Fridays:** nothing for `main` as it was with update 66 (Dec 26, 2026): 2 to 11 were fitted to it, checked one by one and called ready again. `main` moves on, so each is laid beside it once more in the days before its Friday. The English lyrics come next. What is not out by a Friday goes out with the idea.
- **Built outside the Fridays:** How it sounds, under how it is written (it was release 18). Joey asked for it directly on Dec 25, 2026, through the main chat. It is in `main` as 5eae92b.
- **Waiting:** releases 12 to 17, until the Swift version has caught up (Joey, Dec 24, 2026). None was started.
- **One idea in each release.** Joey, Dec 23, asked whether a release has a few ideas in it or one: "One at a time".
- **One every week, small or medium.** Joey, Dec 23: "One every week". A small idea is about an hour of work, most medium ones 2 to 3, and three of them 4 to 5 (Is it really hi-res?, Can you hear it?, How it sounds). That is an estimate, from what went out on Dec 22 and 23. The week is there for use, not because the work needs it.
- **A month's last Friday has no idea, from Jan 29, 2027 on.** It is for cleaning up the code (Joey, Dec 24, 2026). A release that is in `main` and not out yet is still finished on that day.
- **Built ahead by agents, released by the NAS.** Joey, Dec 23: "You can't just use an agent?", and to this way of doing it: "Yes, do that". There is no scheduled task in the Claude app.

## The order

Two of the 20 went to the main roadmap: idea 2, "How are these two connected?", its step 5, and idea 11, "Across the room" (Joey, Dec 23: "I'm pushing Release 15 to main branch to be something done within the timeline"). That leaves 18. One of those, How it sounds, was built on Dec 25 without waiting for a Friday, which leaves 17 releases.

| Release | What it brings | Idea | Size | Friday |
| --- | --- | --- | --- | --- |
| 1 | You and this song | 1 | small | Out, Dec 25 |
| 2 | On this day | 15 | small | Jan 1 |
| 3 | Playlists with a memory | 19 | small | Jan 8 |
| 4 | One field for everything | 16 | medium | Jan 15 |
| 5 | Keep tonight | 17 | small | Jan 22 |
| 6 | Front to back | 9 | small | Feb 5 |
| 7 | The booklet | 4 | medium | Feb 12 |
| 8 | Moments | 6 | small | Feb 19 |
| 9 | The unheard half | 3 | small | Mar 5 |
| 10 | From here to there | 7 | medium | Mar 12 |
| 11 | Is it really hi-res? | 5 | medium | Mar 19 |
| 12 | Can you hear it? | 10 | medium | waits for Swift |
| 13 | A poster of your month | 13 | small | waits for Swift |
| 14 | Your year, whenever you want it | 14 | medium | waits for Swift |
| 15 | The shape of a night | 8 | medium | waits for Swift |
| 16 | Links into ATLAS | 18 | small | waits for Swift |
| 17 | The family tree | 20 | medium | waits for Swift |
| none | How it sounds, under how it is written | 12 | medium | Built, Dec 25, outside the Fridays |

**17 releases, one a week.** Nine are small and eight are medium. The days are for 2027 and hold as long as no Friday fails: a release that does not go out moves itself and all after it.

Why this order:

- **The first two are nearly free** once History and stats is there. A calm start for the weekly rhythm.
- **Playlists with a memory is third** because it can only bring back what it has kept: the sooner it starts, the further back it goes.
- **One field comes early** because later ideas give it more to do. Links into ATLAS comes after it because a link and the field say the same things ("play this", "open that") and use one list of them.
- **The poster comes before the year,** which is drawn with the same hand.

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

## Built with the main roadmap

Not Friday releases any more. What each one needs and what done looks like stay here for the session that builds it.

### Across the room

Idea 11, small.

- Needs: page (the picture), app (the whole screen, and the Mac kept awake while music plays).
- Leans on: covers that move, artists' videos, the lyrics.
- Done when: it comes softly after a few minutes with nobody at it and only while music plays, the words can be read from the couch, and moving the mouse brings the page back where it was. Can be switched off. Nothing stands still long enough to burn into a TV.

### How it sounds, under how it is written

Idea 12, medium. Built on Dec 25, 2026 (5eae92b).

- Needs: Atlas (reads the words once and keeps how they sound), engine and page (the small line under each lyric).
- Leans on: the lyrics.
- To find out first: a free dictionary for Japanese and one for Chinese that may be used this way and fit on the NAS.
- Done when: Cyrillic, Korean, Japanese and Chinese songs have the line, it moves with the words, and it can be switched off. It says that readings can be wrong. Words that came with a reading keep their own.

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
- `publish.py --release 3` sends nothing when the newest entry is another one. What the app says after the update is the name in the changelog (`app/ui/changes.js`), which is the idea's.
- `check-pages.py` refuses an entry that is not whole: a name, a line, a place, a drawing and a page that exists.
- What was seen is kept by the page (`localStorage`), as other choices are.

**It is built first,** before any of the ideas.

## How it goes

Two parts that do not wait for each other: the building, which needs agents, and the releasing, which does not.

### The building

It goes through the list in its order, as long as it takes: about 40 hours of work, so several days. The Claude app has to be open for it. When it stops, it goes on from the files below.

For each idea:

1. **A plan:** `docs/ideas/release-N.md`, with its steps as boxes to tick, and what is decided on taste and why.
2. **The building,** in small steps, each one tested, committed and ticked. Its entry in `news.js` and its drawing belong to it.
3. **The second pass, by another agent** that did not build it: the code, every screen at three window sizes, with nothing in it, with too much in it and with no connection, and each line of "Done when". What it finds is put right and looked at again. This is never what is cut.
4. **Ready:** `tools/release.py --ready N` writes down the idea, its branch and its commit, in `~/atlas-ideas/releases.json`. That file is outside git, so the branches cannot disagree about it, and it holds the switch as well. Only what is in there can go out.

**The ideas are built one after another,** because they change the same files. Each has a branch of its own, such as `ideas/03-playlists-with-a-memory`, that starts from the one before it, in a worktree outside this folder. `main` gets a branch only on its Friday. So half-built things never go to GitHub and never get into a small fix that somebody publishes in between.

**What an idea needs from Atlas goes to the NAS while it is built,** by Atlas's own loop, one release at a time. It adds and changes nothing Joey sees, so it can run for weeks before the app counts on it. What would be seen, such as "Open in ATLAS" on the web, stays off until its Friday. Playlists with a memory starts keeping at once.

**What Joey says about a release** is put right in a session and carried into the branches that are still to come.

**What may not be done:** publish by hand on a Friday's behalf, build on Joey's Mac, restart the app, press anything on Soulseek, change a music file, bring in a pull request, or write in the files of another session.

### The releasing

A timer on the NAS, as `tools/mirror.py` has one. It runs a new tool, `tools/release.py`, **every Friday at 10:00** but a month's last one (from Jan 29, 2027 on). It needs no agent, no Claude app and no Mac that is awake. It:

1. stops when the switch is off, or when nothing is ready;
2. merges the next ready branch with the newest `main` in a worktree of its own, and runs every check there;
3. writes the release into the changelog, `app/ui/changes.js`, as the newest update: a Friday is a drop like any other (Joey, Dec 25, 2026). What was gathered there goes out with it, and the idea leads: the drop has its name, and its line comes first. An idea's own branch leaves `changes.js` alone;
4. moves `main` on only when all of the checks pass, and only when no other session has loose files there that are in the way. Otherwise it looks again every hour until the evening;
5. publishes with `publish.py --release N --github`: GitHub's Mac builds the app, the NAS checks and signs it, and ATLAS takes it the next time it is closed. Pages and app go as one update with one number;
6. writes down what it did (`tools/release.py --state`).

**A check that fails has a second go.** Some of them measure time, and a busy NAS is late. A part of the page checks is run again by itself, and one in which the test browser gets stuck is ended and begun anew. What fails twice counts.

**When something fails, nothing goes out.** `main` and the installed app stay as they are, the reason is written down, and the same idea is tried again the next Friday that has an idea. It never skips to another idea by itself and never repairs anything by itself. An agent has to look at it in a session. Until then a Friday without a new screen is the sign.

**One publisher at a time.** `publish.py` gets a lock, so that a session and the timer cannot publish at once.

**After the NAS has restarted** the timer comes back by itself, without a sign-in. Set up on Dec 24, 2026, with Joey's yes: lingering is on for the user `agent`, and a Post Init command in TrueNAS turns it on again after an update. What it does and how to undo it is at the top of `tools/release.py`. The NAS has not been restarted since, so look at `--state` and `systemctl --user list-timers` after the first restart.

**GitHub's Mac** built six versions that went out on Dec 21 and 22 (updates 2 to 17), each between 1 and 50 minutes after it was asked for. On the evening of Dec 22 Joey went back to building on the Mac, "until we start spacing out development". These releases are spaced out. When GitHub has no Mac free, nothing goes out and the timer asks again the next day.

**When GitHub builds no app at all,** because its free minutes for the month are used up, the release waits: nothing may cost money. `--state` then says to ask Joey, who can build it on the Mac. Only on their yes: `tools/publish.py` sends the pages and prints the one command for the Mac, and once the app is there, `tools/release.py --by-hand` has the next idea go on.

### Hands off

Joey, Dec 23: "I want this hands off from me". No builds, no drafts to approve, no checks to run, no task to set up. ATLAS itself says what is new, on its screen. What is a matter of taste is decided by the design rules and what Joey has said before. A new app that does not get as far as its first page gives way to the one before it.

### On the day the main roadmap is done

The session that builds the roadmap tells the one that keeps this plan. Then:

1. Ask whether all its steps are out and well, and Across the room with them. Look at the Roadmap tab.
2. Go through this plan again: what those steps have changed, and what they already brought.
3. Bring the newest `main` into the branches, run everything again. Releases 1 to 3 took `b8c30a3` (Dec 23) without a hand; from release 4 on it needs one. `302c9e2` on `ideas/08-moments` has it done: copy from there. Release 5 needs its lines in `app/ui/history.js` (`place.view`) although git finds nothing to ask about, or its Show me goes to the wrong view. Talk a vibe (`1c5590d`) is brought in on `ideas/09-the-unheard-half`, and music videos (`b46b733`) and songs that mix into each other (`033c3dd`) on `ideas/10-from-here-to-there` (`0141077`, `25d8938`): copy from there too. Both sides had given the queue a field called `mixed`: what the ideas shuffle is `jumbled` since, from release 6 on. An album front to back (6) and pieces (8) are never mixed (`Queue::mixes_into`, `joined`). What git does not ask about: on Explore the cards of releases 2 and 9 come after Talk a vibe, for Show me as well (`explore.js`, `thisday.js`); a video over the booklet, at a turn of release 6 and before the update screen (`watch.js`, `newsInTheWay` in `news-screen.js`); and the check "Explore does not wait for it" of release 2, which failed on a busy NAS until its answer was held back (`FAKE_DAY_HELD`). Then tell the other session before `publish.py` and the screen go into `main`.
4. Settle that the timer comes back after a restart of the NAS, and start it (`tools/release.py --install`, then `--on`).
5. Write the first Friday under "Where it stands".
6. Give the Roadmap tab the releases in place of the finished steps.

Done on Dec 24, 2026.
