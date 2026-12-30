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
//   "better"   what works better than before, or is put right, each in a line, or []
// The app has a copy in AtlasKit/Sources/AtlasKit/Resources/Words/mac-changes.js. A test says so when the two are not the same.
const CHANGES = [
  {
    "update": 2, "version": "0.2.0", "date": null, "name": "Backup, headphones and AirPlay",
    "new": [
      "Backup, in Settings: a copy of your music, playlists, hearts, play history and what Atlas keeps, in a folder or on a drive you choose. Every copy is checked, and nothing in the backup is ever deleted. A line in the Inbox reminds you once a month.",
      "Headphone correction, in Settings under Sound: evens out the sound for the AirPods Max or the DT 770 Pro X. It is off until you choose it, for each output on its own. While it is on the player bar says Corrected, because it is not bit-perfect.",
      "AirPlay, in Devices: send only ATLAS to a HomePod or another speaker, and leave the other sounds on this Mac.",
      "When an update is ready, a note at the bottom left says so. Press it for the new version and the current one, and Update, which closes ATLAS and opens it again.",
      "The iPhone and iPad say when there is a newer ATLAS, with the same note. A Mac with Xcode can also install it on them over Wi-Fi: that is off until you switch it on, in Settings under Updates.",
      "ATLAS Canary has a switch for the new look, in Settings under Canary: rounded corners, the start of a design refresh. It is off until you switch it on.",
      "Play Next has a new sign: the play arrow stands at the top of the list, and Play Last keeps it at the foot.",
      "iPad: pull Now playing down from anywhere, the words too, and swipe in from the left edge to go back, from Now playing as well.",
      "iPhone: the queue pulls Now playing down once it is at its top, and a swipe from the left edge is not taken by a song's row any more.",
      "A music video opened again goes on where you left it, also when it is another cut than the song.",
      "On this day, on Explore under the daily mix: what you played on today's date in other years, a row for each. Press one to hear that day again, in the order you played it.",
      "Get all on a playlist: its songs stand on one card in the Inbox, with one Import for all that are ready. The card says how many are here, on their way, in need of a look and not found. It shows once Atlas and Doctor on the NAS have their half."
    ],
    "better": [
      "Devices shows a new song on your other devices at once. Until now a song from an album with several discs was never told, and the others stayed at the song before.",
      "Devices goes on by itself after this Mac slept or changed networks.",
      "AirPlay: opening the list of speakers changes nothing. The song goes over once you pick one, without a gap, and keeps its place and its volume. A paused song stays paused where it is.",
      "Another sound output, picked in Devices or in the Settings, takes the song that plays at once and from its place. Until now only the next song went there.",
      "Each device in Devices has the whole card, as This Mac has: the cover, the song, how far it is, and Play here.",
      "Inbox: you can throw out one file after another, or the whole folder, while Doctor looks the folder up again. Until now the first one held up all the others.",
      "Inbox: one thing that takes long does not hold up what you press after it.",
      "Update the iPhone and iPad: one that has the new ATLAS does not get it a second time, and one that is locked is tried again after ten minutes.",
      "Add to playlist shows the cover of each playlist, and the one you added to last stands at the top.",
      "Add to playlist is in the menu with the three dots on Now playing.",
      "Play here waits for a song that takes long to arrive. Until now it said that the song didn't start. The other device plays on until the sound is here.",
      "Play here, paused before the song is there and played later: the other device pauses then, so that never both play.",
      "The name of the device that plays stays inside the screen on the iPhone and iPad.",
      "Lyrics: the English under a foreign line stays when Atlas does not answer once."
    ]
  },
  {
    "update": 1, "version": "0.1.0", "date": "2026-12-28", "name": "ATLAS updates itself",
    "new": [
      "ATLAS on the Mac fetches its own updates. A new version takes the place of the old one when you close ATLAS, or when you press Restart now at the top of Settings. It never closes by itself.",
      "Every new version is checked before it goes in. One that does not work gives way to the one before it.",
      "A song you play without a connection is counted once there is one again, with the time you played it.",
      "Devices, a new key on the player bar: see what ATLAS plays on your other devices, control it from here, and bring it here with Play here. Another device shows once its ATLAS has this too. The sound output of this Mac is chosen there as well."
    ],
    "better": [
      "Check for Updates in the ATLAS menu looks at once.",
      "The Roadmap in Settings says what is made now, what is next and what comes later. Each Friday idea has its day.",
      "The album cover in Now playing has slightly round corners.",
      "Who made a song is in the menu with the three dots on Now playing, as Song credits. Everywhere else its key stays on the player bar."
    ]
  }
];
