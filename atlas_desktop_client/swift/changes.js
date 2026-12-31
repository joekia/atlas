// The Mac app's changelog: what each of its own updates brought, the newest first. Settings shows it at the top, above what came
// before the Mac's app updated itself (app/ui/changes.js, which is Windows' from then on).
//
// No update goes out without its entry here (Joey, Dec 25, 2026). tools/publish-mac.py on the NAS reads it from the commit an app was
// built from. The list under these lines is plain JSON. For each update:
//   "update"   the number ATLAS gets with a GO: one more than the last that went out, and the same through every Canary until then
//   "version"  the version of both apps (MARKETING_VERSION in ATLAS.xcodeproj)
//   "date"     null until it is out, then "2027-01-02". It is written in with the next entry. Until then the app shows the day it was published
//   "name"     what it is about, in a few words
//   "new"      what is new, each in a line, or []
//              A line for one kind of device begins with it: "Mac: ", "iPhone: ", "iPad: " or "iPhone and iPad: ". That one shows
//              the line without it, the Mac shows those of the others with it, and an iPhone and an iPad leave them out
//   "better"   what works better than before, or is put right, each in a line, or []
// The app has a copy in AtlasKit/Sources/AtlasKit/Resources/Words/mac-changes.js. A test says so when the two are not the same.
const CHANGES = [
  {
    "update": 2, "version": "0.2.0", "date": null, "name": "Backup, headphones and AirPlay",
    "new": [
      "Mac: Backup, in Settings: a copy of your music, playlists, hearts, play history and what Atlas keeps, in a folder or on a drive you choose. Every copy is checked, and nothing in the backup is ever deleted. A line in the Inbox reminds you once a month.",
      "Mac: Headphone correction, in Settings under Sound: evens out the sound for the AirPods Max or the DT 770 Pro X. It is off until you choose it, for each output on its own. While it is on the player bar says Corrected, because it is not bit-perfect.",
      "Mac: AirPlay, in Devices: send only ATLAS to a HomePod or another speaker, and leave the other sounds on this Mac.",
      "Mac: When an update is ready, a note at the bottom left says so. Press it for the new version and the current one, and Update, which closes ATLAS and opens it again.",
      "The iPhone and iPad say when there is a newer ATLAS, with a note at the foot. A Mac with Xcode can also install it on them over Wi-Fi: that is off until you switch it on, in Settings under Updates.",
      "ATLAS Canary has a switch for the new look, in Settings under Canary: the tabs, the player bar, the covers and every page in the new design. It is off until you switch it on.",
      "Daily mix and On this day have covers that move: ATLAS's own dial, with the day's albums or the years around it. They stand first in Playlists, under Made for you, and on Explore. While one of them plays, a small dial in the player shows how far you are.",
      "On this day has a page of its own, with every year and its songs. Play all of them, or keep them as a playlist.",
      "Multi-select: pick several songs in any list and do one thing with all of them: Play next, Add to queue, Add to a playlist, or take them out of the playlist. Taken out by mistake? Undo puts them back where they were.",
      "Mac: Pull over songs to pick them. Command and a click adds one, Shift and a click picks all up to there, Command A picks the whole list, Delete takes them out of the playlist, and Escape lets go.",
      "Right-click a song in any list for all you can do with it, on the Mac and on an iPad with a mouse. The queue's menu opens at the pointer too.",
      "Mac: Right-click ATLAS in the Dock for the song that plays, Previous, Pause and Next.",
      "iPhone and iPad: Hold a song to pick it, then tap others or pull over them.",
      "In a playlist, pull a song by its number to move it. When several are picked, they all move together.",
      "Each song in a playlist and in the Daily mix has its album cover next to it.",
      "iPhone and iPad: What is on this device is a list of its own. Settings says how many songs there are and how large they are, and Show all opens them, by artist, album and playlist.",
      "On this day and History: a song that is not in your library has the bookmark that puts it on your wishlist.",
      "Get all: each song on the card says which album it goes into.",
      "Play Next has a new sign: the play arrow stands at the top of the list, and Play Last keeps it at the foot.",
      "iPad: Pull Now playing down from anywhere, the words too, and swipe in from the left edge to go back, from Now playing as well.",
      "iPhone: The queue pulls Now playing down once it is at its top, and a swipe from the left edge is not taken by a song's row any more.",
      "A music video opened again goes on where you left it, also when it is another cut than the song.",
      "In the new look, slide along the keys that stand together: a drop of glass goes with your finger or the mouse, and where you let go is pressed. Let go beside them and nothing is. It works on the tabs, on the keys of the player, on the tabs of the Inbox, Settings and Playlists, on the tools of Playlists, and on a setting with several keys.",
      "The Inbox: a title written in signs, like \"D ☰ ☰ P $ P Λ C E\", is known as the song it is. A song your album has already is named on the page of the download, and nothing is offered to add. When it is not sure, it asks you whether it is the same song.",
      "On this day, on Explore under the daily mix: what you played on today's date in other years, a row for each. Press one to hear that day again, in the order you played it.",
      "Get all on a playlist: its songs stand on one card in the Inbox, with one Import for all that are ready. The card says how many are here, on their way, in need of a look and not found. Its cover opens the playlist."
    ],
    "better": [
      "The colors behind the Daily mix, Favorites and the days in History no longer zoom in. They fade in where they are, also while a page is loading.",
      "Mac and iPad: song names have room in a narrow window with the queue open. The artist stands under the name there.",
      "The keys on a person's page no longer run off its edge in a small window or on an iPhone.",
      "The new look: no more square grounds and lines behind round corners, one grey beside Orbits, and the last line of a side panel fades instead of being cut.",
      "Mac: AirPlay stays on the speaker when you go to another page, or close Devices and open it again. Until now the sound came back to this Mac.",
      "Mac: While AirPlay plays, Settings says to which speaker, and an output picked there brings the sound back.",
      "Explore, the Library, Favorites and Playlists open at once, as they were the last time, and what is new comes a moment later.",
      "iPhone and iPad: The heading at the top of a page is not cut off any more while you scroll.",
      "The key for what a list shows is round and has no box, as on Windows.",
      "iPhone: Under a song stands its format with the sample rate too, next to the bitrate. The key for what a list shows switches it off.",
      "The three dots on Now playing are at the left of the brush.",
      "Lyrics: the words By a machine are gone.",
      "When Play here does not work, the player bar says why, also with Devices shut.",
      "Covers move on the cards of your other devices too.",
      "Mac: ATLAS looks for a new version when it comes to the front, and each minute while it is there.",
      "Mac: The GitHub key can be removed, in Settings under Updates.",
      "iPad: Cmd and the comma open Settings on a keyboard.",
      "This list has what came to the Mac, the iPhone and the iPad, and not what came to Windows alone.",
      "Devices shows a new song on your other devices at once. Until now a song from an album with several discs was never told, and the others stayed at the song before.",
      "Mac: Devices goes on by itself after this Mac slept or changed networks.",
      "Mac: AirPlay: opening the list of speakers changes nothing. The song goes over once you pick one, without a gap, and keeps its place and its volume. A paused song stays paused where it is.",
      "Mac: Another sound output, picked in Devices or in the Settings, takes the song that plays at once and from its place. Until now only the next song went there.",
      "Each device in Devices has the whole card, as This Mac has: the cover, the song, how far it is, and Play here.",
      "Inbox: when you have the album of a download already, press its name to open it. Back returns to the download.",
      "Inbox: you can throw out one file after another, or the whole folder, while Doctor looks the folder up again. Until now the first one held up all the others.",
      "Inbox: one thing that takes long does not hold up what you press after it.",
      "Mac: Update the iPhone and iPad: one that has the new ATLAS does not get it a second time, and one that is locked is tried again after ten minutes.",
      "Add to playlist shows the cover of each playlist, and the one you added to last stands at the top.",
      "Add to playlist is in the menu with the three dots on Now playing.",
      "Play here waits for a song that takes long to arrive. Until now it said that the song didn't start. The other device plays on until the sound is here.",
      "Play here, paused before the song is there and played later: the other device pauses then, so that never both play.",
      "iPhone and iPad: The name of the device that plays stays inside the screen.",
      "Lyrics: the English under a foreign line stays when Atlas does not answer once."
    ]
  },
  {
    "update": 1, "version": "0.1.0", "date": "2026-12-28", "name": "ATLAS updates itself",
    "new": [
      "Mac: ATLAS on the Mac fetches its own updates. A new version takes the place of the old one when you close ATLAS, or when you press Restart now at the top of Settings. It never closes by itself.",
      "Mac: Every new version is checked before it goes in. One that does not work gives way to the one before it.",
      "A song you play without a connection is counted once there is one again, with the time you played it.",
      "Devices, a new key on the player bar: see what ATLAS plays on your other devices, control it from here, and bring it here with Play here. Another device shows once its ATLAS has this too. The sound output of this Mac is chosen there as well."
    ],
    "better": [
      "Mac: Check for Updates in the ATLAS menu looks at once.",
      "The Roadmap in Settings says what is made now, what is next and what comes later. Each Friday idea has its day.",
      "The album cover in Now playing has slightly round corners.",
      "Who made a song is in the menu with the three dots on Now playing, as Song credits. Everywhere else its key stays on the player bar."
    ]
  }
];
