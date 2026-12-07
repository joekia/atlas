"""
engtitles: English names next to foreign titles, the way Narjo and Feishin show them: "ラブソング (Love Song)".

The real title stays as it is. The English name goes in a tag of its own, which Navidrome adds to the title in
brackets (its Subsonic.AppendAlbumVersion and Subsonic.AppendSubtitle settings, both on by default):
  album -> albumversion: ALBUMVERSION (ID3 TXXX:ALBUMVERSION, MP4 ----:com.apple.iTunes:ALBUMVERSION). Navidrome
           reads it before the MusicBrainz album comment (beets' albumdisambig), so it shows instead of that.
  song  -> subtitle: beets' own field (ID3 TIT3, Vorbis SUBTITLE). This plugin adds the MP4 tag
           (----:com.apple.iTunes:SUBTITLE), which beets doesn't write on its own.
$album and $title never change, so beets never renames a folder for this and animated covers keep working.

Where the English names come from: a MusicBrainz pseudo-release, a translated tracklist that MusicBrainz links to the
album's release ("transl-tracklisting"). One in English, or in Latin letters with no language set, counts; a
transliteration into another language (romaji, say) doesn't. For albums without one, Atlas's Rename sheet has an
English name field per album and per song, which writes the same tags through beets.

On import: an album whose title or song titles aren't in Latin letters gets its English names, when MusicBrainz has
them. A name already set is never replaced, and a MusicBrainz hiccup never stops an import.
By hand:
  beet engtitles -p QUERY   preview only
  beet engtitles QUERY      fill in what's missing and write the tags
  beet engtitles -f QUERY   also replace names that are already set

Config (config.yaml):
  pluginpath: /config/beets/plugins
  plugins: [..., engtitles]
  engtitles:
    auto: yes        # look them up on import
"""
import json
import os
import re
import time
import unicodedata
import urllib.error
import urllib.request

from beets import config as beets_config
from beets.plugins import BeetsPlugin
from beets.ui import Subcommand

UUID = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$", re.I)
UA = "beets-engtitles/1.0 ( https://beets.io )"
FIELDS = ("albumversion", "subtitle")
_last = [0.0]


def register_fields():
    """The albumversion tag, and the MP4 subtitle tag beets' subtitle field lacks. Safe to call more than once:
    atlas_beets.py calls it too, so Atlas can write English names whether or not the plugin is switched on."""
    import mediafile
    from beets import library
    if "albumversion" not in set(mediafile.MediaFile.fields()):
        mediafile.MediaFile.add_field("albumversion", mediafile.MediaField(
            mediafile.MP3DescStorageStyle("ALBUMVERSION"),
            mediafile.MP4StorageStyle("----:com.apple.iTunes:ALBUMVERSION"),
            mediafile.StorageStyle("ALBUMVERSION"),
            mediafile.ASFStorageStyle("WM/AlbumVersion"),
        ))
    library.Item._media_fields.add("albumversion")
    sub = mediafile.MediaFile.__dict__.get("subtitle")
    if sub is not None and not any(isinstance(s, mediafile.MP4StorageStyle) for s in sub._styles):
        sub._styles = tuple(sub._styles) + (mediafile.MP4StorageStyle("----:com.apple.iTunes:SUBTITLE"),)


def foreign(s):
    """True when s has a letter that isn't Latin: ラブソング, Монолит, 醜奴兒. Symbols and digits don't count."""
    for ch in s or "":
        if ch.isalpha() and not unicodedata.name(ch, "").startswith("LATIN"):
            return True
    return False


def same(a, b):
    return " ".join((a or "").casefold().split()) == " ".join((b or "").casefold().split())


def mb_base():
    """MusicBrainz as beets is set up to reach it (musicbrainz.host / https), or a stand-in for tests."""
    if os.environ.get("ENGTITLES_MB_URL"):
        return os.environ["ENGTITLES_MB_URL"].rstrip("/")
    host, https = "musicbrainz.org", True
    try:
        mb = beets_config["musicbrainz"]
        host = mb["host"].as_str() if mb["host"].exists() else host
        https = mb["https"].get(bool) if mb["https"].exists() else https
    except Exception:
        pass
    return "%s://%s/ws/2" % ("https" if https or host == "musicbrainz.org" else "http", host)


def mb_get(path, timeout=15):
    """One MusicBrainz request, at most one a second (MusicBrainz's limit), one retry on 503."""
    for attempt in (0, 1):
        wait = _last[0] + (1.1 if attempt == 0 else 3.0) - time.time()
        if wait > 0:
            time.sleep(wait)
        _last[0] = time.time()
        req = urllib.request.Request(mb_base() + path, headers={"User-Agent": UA, "Accept": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                return json.loads(r.read().decode("utf-8"))
        except urllib.error.HTTPError as e:
            if e.code != 503 or attempt:
                raise
    return None


def english_release(mbid):
    """The English names MusicBrainz has for a release: {"id", "album", "rec": {recording id: title},
    "pos": {(disc, track): title}, "lang"}, or None when it has no English pseudo-release."""
    rel = mb_get("/release/%s?inc=release-rels&fmt=json" % mbid)
    cands = []
    for r in (rel or {}).get("relations") or []:
        if r.get("type") == "transl-tracklisting" and r.get("direction") == "forward" and (r.get("release") or {}).get("id"):
            p = r["release"]
            lang = (p.get("text-representation") or {}).get("language")
            if lang in (None, "", "eng"):
                cands.append((lang != "eng", p["id"]))     # English first, then ones with no language set
    for _, pid in sorted(cands):
        p = mb_get("/release/%s?inc=recordings&fmt=json" % pid)
        if not p:
            continue
        lang = (p.get("text-representation") or {}).get("language")
        rec, pos, titles = {}, {}, [p.get("title") or ""]
        for m in p.get("media") or []:
            for t in m.get("tracks") or []:
                title = t.get("title") or ""
                titles.append(title)
                if (t.get("recording") or {}).get("id"):
                    rec[t["recording"]["id"]] = title
                pos[(m.get("position") or 1, t.get("position") or 0)] = title
        if lang == "eng" or not any(foreign(x) for x in titles):
            return {"id": pid, "album": p.get("title") or "", "rec": rec, "pos": pos, "lang": lang or ""}
    return None


def plan(album, items, found, force=False):
    """What English names to set, from what MusicBrainz has: {"album": name or None, "items": [(item, name)]}.
    Only for foreign titles, only names that say something new, and only where none is set (unless force)."""
    out = {"album": None, "items": []}
    if not found:
        return out
    en = (found.get("album") or "").strip()
    if en and foreign(album.album) and not same(en, album.album) and not foreign(en) \
            and (force or not (album.get("albumversion") or "").strip()):
        if not same(en, album.get("albumversion") or ""):
            out["album"] = en
    per_disc = beets_config["per_disc_numbering"].get(bool)
    order = sorted(found["pos"])
    for n, item in enumerate(sorted(items, key=lambda i: (i.disc or 1, i.track or 0))):
        name = found["rec"].get(item.mb_trackid or "")      # pseudo-releases share the release's recordings
        if name is None:
            if len(order) == len(items):                         # otherwise the same place in the tracklist
                name = found["pos"][order[n]]
            elif per_disc:
                name = found["pos"].get((item.disc or 1, item.track or 0))
        name = (name or "").strip()
        if not name or not foreign(item.title) or same(name, item.title) or foreign(name):
            continue
        if (item.get("subtitle") or "").strip() and not force:
            continue
        if not same(name, item.get("subtitle") or ""):
            out["items"].append((item, name))
    return out


def apply(album, changes):
    """Store the names in the library (the album's on its tracks too). Returns the items whose tags need writing."""
    touched = {}
    if changes["album"]:
        album["albumversion"] = changes["album"]
        album.store(inherit=True)
        touched = {i.id: i for i in album.items()}
    for item, name in changes["items"]:
        item.load()
        item.subtitle = name
        item.store()
        touched[item.id] = item
    return list(touched.values())


class EngTitlesPlugin(BeetsPlugin):
    def __init__(self):
        super().__init__()
        self.config.add({"auto": True})
        register_fields()
        if self.config["auto"].get(bool):
            self.import_stages = [self.imported]
            self.register_listener("import_task_files", self.write_asis)

    def lookup(self, album, items, force=False):
        mbid = (album.mb_albumid or "").strip()
        if not UUID.match(mbid):
            return None, plan(album, items, None)
        if not (foreign(album.album) or any(foreign(i.title) for i in items)):
            return None, plan(album, items, None)
        found = english_release(mbid)
        return found, plan(album, items, found, force)

    def imported(self, session, task):
        """Import stage: after beets has added the album, before it writes the files, so the names land in the
        tags with everything else."""
        album = getattr(task, "album", None) if task.is_album else None
        if album is None:
            return
        try:
            items = list(album.items())
            found, changes = self.lookup(album, items)
        except Exception as e:
            self._log.info("couldn't ask MusicBrainz for English names: {}", e)
            return
        if not (changes["album"] or changes["items"]):
            return
        apply(album, changes)
        self._log.info("English names from MusicBrainz for {}: {} album, {} song(s)",
                       album.album, 1 if changes["album"] else 0, len(changes["items"]))
        if not task.apply:
            task.engtitles_write = True

    def write_asis(self, session, task):
        """An as-is import (beets writes no tags then): write just the English-name tags."""
        if not getattr(task, "engtitles_write", False) or not session.config["write"].get(bool):
            return
        from mediafile import MediaFile
        for item in task.imported_items():
            item.load()
            try:
                f = MediaFile(item.path)
                for k in FIELDS:
                    v = item.get(k) or ""
                    if v:
                        setattr(f, k, v)
                f.save()
                item.mtime = item.current_mtime()
                item.store()
            except Exception as e:
                self._log.warning("couldn't write English names to {}: {}", item.path, e)

    def commands(self):
        cmd = Subcommand("engtitles", help="add English names from MusicBrainz pseudo-releases")
        cmd.parser.add_option("-p", "--pretend", action="store_true", help="show what would change, write nothing")
        cmd.parser.add_option("-f", "--force", action="store_true", help="replace English names already set")

        def run(lib, opts, args):
            albums = n_alb = n_trk = 0
            for album in lib.albums(args):
                items = list(album.items())
                try:
                    found, changes = self.lookup(album, items, opts.force)
                except Exception as e:
                    print("%s - %s: couldn't ask MusicBrainz (%s)" % (album.albumartist, album.album, e))
                    continue
                if not (changes["album"] or changes["items"]):
                    continue
                albums += 1
                print("%s - %s  [pseudo-release %s]" % (album.albumartist, album.album, found["id"]))
                if changes["album"]:
                    n_alb += 1
                    print("  album: %s (%s)" % (album.album, changes["album"]))
                for item, name in changes["items"]:
                    n_trk += 1
                    print("  %d-%02d  %s (%s)" % (item.disc or 1, item.track or 0, item.title, name))
                if not opts.pretend:
                    for item in apply(album, changes):
                        item.try_write()
            print("%d album(s), %d album name(s), %d song name(s) %s." % (
                albums, n_alb, n_trk, "would be set" if opts.pretend else "set"))

        cmd.func = run
        return [cmd]
