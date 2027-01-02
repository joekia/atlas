# The design refresh

Dec 29, 2026 · Joey: "I want to start moving into rounded corners as a design refresh. Can I get a separate branch going that is an
option to toggle? It acts as a new launch and will have the design refresh, but doesn't affect main/canary. It is built into Canary,
just not on by default. … I can send this branch off to Astra to do the design"

This is the brief for Astra. Claude Code built the switch and a first plain rounding, so that there was something to switch to. The
design is Astra's to make, and Joey's to choose. Astra's first pull request (PR 5) is in ATLAS Canary on Windows and the Mac, and on the
iPhone and iPad, with four small things put right.

## How it works

- ATLAS Canary has a switch in its Settings: Canary, "The new look". It is off until Joey turns it on. ATLAS itself has no switch.
- On, the page opens anew, as when ATLAS is started, and loads `app/ui/refresh/look.css` after every other stylesheet. `<html>` has the
  class `is-refresh`. The song plays on.
- Off, nothing in `app/ui/refresh/` is loaded. That is what keeps today's look as it is, so the new look stays in that folder.

## What to change

**Only what is in `app/ui/refresh/`:** `look.css`, and pictures or fonts beside it. One stylesheet, no `@import`.

Leave everything else as it is: the other stylesheets, the pages, the scripts, the Rust side, and `swift/`. When something can't be done
without another class or another element in a page, write it in the pull request: Claude Code adds it, for both looks.

The Mac, the iPhone and the iPad are made in Swift and get the same look by hand, from the numbers here. So keep the measures in names at the top of
`look.css` (`--round-s`, `--round-m`, `--round-l`, and more as they are needed), and use those.

## What to know about the look

- **Rounded corners take the place of the square ones.** `CLAUDE.md` and `design/README.md` say square corners. For the refresh Joey's
  words above go before that. The rest of them stands: the fonts, colour from the album art and the three state colours only, thin square-ended icons at 1.5 px,
  4 px spacing.
- It has to be an original design. No code, layout or artwork of another player.
- Joey wants it lean ("too much bloat"), with keys that are easy to see, short words, nothing that cuts off abruptly, covers as sharp as they are, and
  search at the top right, never in the middle.
- Where round things stand in round things, the inner radius is the outer one less the room between them.
- The window goes from 900 by 600 to a 4K monitor.

- **What is round is round all the way.** Joey, Dec 30: "Two different greys are overlapping?", "the borders are not respective of the new
  rounded ones", "These borders are also still being drawn". So no square ground or line behind a round box, in it, or round it. Every picture
  that Claude Code takes of the new look is searched for these (`tools/pages/round.js`).

## Where it stands (Dec 31, 2026)

**Designed:** the tabs and the search at the top, the player bar, Library, Playlists, Favorites, the Inbox, the Settings, the queue, the lyrics beside
the page, how an album's and an artist's page come in, and the glass that slides across a group of keys.

**Only rounded so far, and free to design:** Orbits with its map and keys, Explore (the daily mix, Talk a vibe, On this day), Now playing over the whole
window, Across the room, the History, what stands under an artist's name, a person's page, "How are these two connected?", the smart playlists'
rules, the Roadmap, the What's new screen, the panels for Credits, Devices and You, and the mini player. Keys with brackets round their words, as
[ NEWEST FIRST ], are the old look.

**New since PR 5, with a plain rounding only:**

| What | Where to see it | Its names |
| --- | --- | --- |
| Picked songs, and the bar with what can be done with them | a playlist: pull over some songs beside their numbers | `.track.is-picked` with the check in its `::before`, `.several-bar`, `.several-said`, `.several-key`, `.several-off` |
| The menu of a song | a right click on a song. The pencil of a playlist and the dots on Now playing open the same box | `.edit-menu`, `.edit-row` |
| Covers in playlists and the daily mix, behind the number | any playlist | `.track.has-cover.has-number` |
| Songs of a playlist that are not in the library yet | they are greyed between the others | `.absent`, `.absent-how` |
| Songs of an album's release that are not in the library | an album of which you have only some songs | the same inside `.album-songs`, with `.absent-name`, `.absent-time` and `.absent-mark`; `.whole-told` and `.whole-key` under the keys, `.absent-rest` ("Show all"), `.whole-none` at the foot. `.album-songs.has-absent .track` has one column more |
| The covers of the Daily mix and On this day, a dial that moves (`docs/DIAL.md`) | on Explore, and at the head of their own pages. Small while one of them plays: on the player bar and in the queue | `.made`, `.dial-cover` and what begins with `dial-` in `dial.css`; small: `.is-dial`, `.dial-small` |
| The notes at the bottom left (`docs/NOTICES.md`) | swipe a song for a short one; the others come with an update, or when an album arrives | `.note`, `.note.is-short`, `.note-lead`, `.note-left` (the line that runs out), `.note.is-tinted` |
| The list behind the bell | the bell at the top right | `.hub`, `.hub-row`, `#go-notices.has-news` for its mark |
| The panel of a new version | See it, on its note | `.ask-update`, and the names that begin with `--update-`; the art on its top, `.release-art`, is drawn by a script |

What holds for these:

- A picked row has to be told from one that is pointed at and from the one that plays. Picked rows that follow one another are one piece, round at
  its ends only.
- The bar stands at the foot of the page, over the list and above a note that stays. Where it is narrow (680 px) it shows its signs without words.
- **The dial's drawing is Joey's pick and the same on every device,** so leave its shapes, its frame and its letters. What it stands in is free. Its pictures stay
  round whatever covers get, and only `transform` and `opacity` may move on it: Joey wants nothing there that can stutter.
- **The volume knob is Joey's pick too** (`docs/VOLUME.md`): "something that looks like it's been carried over the versions but stays as the stable unique feature of
  the app". It is the same in both looks and on every device. Leave it, its light and its size as they are, and its words under it.
- **A list of songs has two layouts.** Up to 780 px of list, as beside the queue in a small window, the artist stands under the name, and the time gives its
  place to the small keys while the row is pointed at. From 620 px down the format goes. The rules are `@container songs` in `app.css`.
  Look at both, and leave `grid-template-columns` of `.track` to them: in columns there was no room left for a song's name.

## Sliding across a group of keys

Joey, Dec 30, 2026: "Similar to Apple's Liquid Glass design, add an ability to drag across the new unified UI buttons." `app/ui/slide.js` does it,
in the new look only, for the groups at its top: the six tabs, the keys of the player, the tabs of the Inbox, of Playlists and of the
Settings, a setting with several keys, and the tools of Playlists. The Swift apps do the same, by the same rules:

- Hold a key and slide, with the mouse or a finger. After 5 px sideways, or 220 ms held, a piece of glass goes with the pointer. The nearest key
  has the light and grows by up to 14%, and the group's own light is away meanwhile.
- Letting go presses the key under it, once. The key it began on is not pressed as well.
- Nothing is pressed when it is let go more than 24 px beside the group, on a key that can do nothing now, on the one that is on already, or
  after Escape.
- A plain click or tap is what it was. A finger that goes up or down scrolls the page.
- With less movement the glass steps from key to key, and nothing grows or bends.

How the glass looks is at the end of `look.css`. A new group goes in `SLIDE_GROUPS`, with its own light named beside the others there.
The checks are `tools/pages/slide-steps.js`.

## Swipes

Astra's pull request 6 (Dec 31, 2026), brought in with `app/ui/swipe.js`: a page goes back and forward by a swipe, and a song has its keys beside
it. How it behaves is in `docs/SWIPES.md`, for all four versions. Four things are not as in the pull request:

- The pages slide with the browser's own view transitions, and not as copies of the pages: a copy of a long list takes too long to make. So
  `.sw-deck`, `.sw-flight` and the rules around them are gone, and `.is-turning` with the `::view-transition` rules is there in their place. The way,
  the times and the curve are Astra's.
- Love is a darker red (`--sw-loves`). The bright one is for what is wrong.
- Pulled further than both keys, Play next takes the place of Add to queue, so that it is seen what letting go does.
- A row under 480 px has its keys as signs, 56 px each (`--sw-short`), in the queue too.

The checks are `tools/pages/swipe-steps.js`.

## The panel of a new version

Astra's pull request 7 (Jan 1, 2027), on every device. The numbers are at the top of `look.css`, under the names that begin with `--update-`.

- 448 wide with round corners of 24, and on a narrower screen as wide as there is room. On top a field of 23 % of the window's height, at least 132 and at most 184,
  with the release's own art, as below. Until there was one the wave stood there (`contours.svg`: 48 lines of round dots), with the moving strokes over it.
- Under it, from the left: the logo at 52 with the name at 36 beside it, the two versions with the new one bright and the other faint, the sentence, and two keys of
  one size, 44 high with corners of 12 and no brackets. Update is light with dark words. A key alone takes the whole width.
- The note that it came from is away while it is open. It opens from 97 % of its size in 240 ms, and not when movement is reduced.
- **One thing is not as in the pull request:** the panel cannot be scrolled. On Windows a bar to scroll by came up beside the strokes while they were held. The smallest
  window has room for all of it.

**The art** (Joey, Jan 2, 2027: "Waveform, you can make it more faint, and you can follow the music", then "Yes, build it"). It is `app/ui/release-art.js`, in both looks;
its numbers are at the top of that file, and the same hold for the Mac, the iPhone and the iPad.

- The bars are the song that plays, with the player bar's own waveform: the middle is now, to its left is what was heard, to its right what comes. One bar is 0.2 seconds.
  Paused it stands. With nothing playing, and where a song has not arrived, it is a plain line.
- The number of the release is a ghost that the song lights where its bars reach, orange in Canary and white in ATLAS.
- A finger or the mouse swells the bars near it, and a press is a beat that runs outward. Neither changes the song or presses a key.
- With less movement it is one picture that stands. Nothing is drawn while nothing moves, the window is hidden or the panel is shut.
- Nothing lies behind it: the moving strokes crossed the bars and hid the number. Today's look has them under the art, behind the words. In the new look
  they were in the field only, so they are gone there, and the rule for them beside `.has-release-art` has nothing to do.

The checks are in `tools/pages/refresh-steps.js` and `tools/pages/art-steps.js`.

## From one page to the next

Jan 1, 2027. First in the Mac's, the iPhone's and the iPad's new look, after a recording of Joey's from the iPhone, and then on Windows for
parity ("Everything should have parity. Full stop."). The same rules everywhere:

- The page that is seen stays until the next one has its answer, for a second at the most. After that the next one says itself what it waits
  for. In today's look the page is cleared at the press.
- What is drawn belongs to the page that is seen: its heading line, the map's frame, the cover that moves. What is pressed goes by the page that was asked
  for: its tab has the light at once, and Back leads back to the page that is still there, without a slide.
- From the Settings nothing stays, and to the map neither.
- What is pressed on the page that is still seen belongs to that page. Back from there leads to it, also when it was a search or an order that Back would
  have passed over; its own tab leaves it there; another order of it takes its place. More that is typed takes the place of the search that is asked
  for, and not of the one that is seen. When it is deleted, only it goes, and not the page that was asked for.
- A menu of the player bar or the queue stays open when the next page comes. The next page begins at its top, also when Now playing was opened meanwhile.
- The light behind a page turns into the next one's in `--detail-time`. A page without covers to read does not keep the light of another.
- So nothing of a page that comes in may begin out of sight: `--arrives-from` is .45 for the shelves, as in `detail-reveal`. Keep that in whatever comes in
  on a page.

It is `stays` in `app/ui/library.js` and `lightGoesOn` in `app/ui/artist.js`; the checks are `tools/pages/stay-steps.js`.

## Small things put right

Jan 1, 2027, after the whole new look was gone through at 1280 by 800 and 900 by 600. In `look.css`, each beside the lines it belongs to:

- **The player bar:** the song has 30 % of it at every width, where it had 27, 26 and 23 %. Where there is little room the waveform gives way first: it is at
  least 104 wide in a window of 1200 and more, 64 in one of 1100 and less, and between the two in between. Then the album is cut short, and the artist last.
- **Boxes that were still square:** the list for how an artist's page looks, a backup that is due, and the picture of a vibe or a smart playlist have 10; what to
  pick from in a rule, Watch on the cover, what a video says and the note on the map 6; "Loading" on a video 16; what a copy on Soulseek is worth 8; a folder that
  needs a look 24, as the cards of the Inbox.
- **Pictures that were still square:** an artist's videos have 10, as their covers, and so has the frame of the cover that is picked for their page.
- **What is lit under the pointer:** a name in a menu has 8 and stands 4 in from the edge of its list, a letter over the artists and a year of On this day have 6.
  The line over a year stays straight, as under a song.
- **The keys on a video are circles again,** as in today's look: on a picture they are no part of a group of keys.
- **The small keys with a sign have 6,** as the keys with words. They had 3, which looked square beside them.

`tools/pages/round.js` finds a box with a line round it that was left square. The checks are in `refresh-details`, in `tools/pages/refresh-steps.js`.

## Seeing it

    python3 tools/show-refresh.py

Then open http://localhost:4173/ in a browser: ATLAS's real pages with made-up music, in the new look. http://localhost:4173/?old is today's look,
/mini.html the mini player. Load the page again after a change.

## Handing it in

1. Start from the branch `design-refresh`, not from `main`. Name yours `codex/refresh-<what>`.
2. `python3 tools/check-pages.py` has to find nothing.
3. Open the pull request **into `design-refresh`**, with pictures of the new look at 1280 by 800 of what changed, and at 960 by 700 with the queue open.
   The pictures go in the pull request's text, not into `app/ui/`: what is in there goes out with the app. Leave it open.
4. Claude Code tries it on the NAS, and tells Joey. With Joey's yes it goes into Canary, still behind the switch.
