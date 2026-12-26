# ATLAS on Windows

**Windows keeps today's app: the same pages and the same engine as the Mac, one to one with it** (Joey, Dec 24, 2026). The work is on the branch `windows/first-run`. The whole direction is in `DIRECTION.md` in the `hub` folder, beside this repo.

## Where it stands, Dec 26

**Done**
- Update 66 is in.
- ATLAS runs as a Windows program, on the NAS: in Wine, which is a stand-in for Windows, with the web view that Windows itself has. It signs in, shows the library, plays, opens the mini player, and is still signed in the next time.
- Bit-perfect through exclusive mode. Four songs, 16 to 32 bit and 44.1 to 192 kHz, came out at the other end of a pretend device with every bit as it went in.
- The top row, the media panel, the number on the taskbar, one ATLAS at a time, and the updates.

**Next**
- The first build on the PC. It waits for the first point below.

### For Joey

To decide, most important first:

1. **Where ATLAS for Windows is built.** You settled on: small updates on the PC, large ones on GitHub. That was because the NAS could not build it. Now it can, with a free compiler. Then the PC needs no tools of several GB, GitHub's free minutes stay with the Mac, and updates can come to the PC as they do to the Mac. **I would let the NAS build it.** What speaks against it: it has run in Wine only, not on your PC yet. If it does not run well there, the first plan is ready.
2. **Exclusive mode is on from the start.** While ATLAS plays, other programs on the PC are silent. A pause gives them the sound back. The switch is in Settings, Sound. **I would leave it on:** it is what makes Windows bit-perfect.

**The PC, as far as it is known** (Joey, Dec 26): it plays through a Scarlett, Tailscale is set up, and Smart App Control is off. It stays as it is.

**The first hour on the PC,** one list, for when ATLAS is there:

1. **Which Scarlett it is.** Run this in PowerShell on the PC, and send what it prints. It only reads. It says whether Focusrite's own driver is there or Windows' own, and the two behave differently in exclusive mode:

   ```
   Get-CimInstance Win32_PnPSignedDriver | Where-Object { "$($_.DeviceName) $($_.DriverProviderName)" -match 'Scarlett|Focusrite' } | Format-List DeviceName, DriverProviderName, DriverVersion
   ```

2. **The sound.** Play an album. Does the player bar say bit-perfect? Are there gaps or crackles? Pause: does another program have its sound back? Does ATLAS go on after that?
3. **The top row.** Drag the window, double-click the row, drag it to an edge, rest on the enlarge key until Windows' layouts come, and press F11.
4. **Windows' panel for what plays** (the media keys, or the sound icon on the taskbar). Is it called ATLAS, with its icon and the cover? Do its keys work?
5. **Six songs with the window minimised.** Do they follow each other, and are all six in History?
6. **The map on the home page.** Does it move as smoothly as on the Mac?
7. **The mini player.** Do its corners look right, and does it stay when you press Windows and D?
8. **The taskbar.** Is there a red number on the icon when albums wait in the Inbox?

## Why today's app, and not a new one

Joey, Dec 24, on Swift and Windows: "Swift and Windows rewrites (or for windows, not really?) in conjunction, both working off the same release. Two different sessions".

- **WebView2 draws the pages.** It comes with Windows 11, and Tauri uses it there as it uses WebKit on the Mac. So pages and engine are one piece of work for both computers.
- **No app in WinUI 3,** Microsoft's own toolkit. Every screen would be made again, and each new idea built twice from then on.
- **The sound is the same either way.** The Rust engine plays, whatever draws the windows.

This was decided before the app ran on Windows. If the PC shows something that can't be put right in this app, that goes to Joey, with what was seen.

## What one to one asks for

The same features, names, look and results as on the Mac, and once Windows is finished, each new feature on the same day. For that, a page change has to reach the PC by itself, as it does the Mac: it does, from the first build that carries its name (`tools/native-id.ps1`).

## What is checked on the NAS

| With | What it shows |
| --- | --- |
| `tools/nas-try-windows.sh` | The app as a real Windows program: it is built with MinGW, a free compiler, and runs in Wine. `sound` plays through exclusive mode and compares every bit. `walk` starts ATLAS, signs in to a throwaway Navidrome, plays, presses the window's keys and leaves pictures |
| `tools/nas-check-windows.sh` | A type-check against Microsoft's own kind of Windows, which the PC's compiler makes |
| `tools/nas-show-pages.sh --chromium` | The pages in Chromium, which WebView2 is made of |
| `tools/nas-check-ps1.sh` | The scripts for PowerShell can be read by it, and name the Rust side as the NAS does, also when Git for Windows checked the files out |

**What the walk found,** which no other check had: Windows drew light scroll bars with arrows that took room from the page (now they lie over it, as on the Mac), F11 did nothing while What's new was open, and a press on one of the window's keys took the keyboard away from the page.

**What a review of the whole branch found** (Dec 26), against Microsoft's documentation, because Wine is kinder than Windows. All of it is put right. The ones that would have been felt most:

- Windows would never have offered its places on the screen over the enlarge key: the invisible window there was not switched on all the way.
- A music video opened while a song plays could have stayed silent, because it asked for the sound before the song had let go of it.
- The three keys would have been pale, and Across the room would never have come, because the page has the keyboard and not the window around it.
- Switching exclusive mode off during an album changed nothing until the album was over.
- An ATLAS that was built on the PC would have been told again and again to build itself anew.
- A new version that does not start would have taken the place of the one that does. Now it is tried first.

**Two checks fail now and then, and not because of Windows:** `news-room-bar` in WebKit, where What's new can open before the check presses its key, and one of the map's in Chromium, which asks whether the map still glides a moment after it was let go. Both fail on `main` without this branch too. The NAS draws the map without a graphics chip, so slowly that the glide is over by then.

**What Wine has not,** so only the PC can show it: the panel for what plays, snapping and its layouts, the taskbar, a sound card, and how fast the map is.

## What should work

| What | Why it should | To see |
| --- | --- | --- |
| Signing in | The password goes to Windows' Credential Manager. In Wine it is still signed in after closing and opening | |
| Covers, songs and videos in the pages | The pages use `http://media.localhost` on Windows, and the rules for what a page may load allow it | That a jump within a song or a video works: it is asked for in parts |
| Playing | Bit for bit through exclusive mode in Wine, and through shared mode when that is switched off | With the Scarlett: that it has no gaps between songs, and does not crackle. Which kinds of number it takes depends on its driver |
| Another device chosen in Windows, or one that is unplugged | The engine looks for that by itself, as on the Mac | All of it |
| The queue, downloads, settings | Folders of the app's own under `AppData`. The file names that were looked at suit Windows | That they are there after a restart |
| Keyboard | Every shortcut of the pages takes Ctrl where the Mac has Command | Ctrl+F, Ctrl+K and Ctrl+R are keys of the web view too. The page has to get them first |
| The map on the home page | It needs WebGL2, which WebView2 has, and asks for none of its extras. The Mac's and Windows' ways of reading its drawing programs are not the same, though | How long the first visit takes, and whether it moves as smoothly as on the Mac |
| Playing on while the window is minimised or covered | The engine goes on by itself. What the page draws, the mini player and songs that the web view plays need the page's clock, though, and Chromium slows a page nobody sees: after five minutes to once a minute, and the setting that stops this on the Mac does nothing on Windows. So the app asks for a switch there, `--disable-background-timer-throttling`, in `app/tauri.conf.json`. Measured in Chromium on the NAS, with the five minutes made ten seconds: without it the page's clock did not run once in 30 seconds, with it 132 times. Microsoft names the switch, and says that such switches can change at any time. Should it go, the Rust side has to wake the page | Six songs with the window minimised: the right song in the media panel, and all six in History |
| Across the room | Windows has the calls that say how long nobody touched anything, and that keep the screen on (`engine/src/awake.rs`) | All of it |

## What Windows has its own way

| What | How it is on Windows | Where |
| --- | --- | --- |
| **The top row** | Windows' own title bar is gone, and the row does what it did. The keys to minimise, enlarge and close stand at its right end, in the page's own lines. The row moves the window, a double click enlarges it, and dragging it to an edge snaps it. Resting on the enlarge key brings up Windows 11's snap layouts. F11 takes the whole screen | `app/src/row.rs`, `app/ui/window-row.js` |
| **The media panel** | It knows the program by a name of its own, which the Start menu entry carries too: so it can say "ATLAS" with its icon. The cover goes to it apart from the song, from ATLAS's own copy | `app/src/pc.rs` |
| **The number on the icon** | A red dot with the number in the corner of the taskbar's icon. Windows has no number of its own | `engine/src/badge.rs` |
| **Exclusive mode** | On from the start, with a switch in Settings, Sound. See below | `engine/src/exclusive.rs`, `alone.rs` |
| **One ATLAS at a time** | Opening it again brings the open one to the front, as the Mac does by itself | `app/src/pc.rs` |
| **Updates** | Page updates come by themselves. For a change of the Rust side, Settings says that it is built on the PC. The app can also take the place of itself, as on the Mac, once somebody publishes one for Windows: `update.json` then gets a "windows" beside its "mac" | `app/src/update.rs`, `engine/src/updates.rs` |
| **Words** | "Credential Manager" where the Mac says keychain, "taskbar" where it says Dock | `app/ui/app.js`, `engine/src/keys.rs` |
| **The menu bar** | There is none. Settings are on Ctrl and comma, and in the app. The mini player opens from the player bar | |
| **The mini player** | Its corners are as round as those of every window on Windows 11, which is less than on the Mac | `app/src/pc.rs`, `app/ui/mini.css` |
| **Scroll bars** | They lie over the page and show while it is scrolled, as on the Mac. Windows' usual ones are light, always there, and take room | `app/tauri.conf.json`, `app/ui/app.css` |
| **The mini player's pin** | On the Mac a pinned one stays when ATLAS is hidden. Windows hides no app as a whole. The nearest thing is Windows and D, which shows the desktop, and a window like this one should stay then, pinned or not, as Microsoft [describes it](https://devblogs.microsoft.com/oldnewthing/20040527-00/?p=39153). Then the pin changes nothing there. To see | |
| **Closing the large window with the mini player open** | It hides, as on the Mac. The mini player's own key brings it back, and so does opening ATLAS again | |
| **Fonts to pick for an artist** | Most in the list come with a Mac. Only those that are there are offered | |

## The order

1. The release with the six tabs, and update 66. Done.
2. Everything that needs no PC. Done, but for what the PC will show.
3. **The first build on the PC:** it installs, starts, signs in, shows the library and plays.
4. An hour of use on the PC, with the list at the top.
5. What is different gets put right, the small things first. A flaw in the design itself goes to the main chat, so that every version gets the same cure.
6. It goes out, together with Swift.

## Where it is built

**Decided. Joey, Dec 24: "Let's keep it the same way macOS' build is ran, where large builds accumulate but smaller updates can compile locally on pc."** What was said here then, that the NAS can't build it, was wrong: it has no Microsoft compiler, but MinGW does it too, and Rust supports both. So there is a third way, which is Joey's to choose (the first point at the top).

| | On the PC | On GitHub | On the NAS |
| --- | --- | --- | --- |
| **How** | `tools/package-windows.ps1 -Install`, the twin of `tools/package-mac.sh --install` | `tools/github/windows-app.yml`, the twin of the Mac's job | As `tools/nas-try-windows.sh build` does, made small and fast |
| **What it asks for** | Three tools on the PC, one of several GB, and Joey for each build | Minutes of the $12 a month, shared with the Mac | Nothing. It takes its turn with the other checks |
| **Where it stands** | Written, and tried on the NAS in Microsoft's PowerShell with a pretend compiler | Written, never run, and not on GitHub | A finished ATLAS.exe was made on Dec 26: 31 MB, and it opens in Wine. How it gets to the PC is not made yet |

**How updates get to the PC.** The pages come by themselves, as on the Mac. A new Rust side can too: the app knows how to take an ATLAS for Windows from `update.json` and to put itself in its place. For that `tools/publish.py` has to put one there, which it does not yet. It belongs to the session that publishes for the Mac.

**What GitHub gives for free,** read in its docs on Dec 24, 2026: a free account has $12 of building a month in private repositories. A minute on Windows takes $0.010 of it, and a minute on a Mac $0.062. When the $12 are gone GitHub stops, because paid use is blocked for Joey's account. How much of this month's is left is not known.

### The steps on the PC, when it is built there

All of them in PowerShell, which is in the Start menu. Smart App Control, which would block a program that nobody has signed, is off on this PC (Joey, Dec 26).

**1. Once: the three tools.** Microsoft's is several GB, and asks for an administrator.

```
winget install --id Git.Git -e
```

```
winget install --id Rustlang.Rustup -e
```

```
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Then close PowerShell and open it again, so that it finds them. Not as an administrator: the script says no then, because ATLAS would be open as one too.

**2. Once: the code.** Git opens the browser to sign in to GitHub.

```
git clone -c core.autocrlf=false https://github.com/joekia/atlas C:\Code\atlas
```

**3. Each time: the newest code, built and opened.** With ATLAS closed:

```
cd C:\Code\atlas\atlas_desktop_client; git pull --ff-only; powershell -ExecutionPolicy Bypass -File tools\package-windows.ps1 -Install
```

ATLAS is then in the Start menu. It is put in `%LOCALAPPDATA%\Programs\ATLAS`, with the one before it beside it as `ATLAS-before.exe`. What it writes down in that first run is there too, in `first-run.txt`.

**4. The first start.** Navidrome is only on the tailnet, so Tailscale has to be connected. ATLAS asks for the address (`music.tail37e969.ts.net`), the user name and the password, as it did on the Mac. Because it was built on the PC and not downloaded, Windows should not ask whether to run it. For the updates of its pages it wants the key for GitHub, as the Mac did: Settings, Updates.

## Exclusive mode, for bit-perfect

In shared mode, the usual one, Windows mixes what all programs play and takes it to one rate. Nothing is bit-perfect then. In exclusive mode ATLAS has the device to itself, at the song's own rate and in the device's own kind of number, and nothing is converted.

- **It is tried first,** and shared mode is the way back: when it is switched off, when another program has the device, or when the device is not given to one program. The player bar says which it is, and why.
- **Other programs are silent meanwhile.** A pause of a quarter second gives the device back, so a music video has its sound, and going on takes it again with the very next sample. A device that was at another rate meanwhile gets a third of a second of silence first, as at a song's start.
- **When it can't be had again after a pause,** because it was unplugged or another program keeps it, the song goes on from its place on whatever there is.
- **The switch in Settings** counts from the next song on.
- **The volume in ATLAS** still works. Below full the bar says that it is not bit-perfect, as on the Mac.
- **The rules** are in `engine/src/alone.rs` and tested on the NAS. The talking to Windows is in `engine/src/exclusive.rs`.
- **A second way to open it:** most drivers tell the program when they want more. For one that does not, ATLAS looks by the clock.
