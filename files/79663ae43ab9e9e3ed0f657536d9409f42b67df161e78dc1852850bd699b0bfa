// The changelog: what each update brought, the newest first. Settings shows it at the top (settings.js).
//
// Every update goes out as one drop with an entry here (Joey, Dec 25, 2026: "GOING FORWARD, ALL UPDATES WILL BE PRESENTED
// LIKE A DROP, WITH A CHANGELOG IN SETTINGS."). tools/publish.py sends nothing whose newest entry is not for the next number.
//
// The list under these lines is plain JSON, so that tools/publish.py can read it. For each update:
//   "update"   its number, or the last of them for what went out in two goes
//   "version"  the version of ATLAS it is
//   "date"     null until the day it goes out, then "2026-12-25"
//   "name"     what it is about, in a few words
//   "new"      what is new, each in a line, or []
//   "better"   what works better than before, or is put right, each in a line, or []
//   "release"  only where it has a screen of its own (news.js): the number there
// tools/check-pages.py refuses an entry that is not whole.
const CHANGES = [
  {
    "update": 79, "version": "0.4.0", "date": null, "name": "A new volume knob, notifications and swipes",
    "new": [
      "The volume knob is new: spun metal, and round its foot a ring of light that fills as you turn it and gets stronger to the right, in the colour of the cover that plays. It has 21 notches. Pull it to the right or up, or turn the mouse wheel over it: one click is one notch.",
      "In the new look, swipe with two fingers on a trackpad, or one on a touch screen: to the right goes back, to the left forward. The pages slide over each other, and an album's cover flies to its place.",
      "Swipe a song to the right for Play next and Add to queue, to the left for Love. In the queue: Play next and Take out. A note says what was done, with an Undo.",
      "Notifications at the bottom left: when an album lands in your Inbox, a note says so, and its key plays it. Up to three stand there, with the update's and the Undo of a swipe, and they leave by themselves.",
      "The bell at the top right has what came in the last 30 days: albums, new releases, what waits to be imported, fixes and updates. Settings, Notifications chooses which of them pop up.",
      "Forward, beside Back in the new look. Alt with the right arrow, or Ctrl+], does it in both looks.",
      "Right-click the song on the player bar for its menu, the same as in the queue: Add to playlist, Go to the album or the artist, Song radio, Take out of the queue.",
      "The map's opening plays only the first time you open ATLAS after a restart. Settings, Orbits: every time, after a restart, or never.",
      "An artist's page has their best known songs, their newest release and the genre. Favorites has a list of every song you love.",
      "Settings, Orbits: the map over the whole window, without its frame and scales.",
      "Without a connection you can search your whole library, and every album and artist opens. What is on this computer comes first.",
      "An album's page has a pencil, beside the brush: its settings. Another cover from Apple Music or MusicBrainz, moving or still, seen on the page before you take it.",
      "The same place changes an album's title and what tells it from others of the same name (\"Blue Album\"), or imports it again as another release. Hearts, plays, playlists and your cover stay, and each of these can be undone for 14 days.",
      "The panel of a new version follows your music: the song that plays lights the update's number. Drag or press it to play with the bars.",
      "Playlists can have small covers: the key beside All playlists changes them, in folders too.",
      "In the Inbox, a song of a playlist can be imported alone: the plus in its row, or the right mouse button.",
      "On this day also shows the songs that are not in your library, in grey, each with a bookmark that puts it on your wishlist.",
      "Give each of your devices a name: the pencil beside it in Devices.",
      "Play there: a song, several, an album, a playlist or the Daily mix plays on another of your devices. What plays here plays on.",
      "An album's page shows every song of its release. The ones you do not have stand greyed in their place, each with a bookmark, and one key puts the whole album on your wishlist.",
      "Search understands 24/96, 24 bit, 96 kHz, 320 kbps, FLAC and hi-res, alone or with a name."
    ],
    "better": [
      "In the new look, the page you are on stays until the next one is there, and the light behind it turns into the next one's. Until now the window was black for a moment. It came over from the Mac, iPhone and iPad, and was not asked for by name.",
      "In the new look, the panel of a new version is new, by Astra, with two large keys.",
      "The heart stands right after Play, on the page of an album and of an artist.",
      "The Daily mix is the same on all your devices. Get a new one on one, and the others have it too.",
      "When the connection drops just as you change a playlist, ATLAS looks whether it was done, and you still get your Undo. A playlist shown from its saved copy says so.",
      "Undoing a move that stopped half way puts the right song back, also when it is in the playlist twice.",
      "Smart playlists with a date show the right number of songs while you edit them.",
      "Shut the queue beside the map, and the map goes evenly to its new place instead of jumping.",
      "The Daily mix and On this day are on Explore only. Playlists begins with your month.",
      "Next and any other song play at once, also while the song after this one does not come. After a break in the line the music goes on, and a song always plays to its end.",
      "Unplug your headset while the music is paused, and it stays paused. When an AirPlay speaker goes away the song waits, and the PC stays awake while it plays to one.",
      "ATLAS opens where you left it, on the same screen and as large as it was, also after an update. F5 and the browser's other keys no longer load it anew.",
      "Two quick presses on the x in a playlist take out one song, not two. Every move of a song, a playlist or a folder has an Undo in sight, and a song held at the edge scrolls the page.",
      "Songs that are missing from a playlist stay in it while Atlas is slow. Playlists and Favorites show what you changed on another device when you come back to them.",
      "Why something can't be played, added or changed is said where you see it. A setting that is off says why.",
      "Covers, covers that move and lyrics that did not come at first come by themselves a moment later. A cover that is not square is cut to its middle.",
      "Long lists go on by themselves as you scroll, and All albums, All songs and All artists stay as you left them.",
      "History grows while music plays, and reads \"this morning\", \"last december\" and \"10 to 2am\". A song that changes players part way counts as one play.",
      "Inbox: a folder with something new in it is no longer called nothing new, and what an import left says why. Fixes: a press is done at once, and what could not be done stays to be read.",
      "An album that lands in your library is on the map at once.",
      "Backup sees its drive as soon as it is plugged in, and the PC stays awake until it is done.",
      "Opened while Navidrome starts again, ATLAS shows what is saved.",
      "ATLAS no longer takes more and more memory when it is open for weeks. When Windows drops the page, it comes back while the music plays on.",
      "Now playing and the Settings stay open when you typed something into Search right before. A smart playlist you are making is still there after an update.",
      "In the new look the player bar has more room for the song, its artist and its album, and the last square boxes are round."
    ]
  },
  {
    "update": 78, "version": "0.4.0", "date": "2026-12-31", "name": "Covers for the Daily mix and On this day",
    "new": [
      "The Daily mix and On this day have covers of their own that move: ATLAS's dial, with the day's albums or the years on it. The pointer goes from one to the next, and its cover comes up in the middle.",
      "Both are playlists now. They stand first in Playlists, under Made for you, and on Explore.",
      "On this day has a page of its own, with every song you played on this date in other years. Play all of it, one year, or from any song on, or keep it as a playlist.",
      "While one of the two plays, the cover on the player bar and in the queue is a small dial that shows how far the list is."
    ],
    "better": [
      "In a small window with the queue open a song's name was cut to a letter or two. Now the artist stands under the name, and the time gives way to the small keys while you point at the song. In every list of songs: playlists, the daily mix, albums, the search and the rest.",
      "\"How are these two connected?\" and a person's page no longer run off the edge in a small window."
    ]
  },
  {
    "update": 77, "version": "0.4.0", "date": "2026-12-30", "name": "Backup, headphones and AirPlay",
    "new": [
      "Backup, in the Settings: choose a folder on this PC or on a drive, and ATLAS copies everything there. The music, your playlists, hearts and play history, and what Atlas keeps. Every copy is read again to check it, and the next backup copies only what is new.",
      "A backup only adds and updates. A song you delete from your library stays in the backup.",
      "A line in the Inbox when the last backup is a month old. It can be switched off.",
      "Headphone correction, in the Settings under Sound: for the AirPods Max and the DT 770 Pro X. It is off until you choose, each output has its own, and the player bar says Corrected while it is on. That is not bit-perfect.",
      "AirPlay: the speakers of the house stand in Devices, and under Plays through in the Settings. The song that plays goes on there from its place, without a gap, and back the same way. Each speaker keeps its own loudness. When ATLAS is opened anew it plays on this PC again.",
      "Get all on a playlist is one import: the songs that come for it stand in the Inbox as one card, and one press takes in every song that needs no look. Each song says which album it goes into.",
      "Songs in the History that are not in your library have a bookmark. It puts them on the wishlist, and takes them off again.",
      "Multi-select: drag over songs to pick them, on every page with songs. Ctrl and a click picks one more, Shift and a click all up to there, Ctrl+A all of them, and Escape lets go. A bar offers Play next, Add to queue, Add to a playlist and Take out of the playlist.",
      "Right-click a song for its menu: the same actions, and the way to its album, its artist and its radio.",
      "Songs taken out of a playlist or moved in it can be put back, with Undo or Ctrl+Z. Drag a picked song by its number to move all that are picked.",
      "Previous, Play and Next stand under ATLAS's picture in the taskbar."
    ],
    "better": [
      "Without a connection the Settings keep their tabs and their search.",
      "A play that Navidrome could not be told of is kept and told once there is a connection, also when ATLAS was closed in between.",
      "Add to a playlist shows each playlist's cover, and the one you last added to stands on top. A new name or cover counts as a change too.",
      "Playlists and the daily mix show each song's cover.",
      "In Canary only: a new look, with rounded corners, a player bar and tabs of its own, and covers that lead each page. The switch is in the Settings, under Canary, and is off until you turn it on.",
      "In the new look, hold a key of a group and slide: a piece of glass follows, and letting go opens what is under it. It works on the tabs at the top, the keys of the player, the tabs of the Inbox and the Settings, and the tools of Playlists. Let go beside the group and nothing happens.",
      "Next has a clearer icon: the play sign stands at the top of the list, and for Add to queue at its end, as before.",
      "A note at the bottom left says when a new version is ready. A press on it shows the new version and this one, and Update closes ATLAS and opens the new one.",
      "Devices keeps up: songs from albums with several discs never reached your other devices, and those stayed on the song before. Now the next song, a pause or a jump is there in under a second, also after this PC slept.",
      "Every device in Devices has a card like this PC's, with the cover, the song and where it is. A press on the card controls that device, and Play here brings its music.",
      "The Inbox: files can be thrown out of a folder one after another, also while Doctor looks it up again. One thing that takes long does not hold up what you press after it.",
      "The Inbox: when you have a download's album already, its name on the page of that download opens the album. Back returns to the download.",
      "The Inbox: a title written in signs, like \"D ☰ ☰ P $ P Λ C E\", is known as the song it is. A song your album has already is named on the page of the download, and nothing is offered to add. When it is not sure, it asks you whether it is the same song.",
      "Add to playlist is in the menu with the three dots on Now playing, and the dots stand left of the brush.",
      "English under foreign lyrics comes by itself when it is made while the song plays, and stays when Atlas does not answer once. It no longer says that a machine made it.",
      "Play here waits for a song that takes long to arrive, and begins where the other device is by then. It used to say that the song didn't start."
    ]
  },
  {
    "update": 76, "version": "0.4.0", "date": "2026-12-29", "name": "On this day",
    "new": [
      "What you played on today's date in other years, a row for each. Press one to hear that day again, in the order you played it."
    ],
    "better": [],
    "release": 2
  },
  {
    "update": 75, "version": "0.4.0", "date": "2026-12-28", "name": "Devices",
    "new": [
      "Devices, a new key on the player bar: see what ATLAS plays on your other devices, control it from here, and bring it here with Play here. Another device shows once its ATLAS has this too.",
      "The sound output of this PC can be chosen there as well."
    ],
    "better": [
      "Now playing has a menu with three dots: Go to the artist, Go to the album, and Song credits. Everywhere else the credits keep their key on the player bar."
    ]
  },
  {
    "update": 74, "version": "0.4.0", "date": "2026-12-28", "name": "A softer cover on Now playing",
    "new": [],
    "better": [
      "The large cover on Now playing has slightly round corners, also when it moves."
    ]
  },
  {
    "update": 73, "version": "0.4.0", "date": "2026-12-27", "name": "The Roadmap, brought up to date",
    "new": [],
    "better": [
      "The Roadmap in Settings says what is made now, what is next and what comes later. Each Friday idea has its day."
    ]
  },
  {
    "update": 72, "version": "0.4.0", "date": "2026-12-27", "name": "Song Radio",
    "new": [
      "Song Radio: the new key on every song, and a line in the queue's menu. The song plays and 25 like it follow, by genre, tempo and key. When it plays already, it plays on.",
      "A music video starts where its song is, and when you close it the song goes on where the video was. Atlas compares the sound of the two. When the video has another cut of the song, it starts at the beginning, as before.",
      "Across the room can play a song's music video as its picture, without the video's sound and in step with the song. You switch it on in Settings.",
      "A playlist, a folder or a song in a playlist goes along with the pointer as a small cover when you pick it up. Folders that are out of sight stand at the foot of the page meanwhile. Escape voids the move, and Ctrl+Z, or Command+Z on a Mac, takes back the last one."
    ],
    "better": [
      "A tab opens at once, as you left it. What is new is asked for behind it.",
      "The music is back without a gap when you close a music video.",
      "Settings is a cog now, and what a list shows has the two sliders in place of the word Show.",
      "Asking a page again no longer pushes it down. A thin light under the tabs runs until the answer is there."
    ]
  },
  {
    "update": 71, "version": "0.4.0", "date": "2026-12-27", "name": "Round corners",
    "new": [],
    "better": [
      "On Windows the icon has round corners, so it no longer stands on the taskbar as a hard black square."
    ]
  },
  {
    "update": 70, "version": "0.4.0", "date": "2026-12-26", "name": "A new icon",
    "new": [
      "ATLAS has an icon of its own: a ring of songs around a volume knob, which points to the one that is followed. It is drawn anew for the small sizes."
    ],
    "better": []
  },
  {
    "update": 69, "version": "0.4.0", "date": "2026-12-26", "name": "ATLAS for Windows",
    "new": [
      "ATLAS runs on Windows 11 too. It is the same app as on the Mac, and it updates itself in the same way.",
      "ATLAS starts as loud as you left it. Until now every start was at full volume."
    ],
    "better": [
      "A finished download stands in the Inbox right away. Until now it took about two minutes, and the Inbox said that nothing waits.",
      "Now playing asks less of the processor."
    ]
  },
  {
    "update": 68, "version": "0.4.0", "date": "2026-12-26", "name": "Find a song by what it means",
    "new": [
      "Search a word or a line in English, and songs in Japanese, Russian and other languages that mean it are found too. They stand under \"In other languages\", each with its line and the English."
    ],
    "better": [
      "A sound output you pick in Settings counts from the next song, also when songs follow each other without a gap.",
      "A new version that could not be unpacked is tried again every five minutes, and Settings says why it failed."
    ]
  },
  {
    "update": 67, "version": "0.4.0", "date": "2026-12-26", "name": "English under foreign lyrics",
    "new": [
      "What Japanese, Chinese, Russian, Swedish, Spanish and French lyrics mean, under each line. A translator on your NAS makes it, and nothing is sent out.",
      "It is marked \"By a machine\". A key above the lyrics and a switch in Settings turn it off."
    ],
    "better": []
  },
  {
    "update": 66, "version": "0.4.0", "date": "2026-12-26", "name": "Search by lyric, song repair, and new settings",
    "new": [
      "Find a song by a line you remember, in the search at the top. Our letters find Japanese, Chinese and Russian songs too.",
      "Repair one song from Fixes: get a clean copy, hear both, and put it in. The old one can come back for 14 days.",
      "New settings: this changelog, a search, and what every setting does. What happened has a tab of its own, the Log."
    ],
    "better": [
      "Songs with different sample rates mix into each other too. The second one is then converted, not bit-perfect.",
      "The map keeps moving when your pointer rests beside the songs, in full screen too.",
      "A moving cover that will not play is fetched again by itself, like Ultrasound's."
    ]
  },
  { "update": 65, "version": "0.3.0", "date": "2026-12-25", "name": "The map opens at once", "new": [], "better": ["The map opens from this Mac's own copy and asks for news behind it.", "Spotlight shows ATLAS only once."] },
  { "update": 63, "version": "0.3.0", "date": "2026-12-25", "name": "No grey bar on top", "new": ["The red, yellow and green buttons stand in ATLAS's own top row."], "better": [] },
  { "update": 61, "version": "0.3.0", "date": "2026-12-25", "name": "Zooming in on the map is lighter work", "new": [], "better": ["The map draws less while it zooms and pans."] },
  { "update": 60, "version": "0.3.0", "date": "2026-12-25", "name": "How the lyrics sound", "new": ["Japanese, Chinese, Russian and other lyrics in our letters, under each line."], "better": [] },
  { "update": 58, "version": "0.3.0", "date": "2026-12-25", "name": "The player's rules moved into the engine", "new": [], "better": ["The player works the same in every version of ATLAS to come."] },
  { "update": 56, "version": "0.3.0", "date": "2026-12-25", "name": "Large covers move at once", "new": [], "better": ["Large moving covers start sooner, and say why when they can't."] },
  { "update": 54, "version": "0.3.0", "date": "2026-12-25", "name": "Mixing you can rely on", "new": [], "better": ["The next song mixes in when it was lined up late, and after a jump to near the end."] },
  { "update": 52, "version": "0.3.0", "date": "2026-12-25", "name": "A pin on the mini player", "new": ["Pinned, the mini player stays when ATLAS is hidden."], "better": [] },
  { "update": 50, "version": "0.3.0", "date": "2026-12-25", "name": "Six tabs", "new": ["The Library on one page, and the Inbox with the Wishlist in it."], "better": [] },
  { "update": 48, "version": "0.3.0", "date": "2026-12-25", "name": "A new home page", "new": ["Every song in its album's colour inside a frame, with the cover's colours behind it, and an opening."], "better": [] },
  { "update": 47, "version": "0.3.0", "date": "2026-12-25", "name": "Mini player, smart playlists, and AirPods that mix", "new": ["A small player that floats over other windows.", "Playlists that fill themselves by rules, with an editor.", "Songs mix through AirPods and the web player too.", "Songs a playlist is missing are shown in their place."], "better": [] },
  { "update": 45, "version": "0.3.0", "date": "2026-12-25", "name": "You and this song", "new": ["When you first played a song, how often since, and what you play after it."], "better": [], "release": 1 },
  { "update": 43, "version": "0.3.0", "date": "2026-12-24", "name": "A calmer Now playing", "new": ["The artist's logo is a switch in Settings."], "better": ["Plain text, a smaller title, and notes that go by themselves."] },
  { "update": 42, "version": "0.3.0", "date": "2026-12-24", "name": "Fixes", "new": ["What is wrong with your albums, and what to do about it, beside the Inbox."], "better": [] },
  { "update": 40, "version": "0.3.0", "date": "2026-12-24", "name": "The Wishlist in tabs", "new": ["Coming out and Arrived have tabs of their own."], "better": ["Nothing lies under the scroll bar any more."] },
  { "update": 38, "version": "0.3.0", "date": "2026-12-24", "name": "New versions come in by themselves", "new": [], "better": ["Settings says when a new version is on its way."] },
  { "update": 36, "version": "0.3.0", "date": "2026-12-24", "name": "How are these two connected?", "new": ["The people and bands between any two artists, step by step."], "better": [] },
  { "update": 35, "version": "0.3.0", "date": "2026-12-24", "name": "Songs that mix into each other", "new": ["The end of a song and the start of the next are blended, on the beat where they can be."], "better": [] },
  { "update": 34, "version": "0.3.0", "date": "2026-12-24", "name": "One click plays, two open the album", "new": ["On the map, click a song to play it, twice for its album."], "better": [] },
  { "update": 33, "version": "0.3.0", "date": "2026-12-24", "name": "Music videos", "new": ["Watch a song's video, with your lossless sound under it."], "better": [] },
  { "update": 32, "version": "0.3.0", "date": "2026-12-23", "name": "Talk a vibe", "new": ["Say what you are in the mood for, and get a playlist."], "better": [] },
  { "update": 31, "version": "0.3.0", "date": "2026-12-23", "name": "A heart on every song", "new": ["Covers and hearts in the list of songs."], "better": [] },
  { "update": 30, "version": "0.3.0", "date": "2026-12-23", "name": "New music from inside the app", "new": ["Search Soulseek, follow downloads, and import from the Inbox."], "better": [] },
  { "update": 28, "version": "0.3.0", "date": "2026-12-23", "name": "Across the room", "new": ["The whole screen shows what plays when you leave ATLAS alone."], "better": [] },
  { "update": 27, "version": "0.3.0", "date": "2026-12-23", "name": "History", "new": ["Everything you listened to, with a calendar and a search."], "better": [] },
  { "update": 26, "version": "0.3.0", "date": "2026-12-23", "name": "Your Mac's own sound output", "new": ["ATLAS plays where the Mac's Sound menu says.", "Covers move everywhere."], "better": [] },
  { "update": 25, "version": "0.3.0", "date": "2026-12-23", "name": "Wishlist and new releases", "new": ["What you want, and what your artists bring out."], "better": [] },
  { "update": 24, "version": "0.3.0", "date": "2026-12-22", "name": "Who made this song", "new": ["Everyone on a song, and what else they are on."], "better": [] },
  { "update": 23, "version": "0.3.0", "date": "2026-12-22", "name": "Photos of your artists", "new": ["Photos in the list of artists, and a Lyrics key on the player."], "better": [] },
  { "update": 22, "version": "0.3.0", "date": "2026-12-22", "name": "Your months", "new": ["A playlist for each month, and covers at their best quality."], "better": [] },
  { "update": 21, "version": "0.3.0", "date": "2026-12-22", "name": "Covers that move", "new": ["Moving covers, lyrics word by word, and a new queue."], "better": ["Clearer switches."] },
  { "update": 17, "version": "0.3.0", "date": "2026-12-22", "name": "Icons for playlists and tabs", "new": ["An edit menu for playlists, and a clear view of Now playing."], "better": [] },
  { "update": 16, "version": "0.3.0", "date": "2026-12-22", "name": "Now playing, dressed", "new": ["The artist's lettering, with the album's colours flowing behind it."], "better": [] },
  { "update": 15, "version": "0.3.0", "date": "2026-12-22", "name": "Your own look for each artist", "new": ["Pick the font, logo and background of an artist's page."], "better": [] },
  { "update": 13, "version": "0.3.0", "date": "2026-12-22", "name": "Favorites and pinned playlists", "new": ["A Favorites tab, pinned playlists, and a Roadmap."], "better": [] },
  { "update": 11, "version": "0.3.0", "date": "2026-12-22", "name": "Albums in their cover's colours", "new": ["You stay signed in after an update."], "better": [] },
  { "update": 10, "version": "0.3.0", "date": "2026-12-22", "name": "Descriptions", "new": ["What an album or an artist is about.", "AudioMuse's playlists can be hidden."], "better": [] },
  { "update": 8, "version": "0.3.0", "date": "2026-12-22", "name": "Artists' pages", "new": ["Videos, photos and logos on each artist's page."], "better": [] },
  { "update": 4, "version": "0.3.0", "date": "2026-12-21", "name": "A softer map", "new": ["Daily mix on the map, and a queue that slides."], "better": ["Light behind the whole window."] },
  { "update": 2, "version": "0.3.0", "date": "2026-12-21", "name": "ATLAS updates itself", "new": ["New versions come from GitHub by themselves."], "better": [] }
];
