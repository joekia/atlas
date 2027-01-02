"""Run the local checks before any commit that changes code and before make_release.

  python3 tests/run.py

1. Python files compile (server, doctor, deploy, tools, tests).
2. Node checks the app's syntax and tests history search, animated covers and the lyrics clock.
   These checks are skipped with a note if Node isn't installed.
3. The NAS app builds, and how it compares with what's on the NAS (deploy/nas-state.json).
4. README's fingerprint command is current.
5. Doctor's pick between duplicate albums (tests/test_dupes.py), which albums the Inbox calls copies of the one coming
   in (tests/test_inbox_copies.py; tests/beets/inbox_twins.sh does it with real beets), songs of one album that came one
   by one becoming one Inbox folder (tests/test_bundles.py; tests/beets/inbox_bundle.sh with real beets), Doctor's "It's fine" (tests/test_fine.py), the
   wishlist's deepcrate hand-off against a fake deepcrate (tests/test_wishlist.py), downloads stuck in slskd's
   complete folder (tests/test_stuck.py), the Soulseek page's server side against a fake slskd
   (tests/test_soulseek.py), Atlas building again after the library changes (tests/test_rebuild.py),
   the animated cover script finding Apple Music's token (tests/test_amtoken.py), and the Playlists page's song states
   and mass wishlist (tests/test_playlists.py), Spotify playlists read from a link and imported
   (tests/test_spotify_playlists.py, tests/test_doctor_playlists.py; tests/navidrome/playlists.sh runs Doctor's part
   against a real Navidrome from tools/nas-check.sh), new releases by your artists from a fake MusicBrainz
   (tests/test_releases.py), the quick add page and its MusicBrainz matches (tests/test_quickadd.py), how Atlas serves the app (tests/test_serve.py), each song's musical key
   (tests/test_songkeys.py; tests/beets/songkeys.sh writes real files from tools/nas-check.sh), who
   made each song (tests/test_credits.py), and the readable
   names Doctor gives AudioMuse's mood playlists (tests/test_moodlists.py), the folders of playlists Atlas keeps
   for the desktop app (tests/test_folders.py), the videos, photos and logos of its artists' pages against a fake Apple
   Music (tests/test_looks.py), music videos (tests/test_videos.py), what there is to read about albums and artists (tests/test_stories.py), that only
   MusicBrainz gets the contact address (tests/test_contact.py), English names reaching Doctor
   (tests/test_english_api.py), releases refusing Impeccable's live mode (tests/test_release_guard.py), the
   home page and the two greys every page wears (tests/test_lab.py), live lyrics: where the song is and
   Navidrome's lyrics as TTML (tests/test_lyrics.py), and fixcover and fixanimcover asking which album and which
   edition (tests/test_fixcover.py), old listens going into Navidrome once (tests/test_nd_history.py), and the earlier
   versions of Navidrome's playlists (tests/test_playlist_memory.py; tests/navidrome/memory.sh does it with a real one), moments, the seconds in songs
   the desktop app keeps (tests/test_moments.py; the same memory.sh), and Talk a vibe reading what somebody writes
   (tests/test_vibe.py; tests/vibe_sound.py has the numbers, from tools/nas-check.sh), and the way between two songs
   (tests/test_way.py; tests/way_sound.py has the numbers, from there too), and how lyrics in another script sound
   (tests/test_readings.py), finding a song by a line of its words (tests/test_words.py), and
   repairing one song (tests/test_repair_api.py; tests/navidrome/repair.sh does the swap with a real Navidrome),
   an album's settings (tests/test_album.py; tests/beets/album_names.sh, album_cover.sh and album_stop.sh with real beets and files,
   tests/navidrome/album.sh with a real Navidrome), the songs of an album's release that aren't here (tests/test_whole_album.py),
   ATLAS Connect (tests/test_connect.py), the one Daily mix of all devices (tests/test_daily_mix.py), what the desktop app's backup gets and never gets (tests/test_backup.py),
   the Opus copies for a phone that takes the whole library with it (tests/test_copies.py),
   English under foreign lyrics (tests/test_english_lyrics.py), and an artist's best known songs
   (tests/test_topsongs.py).
6. The deploy tools, end to end on a fake NAS (tests/test_deploy.py).
"""
import glob
import json
import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "deploy"))
import nashash  # noqa: E402

bad = 0


def step(title):
    print("\n== " + title, flush=True)


step("Python compiles")
PARSE = "import sys\nfor f in sys.argv[1:]:\n    compile(open(f, encoding='utf-8').read(), f, 'exec')"


def new_python():
    """Atlas and Doctor run Python 3.12 in their containers, and Doctor uses 3.12-only syntax."""
    for name in ("python3.14", "python3.13", "python3.12", "python3"):
        exe = shutil.which(name)
        if exe:
            r = subprocess.run([exe, "-c", "import sys; print(sys.version_info >= (3, 12))"], capture_output=True, text=True)
            if r.stdout.strip() == "True":
                return exe
    return None


def compile_with(exe, files):
    global bad
    for f in files:
        r = subprocess.run([exe, "-c", PARSE, f], capture_output=True, text=True)
        if r.returncode:
            print("  FAIL", os.path.relpath(f, ROOT), (r.stderr.strip().splitlines() or [""])[-1])
            bad += 1


compile_with(sys.executable, sorted(sum((glob.glob(os.path.join(ROOT, p)) for p in ("deploy/*.py", "tools/*.py", "tests/*.py")), [])))
py12 = new_python()
nas_code = sorted(glob.glob(os.path.join(ROOT, "server", "*.py")) + glob.glob(os.path.join(ROOT, "doctor", "*.py"))
                  + glob.glob(os.path.join(ROOT, "plugins", "*.py")) + glob.glob(os.path.join(ROOT, "scripts", "*.py")))
if py12:
    compile_with(py12, nas_code)
    print("  done (server and doctor checked with %s)" % py12)
else:
    print("  server/ and doctor/ skipped: they need Python 3.12 or newer (brew install python@3.12; on the NAS: bash tools/nas-check.sh). The installer still checks them inside the containers.")

step("JavaScript syntax and behaviour")
node = shutil.which("node")
if not node:
    print("  skipped: node isn't installed (brew install node; on the NAS: bash tools/nas-check.sh)")
else:
    for f in sorted(glob.glob(os.path.join(ROOT, "app", "js", "*.js"))):
        r = subprocess.run([node, "--check", f], capture_output=True, text=True)
        if r.returncode:
            print("  FAIL", os.path.relpath(f, ROOT), r.stderr.strip().splitlines()[-1:])
            bad += 1
    for test in ("album_id.js", "history_search.js", "inbox_replace.js", "live_cover.js", "lyrics_clock.js"):
        step(test)
        r = subprocess.run([node, os.path.join(ROOT, "tests", test)], cwd=ROOT)
        if r.returncode:
            print("  FAIL", test)
            bad += 1

step("App builds")
r = subprocess.run([sys.executable, os.path.join(ROOT, "tools", "build.py"), "nas"], cwd=ROOT, capture_output=True, text=True)
if r.returncode:
    print("  FAIL tools/build.py nas\n" + r.stderr)
    bad += 1
else:
    state = json.load(open(os.path.join(ROOT, "deploy", "nas-state.json")))
    same = nashash.tree_sha(os.path.join(ROOT, "dist-nas")) == state["app"]
    print("  built dist-nas; " + ("same as the NAS (%s)" % state["release"] if same else "differs from the NAS: there are app changes not released yet"))

step("README's fingerprint command is current")
r = subprocess.run([sys.executable, os.path.join(ROOT, "deploy", "fingerprint.py")], capture_output=True, text=True)
if r.stdout.strip() and r.stdout.strip() in open(os.path.join(ROOT, "README.md")).read():
    print("  done")
else:
    print("  FAIL README.md doesn't contain the command deploy/fingerprint.py prints; update it")
    bad += 1

for title, test in (("Doctor's pick between duplicate albums", "test_dupes.py"),
                    ("Which albums the Inbox calls copies, and what Replace may put in the trash", "test_inbox_copies.py"),
                    ("Which songs of a playlist's Get all may go in with one press", "test_getall.py"),
                    ("Songs of one album that came one by one are one import, and can be taken apart", "test_bundles.py"),
                    ("Doctor's \"It's fine\" and its Undo", "test_fine.py"),
                    ("The wishlist follows each download (fake deepcrate)", "test_wishlist.py"),
                    ("Downloads stuck in slskd's complete folder", "test_stuck.py"),
                    ("The Soulseek page talks to slskd for Atlas (fake slskd)", "test_soulseek.py"),
                    ("Atlas builds again after the library changes", "test_rebuild.py"),
                    ("The animated cover script finds Apple Music's token", "test_amtoken.py"),
                    ("Playlists: what's in the library, and the mass wishlist", "test_playlists.py"),
                    ("Spotify playlists: reading a link, Import, the hand-over to Doctor (fake Spotify)", "test_spotify_playlists.py"),
                    ("Doctor keeps imported playlists filled in Navidrome (fake Navidrome)", "test_doctor_playlists.py"),
                    ("New releases: the daily MusicBrainz pass over your artists (fake MusicBrainz)", "test_releases.py"),
                    ("Quick add: the /add page, and a MusicBrainz match for what was added as is (fake MusicBrainz)", "test_quickadd.py"),
                    ("How Atlas serves the app: listens apart, 304s, gzip, the 404 page", "test_serve.py"),
                    ("Each song's musical key: Atlas's copy, the fill-in's rules, \"It's fine\" carried over", "test_songkeys.py"),
                    ("Who made each song, kept for the desktop app", "test_credits.py"),
                    ("Readable names for AudioMuse's mood playlists", "test_moodlists.py"),
                    ("Folders of playlists, kept for the desktop app", "test_folders.py"),
                    ("Videos, photos and logos for artists' pages in the desktop app", "test_looks.py"),
                    ("What there is to read about albums and artists (fake Apple Music and Wikipedia)", "test_stories.py"),
                    ("An artist's best known songs, and the ListenBrainz token (fake ListenBrainz)", "test_topsongs.py"),
                    ("Only MusicBrainz gets the contact address", "test_contact.py"),
                    ("English names reach Doctor from the app", "test_english_api.py"),
                    ("Releases refuse to ship Impeccable's live mode", "test_release_guard.py"),
                    ("The home page and the two greys every page wears", "test_lab.py"),
                    ("Live lyrics: where the song is, and Navidrome's lyrics as TTML", "test_lyrics.py"),
                    ("fixcover and fixanimcover ask which album and which edition", "test_fixcover.py"),
                    ("Old listens into Navidrome: no overlap, nothing sent on, the undo (fake Navidrome)", "test_nd_history.py"),
                    ("Music videos: which file is which song's, what plays, how it is handed over", "test_videos.py"),
                    ("The helper beside Vidarr: whose turn it is, and putting a video in its place", "test_videofill.py"),
                    ("Earlier versions of Navidrome's playlists: what is kept, thinned out, found again (fake Navidrome)", "test_playlist_memory.py"),
                    ("Moments: kept once, taken away for good, found again with the song (fake Navidrome)", "test_moments.py"),
                    ("Talk a vibe: what somebody writes, read into parts, and the API before it is set up", "test_vibe.py"),
                    ("From here to there: what may be asked, and the API before there are songs", "test_way.py"),
                    ("How lyrics in another script sound", "test_readings.py"),
                    ("Finding a song by a line of its words, with Navidrome's ids", "test_words.py"),
                    ("An album's settings: which album, whether Navidrome has read it, who is asked outside", "test_album.py"),
                    ("The whole album: which songs of a release are missing, and how they stand on the wishlist", "test_whole_album.py"),
                    ("Repairing one song: the search, the one file, how it stands (fake slskd)", "test_repair_api.py"),
                    ("ATLAS Connect: which device plays what, and commands between them", "test_connect.py"),
                    ("One Daily mix for all devices: two at once, another one, an Atlas that was started again", "test_daily_mix.py"),
                    ("ATLAS Backup: what is handed out, and that no sign-in ever is", "test_backup.py"),
                    ("The Opus copies: made once, told by their sound, handed out to a phone over days", "test_copies.py"),
                    ("English under foreign lyrics: which songs, what a player is told, the translator's helper (a made-up model)", "test_english_lyrics.py")):
    step(title)
    r = subprocess.run([sys.executable, os.path.join(ROOT, "tests", test)], cwd=ROOT)
    bad += 1 if r.returncode else 0

step("Deploy tools on a fake NAS")
r = subprocess.run([sys.executable, os.path.join(ROOT, "tests", "test_deploy.py")], cwd=ROOT)
bad += 1 if r.returncode else 0

print("\nAll checks passed." if not bad else "\n%d check(s) failed." % bad)
sys.exit(1 if bad else 0)
