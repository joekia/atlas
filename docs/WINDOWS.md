# ATLAS on Windows

**Windows keeps today's app: the same pages and the same engine as the Mac, one to one with it** (Joey, Dec 24, 2026). The work came into `main` with update 68. The whole direction is in `DIRECTION.md` in the `hub` folder, beside this repo.

## Where it stands, Dec 26

**Done**
- Update 66 is in.
- **The NAS makes a finished ATLAS.exe,** one file of 31 MB that needs nothing installed (`tools/nas-build-windows.sh`).
- It runs on the NAS in Wine, which is a stand-in for Windows, with the web view that Windows itself has. It signs in, shows the library, plays, opens the mini player, and is still signed in the next time.
- Bit-perfect through exclusive mode. Four songs, 16 to 32 bit and 44.1 to 192 kHz, came out at the other end of a pretend device with every bit as it went in.
- The top row, the media panel, the number on the taskbar, one ATLAS at a time.
- It takes a new version of itself, and leaves one alone that does not start. One that starts and never shows a page that works gives way to the one before at the third opening.

**Next**
- **It runs on Joey's PC (Dec 26).** The first test found three faults. After the second, with all three worked on, Joey wrote: "all ok, 36.9% over 30 sec". That is the processor with Now playing on show: 92.2% before, 46.6% on the Mac.
- What came out of that test is on the branch `windows/first-run`, for the next drop that needs a new Mac app.
- **Windows goes out by itself,** since the Mac has its app in Swift (Joey, Dec 27, 2026): first to ATLAS Canary, for Joey to try, and on their GO to ATLAS (`tools/publish.py`).
- Then the PC needs the key for GitHub once, in Settings. After that updates come by themselves.

### For Joey

**The PC, as far as it is known** (Joey, Dec 26): it plays through a Scarlett, Tailscale is set up, and Smart App Control is off. It stays as it is.

**Nothing to try at the moment.** The line below puts a new ATLAS in the place of the old one, for as long as updates don't come by themselves. Close ATLAS first.

**Put ATLAS on the PC.** Tailscale has to be on. Open PowerShell from the Start menu, the plain way and not as an administrator. Paste this one line and press Enter:

   ```
   & { $ErrorActionPreference='Stop'; $n='\\100.100.152.72\documents'; $f="$n\code\atlas_app\atlas-for-windows\ATLAS.exe"; $t="$env:LOCALAPPDATA\Programs\ATLAS"; try { if (Get-Process ATLAS -ErrorAction SilentlyContinue) { throw 'ATLAS is open. Close it, then paste this again.' }; if (-not (Test-NetConnection '100.100.152.72' -Port 445 -InformationLevel Quiet -WarningAction SilentlyContinue)) { throw 'the NAS does not answer. Is Tailscale on?' }; if (-not [IO.File]::Exists($f)) { New-PSDrive NAS FileSystem $n -Credential ([pscredential]::new((Read-Host 'Your name on the NAS'),(Read-Host 'Your password there' -AsSecureString))) | Out-Null }; New-Item $t -ItemType Directory -Force | Out-Null; Copy-Item $f $t -Force; Start-Process "$t\ATLAS.exe" '--start-menu' -Wait; Start-Process "$t\ATLAS.exe" -RedirectStandardError "$t\first-run.txt"; 'Done. ATLAS opens now.' } catch { Write-Host "It stopped: $($_.Exception.Message)" -ForegroundColor Red } }
   ```

It asks for the name and the password you have on the NAS, the ones you open its folders with on the Mac. Then it copies ATLAS, puts it in the Start menu and opens it. If something is in the way it says "It stopped", and why. You stay signed in to the music.

**Put ATLAS Canary on the PC,** once. It is a second app beside ATLAS, with an orange icon, that gets what is new first (Joey, Dec 27, 2026). ATLAS stays as it is and can stay open, but only one of the two should play at a time: each wants the Scarlett for itself.

   ```
   & { $ErrorActionPreference='Stop'; $n='\\100.100.152.72\documents'; $f="$n\code\atlas_app\atlas-for-windows\ATLAS Canary.exe"; $t="$env:LOCALAPPDATA\Programs\ATLAS Canary"; try { if (Get-Process 'ATLAS Canary' -ErrorAction SilentlyContinue) { throw 'ATLAS Canary is open. Close it, then paste this again.' }; if (-not (Test-NetConnection '100.100.152.72' -Port 445 -InformationLevel Quiet -WarningAction SilentlyContinue)) { throw 'the NAS does not answer. Is Tailscale on?' }; if (-not [IO.File]::Exists($f)) { New-PSDrive NAS FileSystem $n -Credential ([pscredential]::new((Read-Host 'Your name on the NAS'),(Read-Host 'Your password there' -AsSecureString))) | Out-Null }; New-Item $t -ItemType Directory -Force | Out-Null; Copy-Item $f $t -Force; Start-Process "$t\ATLAS Canary.exe" '--start-menu' -Wait; Start-Process "$t\ATLAS Canary.exe" -RedirectStandardError "$t\first-run.txt"; 'Done. ATLAS Canary opens now.' } catch { Write-Host "It stopped: $($_.Exception.Message)" -ForegroundColor Red } }
   ```

Then in ATLAS Canary: sign in to Navidrome, and put a key for GitHub into Settings, GitHub key. It keeps both by itself and shares nothing with ATLAS. The key that ATLAS on the PC has will do; GitHub shows a key only once, so if it is not at hand, make another in the same way. From then on each Canary comes in by itself. The music, the hearts, the playlists and the Inbox are the real ones: what is changed or deleted in Canary is changed or deleted.

To take it off again: close it, delete the folder `%LOCALAPPDATA%\Programs\ATLAS Canary` and "ATLAS Canary" in the Start menu.

**What Windows may show.** ATLAS has no signature, which costs money. Copied like this, Windows should still open it without a question, because its warnings are for files that a browser or the Explorer brought. So:

| What you see | What to do |
| --- | --- |
| Nothing for some seconds at the first start | Wait. Windows Defender looks a new program over |
| "Your IT administrator requires a security scan of this item" | Wait. It is the same, and nobody administers your PC |
| "Oops, something went wrong. Please report this bug" in red, right after pasting | Nothing has run. Close PowerShell, open it anew, and paste again |
| "Windows protected your PC", or "Open File - Security Warning" | Press "Don't run" or "Cancel", and send the words. They should not come this way |
| "Do you want to allow this app to make changes to your device?" | Press "No", and send the words. ATLAS needs no administrator |
| Windows Defender "found threats", or a question from the firewall | Allow nothing, and send the words |

If ATLAS does not open, or goes away again, this shows what it wrote down:

   ```
   Get-Content "$env:LOCALAPPDATA\Programs\ATLAS\first-run.txt"
   ```

**What ATLAS costs the processor.** With a song that has words and Now playing on show, this in PowerShell. It was 92.2% at first and is 36.9% since the evening of Dec 26:

   ```
   & { $look={ $h=@{}; Get-CimInstance Win32_Process -Filter "Name='ATLAS.exe' OR Name='msedgewebview2.exe'" | Where-Object { $_.Name -eq 'ATLAS.exe' -or $_.CommandLine -like '*\local.atlas.desktop\EBWebView*' } | ForEach-Object { $h["$($_.ProcessId) $($_.CreationDate.Ticks)"]=[double]$_.KernelModeTime+$_.UserModeTime }; $h }; $a=& $look; $w=[Diagnostics.Stopwatch]::StartNew(); if (-not $a.Count) { 'ATLAS is not open. Open it, then paste this again.'; return }; 'Measuring for 30 seconds ...'; Start-Sleep 30; $b=& $look; $s=$w.Elapsed.TotalSeconds; $sum=0; foreach ($k in $b.Keys) { $sum+=$b[$k]-[double]$a[$k] }; "ATLAS took $([Math]::Round($sum/1e5/$s,1))% of one processor core over $([Math]::Round($s)) seconds ($($b.Count) processes)" }
   ```

**To decide:** exclusive mode is on from the start. While ATLAS plays, other programs on the PC are silent, and a pause of a second gives them the sound back. The switch is in Settings, Sound. **I would leave it on:** it is what makes Windows bit-perfect. It stays on until Joey says otherwise.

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
| `tools/nas-try-windows.sh` | The app as a real Windows program: it is built with MinGW, a free compiler, and runs in Wine. `sound` plays through exclusive mode and compares every bit. `walk` starts ATLAS, signs in to a throwaway Navidrome, plays, presses the window's keys and leaves pictures; `walk finished` does it with the program made as fast as the one for the PC. `update` has ATLAS take a new version of itself from a pretend GitHub, and go back to the one before when that one does not work |
| `tools/nas-build-windows.sh` | The finished program itself: that it needs nothing Windows 11 does not have, and starts alone in an empty folder |
| `tools/nas-check-windows.sh` | A type-check against Microsoft's own kind of Windows, which the PC's compiler makes |
| `tools/nas-show-pages.sh --chromium` | The pages in Chromium, which WebView2 is made of |
| `tools/nas-check-ps1.sh` | The scripts for PowerShell can be read by it, and name the Rust side as the NAS does, also when Git for Windows checked the files out |

**What the walk found,** which no other check had: Windows drew light scroll bars with arrows that took room from the page (now they lie over it, as on the Mac), F11 did nothing while What's new was open, and a press on one of the window's keys took the keyboard away from the page.

**What a review of the whole branch found** (Dec 26), against Microsoft's documentation, because Wine is kinder than Windows. All of it is put right. The ones that would have been felt most:

- Windows would never have offered its places on the screen over the enlarge key: the invisible window there was not switched on all the way.
- A music video opened while a song plays could have stayed silent, because it asked for the sound before the song had let go of it.
- The three keys would have been pale, and Across the room would never have come, because the page has the keyboard and not the window around it.
- Switching exclusive mode off during an album changed nothing until the album was over.
- A new version that does not start would have taken the place of the one that does. Now it is tried first.

**Three checks fail now and then, and not because of Windows:** `news-room-bar` in WebKit, where What's new can open before the check presses its key; `library` in WebKit, where Settings can stay out of reach of its key; and the map's in Chromium, which ask whether the map still glides a moment after it was let go. The last two fail without this branch's work too. The NAS draws the map without a graphics chip, so slowly that the glide is over by then.

**What Wine has not,** so only the PC can show it: the panel for what plays, snapping and its layouts, the taskbar, a sound card, and how fast the map is.

## What should work

| What | Why it should | To see |
| --- | --- | --- |
| Signing in | The password goes to Windows' Credential Manager. In Wine it is still signed in after closing and opening | |
| Covers, songs and videos in the pages | The pages use `http://media.localhost` on Windows, and the rules for what a page may load allow it | That a jump within a song or a video works: it is asked for in parts |
| Playing | Bit for bit through exclusive mode in Wine, and through shared mode when that is switched off | With the Scarlett: that it has no gaps between songs, and does not crackle. Which kinds of number it takes depends on its driver |
| Another device chosen in Windows, or one that is unplugged | The engine looks for that by itself, as on the Mac | All of it |
| The queue, downloads, settings | Folders of the app's own under `AppData`. The file names that were looked at suit Windows | That they are there after a restart |
| Keyboard | Every shortcut of the pages takes Ctrl where the Mac has Command. The browser's own keys are switched off (`browserAcceleratorKeys` in `app/tauri.conf.json`): F5 and Ctrl+Shift+R would load the page anew, Ctrl+P print it, and F3 and F7 are a browser's too. Its menu comes only where something is typed, for cut, copy and paste | That Ctrl+F, Ctrl+K and Ctrl+R still do what the page does with them, and that cut, copy and paste work in a field, by key and by menu |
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
| **Updates** | As on the Mac: page updates come by themselves, and a new app takes the old one's place when ATLAS closes. For that `update.json` gets a "windows" beside its "mac". Before a new app is taken it is started once, with nothing to do: one that does not start on this PC is left out, and Settings says so | `app/src/update.rs`, `engine/src/updates.rs` |
| **Words** | "Credential Manager" where the Mac says keychain, "taskbar" where it says Dock | `app/ui/app.js`, `engine/src/keys.rs` |
| **The menu bar** | There is none. Settings are on Ctrl and comma, and in the app. The mini player opens from the player bar, and with Ctrl, Shift and M | |
| **The window's place** | It opens where it was left, as large as it was, and fills the screen when it did. The Mac sees to that by itself. Where its screen is gone it stands in the middle of the main one, and it is never larger than its screen. Kept in `window.json`, beside `mini.json` | `engine/src/place.rs`, `app/src/main.rs` |
| **AirPlay** | ATLAS speaks with the speakers itself. One that goes away makes the song wait at its place, and nothing goes on out loud somewhere else. While it plays to one the PC does not go to sleep by itself. Put to sleep by hand, it goes on where the speaker stopped | `engine/src/airplay.rs`, `engine/src/player.rs` |
| **The mini player** | Its corners are as round as those of every window on Windows 11, which is less than on the Mac | `app/src/pc.rs`, `app/ui/mini.css` |
| **Scroll bars** | They lie over the page and show while it is scrolled, as on the Mac. Windows' usual ones are light, always there, and take room | `app/tauri.conf.json`, `app/ui/app.css` |
| **The mini player's pin** | On the Mac a pinned one stays when ATLAS is hidden. Windows hides no app as a whole. The nearest thing is Windows and D, which shows the desktop, and a window like this one should stay then, pinned or not, as Microsoft [describes it](https://devblogs.microsoft.com/oldnewthing/20040527-00/?p=39153). Then the pin changes nothing there. To see | |
| **Closing the large window with the mini player open** | It hides, as on the Mac. The mini player's own key brings it back, and so does opening ATLAS again | |
| **The map's opening after a restart** | Whether ATLAS runs for the first time since Windows was started is known by a key in the registry that Windows keeps in memory only (`engine/src/started.rs`). It is gone after a restart, and after a shutdown that is a quick one (Fast Startup), as the user is signed out then. In Wine: the first run says yes, the next one no, and after a restart yes again | That it plays once after the PC was off, and not when ATLAS is closed and opened |
| **Fonts to pick for an artist** | Most in the list come with a Mac. Only those that are there are offered | |

## The order

1. The release with the six tabs, and update 66. Done.
2. Everything that needs no PC. Done, but for what the PC will show.
3. The first build for the PC. Done.
4. An hour of use on the PC. Done on Dec 26: it runs, with three faults.
5. **What is different gets put right,** the small things first. Done for what came out of the first hour: Joey looked again on Dec 26, and all was right. A flaw in the design itself goes to the main chat, so that every version gets the same cure.
6. It goes out with the next update that has a new Mac app, and does not wait for Swift (Joey, Dec 26).

## Where it is built

**On the NAS. Joey, Dec 26: "Yes, on the NAS".** Before that it was to be small updates on the PC and large ones on GitHub, because the NAS was thought unable to build it. It has no Microsoft compiler, but MinGW does it too, and Rust supports both.

**How:** `tools/nas-build-windows.sh <file.zip>`, the twin of `tools/package-mac.sh`. It takes about a minute, builds only what is committed, and takes its turn with the other checks. The program has everything in it, Microsoft's loader for the web view too (`tools/mingw/loader.c` says how). Before it is packed it is looked through: that it asks for nothing Windows 11 does not have, and that it is not one for trying. Then it is started once in Wine, alone in an empty folder.

**How it gets to the PC.** The first one by hand, from the folder `atlas-for-windows` on the NAS (the list at the top). After that by itself, as on the Mac: the app knows how to take a new ATLAS from `update.json`, signed with the same key as the Mac's, and to put itself in its place. The first one can do that already. It needs the key for GitHub in Settings for it, as the Mac did. `tools/publish.py` puts it there. ATLAS Canary does the same from a branch of its own.

**If it runs badly on the PC,** the first plan comes back. It is all there: `tools/package-windows.ps1` builds the same app on a PC with Microsoft's compiler, and `tools/github/windows-app.yml` has GitHub do it. Both are written, and neither was ever run on Windows. GitHub gives a free account $12 of building a month in private repositories; a minute on Windows takes $0.010 of it, a minute on a Mac $0.062, and when it is gone GitHub stops, because paid use is blocked (its docs, Dec 24, 2026).

**Why a line for PowerShell, and not a drag with the mouse** (looked up on Dec 26, 2026, not tried on a PC). What the Explorer copies from an address with dots gets the mark of a download, and an unsigned program with that mark is stopped by a warning. What PowerShell copies gets none. The line asks for the sign-in itself, because the window that PowerShell has for that often does not show up in Windows 11's Terminal. It is one line, because Terminal warns of several, and because several go on after one of them has failed. `tools/nas-check-ps1.sh` reads the lines from this page and checks that PowerShell understands them.

**The processor's number** counts ATLAS and the web view's processes. Windows' own share for drawing the window is not in it, nor is the Mac's in the Mac's number. People report that Windows 11 counts a program's time too low, so compare it with another day on the same PC, and with the Mac only roughly.

## The play/pause key of the keyboard

The Mac tells a program that the key was pressed. Windows never does. It says Play or Pause, by what the program told it last. ATLAS told it twice a second, so of ten quick presses a second three quarters came as a word that asked for what was so already, and did nothing (measured on the NAS with the real engine and a pretend Windows, Dec 26, 2026).

- **After each press Windows is told at once** how things stand (`system_controls` in `app/src/main.rs`).
- Under a music video the same rule holds. There Windows was told that the song stands, so its Play is the key.
- **A word that asks for what is so already is the key once more,** as long as Windows can't know better: it was told something else last, or heard of the change less than a quarter second ago. After that a Pause is a Pause: earphones that are taken out send one, also when the music stands.
- **Less than 60 ms after the last press it is the same press:** a key that is held down.
- The rule is `Heard` in `engine/src/system.rs`, with tests in which Windows hears late.

Joey tried ten fast presses, ten slower ones and a key held down on the PC on Dec 26: all right.

## The mini player's window

Tauri makes room for a frame around a window that is to have a shadow. Windows keeps that room out of sight on a window whose size can be changed, and draws it white on one like the mini player's. So this window asks for no shadow, and gets it from Windows together with the round corners. The page fills its corners, and Windows cuts them. In Wine the window is now as large as its page, in both forms; it draws neither round corners nor shadows, so those are seen on the PC only. Joey looked on Dec 26: all right.

## What Now playing costs

Joey's PC, Dec 26: 92.2% of a processor core, against 46.6% on the Mac. Measured on the NAS in Chromium with the PC's kind of web view, by the browser's own processes and without the graphics chip's part. The numbers are for comparing with each other, not with the PC's.

**The cause:** the web view puts the whole window together anew for every frame in which anything moves. The words asked for every frame of the screen, 144 a second on a fast one. Two transitions did the same without being noticed: a word that rises when it is sung, and the line under the card in the queue.

| A song with words, share of a core | Before | Now |
| --- | --- | --- |
| A screen with 144 frames a second | 79% | 51% |
| One with 60 | 37% | 32% |
| 144, words timed by the line | 35% | 26% |
| 144, no words | 21% | 13% |

The finished state was measured once more, words timed one by one, at an hour when the NAS was slower: 166% before and 130% now at 144, 103% and 84% at 60. That is a fifth less, not a third.

**On the PC it is 36.9% now** (Joey, Dec 26), 60% less than before. That is more than the NAS had promised, and it is not known whether both were measured with the same song, nor how fast the screen is.

- **One clock** for the words and the light (`inStep` in `app/ui/sung.js`). Nothing asks for a frame that nothing is drawn in, and a screen with more than 100 a second has every second or third one. Up to 100 nothing changes. The Mac has 60.
- **The light** is worked out in half the time, with the same result: 1.9 million numbers compared, and no difference. This helps the Mac too.
- **The line in the queue** takes a small step with each answer of the engine's, four a second, and slides only after a jump.
- **What an eye could notice, if it looks for it:** on a screen with 120 or 144 frames a second the light on the words moves in 60 or 72 steps a second, as on the Mac, and not in 120 or 144. The queue's line moves in steps of less than half a dot.
- **Left as it is, because it would show:** the soft blur on the lines that are not being sung, which is the next largest part (30% of all the work before these changes, counted in instructions), and the glide from one line to the next. Not needed at 36.9%.

## Exclusive mode, for bit-perfect

In shared mode, the usual one, Windows mixes what all programs play and takes it to one rate. Nothing is bit-perfect then. In exclusive mode ATLAS has the device to itself, at the song's own rate and in the device's own kind of number, and nothing is converted.

- **It is tried first,** and shared mode is the way back: when it is switched off, when another program has the device, or when the device is not given to one program. The player bar says which it is, and why.
- **Other programs are silent meanwhile.** A pause of a second gives the device back, and a music video gets it at once. Going on takes it again with the very next sample. To take it can last a third of a second or more, so until Dec 26 (it was given back after a quarter second then) Play and Pause in quick turns gave hardly any music in between. A device that was at another rate meanwhile gets a third of a second of silence first, as at a song's start.
- **When it can't be had again after a pause,** because it was unplugged or another program keeps it, the song goes on from its place on whatever there is.
- **The switch in Settings** counts from the next song on.
- **The volume in ATLAS** still works. Below full the bar says that it is not bit-perfect, as on the Mac.
- **The rules** are in `engine/src/alone.rs` and tested on the NAS. The talking to Windows is in `engine/src/exclusive.rs`.
- **A second way to open it:** most drivers tell the program when they want more. For one that does not, ATLAS looks by the clock.
