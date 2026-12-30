# Two faults when the music moves to the iPad

Status: ready-for-agent (right after the codebase review, before everything else; Dec 29, 23:00)

Joey, Dec 29, 21:42, iPad mini: "doing a switch to a different device (in this case, iphone to ipad mini), a error is shown and a
pause then play is needed. also, the device its playing out of is not sized properly and flows off screen". Pictures:
`hub/refs/device-switch-dec-29/`. Canary only; check the iPhone and the Mac too.

## 1. "The song didn't start.", and pause then play is needed

In the picture: the iPad shows Nervous going at 2:44, OPUS 320 on VPN, with AirPods; the iPhone stands at 2:47 of the same song.

Read in the code, not reproduced:
- The words come from `is_heard` in `engine/src/connect.rs`, in two ways: the player says it does not go after 0.5 s, or nothing moved
  within `SOUND` (10 s). A song begun in the middle as Opus over VPN may need longer than that. Which of the two it was is not known.
- When it fails, `here` returns before it tells the other device to pause.
- Pause then play helps, so the player believes it goes and gives out nothing. Suspects: the output is not open yet or was taken
  (AirPods changing from the iPhone to the iPad at that very moment), the audio session not active, the start in the middle of a song
  that still arrives.

To do: a test that fails first (slow server, start in the middle, transcoded; an output that comes late or changes at the start).
Then the cause, not only a longer wait. Words that came too early must go once the song is heard, and the other device then pauses.
Read what the app wrote down on that evening if Joey's report has it. Never a command to one of Joey's devices from a test.
The engine part in a commit of its own, to the app session: Windows has the same code.

## 2. The name of the output runs off the edge

`SideKeys` in `Bar/BarView.swift`: the name is 104 wide and centred under a key about 40 wide. On iPhone and iPad Devices is the last
key, so it reaches past the edge. On the Mac the mini player's key stands after it. The name has to end inside the bar, cut with dots.
Pictures with a long name: iPad both ways up, iPhone, Mac at its narrowest, old and new look; a controlled device's long name too.

## From the app session, Dec 29

- No record of it on Windows, but Play here was only tried with made-up devices that answer at once. Windows runs the same code.
- The two places that say "The song didn't start." should leave different lines in the log, so that the next report settles which it was.
- It leaves `here`, `there`, `takes` and `is_heard` alone until the commit is there, then tries it on Windows with a slow made-up
  player (opens after 12 s, and one that stalls first), and looks at long output names there.
