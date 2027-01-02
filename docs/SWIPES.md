# Swipes

Dec 31, 2026 · Joey: "And you build astra's stuff" (pull request 6). In the new look only. With a finger on the screen, or two on a trackpad.
A mouse never swipes: pulled over songs it picks them. On Windows it is `app/ui/swipe.js`, with the measures at the top of
`app/ui/refresh/look.css`; the Mac, the iPhone and the iPad go by this page.

## What counts

- A swipe counts from 11 px on, when it goes more sideways than up or down.
- Over a song it is the song's. Within 40 px of the left or right edge of the page it is the page's, also over a song.
- What scrolls sideways (rows of covers), the map, sliders and text fields keep their own movement. So does everything while a song is
  carried or songs are picked.
- A trackpad that says nothing for 120 ms is let go. What comes after a page has gone belongs to the same swipe.

## A page

- To the right goes back, to the left forward. With nowhere to go nothing shows.
- An arrow in a disc of 52 px comes in from that edge of the page, half as high as the page is, and its ring fills over 100 px. The page does not
  follow the finger.
- Let go with the ring full, the disc turns white (146 ms) and the page goes. Let go earlier, it draws back (132 ms). On a trackpad the page
  goes as soon as the ring is full, because a trackpad does not say when it is let go on Windows.
- The page on top leaves to the right in 282 ms, cubic-bezier(.22, .8, .24, 1). The one under it comes from 24% further left and
  from 55% bright to full. Forward is the other way round.
- An album's large cover flies to its card in 270 ms, and back. Where the page has no card of it, it goes with its page.
- To the map and from it, one turns into the other. What stands around the page stays where it is.
- The keys and the keyboard do the same: Back and Forward side by side at the top left, Alt with the arrows, Ctrl+[ and Ctrl+].
- Forward leads to what Back left, scrolled as it was, until somebody goes anywhere new.
- In the Settings, a swipe to the right shuts them.

## A song

| | to the right | to the left |
|---|---|---|
| in a list | Play next (112 px), Add to queue (132 px) | Love, or Take back (112 px) |
| in the queue, further down | Play next: moves it there, Take out | Love, or Take back |
| next in the queue | Take out | Love, or Take back |

- The song that plays and the ones before it have none.
- A row under 480 px has its keys to the right as signs, 56 px each.
- Let go under 38 px, they shut. From there on they stay open until one is pressed, anything else is pressed, another song is pulled, the list
  scrolls, or Escape. A press on the song itself then only shuts them.
- 84 px further than the open keys, letting go does Play next at once, and its key takes the place of the other. For Love it is 84 px in all. Take
  out never goes that way, and nothing does on a trackpad on Windows.
- Love is #3b201e with #ff8776. When letting go does it: #7a2a1e with the text's white, and the heart a little larger (1.14).

## The note

- A short one in the stack at the bottom left (`docs/NOTICES.md`): what was done, and Undo. It stays 5 seconds, longer while it is pointed at. The
  next one stands under it, or takes its place when it is about the same song.
- Undo takes the song out of the queue again (not when it plays by then), puts a moved one or one taken out back in its place, and takes a heart
  back or gives it again. Its place is behind the nearest song before it that is still in the queue. One that was taken out comes back as the
  same entry (`queue_put_back`), so nothing else in the queue changes.
- History does not know whether a song is loved, and always offers Love. One that was loved already stays so: the note says "is loved already" and
  has no Undo.

## With less motion

No arrow and no slide: the page changes at once, and the keys are there at once.
