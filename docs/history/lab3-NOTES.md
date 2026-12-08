# lab3: the System home as one page, and a grey draft of every other page (Dec 7, 2026)

Joey looked at the three drafts (lab1, lab2) and said: "Do System. Show me drafts on reconstruction of the other
tabs as well". Nothing is swapped in yet: both parts are drafts he can look at on the NAS.

## The new home (`#lab`, `app/js/lab.js`)

One page, seven chapters, one canvas that stays behind all the dark ones (`.lab__sky`, sticky) while the chapters
scroll over it (`.lab__flow`). The bar bottom right says which chapter you are in.

1. Constellation. The word ATLAS made of the library's dots lets go into the sound map. The most played song this
   week is tagged; click any dot to follow that one instead.
2. System. The dots settle onto a band of orbits per decade, oldest in the middle.
3. Album. The followed song opens into its album: the cover grows out of the dot, the album's other songs fly to
   its track rows. It closes back into the dot before the next chapter.
4. Issues. The system tilts up and gains year orbits and a scale. Each album Doctor has a problem with is a dot
   ringed in amber; the first few fly to rows in a column where you can Fix, say It's fine, or ask for a clean copy.
   Clicking a ringed dot opens the same choices. With Doctor out of reach it says so.
5. Wanted. The wishlist is a dashed orbit outside the newest decade; the column has the covers still to get and
   the add field (the same `A.quickAdd` the current home uses).
6. People. The most credited people, each with a small drawing of their part of the system (a square per album on
   its decade's ring). Pointing at one lights their songs in the big system.
7. Listening. Every drawn song drops onto the day it was last played in the year's calendar, in its genre's
   colour; the calendar's grey levels fade in over them; then the page turns white as a disc growing out of the
   followed song's day. Under it, on the white page: pick a day or a week (click, the Day/Week and Earlier/Later
   buttons, or the arrow keys on the calendar) and see the listens, songs with times, artists, genre shares in the
   genres' colours, and a bar per hour or per day.

Things that were decided on the way:

- The white turn is one layer with `mix-blend-mode: difference` clipped to a growing circle (`.lab__turn`), not a
  fade. A fade from black to white goes through mid-grey, where the calendar disappears. The two greys were
  already near inverses of each other, so the inverted black page and the real white page match; when the disc
  covers the screen the section switches to its real white colours (an inverted genre colour is the wrong colour;
  lab4 also hides the followed song's colour chip while the disc is passing over it).
- The sticky layers are pulled over each other with `margin-top: -100svh` on the later one, never
  `margin-bottom` on the earlier one: a sticky box is kept inside its parent by its margin box, and a negative
  bottom margin lets it hang out below the page's dark part.
- Behind a column the songs dim a little (`veil`) and the rings do not; once the system is in order even unplayed
  songs are drawn clearly, because with a real library most songs have no plays and the system went almost black.
- The calendar ends on the newest listen (`latest()`), not on the library's build time.
- Songs are drawn as squares, so a song landing on a day is already the shape of the day.

## The grey draft of the other pages

A skin, not a rebuild: `html[data-skin='mono']`, switched by the small "New design On/Off" button bottom right
(`A.setSkin` in core.js, kept in the browser's storage; index.html reads it before anything is drawn). With it on:

- the five page colours become the two greys (the dark pages black, the working pages paper white);
- corners are square, shadows and glass are gone, labels, buttons and data are Plex Mono in capitals, names of
  things are Agency FB in capitals;
- only music keeps colour: genre dots, covers, the genre bars in Stats. People's initials and photos are grey;
- every page starts with the wordmark and its own name beside the menu button, over a hairline with one register
  mark, as the new home does (`.mhead`, `.mrule`); the sky bar of the old page colours is hidden;
- Home is the new home, and its footer link "The current home" switches the skin off again.

The skin's rules are all prefixed `:is([data-skin='mono'], [data-page='lab'])`, so the new home wears them too
(its wishlist field, the pop-up on a ringed dot, toasts) and nothing changes for a browser that never switched.
The one blunt rule is `border-radius: 0 !important` on everything but faces, spinners and genre dots. That is fine
for a draft; when the look is approved the rounded corners should be taken out of each component instead.

## How it was looked at

Screenshots with the sample library and, through the read-only pass-through, with the real one (Doctor's state
included, so the issue rows were real): every chapter of the new home at 1440x900 and 390x844, and every page with
the skin on (Library, an album, People, a person, Connections, Wishlist, Doctor, Doctor's list, an album in Doctor,
Stats, Inbox, Playlists, the menu, search), plus Library with it off to see nothing moved.

Headless Chrome traps met again: the window is 87px shorter until the picture is taken, so a scrolled page lands
short and Lenis's idea of the page height is stale (tell it with `lenis.resize()` first); gsap fades do not finish
under virtual time, so a page reached by changing the address mid-run is caught half faded (load the address
directly instead).

## Not checked

- On a real phone or with a real pointer: dragging the system, the feel of the scroll, hover on people.
- The Explore and Connections canvases with the skin (headless Chrome wipes them at capture); their colours come
  from the genres, so they should be unchanged.
- Inbox, Stats and Playlists were only looked at with the sample library.

## If he says yes

- Home: make `lab` the home page for everyone, drop `home.js`'s sections and `sky.js`'s planet that it replaces,
  and take "Draft / The new home" off the wordmark.
- Other pages: turn the skin into the real styles component by component (remove the blanket radius rule, the old
  five page colours, the sky bar and `HOURS`), then look at each page's structure in the new language (Stats could
  share the day and week detail built here; Doctor's overview could share the issue rows).
