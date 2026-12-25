# ATLAS on Windows

Started Dec 24, 2026, on the branch `windows/first-run`. The question is Joey's: is the Tauri app good enough on Windows, or is a separate native app worth it? It is answered on the real PC, not here.

**The PC:** Windows 11 (Joey, Dec 24). What the sound plays through is not known yet.

**Where it stands:** nothing has been built or run on Windows. All that is said below was read in the code and in the libraries' sources, or checked on the NAS. What only the PC can show is marked "to see".

## WebView2 or WinUI 3

Joey, Dec 24: "What's the best way to build off windows? WebView3 or WinUI3?"

**First WebView2, with the app as it is.** (There is no WebView3.) It is the web view that comes with Windows 11, and Tauri uses it there as it uses WebKit on the Mac. All pages, the engine and the updates of the pages are then one piece of work for both computers.

**WinUI 3 is the fallback.** It is Microsoft's own toolkit, and the one Microsoft recommends for new desktop apps. It has no use for the pages: every screen would be made again, in C# or C++, with a bridge to the Rust engine, and each new idea would be built twice from then on.

**The sound does not decide it.** The Rust engine plays, whichever of the two draws the windows. Bit-perfect playback needs the same new piece of the engine in both (see "Exclusive mode").

What would speak for WinUI 3 is what the PC shows: scrolling or Orbits that stutter, too much memory, text or windows that feel foreign, or media keys that can't be made to work.

## What was checked on the NAS

- **The app fits Windows, as far as a type-check goes.** `tools/nas-check-windows.sh` is new and checks the shell, the engine and the Navidrome client for Windows, where so far only the engine without the client was checked. It passed as it was, without a change to the app. A mistake planted in the Windows part of the media keys was caught. It links nothing and runs nothing.
- **The pages in Chromium,** which WebView2 is made of: `tools/nas-show-pages.sh --chromium`, new too. 1,225 of 1,234 checks pass, music videos and moving covers among them. Nine do not, the same nine in a second run. All are about where something stands, and most are in small windows. The pictures of the other screens were not gone through one by one; Now playing looks as it should:
  - The screen after an update, 7 of them, at 1280 by 720 and 900 by 600: the title breaks into more lines, and "Show me" slides into the line under it.
  - You and this song, 2 of them: the line that says what came of a press does not stand as it should, at 960 by 640 and with no connection.

## What should work

| What | Why it should | To see |
| --- | --- | --- |
| Signing in | The password goes to Windows' Credential Manager. The library (`keyring`) has that part, and it is switched on | That it is still signed in after closing and opening |
| Covers, songs and videos in the pages | The pages use `http://media.localhost` on Windows, and the rules for what a page may load allow it | That a jump within a song or a video works: it is asked for in parts |
| Playing | The engine plays through Windows' shared mode. Windows takes every rate and converts it to the one it is set to | That it starts, has no gaps between songs, and does not crackle |
| Another device chosen in Windows, or one that is unplugged | The engine looks for that by itself, as on the Mac | All of it |
| The queue, downloads, settings | Folders of the app's own under `AppData`. The file names that were looked at suit Windows | That they are there after a restart |
| Keyboard | Every shortcut of the pages takes Ctrl where the Mac has Command | Ctrl+F, Ctrl+K and Ctrl+R are keys of the web view too. The page has to get them first |
| Across the room | Windows has the calls that say how long nobody touched anything, and that keep the screen on (`engine/src/awake.rs`) | All of it |

## What is missing, or different

| What | How it is now | How much it is |
| --- | --- | --- |
| **A way to build and install it** | Written: `tools/package-windows.ps1` | To be tried on the PC |
| **Bit-perfect** | Never on Windows: shared mode mixes and converts. The app says so in the player bar | A piece of its own, later |
| **The app's name and icon in Windows' media panel** | Media keys and the song are handed over (`playwire`). Windows takes the name and icon from an entry in the Start menu with the same id. Without it the panel says "Unknown app" | Small: the entry in the Start menu is there, the id is not yet |
| **The cover in that panel** | Left out: it takes no file from the app as it is handed over now | Small to medium |
| **Updates of the app** | Written for the Mac: a Mac pack, unpacked with the Mac's tools. The first builds take no updates at all, not even of pages, so a Mac pack can't reach the PC | Medium. `tools/publish.py` has to know a second app, and `engine/src/updates.rs` a second pack. Only when the app stays |
| **The number on the app's icon** | Windows has no such number. It has a small picture on the taskbar's icon | Small |
| **The mini player** | Its round corners are cut with Apple's tools. Windows 11 has a call of its own for that | Small |
| **The menu bar** | The Mac's only. Settings are on Ctrl and comma, and in the app. The mini player opens from the player bar | Nothing to do at first |
| **Closing the large window with the mini player open** | It hides, as on the Mac, but there is no Dock to bring it back with. The mini player's own key does | To see whether that is enough |
| **Words that name the Mac** | "In the Dock" in the Inbox's settings, "keychain" on the sign-in page, and "Its updates come with git pull" in Settings | Small |
| **Fonts to pick for an artist** | Most in the list come with a Mac. Only those that are there are offered | Nothing to do at first |

## The order

1. **Settle where it is built** (below). Done, Dec 24.
2. **The first build,** on the PC, from the version that goes out on Friday, Dec 25: it installs, starts, signs in, shows the library and plays.
3. **An hour of use on the PC,** with a list to go through: the "to see" column above.
4. **What is small gets fixed:** the name in the media panel, the mini player's corners, the words, the number on the icon.
5. **The recommendation,** at the end of this file.
6. Only if the app stays: updates, then exclusive mode.

## Where it is built

**Decided. Joey, Dec 24: "Let's keep it the same way macOS' build is ran, where large builds accumulate but smaller updates can compile locally on pc."** The NAS can't build it: it has neither Microsoft's compiler nor its libraries.

| | On the PC | On GitHub |
| --- | --- | --- |
| **What for** | Small updates, and all builds while the app is being got to run | The large ones that have piled up, as with the Friday releases |
| **How** | `tools/package-windows.ps1 -Install`, the twin of `tools/package-mac.sh --install` | `tools/github/windows-app.yml`, the twin of the Mac's job |
| **Where it stands** | Written, and tried on the NAS in Microsoft's PowerShell with a pretend compiler. Not run on Windows | Written, never run, and not on GitHub. Turned on once updates know Windows (below) |

**Why GitHub's job waits:** on the Mac, what GitHub builds arrives in the app by itself. On Windows nothing would take it from there yet. `tools/publish.py`, `tools/mirror.py`, `engine/src/updates.rs` and `app/src/update.rs` each have to learn a second kind of app. That is a change to what publishes for the Mac, so it goes through the session that owns it, and only when the app stays.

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

**3. Once: the code,** when this branch is in `main` and so on GitHub. Git opens the browser to sign in to GitHub.

```
git clone -c core.autocrlf=false https://github.com/joekia/atlas C:\Code\atlas
```

**4. Each time: the newest code, built and opened.** With ATLAS closed:

```
cd C:\Code\atlas\atlas_desktop_client; git pull --ff-only; powershell -ExecutionPolicy Bypass -File tools\package-windows.ps1 -Install
```

ATLAS is then in the Start menu. It is put in `%LOCALAPPDATA%\Programs\ATLAS`, with the one before it beside it as `ATLAS-before.exe`. What it writes down in that first run is there too, in `first-run.txt`.

Because it was built on the PC and not downloaded, Windows should not ask whether to run it. To see.

## Exclusive mode, for bit-perfect

Not started, on purpose. What it needs:

- A second way out beside `engine/src/output.rs`, with the `wasapi` library: `cpal` knows shared mode only. The rules in `play.rs` and `deck.rs` stay as they are.
- The device's own kinds of number. In exclusive mode Windows converts nothing, and many devices want 24-bit whole numbers where the engine sends floats now.
- A switch in Settings. While it is on, no other program on the PC can play through that device.
- Shared mode as the fallback, when another program has the device.
- Joey's ears and the device's own rate display. The NAS can only type-check it.

## The recommendation

Not yet. It comes after step 3.
