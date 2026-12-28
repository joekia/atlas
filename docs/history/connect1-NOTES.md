# connect1: ATLAS Connect, Atlas's side (Dec 28, 2026)

Atlas 0.6.76. Joey, Dec 27: "being able to see what device is playing what, then being able to control that device from another".
Installed on their "Join and install it" (Dec 28), after auto mode had held the change to the server back for a yes of their own.

**What it does.** Each ATLAS (Windows, Mac, iPhone, iPad) tells Atlas what it plays, and keeps one question open. Atlas answers it when
another device changed or sent a command. `docs/connect.md` is the protocol; `server/atlas_connect.py` does it, on
`GET api/connect`, `GET api/connect/queue` and `POST api/connect/now`, `/do`, `/bye`. Atlas's own pages show nothing of it.

**What it does not do.** Nothing is written to disk or to the log. After a restart of Atlas the devices say anew what they are, within
seconds. Atlas has no sign-in, so whoever can open it on the tailnet can control the devices. A sleeping iPhone can't be reached.

**Decided on the way**
- The numbers of commands start at the time in milliseconds, so one from before a restart never looks like a new one (found by the
  Swift session).
- A command waits 15 seconds and then is gone, so that nothing starts to play long after a press.
- The other device's volume is in the protocol but no device takes it yet: Joey has not said what the volume wheel should do.
- A queue travels as Navidrome's ids only, so the marks "autoplay" and "added by you" stay behind.

**Checked.** `tests/test_connect.py`, also through Atlas's own server. What the shared part of the apps sends (`engine/src/connect.rs` in
atlas_desktop_client) was held against this module: 62 messages, all taken as they are.

`tests/run.py` passes. In `tools/nas-check.sh` everything passes but `tests/navidrome/plays.sh`, which fails the same without this
change: Navidrome 0.66.0 keeps "last played" as a number, and `settle` in `server/atlas_plays.py` compares it with the text from before.

**Live (Dec 28).** Two made-up devices: a press on one reached the other in 3 ms, and a page of another site is refused. A device that
says goodbye stays on the list for a week by name, so after a try like this restart Atlas, or Joey sees the made-up ones.

**Undo.** `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-connect1.sh`, then `python3 deploy/mark_installed.py connect1 --rolled-back`.
The apps play on as before without it.
