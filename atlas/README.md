# Atlas on Claude Code: setup, step by step

This folder is the code for Atlas and Library Doctor, as a git repo, plus the tools that put changes on the NAS.
Claude Code reads `CLAUDE.md` (your ground rules and how releases work) at the start of every session.

How a change reaches the NAS from now on: Claude Code changes the code and runs the checks, builds a release
package straight into the media share, and gives you one install command. You paste it in the TrueNAS shell and
paste the output back, just like the packages so far.

## Once, on the Mac

**1. Install Apple's command line tools (git and Python 3; free).** Open Terminal and run:

```
xcode-select --install
```

If it says they're already installed, that's fine.

**2. Put the repo in place.** With `atlas-repo.tgz` in Downloads:

```
mkdir -p ~/Code && tar xzf ~/Downloads/atlas-repo.tgz -C ~/Code && cd ~/Code/atlas && git log --oneline
```

You should see two commits: the code as it is on the NAS now (contact1), and the first change waiting to go out.

**3. Mount the media share** (if it isn't already): Finder, Cmd+K, `smb://100.100.152.72/media`. It shows up as
`/Volumes/media`.

**4. Open it in Claude Code.** In the Claude app, open the Code tab and pick the `~/Code/atlas` folder. Send:

> Read CLAUDE.md and TODO.md, run the checks, then set up the NAS backup remote.

It runs `python3 tests/run.py` (everything should pass) and makes a backup copy of the repo on the media share:
`git init --bare /Volumes/media/code/atlas.git`, `git remote add nas /Volumes/media/code/atlas.git`,
`git push nas --all`. Optional, for the fullest checks: `brew install python@3.12 node` (Claude Code can walk you
through Homebrew if you don't have it).

## Once, on the NAS: confirm it matches the repo

Paste this read-only command in the TrueNAS shell. It only reads files and prints checksums:

```
sudo bash -c 'cd /mnt/Main/apps/beets/config/beets || exit 1; for f in scripts/atlas.py scripts/library_doctor.py scripts/doctor_inbox.py scripts/doctor_intake.py scripts/doctor_lyrics.py scripts/doctor_playlists.py scripts/atlas_beets.py plugins/genrecap.py plugins/engtitles.py scripts/animated_cover.py scripts/cover_upgrade.py scripts/fixcover.py; do if [ -f "$f" ]; then s=$(sha256sum "$f" | cut -c1-64); else s=none; fi; echo "$s  $f"; done; if [ -d atlas/app6 ]; then s=$(cd atlas/app6 && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64); else s=none; fi; echo "$s  atlas/app6/"'
```

Paste the output into Claude Code. It should say **The NAS matches deploy/nas-state.json (contact1)**.

## The first release: dupes1

Send Claude Code: **Release dupes1.** It's the small wording fix for Doctor's Duplicate albums page, and it proves the
whole loop. Claude Code builds `dupes1.tgz` into the media share and gives you the install command. Paste it in the
TrueNAS shell, paste the output back. If the output ends with `Done: dupes1`, Claude Code records it, commits and
pushes. If it says `STOP:`, nothing changed on the NAS.

## After that

Ask for what you want ("fix the duplicate pick", "next thing on the list"). Claude Code follows `CLAUDE.md`:
read-only check when it needs facts from the NAS, change, checks, release, you paste, it records.

## Where the code is kept

- `~/Code/atlas` on the Mac: the working copy.
- `/Volumes/media/code/atlas.git`: the backup remote on the NAS (the media share isn't snapshotted).
- `/mnt/Main/apps/beets/config/beets/repo-backups/<release>.bundle`: every install also saves a full copy of the repo
  in beets' config folder, which the daily snapshots cover. To restore: `git clone <bundle> atlas`.

## Undo

Every release prints its own undo command: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-NAME.sh`.
It puts back exactly what that release replaced, and refuses if a later release changed the same files. Paste its
output into Claude Code so the record goes back too.
