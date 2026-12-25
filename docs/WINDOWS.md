# ATLAS on Windows

Started Dec 24, 2026, on the branch `windows/first-run`. **Windows keeps today's app: the same pages and the same engine as the Mac, one to one with it.** Joey settled that the same evening. The whole direction is in `DIRECTION.md` in the `hub` folder, beside this repo.

**The PC:** Windows 11 (Joey, Dec 24). What the sound plays through is not known yet.

**Where it stands,** Dec 25: the release with the six tabs passes every check the NAS can make for Windows, and everything the first build needs is in `main` and on GitHub. The one thing that waits is the switch for a minimised window (below): it changes what the Mac app is built from, so it goes into `main` with the next Mac build. Nothing has been built or run on Windows. All that is said below was read in the code and in the libraries' sources, or checked on the NAS. What only the PC can show is marked "to see".

## Why today's app, and not a new one

Joey, Dec 24, on Swift and Windows: "Swift and Windows rewrites (or for windows, not really?) in conjunction, both working off the same release. Two different sessions".

- **WebView2 draws the pages.** It comes with Windows 11, and Tauri uses it there as it uses WebKit on the Mac. So pages and engine are one piece of work for both computers.
- **No app in WinUI 3,** Microsoft's own toolkit. Every screen would be made again, and each new idea built twice from then on.
- **The sound is the same either way.** The Rust engine plays, whatever draws the windows.

This was decided before the app ran on Windows. If the PC shows something that can't be put right in this app, that goes to Joey, with what was seen.

## What one to one asks for

The same features, names, look and results as on the Mac, and once Windows is finished, each new feature on the same day. What stands in the way of that today:

- **Updates.** A page change reaches the Mac by itself, and the PC only with a build. "The same day" needs updates on Windows, so they come before Windows goes out.
- **The "missing, or different" list** (below), where Windows can have the same thing.
- **Bit-perfect.** The Mac has it, and Windows doesn't without exclusive mode. Whether Windows may go out before it has that is for Joey to say.

## What was checked on the NAS

- **The app fits Windows, as far as a type-check goes.** `tools/nas-check-windows.sh` is new and checks the shell, the engine and the Navidrome client for Windows, where so far only the engine without the client was checked. It passed as it was, without a change to the app. A mistake planted in the Windows part of the media keys was caught. It links nothing and runs nothing.
- **The pages in Chromium,** which WebView2 is made of: `tools/nas-show-pages.sh --chromium`, new too. All 1,314 checks pass on the release with the six tabs. The parts that changed after it (`mini`, `news`, `news-map` and `map`) were run again on Dec 25, with the mini player's pin.
- **The new map** is drawn as on the Mac: the songs in their colours, the frame and the ground. It was also looked at in a real Chromium window on a pretend screen, at rest and under the screen after an update.

**Put right on Dec 25:** nine places that were said here to stand differently in Chromium don't. On Linux it makes every letter a whole number of dots wide, so words came out too wide. Windows doesn't do that, and the check doesn't any more. In the check's pictures the player bar can be white where the map stands still behind it. That is the picture only: on a screen it is dark.

## What should work

| What | Why it should | To see |
| --- | --- | --- |
| Signing in | The password goes to Windows' Credential Manager. The library (`keyring`) has that part, and it is switched on | That it is still signed in after closing and opening |
| Covers, songs and videos in the pages | The pages use `http://media.localhost` on Windows, and the rules for what a page may load allow it | That a jump within a song or a video works: it is asked for in parts |
| Playing | The engine plays through Windows' shared mode. Windows takes every rate and converts it to the one it is set to | That it starts, has no gaps between songs, and does not crackle |
| Another device chosen in Windows, or one that is unplugged | The engine looks for that by itself, as on the Mac | All of it |
| The queue, downloads, settings | Folders of the app's own under `AppData`. The file names that were looked at suit Windows | That they are there after a restart |
| Keyboard | Every shortcut of the pages takes Ctrl where the Mac has Command | Ctrl+F, Ctrl+K and Ctrl+R are keys of the web view too. The page has to get them first |
| The map on the home page | It needs WebGL2, which WebView2 has, and asks for none of its extras. The Mac's and Windows' ways of reading its drawing programs are not the same, though | How long the first visit takes, and whether it moves as smoothly as on the Mac |
| Playing on while the window is minimised or covered | The page follows the queue four times a second. Chromium slows a page nobody sees: after five minutes to once a minute, and the setting that stops this on the Mac does nothing on Windows. So the app asks for a switch there, `--disable-background-timer-throttling`, in `app/tauri.conf.json`. Measured in Chromium on the NAS, with the five minutes made ten seconds: without it the page's clock did not run once in 30 seconds, with it 132 times. Microsoft names the switch, and says that such switches can change at any time. Should it go, the Rust side has to wake the page | Six songs with the window minimised: the right song in the media panel, and all six in History. **Not with the first build:** the switch is not in `main` yet, so that one slows down after about five minutes. It is for the build after it |
| Across the room | Windows has the calls that say how long nobody touched anything, and that keep the screen on (`engine/src/awake.rs`) | All of it |

## What is missing, or different

| What | How it is now | How much it is |
| --- | --- | --- |
| **A way to build and install it** | Written: `tools/package-windows.ps1` | To be tried on the PC |
| **Bit-perfect** | Never on Windows: shared mode mixes and converts. The app says so in the player bar | A piece of its own, later |
| **The app's name and icon in Windows' media panel** | Media keys and the song are handed over (`playwire`). Windows takes the name and icon from an entry in the Start menu with the same id. Without it the panel says "Unknown app" | Small: the entry in the Start menu is there, the id is not yet |
| **The cover in that panel** | Left out: it takes no file from the app as it is handed over now | Small to medium |
| **Updates of the app** | Written for the Mac: a Mac pack, unpacked with the Mac's tools. The first builds take no updates at all, not even of pages, so a Mac pack can't reach the PC | Medium. `tools/publish.py` has to know a second app, and `engine/src/updates.rs` a second pack. Before Windows goes out |
| **The number on the app's icon** | Windows has no such number. It has a small picture on the taskbar's icon | Small |
| **The mini player** | Its round corners are cut with Apple's tools. Windows 11 rounds a window like this one by itself, as Tauri's docs have it, only less than on the Mac | To see. Small, if it needs anything |
| **The mini player's pin** | On the Mac a pinned one stays when ATLAS is hidden, and one that is not pinned goes along. Windows hides no app as a whole. The nearest thing is Windows and D, which shows the desktop. As Microsoft [describes it](https://devblogs.microsoft.com/oldnewthing/20040527-00/?p=39153), a window that is always on top and has no key to minimise it stays there, and the mini player is one. So it should stay, pinned or not, and the pin changes nothing | To see: Windows and D, and Windows and M, with the pin on and off. If it stays each time, what the pin is for on Windows is a question of design, for the main chat |
| **The menu bar** | The Mac's only. Settings are on Ctrl and comma, and in the app. The mini player opens from the player bar | Nothing to do at first |
| **Closing the large window with the mini player open** | It hides, as on the Mac, but there is no Dock to bring it back with. The mini player's own key does | To see whether that is enough |
| **Words that name the Mac** | "In the Dock" in the Inbox's settings, "keychain" on the sign-in page, and "Its updates come with git pull" in Settings | Small |
| **Fonts to pick for an artist** | Most in the list come with a Mac. Only those that are there are offered | Nothing to do at first |

## The order

1. **Settle where it is built** (below). Done, Dec 24.
2. **The release with the new tabs,** which Swift and Windows both start from. Joey, Dec 24: "updates, homepage, tabs, then swift and windows initial testing then deployments". Done: it went out on Dec 25.
3. **The first build,** on the PC, from that release: it installs, starts, signs in, shows the library and plays. Next: the code is on GitHub, and the steps are below.
4. **An hour of use on the PC,** with a list to go through: the "to see" column above.
5. **What is different gets put right,** the small things first. A flaw in the design itself goes to the main chat, so that every version gets the same cure.
6. **Updates on Windows.** Then it can go out, together with Swift.

Exclusive mode is a piece of its own (at the end). Its place in this order is not settled.

## Where it is built

**Decided. Joey, Dec 24: "Let's keep it the same way macOS' build is ran, where large builds accumulate but smaller updates can compile locally on pc."** The NAS can't build it: it has neither Microsoft's compiler nor its libraries.

| | On the PC | On GitHub |
| --- | --- | --- |
| **What for** | Small updates, and all builds while the app is being got to run | The large ones that have piled up, as with the Friday releases |
| **How** | `tools/package-windows.ps1 -Install`, the twin of `tools/package-mac.sh --install` | `tools/github/windows-app.yml`, the twin of the Mac's job |
| **Where it stands** | Written, and tried on the NAS in Microsoft's PowerShell with a pretend compiler. Not run on Windows | Written, never run, and not on GitHub. Turned on once updates know Windows (below) |

**Why GitHub's job waits:** on the Mac, what GitHub builds arrives in the app by itself. On Windows nothing would take it from there yet. `tools/publish.py`, `tools/mirror.py`, `engine/src/updates.rs` and `app/src/update.rs` each have to learn a second kind of app. That is a change to what publishes for the Mac, so it goes through the session that owns it. It is step 6 of the order.

**Until then every change needs a build on the PC,** a change of the pages too, which the Mac gets by itself. So changes are gathered, and Joey gets one line to run for all of them.

**What GitHub gives for free,** read in its docs on Dec 24, 2026: a free account has $12 of building a month in private repositories. A minute on Windows takes $0.010 of it, and a minute on a Mac $0.062. So 15 minutes on Windows take $0.15, and 15 minutes on a Mac $0.93. With no way to pay on file, GitHub stops building when the $12 are gone. **With a card on file it goes on and charges.** What Joey's account has is not known here.

### The steps on the PC

All of them in PowerShell, which is in the Start menu.

**1. Look whether Smart App Control is on.** It blocks programs nobody has signed, and the build makes some and runs them:

```
(Get-MpComputerStatus).SmartAppControlState
```

`Off` is fine. With `On` or `Eval`, stop here and tell Claude Code. No way was found to let one single program past it, and what people say about turning it on again after it was off does not agree: some needed to install Windows anew.

**2. Once: the three tools.** Microsoft's is several GB, and asks for an administrator.

```
winget install --id Git.Git -e
```

```
winget install --id Rustlang.Rustup -e
```

```
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Then close PowerShell and open it again, so that it finds them.

**3. Once: the code.** Git opens the browser to sign in to GitHub.

```
git clone -c core.autocrlf=false https://github.com/joekia/atlas C:\Code\atlas
```

**4. Each time: the newest code, built and opened.** With ATLAS closed:

```
cd C:\Code\atlas\atlas_desktop_client; git pull --ff-only; powershell -ExecutionPolicy Bypass -File tools\package-windows.ps1 -Install
```

ATLAS is then in the Start menu. It is put in `%LOCALAPPDATA%\Programs\ATLAS`, with the one before it beside it as `ATLAS-before.exe`. What it writes down in that first run is there too, in `first-run.txt`.

**5. The first start.** Navidrome is only on the tailnet, so Tailscale has to be on this PC and connected. If https://music.tail37e969.ts.net/atlas/ opens in the PC's browser, it is. ATLAS then asks for the address (`music.tail37e969.ts.net`), the user name and the password, as it did on the Mac.

Because it was built on the PC and not downloaded, Windows should not ask whether to run it. To see.

## Exclusive mode, for bit-perfect

Not started, on purpose. What it needs:

- A second way out beside `engine/src/output.rs`, with the `wasapi` library: `cpal` knows shared mode only. The rules in `play.rs` and `deck.rs` stay as they are.
- The device's own kinds of number. In exclusive mode Windows converts nothing, and many devices want 24-bit whole numbers where the engine sends floats now.
- A switch in Settings. While it is on, no other program on the PC can play through that device.
- Shared mode as the fallback, when another program has the device.
- Joey's ears and the device's own rate display. The NAS can only type-check it.
