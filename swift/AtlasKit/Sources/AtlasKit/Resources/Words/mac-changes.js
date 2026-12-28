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
    "update": 1, "version": "0.1.0", "date": null, "name": "ATLAS updates itself",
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
