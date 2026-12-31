# ATLAS in Swift: how it stands

Branch `swift/first-run`. The plan is `docs/SWIFT.md`. Last brought up to date: Dec 31, 2026.

## Where it is

- **Dec 31, noon: the covers of the Daily mix and On this day, and no more zoom** (for Mac Canary 22):
  - **The zoom of the colours** (Joey): the round corner of the new look grew with the light from nothing. The light has its size from the start now and only fades (`Look/BoxLight.swift`, `LightTests`).
  - **The covers** (Joey: "C looks good"), drawn by `docs/DIAL.md` as on Windows: `Look/DayCover.swift`. First in Playlists under "Made for you", on their pages, on Explore, and small in the player bar and the queue. A move is handed to the system whole, so a busy app does not make it stutter. They stand still with Reduce Motion and out of sight. Measured on the Mac: 0.7% of one core while one turns, nothing measurable at rest.
  - **On this day has a page** (`Past/ThisDayCard.swift`): each year with its songs, each once. The key of a year plays that day as it was heard.
  - **Read by three readers, each find checked by another:** 13 held up and 12 are repaired, among them: covers that failed once stayed dark, a new listen cut the songs of On this day short, and Playlists kept yesterday's two over midnight. The 13th is for the engine (below).
  - Looked at in both looks on the Mac, and in the new look on the simulators of the iPhone and the iPad mini. How smooth it is on a real iPhone, only Joey's shows.
- **Dec 31, 00:50: song names in narrow lists** (after Mac Canary 20). At 901 wide with the queue open a name in a playlist had no room at all, as on Windows. Now, with Windows' own two widths (`Cards.isTight`, 780 and 620): the artist stands under the name, the time gives way to the small keys, and the format goes at 620. Missing songs, an album's songs, a person's songs and the steps between two artists do the same. `NarrowTests` draws the rows without a window, so it runs with the screen locked. Packed as `d14a696`, out as Mac Canary 21.
- **After Canary 21:** the keys on a person's page wrap where a photo leaves them no room (901 wide with the queue open, and on an iPhone). "How are these two connected?" stayed in its page already. `windows-home` (`aa6b53b`) is in.
- **Dec 30, 23:50: `main` at update 77 (`6a573b7`) is in, after Mac Canary 20.** One change of ours with it: the faces in the credits, on a person's page and between two artists are round in the new look, as on Windows. Looked at on the iPad's simulator. Tests that look at a window fail while the Mac's screen is locked.
- **Dec 30, the evening: several songs at once, the menus, the covers, the Dock, and the corners of the new look** (for Mac Canary 20):
  - **Picking several songs** (`Lists/Handful.swift`), one to one with Windows, in every list of songs but the queue. With the mouse: pull over rows, Command-click, Shift-click, Command A, Delete, Escape. With a finger: hold, then tap others or pull over them. The number of a song still moves it, and moves all that are picked when it is one of them. A bar over the player does one thing with all, and "3 songs taken out" has an Undo. The engine's part (`playlist_take`, `playlist_back`, `playlist_places`) came from the app session.
  - **The menu of a song** opens under the other button of the mouse, with Control and a click, and at the three dots. On an iPad with a mouse it was not tried: the simulator has no second button.
  - **Covers in the Mac's playlists,** the Daily mix and the months, as on the iPhone and iPad.
  - **The Dock's menu** has the song, Previous, Play or Pause, and Next (`Shell/DockMenu.swift`). Tested by its keys, not opened in the real Dock.
  - **The new look:** one grey beside the map, and 27 places with a square corner, a line that ran out of a round one, or a line cut at the foot. Read by six readers and looked at in pictures.
- **The night of Dec 29, the list for after the reset** (`hub/RUN-DEC-28.md`), for Mac Canary 15:
  - **The review of `swift/`:** about 640 lines fewer in the sources and the tests, and nothing left out. What Joey should decide stands under "For Joey". Small faults that came up are put right: Back to an empty page says so again, a refused "Bring back" stays faded, a vibe or a smart playlist can be asked for again after a failure.
  - **The switch from iPhone to iPad:** a song that Navidrome makes small comes whole before it can start, and was waited for only 10 seconds. Now it is waited for, the other device plays on until the sound is here, and it begins where that one is by then. The device's name no longer runs off the screen.
  - **"Add to playlist"** is in the menu with the three dots on Now playing.
  - **English under the romanized line:** a kept page lost its English when Atlas failed to answer once. It stays now, on all devices. Whether Atlas makes the English is checked by the app session.
  - **"Get all" of a playlist is one card in the Inbox** with one Import (`Tray/InboxView.swift`). Atlas's and Doctor's half is on the NAS since Dec 30 (`getall1`). Tried with 200 songs on the Mac and the iPhone's simulator. Read from the live ones on Dec 30: Doctor says how a folder stands (`single`), and Atlas names the fields as the app reads them. No "Get all" was under way then, so the card with real songs is not seen yet.
  - **On this day** (`Past/ThisDay.swift`, `Past/ThisDayCard.swift`), one to one with update 76: the card on Explore, its drawing on the release's screen and Show me. On the iPhone the keys of a row are in a menu.
- **Dec 29, "Add to playlist" with covers** (Joey: "with the most recently added to playlist"): each row has the playlist's cover, and the one added to last is on top, on Mac, iPhone and iPad. By `turn`, Navidrome's time of the last change, asked for anew each time; a new name or a song taken out counts too, as Navidrome tells no other time. AudioMuse's come after the others. Windows does the same. A press on a real list was not tried.
- **Dec 29, Joey's Inbox fault** ("I can only delete one item and it blocks me out of downloading other ones"): done on Mac, iPhone and iPad, packed as `d4e31ad` for the Mac Canary. On a folder's page one deleted file took all the other bins away until Doctor had looked the folder up again; now they stay. And one slow answer of Doctor's held up every press after it; not any more. Tried on the pretend server only.
- **Step 1, the bridge: done.** `shared/` answers what the pages ask, without a window. Since Dec 30 the Windows app runs on it too. `swift/bridge/` hands it to Swift with UniFFI, `swift/AtlasKit` is the Swift side.
- **Step 2, the player bar and Now playing on the Mac: done, and measured.** The app is `swift/build/ATLAS.app`: sign-in, the bar, the words, Now playing with its colours, the queue at the side, the keys, the system's media controls, and a second player for what the engine does not play. Now playing has the artist's own font and logo too.
- **Step 3, the rest of the Mac app: every screen is in,** built one by one from `docs/swift/screens.md`. Each was laid beside today's in pictures:
  - the top row with its tabs, Back, search and the Mac's own window buttons;
  - Library, Albums, Songs, Artists, and the album page with its light and its story;
  - search, in the lyrics too;
  - the queue panel: the playing card, pulling songs to another place, the song menu, Clear and its Undo, the sleep timer;
  - the artist page: the name or the logo, the photo or video behind it, Play, Shuffle and Play Last for all their songs, the story, releases by kind, and The look with its fonts, logos and backgrounds. Who they are connected with, and through whom. And what of theirs is not in your library. And their music videos in a row;
  - Explore with the Daily mix, "Get a new one" and its rows of albums. With Talk a vibe on it, and its page. And "How are these two connected?": the two of the day, the chain between any two artists, another way, and picking others;
  - Favorites: the band of loved songs, the albums and the artists;
  - Playlists: folders, pins, a playlist's own page, new covers, pulling a song by its number, dragging a card onto a folder, the box that asks which playlist songs go to, your months, the songs that are not here yet with Get it, the Apple Music tab, and making or changing a smart playlist;
  - Credits: who made the song that plays, beside it, and a page for each person with every song they are on;
  - You and this song: since when you know the song that plays, how often you came back, and what often comes after it;
  - History: any names, dates and times in one field, the year of days, what was played most, and every session;
  - the Orbits map, which the app now opens on, with its opening. It is today's own map, its files unchanged, shown inside; the header, the queue and the bar over it are the new ones. Clicks, keys, carrying a song to the bar, the map alone, and opening from the kept copy without a line are tested;
  - covers that move: large on an album's page and on Now playing, small in the grids, the lists, the queue and on the bar. Only those in sight move, and at most 32 at once;
  - music videos: a key on the bar, on the cover of Now playing and in the queue's menu, and the row on an artist's page. A video grows out of the cover and goes back into it, the song waits, and it has its own line, volume, keys, whole screen and "Not this video";
  - Across the room: the whole screen becomes the cover or the artist's video, with words to read from the couch. By itself after a while, or with F;
  - the mini player: a small window over all others, in two forms, with the keys, the line and the pin;
  - the Settings with the changelog, the search over them and every setting of Update 68, the Log, and the Roadmap;
  - the screen after an update, "What's new": by itself when nothing plays, and a line on the bar while a song does;
  - the Inbox with its five tabs: Waiting, Fixes, Wanted, Releases and Arrived. Its number on the tab and the Dock, the Soulseek search, the page of a folder that needs a look, and repairing one song step by step.
- **Measured with a large library too,** on Dec 26: see The numbers.
- **The volume is what it was when ATLAS was last closed** (Joey, Dec 26), silence too. It is kept in `volume.json` in the app's settings by `shared/`, within a second of a change and when the app closes. Closing it while the volume was just being written could lose the last change; a test showed that, and it is repaired. The engine was not changed.
- **The frame round what has the keyboard** shows only when the keyboard brought it there, as in today's app. A click on the waveform drew it too (Joey, Dec 26).
- **Checked by readers:** the mini player, Across the room, the Settings and the moving covers were read through for faults against today's app, and each find was checked a second time. Repaired, among others: the page jumped up by six points while the queue slid; Across the room could come right after a music video, and over What's new; typing in the Settings' field from the Log lost the keyboard after one letter; "Your months" could hide the monthly playlists; the Log said nothing of most failures.
- **Step 4, the iPhone: every screen is in, in the simulator.** The app runs in Apple's simulator (iPhone 18 Pro) with the pretend server. The same screens, folded: the six tabs stand at the foot, over them the song in one row, and Now playing has the whole screen. There the words, the queue, the credits and You and this song take the place of the cover, one at a time. Song rows have their keys in a menu at their end. Looked at in pictures: every tab, Albums' neighbours Songs and Artists, an album, an artist, a playlist, History, the Settings, a search and all five forms of Now playing. Tried by touch: a song's menu, Play next, opening and closing Now playing.
- **The iPhone has its sound.** Tried in the simulator at volume 0, with the pretend server: songs run into each other without a gap, 44.1 changes to 96 kHz, and the music plays on with another app in front. A pause of any length goes on from the same place; after ten seconds the device is let go to save battery. A call and pulled-out headphones were told to the app by hand, as the simulator has neither: the music stands for a call and goes on after it, and stays still when the headphones are pulled. A music video keeps to the same.
- **Read for faults:** three readers went through the first version. The worst find: a music video would have stopped after ten seconds. It and the others that held up on a second look are repaired. Two were not proven and need a real iPhone (below).
- **Only a real iPhone can show:** a real call, Bluetooth, a DAC on the cable and whether it is bit-perfect there, whether a video goes on after a call, and whether the music goes on when Next is pressed several times with the screen locked on a slow line. If iOS's sound service falls over, songs come back, but a music video has to be opened again.
- **The lock screen** has the cover, the title, the artist and the time, and Pause, Play and Next work there. The simulator does not draw the keys themselves, so how they look is for a real iPhone.
- **Out of sight it rests:** with another app in front or the screen off, nothing is drawn while the music goes on. Processor in the simulator, a test build: Now playing 35% on show, and out of sight 39% before and 2.75% now. A real iPhone's battery is not measured.
- **A line that comes and goes:** without one the song and the next play on, the one after is refused with words, and all of it recovers by itself, also with another app in front. Not proven: an app that iOS has put to sleep while paused.
- **Every screen was looked at on the iPhone's size,** in pictures: also making a smart playlist, Talk a vibe, a person's page, the chain, all five Inbox tabs, a folder that needs a look, the Soulseek search, the Apple Music tab, the Log, the Roadmap, What's new and the box that asks for a playlist. What ran off the edge is folded now. The keyboard covers nothing that is typed in. Keys that the Mac shows under the mouse are always there. The bars of You and this song answer a finger.
- **Across the room on the iPhone** has the song and its words under each other. It comes by itself only on a cable, as it keeps the screen on; its key on Now playing calls it at any time.
- **The Orbits map on the iPhone** is fitted now: before, its keys ran off the edge and under the bar. Dragging, zooming with two fingers and pressing a song were tried by touch on the iPad, the keys on both. With the map alone there was no way back without a keyboard; now a line at the foot is a key for that. The map's own files are still today's, unchanged: what a touch screen needs is given by the app (`forTouch` in `MapModel.swift`).
- **Step 5, the iPad: every tab was looked at,** in the simulator: the iPad Pro 11-inch upright and on its side, the iPad mini upright. It has the Mac's layout, with the queue beside the page. Repaired: the top row lay under the clock, the pencils covered the names of the months, the Inbox's number was drawn as a strip, and a song's row hid its keys from a finger (it has the iPhone's menu now). Tried by touch: a song's menu, the map, a day in History, a music video, and the tabs that leave Now playing and come back with a touch at the top. Left out, as they do nothing there: the volume wheel, the mini player's key, and in a video the volume and the whole-screen key.
- **On an iPad mini held upright** the signal path stands under the time line instead of beside it. The song's name was cut to "Pape…" otherwise.
- **The sign-in was tried by hand** on both, with the keyboard on and the pretend server: nothing lies under the keyboard, and what Navidrome answers can be read (it stood behind the keyboard before). iOS offers its own passwords there.
- **A keyboard on the iPad** works the app as on the Mac: Space, the arrows, Page Up and Down, Home and End, "/", F and H (`Shell/WindowKeys.swift`). Tried in the simulator: Space, Page Down, "/", and that a field keeps what is typed in it. The others go the same way and were not pressed one by one. Cmd with the arrows up and down does nothing there: the iPad shows no volume wheel to turn it back with.
- **A window that does not fill the iPad's screen** (two apps side by side, or pulled smaller) was tried from 375 to 780 points. Below 744, the narrowest iPad held upright, it folds as on the iPhone; the tabs lay over the search field before. The three buttons in the window's corner lay over the key for back; the top row and Now playing leave them room now.
- **The 13-inch iPad** was looked at upright and on its side: nothing to repair.
- **The iPad's and the iPhone's part was read for faults** (Dec 26), each find checked a second time. Repaired, and tried by touch in the simulator: a song in the queue had no way out, no menu and could not be moved with a finger; the down arrow in a video turned ATLAS's own volume down for good; the keyboard stayed over what a search had found; the map's lower keys lay under the foot in a narrow window; "Show me" showed nothing there; an iPhone on its side got the iPad's layout (its pages stay upright now, a video and Across the room may lie on the side); the last place in a song was not saved when the app was put aside. Repaired but not tried: Across the room coming over somebody who scrolls with a trackpad or has just come back, its drift and the light standing still after the app was put aside, What's new coming over somebody who types, and what is typed in Soulseek's field being lost when the iPad is turned.
- **On Joey's iPhone 18 Pro and iPad mini** since Dec 26, at Joey's word: `swift/install-phone.sh`. It is signed with the free Personal Team, so it opens for seven days, until Jan 2 in the evening; the script puts it on again, and what is in the app stays. Since Dec 27 it changes the real library, as the Mac does (below).
- **The Mac app counts plays and changes the library** since Dec 26, at Joey's word ("switch on hearts, playlist changes, repairs, imports, searches and play counts in the Mac app"). One line switches it: `Start.changesTheLibrary`. Before that all 36 commands were laid beside today's app: the same places send them, with the same words, through the same engine, and the same questions come before something is thrown out, deleted, replaced or undone. None was left off. A play is told by `scrobble` alone, once a song; `reportPlayback` is never sent. All of it was tried on the pretend server only, never on Joey's library.
- **It has the Dial, the icon of update 70,** on the Mac, the iPhone and the iPad (`swift/App/Assets.xcassets`). The Mac's files are those of `app/icons/ATLAS.iconset`. iOS takes one full square of 1024 and rounds it itself; it was drawn from `hub/logo-drafts/r3-dial.svg` and laid beside `app/icons/icon.png`. Looked at in the Mac's own sizes and on the simulator's iPhone; not on an iPad, which uses the same file. The devices get it with the next `swift/install-phone.sh`. When the icon changes, these files have to be changed too.
- **Updates 67 to 70 of `main` are in.** Of update 69 the Inbox has the downloads that Doctor has not checked yet: nothing can be done with those, as in today's app. How today's app spares the processor is not taken over; this one draws in its own way.
- **It is called ATLAS now,** at Joey's word (Dec 27: "Rename atlas swift to just atlas and have it brought in as a main mac app"). The identifier stays `local.atlas.swift`, and with it the sign-in, the settings and the downloads. The two apps share nothing: no folder, no cache, no keychain entry.
- **Update 72 is commit `be15fea`, in Canary only until Joey says GO** (Dec 27). Canary and the release are made of that commit, not of a later one: `swift/canary.sh be15fea`.
  - A cog stands for Settings, and two sliders for what a list shows, as in the other app.
  - Asking for a page again says nothing over it. "Asking Navidrome." is only said on an empty page.
  - What is picked up goes along with the hand as a small cover: playlists, folders, and songs in a playlist. The folders that are out of sight stand at the foot of the page meanwhile ("Drop it in").
  - The video of the song that plays begins where the song is, and the song goes on where the video was left. A song in its first 3 seconds has its video from the beginning. Atlas tells where the one is in the other (`Video.at`, the rule of `across` in `engine/src/videos.rs`). Another cut of the song, or one that is not compared yet, starts at the beginning, and the song goes on where it was.
  - Settings, Across the room, "It shows", "Music videos": the song's own video in the place of the artist's, without sound and in step, as in the other app. A video is 40 to 110 MB.
  - Song Radio: a key on every song, and a line in the menus. The song plays, or plays on, and 25 like it follow (`engine/src/radio.rs`, by the app session; command `song_radio`).
  - **Joey's first try was one NO GO** (`be15fea`, Dec 27). Repaired since:
    - The tabs and Settings. Each press in the top row was heard only after 0.36 to 0.52 seconds, in 72 and just as much in ATLAS at `03a6850`: the row waited whether a second click would come, which makes the window larger. An AppKit strip behind the keys does that now (`Shell/WindowPlace.swift`), and the keys hear at once. After that a tab also waited for Navidrome. Now the tabs' pages are asked for shortly after the start and kept; a press shows what is there, and what is new comes in behind it. A trial build with 640 albums and 25 ms for each answer, from the press to the drawn page: 72 to 121 ms for the tabs and Settings, and 123 to 237 ms for the Inbox. `swift/compare/clicks.sh` measures it.
    - Escape while a playlist is dragged. With the cursor in the search field it only left the field, and the playlist was moved. It lets go first now, wherever the cursor is.
    - Command (or Control) and Z takes back the last move of what is on show: playlists and folders, or the songs of one playlist, up to 30 moves. While words stand in a field it is the field's.
    - The song after a music video. It went on only when the picture was back in its cover, about 0.45 seconds by the times in the code. Now it goes on with the press and the video's sound fades into it: 0.02 seconds until the engine plays, with the pretend server.
    - The thin light under the tabs, from 0.35 seconds on, as in the other app.
- **iPhone and iPad, batch 1** (Joey, Dec 27: "Add downloads as highest prio + the queue scroll"), done and tried in the simulator (iPhone 18 Pro, iPad mini) with the pretend server:
  - The queue and the playlists scroll with a finger again. Holding a song and pulling it moves it.
  - Downloads: a key on the page of an album, an artist and a playlist, and a line in a song's menu. The songs come as Opus at 320 and stay until they are taken off. A tick on a cover and an arrow behind a title say what is here. They play without a line.
  - Which way a song comes that is not downloaded: Opus on cellular and on a hotspot. On a Wi-Fi that is new the app asks once, FLAC or Opus, and keeps the answer. A Wi-Fi is known by its router, as iOS tells no app its name without asking where you are. Until there is an answer it is Opus.
  - Settings, Downloads: the answer for this Wi-Fi, downloading over cellular (off), how much is here, and Take off.
  - The bar says "Opus 48 kHz, not bit-perfect" for them. A FLAC that is already on the device plays as FLAC, on cellular too.
  - Not proven: that Joey's Navidrome sends Opus at 320 when it is asked, and how long the first song takes on cellular. An Opus song comes whole before it starts, as Navidrome can't say how long it will be; the next one is fetched ahead. Downloading goes on only while ATLAS is open or plays.
- **iPhone and iPad, batch 2, and what of batch 3 needed no draft** (Joey, Dec 27). In, and tried in the simulator (iPhone 18 Pro) with the pretend server:
  - Pulling a song to the right adds it to the queue, pulling it further makes it the next one. To the left it gets a heart (`Look/Swipes.swift`).
  - A press on the tab one is on glides to the top.
  - On the iPhone what is said about something that was done stands over the foot for a while, and no longer pushes the page down.
  - Now playing comes up over the page, goes with the finger and is thrown down (`Shell/Sheet.swift`). The large cover glides into the short row when the queue or the words take its place. With Reduce Motion it opens and shuts as before.
  - The song and the tabs float at the foot, in glass (iOS 26; before that the older blur), and the page goes on under them. What is open is lit, and the light glides from tab to tab.
  - An iPhone laid on its side while music plays shows Across the room; upright again, the page is where it was. A touch sends it away, and the pages then stay upright until the iPhone is. With the rotation lock on it does not come. The iPad keeps its key for it, as its pages have room both ways.
  - The band of Favorites is one key that opens all of its songs as a list (`Place.loved`). Its own three keys stay.
  - Playlists are drawn small, three beside each other, and a key beside "All playlists" makes them large again. The app keeps the choice. Small ones have no pencil and no pin: those are on the playlist's page.
  - A playlist or a folder that is held can be carried into a folder. It never worked on a touch screen before: the button under the finger kept it.
  - The intro: the iPhone starts black (it was white), and the map's opening plays with nothing over it. Header, foot, news and the question about the Wi-Fi wait for its end.
  - Covers that move do so on the lock screen too, over all of it (iOS 26 and later). iOS takes only 3:4, so the copy for it is marked to show the middle (`Moving/Tall.swift`): an eighth of the cover is lost at each side. Nothing is encoded anew. The large video over Wi-Fi, the small one over cellular, and only when iOS asks for it.
  - Motion: a page comes in from the right when one goes deeper, from the left when one goes back, and from below on another tab. What is pressed gives way a little. With Reduce Motion pages only fade in.
  - **Joey's list of Dec 27, evening.** In, and tried in the simulator (iPhone 18 Pro): the "…" menu on Now playing (artist, album, download the album); the signal path box stays on the screen; the heart stands beside the title; a song pulled to the right shows two keys (play last, play next) and stays open, pulled on it plays next; a row of the queue is pulled to either side to take it out; from the left edge a finger goes back a page; Now playing is pulled down from any empty place, its keys too (the lists in it still scroll); a cover that did not come is asked for again.
  - **Opus:** nothing was loaded twice. Until the first sound the line showed the library's file. It says "Opus 320" now. A song that is here whole as FLAC already still plays as FLAC. Opus comes in one piece, so a song starts only when all of it is here: to be made better in the engine.
  - **Orbits over the whole screen** (Joey's yes of Dec 27, passed on by the main chat: "same model/zoom as it is currently"). In: no frame, one key at the bottom right for all its settings. Where the songs stand was measured in the version before and in this one, for decades, years and sound: the same on the iPhone, and on the iPad upright and on its side. The option for such a map on the Mac is not built.
  - **The artist page** (Joey, Dec 27: "Yes, build it"; draft `hub/ios-list-dec-26/artist-page-draft-dec-27.png`). iPhone and iPad only (`Library/ArtistTouch.swift`); the Mac's page is as it was. The picture or video over the whole width, the name in the middle, heart, play and shuffle; the rest behind three dots. Then the newest release, the top songs, each kind of release in a row that is pushed sideways, videos, About, the connected artists, and what is not in the library.
  - **Top songs** come from Atlas (`api/topsongs`, Atlas 0.6.75; engine `wishes::top`, asked as `artist_top`): five, and up to twenty with More. One that is not in the library is grey and has the bookmark. Atlas needs a ListenBrainz token for it, which Joey has to put in. Until then, and while Atlas is still asking (up to 12 seconds the first time), the songs played most here stand there, headed "Most played" (`Library/TopSongs.swift`). Not tried yet: a real answer.
  - The heart on the lock screen: built, not seen. The simulator does not draw those keys.
  - **Changes are on for the iPhone and the iPad too** (Joey, Dec 27: "Yes"): plays, hearts, playlists, the Inbox, imports and the wishlist act on the real library, as on the Mac (`Start.changesTheLibrary`). Every delete asks first. Tried in the simulator against the pretend server only: a play, a heart, the bookmark, and the question before a playlist goes.
  - **Plays without a connection count too** (Joey, Dec 27: "Go ahead"). Such a play is written down on the device (`listens-kept.json`, beside the settings) and told to Navidrome with its own time, up to a minute after there is a connection again, also after the app was closed. Navidrome does not look for the same play sent twice, so the song is first asked when it was last played: if that is this play, it is not sent. The Mac has it as well.
- **ATLAS Canary** (Dec 27, Joey's word: changes are tried there first, then released into ATLAS). A second app beside ATLAS with an orange Dial, `local.atlas.swift.canary`, and a sign-in, settings and downloads of its own. The library is the real one, and every question before something is deleted is there as in ATLAS. Three commands, all on this Mac, no GitHub minutes:
  - `swift/canary.sh` builds the newest of `main` in a folder of its own, puts it into Applications and opens it. With a commit or branch behind it, that one. It builds ATLAS from the same commit at the same time and keeps it ready.
  - `swift/release.sh` puts that ATLAS into Applications: the commit that Canary has, not built again. If the two are not the same commit it stops. `swift/release.sh --back` brings the ATLAS before it back.
  - Canary needs a sign-in once. ATLAS needs none after a release: it keeps its identifier. Both are signed with this Mac's own Apple certificate, so the keychain asks at most once more. Without the certificate it would ask after each build.
  - The iPhone and the iPad have one ATLAS, no Canary. The Mac's Canary brings it to them over Wi-Fi, or `swift/install-phone.sh`.
  - What is built stays out of the Mac's list of apps (`swift/forget-builds.sh`, called by the builds). Joey's search showed ATLAS six times and more, most of it builds of mine.
- **The swap in Applications is done** (Joey, Dec 27, with `swift/release.sh`; ATLAS and Canary at `03a6850`). `swift/install-mac.sh` does it: today's ATLAS is moved to "ATLAS (before Swift).app" and stays whole; `--back` turns it round. Neither app may be open, and it checks that: today's puts a waiting update in its place as it closes. The first time it copies autoplay, mixing, the sound's way out, the daily mix, pins and what was picked for artists out of today's folder, where this one has none of its own. Tried on copies, there and back; today's app and its data came out the same, byte for byte. **After the swap never run `tools/package-mac.sh --install`:** it replaces whatever is at `/Applications/ATLAS.app`, and that is this one then.
- **What today's app does and this one does not:** nothing by count, every command and every setting is in. Each new idea of the weekly releases has to be built here too, as On this day was.
- **Update 72 is released on the Mac** (Dec 27, `50c50f6`): Song Radio, with the light under the tabs. The one before is kept for `swift/release.sh --back`.
- **Next:** what Joey finds on the Mac, now that it is the one in use, and on the two devices.

## Dec 30, evening: your own album from a download, and sliding along the keys

- **A download of an album that is here** names it, in the head and under "You have this already", and the name opens it. Back comes back with the release that was picked. The engine says which album it is (`have[].album`, the app session's).
- **Sliding along keys that stand together** (`Look/Rail.swift`), in the new look only: the six tabs, the player bar's keys, the tabs of the Inbox, Settings and Playlists, the tools of Playlists, a setting with several keys, and the keys on Now playing of the iPhone. The rules are the ones of Windows (`docs/REFRESH.md`): 5 points sideways or 220 ms held begins it, more than 24 points beside the keys presses nothing, Escape ends it. Not on it: the row of play, next and shuffle.
- **Choices:** the glass lies under the keys, as over them it bent their names until nobody could read them. Let go on the key that is on already, nothing happens. With Reduce Motion the light steps from key to key. A slide to the right from the left edge of an iPhone or iPad stays the way back.
- **What a download has already** (`has`, `whole`, `ask` of `inbox_review`): the page names the song the album has, offers to throw the folder out, or asks whether it is the same song. Atlas on the NAS says so since Dec 30, 19:17.

## Dec 30: Astra's design, and what Joey found in Mac Canary 16

- **The new look is Astra's design now,** on the Mac, the iPhone and the iPad (Joey: "Everything should have parity. Full stop."). It is built from `app/ui/refresh/look.css`, stays behind the switch "The new look" in Settings, and is off by default. With it off, the app looks as before, but for two small things in both looks: the key for what a list shows is round without a box, as on Windows, and on the iPhone a song's format stands beside its bitrate.
- **How it was checked:** each page as a picture beside the Windows page in the same look, 1280, 1100, 960 and 900 wide (`ATLAS_LOOK=new swift test --filter PictureTests` makes them), and every page in the simulators: iPhone upright, iPad mini upright and on its side.
- **Choices:** on the iPhone the tabs stay at the foot and the lyrics keep their size, as Windows has no such small window; "Your artists" keeps its place at the right with its arrow (on Windows it slipped to the left); a song's lines are straight to the end.
- **From Canary 16:** AirPlay keeps its speaker when the page changes (`AirPlayKeyTests`; not tried with a real speaker), the three dots stand left of the brush, "From a machine" is gone, and a song on On this day or in History that is not in the library has the bookmark for the wishlist (`wanted_songs`, the app session's).
- **iPhone and iPad only:** covers beside the songs of a playlist, and what is downloaded in a list of its own behind "Show all" in Settings.
- **As Windows has it:** the card of "Get all" opens its playlist and says which album a song goes into; each device's changelog has only what came to it; the GitHub key can be taken away; Settings says when AirPlay plays; the tabs open from the kept copy; a search works while the map is alone; Play here says why it failed.
- **What Windows has and this can't, or shouldn't:** Exclusive mode is a sound mode of Windows. AirPlay speakers come in Apple's own list, without a loudness of their own. The mini player, the volume by the wheel and Backup are for a computer, not for the iPhone or iPad. An artist's logo of your own can't be added from an SVG file on the iPhone and iPad: iOS doesn't draw one. PNG, JPG and WebP work.

## Dec 29: cards, the update screen, phones, the new look (Mac Canary 8, 9 and `c95e7c9`)

- **Devices:** every device has the whole card, as This Mac has.
- **The update pop-up:** a note at the bottom left once a new version is ready, and a box with the logo, both versions and Update. Behind it moving strokes, drawn live (`Look/Strokes.swift`; Windows has the same numbers). They stand still under Reduce Motion.
- **iPhone and iPad show the same note and box.** The Mac's Canary says over Connect which ATLAS is the newest, the phone says which it has. Atlas's half (`phones1`) is on the NAS since Dec 29.
- **Installing over Wi-Fi is on since Dec 29, 12:08** (Joey switched it on: Settings, Updates; `Connect/Phones.swift`, `swift/phone/put.sh`). The Mac installs by itself, never while the phone plays or has ATLAS on its screen. First try with real ones: the iPad got `7c2acfc` in 3 seconds; the iPhone was locked and refused (Apple's developer files could not be loaded on it while locked). Put right after it: what Atlas still had of the iPad from before the install was taken for new, so it would have got the same one every half hour until ATLAS was opened there; and a locked one is tried again after 10 minutes, without a word on its screen. Not known: whether an iPhone takes it locked once those files are loaded, and whether Apple renews the signature this way. A phone that plays downloaded songs while it can't reach Atlas is not seen as playing.
- **The new look:** rounded corners behind a switch in Settings, Canary, off by default. All of it is in `Look/Refresh.swift`: 6, 10 and 16. Astra draws on the branch `design-refresh`; sizes are taken over by hand.
- `install-phone.sh` writes the commit into the app, so that the phone knows which one it is.

## Joey's iPad report (Dec 29, `7c2acfc`)

- **Now playing on an iPad** lies over the page (`WideNow`), under the header and the bar, and is pulled down from anywhere (`Shell/WindowPull.swift`). Over the words too, while they follow the song; once somebody has scrolled them they scroll. A list has to be at its top first. The iPhone's queue has the same now; its words scroll, as before. A Mac's Now playing is as it was.
- **The left edge goes back:** 44 points wide on an iPad, also from Now playing. A song's row had taken that swipe on both, since it looked where the finger was and not where it came down.
- **A music video** without places (another cut) goes on where it was left. One that Atlas compares only while it runs tells its places late, and the song still goes on where the video was.
- **Play Next** has its arrow at the top of the list, the same drawing as Windows.
- Tried with touches on the simulators, iPad mini upright and on its side, and iPhone. Not on a real one.

## The Mac's app updates itself (Dec 28)

Out since Dec 28 as Mac update 1. Mac Canaries come the same way, up to 14 so far.

- **How it goes.** Every 15 minutes ATLAS asks GitHub, on a branch of its own (`mac`, Canary `mac-canary`). What is new was signed on the NAS. The app fetches it, looks that it is whole, ours, from the commit that was published, and that it starts at all. It takes the old one's place when ATLAS closes, or on "Restart now" in Settings. It never closes ATLAS by itself.
- **When a new one does not work:** after two starts that never came to its window, the third brings the one before back, and that new one is not fetched again.
- **No GitHub Mac build is needed.** `swift/canary.sh` builds both apps on this Mac and packs them for the NAS (`swift/pack-update.sh`), 14 MB each. So this Mac has to be on when an update is built.
- **Tried:** `shared/tests/update.rs`, and a real, signed trial app against a pretend GitHub: the old one closed, the new one opened by itself, a broken one gave way, and it was not fetched again.
- **The changelog** is `swift/changes.js`, with the Mac's own numbers from 1 on. Settings shows it at the top, and today's list under it. No update goes out without an entry there.

## The cover in Now playing (Dec 28)

Its corners are a little round, 6 points on every device, matched to Joey's picture (`hub/refs/now-playing-cover-corner-dec-28.jpg`). A moving cover too. All other covers, and the picture for the whole screen, are as before. Seen on the Mac, and in the simulator on iPhone and iPad. On Joey's iPhone and iPad with the next build Joey asks for.

## The run of Dec 28 (`hub/RUN-DEC-28.md`, up to 98% of the week)

- **Row 1, the search on iPhone and iPad:** done (`b9cba45`). A touch beside the field takes the keyboard away. Before anything was found it opens nothing; with results it still presses what it touched. Back is there as soon as somebody types, and leaves the search and the keyboard in one press. Tried in the iPhone simulator, not on the iPad.
- **Row 7, headphone correction:** done. Settings, Sound. Off until chosen, for each output on its own, heard at once. While it is off no sample is touched (tested). The bar says Corrected. AirPods Max and DT 770 Pro X, from AutoEq (MIT); the second by the measurement of its Limited Edition, because the plain one stands only in a request nobody took in. **AirPods Pro 3: no measurement there, so none is offered.** Costs 0.07% of a core at 44.1 kHz, 0.25% at 192. Seen in the iPhone simulator.
- **Row 8, AirPlay on the Mac:** done as far as it can be without a speaker (`Connect/AirPlay.swift`). Apple's list steers only a player of Apple's own, so ATLAS goes over to its second player, at the same place, and only ATLAS goes to the speaker. Not bit-perfect, a short gap between songs, no mixing, no correction. Choosing an output of the Mac comes back to the engine. **Not tried with a speaker:** that would have been heard in the house.
  - **The switch (Joey's recording of Dec 28: "There should be no gaps in playback when simply selecting the option").** Opening Apple's list changes nothing now. It only makes the song ready in Apple's player. Once a speaker is picked, that player runs beside the engine at the same place, unheard on this Mac, and then the engine lets go. Coming back is the same the other way round. Place, volume and pause stay, and the bar's label no longer flashes. In the test one of the two was always playing, and the time shown was off by 0.25 s at most. That is with a made-up pick and no speaker, so a speaker's own delay (about two seconds with AirPlay) is not in it.
  - **How it knows of the pick:** the route of Apple's player (`AVPlayer.outputContext`) is in no header of Apple's. It is asked for only where it exists. If Apple takes it away, a pick is not noticed and the engine plays on. This is the first thing to look at when Joey tries a real speaker.
- **Row 5, Backup:** built and joined with the engine (`AtlasKit/Backup/`, `engine/src/backup.rs`), in the words of `app/ui/backup.js`. A part of the Settings and a line in the Inbox, on the Mac only: iPhone and iPad have none. A test runs a whole backup from the pretend server into a folder of its own, compares the copies, and has a damaged one found and replaced. **Not tried:** a real library and a real drive. Atlas's half is on the NAS since Dec 30 (`backup1`). Read from it that day: 5,451 files of music (225 GB) and 873 videos (54 GB), each row as the engine reads it, no two names that a Mac's drive would take for one, and the start of six files and of the data.
- **Row 4:** nothing needed from here. Mac Canary 4 is `0348c8e`, which Joey said GO to; the app session brings it into ATLAS. It is out as Mac update 1. `238d0d9` was packed after it and can't go out: it had no entry of its own in the changelog. Mac update 2 (0.2.0) is packed as `92b5993`, for Canary only: the app session looks through it for Mac Canary 5. Not for ATLAS before Atlas's half of Backup is installed. The packed app was not started here. It is out as Mac Canary 5. Mac Canary 6 is `bbe942a`: Connect put right, and the AirPlay switch. Not in it yet: another output of the Mac takes the song that plays at once (`Deck::move_there`, by the app session). Tried here between two real outputs open at the same time, unheard (`engine/tests/two_outputs_mac.rs`, run by hand): no break in the music, the next output begins 11 to 13 ms after the last. Both were on this Mac's own speakers. A Scarlett or headphones have not been tried.
- **iPhone and iPad:** Joey runs `swift/install-phone.sh`. Nothing was installed from here.
- **Still open:** whether an album pressed here plays on the controlled device (asked), a place for a device's name.

## Song credits in the three dots (Dec 28)

Joey: "Also move Song credits into the kebab menu", "meatball menu in now playing", "Add parity to the other apps […] no need for download on Mac/Windows."

- Now playing has the menu with the three dots on every device now, beside the brush: artist, album, Song credits. iPhone and iPad have Download album in it too. The key for the credits is gone from Now playing. On the other pages of the Mac and the iPad it stays on the player bar: there is no menu there to have it.
- Pressed again it says Close Song credits.

## ATLAS Connect (begun Dec 28)

See what each device plays, control it, and "Play here". Joey, Dec 28: "carry on, build connect". The NAS first, then Windows and the Mac; iPhone and iPad when Joey asks.

- **The look** is `hub/connect-draft-dec-28/3-one-button-all-devices.png`. Joey, Dec 28, through the main chat: "Draft is fine, yes."
- **Built on the Mac (Dec 28):** `AtlasKit/Connect/`. The key on the bar, the sheet, and the bar standing for another device: `ConnectModel.remote` is a second `Player` whose presses go to that device. A press shows at once and goes back when it is refused. Tried against a list made up by the tests, not with a second device.
- **Joined to the shared part (Dec 28):** `engine/src/connect.rs` from branch `connect`, asked through `shared/src/connect.rs`. Two whole apps on one pretend Atlas are a test (`ConnectTests.twoAppsOnOneAtlas`): one sees the other, pauses it, skips, and takes its queue over. A press is seen on the other side in about a quarter of a second there. Not tried: the real Atlas, a real second device, and the sound itself.
- **Atlas's side is live (Dec 28, Atlas 0.6.76).** The Canary with Devices is `718b8cc`, with update 74 in it. Joey, Dec 28: "Publish it". It is out as Mac Canary 2, on the Mac's Canary channel only (Mac Canary 1 was `460f3e9`). It arrives once Joey's GitHub key is in Canary's Settings. Seen so far: the real Atlas answers from this Mac. No app has talked to it yet. The key on the bar comes once Atlas has answered. Windows has its screen in Canary 6. A real PC and a real Mac have not been tried together.
- **Stuck on an old song, and songs that never came (Joey, Dec 28): put right.** Navidrome's cover of a song on a disc is `dc-<album>:1`. Atlas takes no colon and refused the whole report, and the engine counted it as told. Now such a cover is the album's, and a report that is refused is sent again with less, with the reason in the Log. After sleep, on another network, or on a line that went dead, a new question is asked at once (`connect_again`, from the Mac, iPhone and iPad). Measured by the app session with two real players and Atlas's own half: a song change is there after about 0.25 s. **Not tried:** a real Mac that sleeps, a real iPhone that changes networks.
- **How it behaves:** the volume wheel rests while another device is controlled. Music that is put on here brings the bar back to this Mac. That goes for Song radio, a song heard from a lyric line and one from Fixes too (Dec 28), as on Windows. The media keys and the mini player stay with this Mac.
- **iPhone and iPad (Dec 28, Joey: "Pass new version for iPhone"):** the key stands on Now playing, the sheet comes up over it, and Now playing and the foot stand for the device that is controlled. On an iPad held upright it is a sheet too: the side place stands at the end of the page there. Tried with two simulators on one pretend Atlas, muted: the iPhone paused the iPad, skipped, and took its queue over. Not tried: real devices, and what Apple's list (AirPlay, Bluetooth) does.
- **While another device is controlled on the iPhone** the words, the queue, who made it and the heart rest: they are looked at on that device. An iPhone that sleeps with nothing playing is away to the others, as the protocol says.
- **Open:** whether an album pressed here plays on the device that is controlled (asked). A place to change a device's name: an iPhone is called "iPhone" until then, iOS tells an app no more.
- **AirPlay:** iPhone and iPad only through Apple's own list. On the Mac through Apple's player (the run of Dec 28). On Windows the engine has its own, `engine/src/airplay.rs`.
- **The protocol** is `docs/connect.md` in the atlas repository.

## The numbers

**With a large library in both** (about 5,000 made-up songs, 640 albums), every screen built, today's app at Update 68. Dec 26, on battery, one app at a time, 20 seconds each, nobody at the Mac. Mine three rounds from 16:50, after a repair; today's four rounds from 16:03, and its library screen again in between mine:

| Median (lowest to highest) | ATLAS Swift | Today's app |
|---|---|---|
| Processor, Now playing | 7.8% (7.6-8.3) | 47.7% (47.3-48.2) |
| Processor, the words alone | 7.4% (7.2-7.4) | 46.5% (46.4-46.7) |
| Processor, the library | 3.8% (3.6-3.8) | 7.6% (7.5-7.9) |
| Processor energy, Now playing | 13 mW (13-14) | 204 mW (203-205) |
| Processor energy, the library | 4 mW (4-4) | 9 mW (8-9) |
| Graphics chip, Now playing | 2.5% (1.7-2.7) | 5.0% (4.9-5.1) |
| Times a second it wakes the processor, Now playing | 91 | 402 |
| Memory, Now playing | 227 MB | 494 MB |
| Memory, the library | 173 MB | 316 MB |
| The whole Mac, the words alone: two rounds of 100 s, before the repair | 6.0 W (5.6-6.4) | 6.9 W (6.9-7.0) |

With neither app open the Mac drew 5.2 W (4.9-5.5).

- **What the first round found, and what was repaired:** with every screen built, mine took 8.5% on the library screen, more than today's app, and 11.2% on Now playing. Parts were switched off one by one. The waveform's mark, the clock and the line on the queue's card each read the song's place while they were drawn, and any one of them had SwiftUI go through the whole window for every step of the song. Now the marks and the words are moved beside SwiftUI (`SongSteps.swift`), and the clock is looked at once a second. The look is the same.
- **For whoever adds a screen:** no view's body may read `Player.at`. `Player.second` is there for whole seconds, `SongSteps` for all that moves.
- **How evenly the pictures come** was not measured again after the repair.
- **The map** costs the same in both, as before: 98% against 97% of a processor, 2.75 against 2.73 W, and more memory in mine, 700 against 573 MB. One of my two rounds did not count, as the window was covered.
- Two simulators were open, and held the sound output without playing. That was so for both apps.
- Both apps show the library here. Today's app opens on the map, and the tool for measuring did not know that at first; those runs were thrown away.

Counted on the morning of Dec 26, before the library was in: frames held up on the words alone, 0.6 ms a second against 2.4, the worst 33 ms against 29.

**The Orbits map,** with about 5,000 made-up songs and music playing. Two rounds of 15 seconds each, and two of 30 seconds with the camera moving:

| | ATLAS Swift | Today's app |
|---|---|---|
| Frames a second, camera moving | 60, none late | 60, none late |
| Processor, the map drifting | 101-102% | 98-99% |
| Power, the map drifting | 2.9 W | 2.8 W |
| Memory | 690-740 MB | 575 MB |

So the map is as smooth as today's, and stays the one shown inside. It saves nothing: nearly all of it is the map's own drawing, the same in both. The frames are counted inside the page, not seen on the screen.

What these numbers do not say:

- **Smoothness is counted inside each app,** by when its main thread gets to each frame: mine 120 a second, today's 60. What the eye sees on the screen could not be counted without recording the screen. In mine the words glide by themselves, also when the main thread is busy. That was one run each, before the last small repair to the lines; after it, a line that comes forward still holds the main thread for less than 4 ms.

**The sound is the same.** Both use the same engine, unchanged. A test follows songs the whole way and finds the files sample for sample at the device, two songs with no gap between them, and a third at its own rate (`shared/tests/home.rs`). On this Mac's own speakers both apps went from 44,100 to 96,000 Hz and back at the same songs. Not tried yet: the Scarlett.

To measure again: `swift/build-app.sh --trial`, `swift/compare/build-today.sh`, then `swift/compare/rounds.sh screens`.

## For Joey

0. **Downloads and the queue on the iPhone and the iPad.** Connect them, then run `swift/install-phone.sh`. Answer the question about your Wi-Fi, download an album, switch on flight mode and play it. Then try a song that is not downloaded on cellular: how long until it starts?
1. **Ready to try: the Orbits map, the library, the artists, Explore, Favorites, Playlists and the queue.** Open `swift/build/ATLAS.app` in Finder, and sign in to Navidrome there. Not the one in `swift/build/trial`: it has the same name and is only for tests. Your own ATLAS stays as it is. Pause it first, so that they do not play at once.
   1. Scroll through Albums and Artists. Is it smoother than today's?
   2. Open an album, then press Back. Are you where you were?
   3. Play an album, pull a song in the queue to another place, press Clear, then Undo.
   4. Open an artist with a photo or a video, and press the brush. Pick another font, then Put everything back.
   5. Look at Explore, Favorites and Playlists. Do they show what your own ATLAS shows?
   6. On Explore, type a mood under Talk a vibe and press Enter. Then press one of the words it understood.
   7. Play a song and press the key with a person on the bar. Then press one of the names. Are the right people there?
   8. Play a song you know well and press the key with the bars on the bar. Then press the clock at the top right, and type an artist and "last summer". Do the numbers match your own ATLAS?
   9. Open the Inbox and go through its tabs. Is the same waiting there as in your own ATLAS, and the same under Fixes?
   10. Open a song that has a music video and press Video on its cover. Press F for the whole screen, try Space and the arrows, and press Esc twice. Is the window back as it was, and does the song go on where it was?
   11. The app opens on the Orbits map. Drag it and zoom: does it feel like today's with all your songs? Click a song, click twice for its album, press Back, and press H for the map alone.
   12. Play a song you know the words of and press F. Can you read it from the couch? Move the mouse, and you are back.
   13. Press the key at the top right. Are all your settings there, and does each do what it says?
   14. Press the mini player's key on the bar, at the right. Drag it to a corner, make it larger, and pin it. Hide ATLAS with Cmd+H: does it stay? Close the large window: does the music go on, and does "Back to ATLAS" bring it back?

   On the Mac everything counts now: plays, hearts, playlists and folders, Get it, Import, throwing out, repairs, Soulseek and the wishlist act on your real library. So play music in one of the two Mac apps at a time, or a song counts twice. Pins, and what you pick under the brush, are kept in this app only. What you picked in your own ATLAS is not in it yet. On the iPhone and the iPad all of that is still refused, and plays are not counted there.
2. **Have a look at the iPhone's and the iPad's layout.** The iPhone's is the one thing that can't look like today's app; the iPad's is the Mac's. The pictures are `swift/build/pictures/iphone.png` and `ipad.png`. Two choices of mine to say yes or no to, for both: the volume wheel is left out, as they have their own keys for that, and the mini player too, as there are no other windows to lie over. In its Settings four rows are left out, as they do nothing there: the tabs' two, the number on the icon and the GitHub key. "Plays through" only says what iOS plays to. And Across the room comes by itself only on a cable.
3. **To know, nothing to do.** The app is signed with the certificate Xcode made on this Mac, so the Mac does not ask about the keychain after each new build. It is the same certificate that lets the app update itself.
4. **To decide: the comparison with the old app** (`swift/compare/`, about 260 lines). It measured both apps side by side. The old app is no longer in use on this Mac. Delete it?
5. **To decide: one line that carries a setting over** from before Dec 27 (Music videos in Across the room). It can go once ATLAS was opened on every device since then.

## For the engine

- **Dec 31, open:** at the first start of a day two questions for `explore` can come at the same time (Playlists asks for the mix's cover, Explore for its page). `daily::page` then makes two mixes, and one replaces the other a moment later. A lock from reading the kept mix until it is written would do. Asked of the app session.
- **The night of Dec 29,** `engine/` and `shared/`, each in a commit of its own: `7cac817` (Connect: a song on its way is waited for), `6b0f5e7` (Lyrics: `english_waits`), `6792b6c` and `83cc66e` (the Inbox: a playlist's songs as one bundle), `53c266e` (a test only). All of them are in `backup`, with the app session's own on top (switching devices, bundles while Atlas is silent), and that is in here since Dec 30. In `shared/` alone: `this_day` and `this_day_songs`, in the merge `528f495`.
- Dec 29: `f0240204` of `backup` is in here as a cherry-pick (the Inbox: a press does not wait for the page's own question). It goes with the Mac Canary after 13.
- Dec 29, the Inbox (`engine/` only, commit "Inbox: files go one after another"): `inbox::review` also says `busy` (a job of Doctor's has the folder); `waits` stays as it was. `have_doctor` does not hold the token while Doctor is at work. The pages of today's app still go by `waits` (`inbox.js`, the bins on a folder's page) and need `busy` there.
- Dec 29: `6881de5` and `d402268` (Connect: `says`, "bring", `House::brings` with a default that does nothing). `shared/` only: `a6164c0`, `9ab4c7b`.

- **Dec 28:** `correct.rs`, headphone correction (`a308596`, `1aa8f5e`), and its two commands in `shared/` (`8d0aecd`). Passed to the app session, which brings it to Windows.
- **Dec 28, Connect** (`abd3a44`): merged into `backup` by the app session, and out in Windows Canary 10 (their word).
- **Dec 28, a switch that keeps the place** (`45ff1b3`, `engine/` and `shared/`): `player_switch` takes `at`, `Player::switch_at`, and `other_goes_by_the_cube`, which only the Swift app asks for. Today's app and Windows never send `at`, so nothing changes there.
- **Dec 28, tests only:** `engine/tests/backup.rs` (`1871527`): one test counted a file twice on a Mac's disk, and a new one for accents written in two ways. `shared/examples/parts/backup.rs` (`225c4df`): the pretend server's part for a backup.

- `engine/tests/common/atlas.rs`: the pretend Atlas out of `tests/connect.rs`, unchanged, so that `shared/` can use it (Dec 28). Tests only.

**Downloads, commit `6bb818d`** (`engine/` and `shared/` only). Not for `main` before Joey's GO on update 72 or before Friday's release is out.

- `subsonic.rs`: `Server::small` fetches a song as Opus at 320, whole; one without its last page is refused.
- `media.rs`: a second folder for downloads, and `come_small`. As long as nobody calls it, every song is the file as it is: today's app plays as before. The whole file and the small one have names of their own, and a song goes the way it began until it is over.
- `downloads.rs`: the list and the fetching. Commands `downloads`, `download_add`, `download_remove`, `download_way`, which today's app does not ask for.
- Seven tests in `engine/tests/downloads.rs`, among them that neither file is ever served for the other. All 1003 pass on this Mac. Not run here: the Windows build and its trial.

**What a song's line says before it sounds, commit `c210d0b`** (`engine/` only). `Desk::comes_small`, `bar::signal_small`, and four lines in `playing.rs`. Where nobody chose a way, as in today's app, nothing changes. Goes with the downloads.

**An artist's best known songs, commit `bab5696`** (`engine/` only; the command `artist_top` is in `shared/`). `wishes::top` and one test. Today's app does not ask for it.

**Plays without a connection, commit `1e07322`** (`engine/` only; `shared/` switches it on). `Listens::keep_in`, `may_send`, `send_kept`, `Server::last_played`, `days::moment`, and four tests. Today's app never calls `keep_in`, so it does as before: a listen that can't be told is tried again while its song plays, and is lost after that.

**Update channels for the Mac's app in Swift, commit `912b6b6`** (`engine/` only). `Channel::Mac` and `MacCanary` with branches of their own, no pages allowed for those two and `index.html` still asked of the others, and `Updates::written_at`: an app put in place by hand that is newer than what is published stays. Today's app never calls that, and its channels are as they were. All 1012 pass. Not run here: the Windows build and its trial.

To know:

- `engine/src/moving.rs`: when songs are skipped while Atlas is slow to say which covers move, an older question may be the last to set `newest`. The cover on show is then refused and comes 20 seconds later. Rare, and the same in today's app. A number taken at the start of `of()` and `anew()` would solve it.
- Two small faults that today's app has too, repaired in this one: the heart on the mini player does not change during a music video, and closing the large window in full screen puts it away after 1.2 seconds even if it was asked back meanwhile (`windows_go`).

- **Since Dec 30 `app/src/main.rs` runs on `shared/`** (`Home::with_pages`), so a change in `shared/` changes Windows too. What only Windows has is there behind `cfg(target_os = "windows")`: exclusive mode and ATLAS's own AirPlay. A test (`shared/tests/same_commands.rs`) fails when a page asks for a name that neither answers, or both.

## Decided along the way

- For the whole screen the window loses its title for that time, as in today's app. SwiftUI's window then gives up the keyboard, so its class is told to keep it for the one window that has the whole screen. Checked in the built app, behind the wallpaper.
- The volume does not get the keyboard when the app opens, so the arrows scroll the page, as today.
- While Across the room fills the screen, the page under it keeps its size, so nothing is laid out anew and you come back to the same place.
- A press on the mini player does not bring ATLAS to the front. Closing the large window while it is open only puts that window out of sight, as today.
- The app is called ATLAS since Dec 27 ("ATLAS Swift" before), with the identifier `local.atlas.swift` and folders and keychain entry of its own. A trial build for tests has others again.
- Until it is switched on it reports no plays and refuses to change anything. A test holds it to that. It is on for the Mac, the iPhone and the iPad, and off for every trial.
- It is tried against a pretend server with made-up songs (`swift/pretend/songs.sh`, `shared/examples/pretend.rs`), and in the tests a device that makes no sound (`shared/src/silent.rs`).
- Behind other windows the colours stand still.
- "Bit-perfect" on the bar is white over the album's colours and cyan everywhere else. Joey's word, Dec 26.
- The line on the queue's playing card moves in steps with the time, and is not an animation that never ends. That saves battery.
- The words are drawn in the screen's own colours, ahead of time. Changing them at the last moment held the main thread for up to 42 ms at each line.

## Checks

| What | Result |
|---|---|
| Swift tests (`swift test` in `swift/AtlasKit`) | 312 pass, and the 26 that make pictures are run apart from them |
| `cargo test` in `shared/` | 19 of 19 |
| Engine's own tests on this Mac | all 1,100 pass; those that need a real Navidrome were not run |
| The mini player | its keys, both forms, the pin's setting, and closing and bringing back the large window are tested behind the wallpaper. Not tried: the pin with ATLAS really hidden, the Dock's icon, dragging it by hand, and a music video on it |
| Pictures of each screen that is in, beside today's | the same to within about a point. For covers that move only their place was compared: today's videos do not play in the test window. The same goes for music videos: only their still, their keys and their places could be compared. A made-up video of 150 MB takes about 220 MB of memory while it plays, and gives half of that back. What moving covers cost in power is not measured yet |
