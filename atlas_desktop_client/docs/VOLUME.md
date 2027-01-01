# The volume knob

Joey, Dec 31, 2026: "I want to do a redesign of the volume knob. Make it my own instead of pulling off someone else. The biggest thing is that I want it
to be operable across all platforms. In platforms where haptic feedback is able. Every notch should give a bit of feedback. Also add it to be used in
mobile, with it controlling the regular audio." Then: "Keep it similar to the original, where there's depth and it's almost 3d. I want it to be a standout
feature, like something that looks like it's been carried over the versions but stays as the stable unique feature of the app." And of three drawings:
"Let's do Option 2 and have the dial light up based off the album cover."

That is the halo: a black, fluted knob with a cap of spun metal, 21 engraved marks, and round its foot one ring of light that fills as it is turned and gets
stronger to the right, in the colour of the cover that plays. One knob for Windows (`app/ui/knob.js`, `knob.css`), Mac, iPhone and iPad. It is the same in
today's look and in the new one, and a redesign leaves it alone. Both apps go by the numbers below: change them here and in both.

## What it turns

| Device | Turns | Says |
| --- | --- | --- |
| Windows, Mac | ATLAS's own volume. At 100 the samples are left untouched | "-18.1 dB", "0.0 dB", "Muted": the engine's words (`engine/src/bar.rs`) |
| iPhone, iPad | the device's own volume, the one the side buttons turn. ATLAS's own stays at 100, so a song stays bit-perfect by our rule | "50%", "Muted". Not in dB: nobody tells how many that would be there |

When the side buttons, another device or a key changes the volume, the knob turns along. If the device's volume can't be had, the knob rests
(35%, can't be pressed) and does not pretend. So it does while another device is controlled.

## Notches

21 of them, one every 5 percent, 13.5 degrees apart. The hand goes from -135 degrees (0) to +135 (100), 0 being up: `-135 + 2.7 x percent`.
The marks at 0, 10, 20 … 100 are long, the ten between them short.

The knob can stand on every percent, not only on a notch. But a notch holds: turned by hand, the way from one to the next is 12 px, and for 2 before it and 2
behind it nothing changes. The four percents between are in the 8 that are left. So with `n = round(way / 12)` and `off = way - 12 n`:

- `|off| <= 2`: `5 n`
- else: `5 n + round(sign(off) x (|off| - 2) x 5 / 8)`

The way goes from 0 to 240 and no further. A press alone changes nothing and never jumps to where it was pressed: the way starts at
`12 n + sign(o) x (2 + |o| x 8 / 5)`, with `n = round(percent / 5)`, `o = percent - 5 n`, and `12 n` when `o` is 0.

## Turning it

- **Pulled:** to the right and up is louder, to the left and down quieter: `way += dx - dy`. It goes on outside the knob. It ends on release, on cancel, and
  when the window loses the focus. With Shift all of it is five times as far, also pressed or let go in the middle.
- **Round it,** only on a large one: the way goes by the angle round its middle, 13.5 degrees being 12 px. Nearer to the middle than a fifth of its radius
  nothing counts.
- **The wheel** of a mouse over it: one click is one notch, up is louder. What a trackpad sends is added up to a click (100 px), and no two notches come
  faster than 45 ms, so that one that runs out does not make it loud.
- **Double-click:** full, 0.0 dB. Not by finger.
- **Keys** with the knob in focus: arrows 1 percent, Page Up and Page Down one notch, Home and End as a slider has them. From anywhere Ctrl (or Command) with Up
  or Down: one notch. "One notch" is the next one from where it stands: from 52 it is 55 or 50.

## What a notch gives back

- **To the eye, everywhere:** its mark lights up in the colour of the light and goes dark again in 260 ms, ease-in. Turned over several at once, only the last.
  Not when less motion is asked for.
- **To the hand, where it can be:** a tap for each notch it comes to or goes over, and another, firmer one at 0 and at 100. One at most for each time the
  screen is drawn. Only while a hand turns it, never when the volume changes by itself.
  - iPhone: `UISelectionFeedbackGenerator`; the ends `UIImpactFeedbackGenerator(style: .rigid)`.
  - Mac, on a trackpad that can: `NSHapticFeedbackManager`, `.levelChange`; the ends `.alignment`.
  - iPad: nothing in it taps. It is asked through the call that iPadOS can pass on to a Pencil Pro or a Magic Keyboard.
  - Windows: the mouse wheel has clicks of its own, and one of them is one notch. Windows 11 can also tap in a few mice and trackpads
    (`InputHapticsManager`), but only on the thread that got the hand's last input, which is the web view's and not ATLAS's. Not built, and not tried.
- **No sound.** It would lie over the music.

## The pictures

The knob is traced, light by light, and not drawn by the apps: there is a picture of it for every percent, 0 to 100, in two layers.

| Layer | What |
| --- | --- |
| Room | the knob in the light of a room, seen from above. Its plate fades out to clear. The white of the hottest light is in it too |
| Light | its own light by itself: white, with the light in the alpha channel. How strong and how soft it is at that percent is in it |

- Put together: `screen(room, colour x alpha)`, which is `1 - (1 - room)(1 - alpha x colour)`. The colour itself never gets whiter, so a red stays red at full.
- The marks are 156 across in a picture of 200. As shares of half the picture's width: the long ones from 0.695 to 0.79, the short ones from 0.717 to 0.762, 0.021 wide.
  What lights up on them is a little wider, 0.036, so that it is seen. Windows shows the picture at 68, a whole number of dots at 100, 125, 150, 175 and 200 percent, so that nothing
  wobbles as it turns; its marks are then 53 across. 56 on the video page.
- Turned by hand it shows the percent it is at, at once. Changed by a wheel, a key or from elsewhere it goes through the pictures between in 90 ms, ease-out. At
  once when less motion is asked for.
- Under the pointer of a mouse the room's picture is 1.14 times as bright, in 120 ms.

How they were made, on Joey's Mac (the tracer `knob.rs` and the packer `pack.swift` are in `tools/knob/`; for Windows `tools/knob-sheet.py` puts them on two sheets of ten in a row):

- Strength of the light: 0 at nothing, else `0.28 + 2.6 x share^1.7`. Glare: `0.85 + 0.6 x share`, three blurs of 0.006, 0.020 and 0.065 of the picture's width,
  weighing 0.55, 0.40 and 0.30.
- `alpha = film(strength x (light + glare x blurs))`, `room = film(the room's light)`, and over it in white `screen(room, 0.25 x alpha^10)`.
- Again: `rustc -O knob.rs`, `swiftc -O pack.swift`, then for each percent `knob 2 PERCENT top 400 150 P.raw` and `pack top P.raw 400 400 PERCENT 200 0.25 small-room-000.png
  small-light-000.png`. About 3 seconds a picture on the Mac. The names have three digits.

## The colour

Worked out as `lampColour` in `app/ui/knob.js`, from what stands out on the cover that plays (`app/ui/colours.js`). `shade(level, strength, hue)` is OKLCH that gets
weaker until the screen has it.

- **The first colour that stands out:** with `y = max(0, 1 - |hue - 0.28| / 0.08)`, which is how yellow it is: `shade(0.68 + 0.12 y, 1.5 x strength kept between 0.13
  and 0.24, hue - 0.035 y)`. Lighter than 0.68 a red is pink.
- **None stands out,** but one soft colour lies over the whole cover: `shade(0.82, 3 x strength kept between 0.03 and 0.07, hue)`.
- **No colour at all, no cover, or nothing playing:** bone white, `#fff9eb`.

From one colour to the next it takes 600 ms. At once when less motion is asked for.

## Where it stands

- **The player bar** on Windows, Mac and iPad: about 52 across its marks, the words under it in IBM Plex Mono 10, #bac2cb.
- **The video page** on Windows and Mac: about 44 across its marks, in place of the line it had there. No words.
- **iPhone, Now playing:** 38 across its marks, in a field of at least 44, among the keys at the foot. It turns where it stands when it is pulled. On a knob a pull
  never closes Now playing.
- **Large, on iPhone and iPad:** a press on the small one brings it up, on the raised landing of Joey's third picture: in a sheet on the iPhone, in a popover on
  the iPad. It can be turned round its middle too, and stays until it is sent away.
