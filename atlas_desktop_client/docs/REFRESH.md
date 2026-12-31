# The design refresh

Dec 29, 2026 · Joey: "I want to start moving into rounded corners as a design refresh. Can I get a separate branch going that is an
option to toggle? It acts as a new launch and will have the design refresh, but doesn't affect main/canary. It is built into Canary,
just not on by default. … I can send this branch off to Astra to do the design"

This is the brief for Astra. Claude Code built the switch and a first plain rounding, so that there is something to switch to. The
design is Astra's to make, and Joey's to choose.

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

The first plain rounding has three sizes: 6 px for keys, fields and rows, 10 px for covers, cards and menus, 16 px for large boxes. Not
done yet: the map of Orbits and its keys, Now playing's words and film, Across the room, the news screen, the tabs, an artist without a
photo, the small squares and marks.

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

## Seeing it

    python3 tools/show-refresh.py

Then open http://localhost:4173/ in a browser: ATLAS's real pages with made-up music, in the new look. http://localhost:4173/?old is today's look,
/mini.html the mini player. Load the page again after a change.

## Handing it in

1. Start from the branch `design-refresh`, not from `main`. Name yours `codex/refresh-<what>`.
2. `python3 tools/check-pages.py` has to find nothing.
3. Open the pull request **into `design-refresh`**, with pictures of the new look at 1280 by 800 of what changed. Leave it open.
4. Claude Code tries it on the NAS, and tells Joey. With Joey's yes it goes into Canary, still behind the switch.
