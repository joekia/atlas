"""
genrecap: tidy genres without Last.fm.

Takes the genres beets already has (from MusicBrainz or from the downloaded files),
fixes capitalisation, drops anything not on your genre list, removes duplicates,
and keeps only the top few (MusicBrainz lists genres most-voted first).

Runs automatically on every import, as an import stage: after beets has added the album to the library and before
it writes the files, so the tidy genres are what ends up in the tags. (Until Dec 4, 2026 it listened to
import_task_apply. beets 2.14 sends that before the album exists, then copies MusicBrainz's lowercase genres onto
the new album and its tracks, so the files kept them.) beets writes tags only when it applied a match, so for an
album imported as-is genrecap writes the genre tag itself (that tag only) once the files are in place. Can also be
run by hand:
  beet genrecap -p QUERY   preview only
  beet genrecap QUERY      apply and write tags to the files

Config (config.yaml):
  pluginpath: /config/beets/plugins
  plugins: [..., genrecap]
  genrecap:
    count: 3
    whitelist: /config/beets/genres.txt
"""
import os

from beets.plugins import BeetsPlugin
from mediafile import MediaFile
from beets.ui import Subcommand

SPECIAL = {
    "idm": "IDM", "edm": "EDM", "ebm": "EBM", "r&b": "R&B", "uk": "UK", "us": "US",
    "dnb": "DnB", "j-pop": "J-Pop", "k-pop": "K-Pop", "c-pop": "C-Pop",
    "j-rock": "J-Rock", "k-rock": "K-Rock", "lo-fi": "Lo-Fi", "hi-nrg": "Hi-NRG",
    "nyc": "NYC", "dj": "DJ", "mpb": "MPB", "aor": "AOR",
}
SMALL = {"and", "of", "the", "n", "&", "a", "in", "on"}


def nice(genre):
    """'indie pop' -> 'Indie Pop', 'idm' -> 'IDM', 'drum and bass' -> 'Drum and Bass'."""
    key = genre.strip().lower()
    if key in SPECIAL:
        return SPECIAL[key]
    words = []
    for i, w in enumerate(key.split()):
        if w in SPECIAL:
            words.append(SPECIAL[w])
        elif i > 0 and w in SMALL:
            words.append(w)
        else:
            words.append("-".join(p[:1].upper() + p[1:] for p in w.split("-")))
    return " ".join(words)


def as_list(value):
    if not value:
        return []
    if isinstance(value, str):
        return [v for v in (s.strip() for s in value.replace(",", ";").split(";")) if v]
    return [v for v in value if v]


class GenreCapPlugin(BeetsPlugin):
    def __init__(self):
        super().__init__()
        self.config.add({"count": 3, "whitelist": "", "auto": True})
        self.whitelist = set()
        path = self.config["whitelist"].as_str()
        if path and os.path.isfile(path):
            with open(path, encoding="utf-8") as fh:
                self.whitelist = {ln.strip().lower() for ln in fh if ln.strip()}
        if self.config["auto"].get(bool):
            self.import_stages = [self.imported]
            self.register_listener("import_task_files", self.write_asis)

    def clean(self, genres, typed=False):
        """typed: genres Joey set himself at import (the Inbox's genre field). Those keep every genre and only get
        their capitals fixed."""
        seen, keys = set(), []
        for g in as_list(genres):
            k = g.strip().lower()
            if k and k not in seen:
                seen.add(k)
                keys.append(k)
        if typed:
            return [nice(k) for k in keys]
        if self.whitelist:
            allowed = [k for k in keys if k in self.whitelist]
            if allowed:  # never wipe an album's genres just because none are on the list
                keys = allowed
        return [nice(k) for k in keys[: self.config["count"].get(int)]]

    def imported(self, session, task):
        """Import stage: tidy the new album's genres (storing the album gives its tracks the same ones), then any
        track whose own genres still differ, and a single track imported on its own."""
        sets = session.config["set_fields"].get() or {}
        typed = "genres" in sets or "genre" in sets
        changed = False
        album = getattr(task, "album", None) if task.is_album else None
        if album is not None:
            new = self.clean(album.get("genres"), typed)
            if new != as_list(album.get("genres")):
                album.genres = new
                album.store()
                changed = True
        for item in task.imported_items():
            item.load()
            new = self.clean(item.get("genres"), typed)
            if new != as_list(item.get("genres")):
                item.genres = new
                item.store()
                changed = True
        if changed and not task.apply:
            task.genrecap_write = True

    def write_asis(self, session, task):
        """After beets put the files in place: for an as-is import (beets writes no tags then), write the tidy genres
        into each file's genre tag, and nothing else."""
        if not getattr(task, "genrecap_write", False) or not session.config["write"].get(bool):
            return
        for item in task.imported_items():
            item.load()
            try:
                f = MediaFile(item.path)
                f.genres = as_list(item.get("genres"))
                f.save()
                item.mtime = item.current_mtime()
                item.store()
            except Exception as e:
                self._log.warning("couldn't write genres to {}: {}", item.path, e)

    def commands(self):
        cmd = Subcommand("genrecap", help="tidy genres: fix capitals, keep the top few")
        cmd.parser.add_option("-p", "--pretend", action="store_true",
                              help="show changes without saving")

        def run(lib, opts, args):
            changed = 0
            for album in lib.albums(args):
                old = as_list(album.get("genres"))
                new = self.clean(old)
                if new == old:
                    continue
                changed += 1
                print(f"{album.albumartist} - {album.album}: "
                      f"{'; '.join(old)}  ->  {'; '.join(new)}")
                if not opts.pretend:
                    album.genres = new
                    album.store()
                    for item in album.items():
                        item.try_write()
            print(f"{changed} album(s) {'would change' if opts.pretend else 'updated'}.")

        cmd.func = run
        return [cmd]
