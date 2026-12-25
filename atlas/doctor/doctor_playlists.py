"""Navidrome playlists that Atlas asks for (spotplay1, Doctor 2.20.0).

Atlas has no Navidrome login; Doctor has one (ND_USER, ND_PASS). So when Joey imports a playlist on Atlas's Playlists
page, Atlas writes atlas/nd-playlists.json: for each imported playlist, its name and the Navidrome ids of its songs
that are in the library, in the playlist's order. Atlas rewrites it after every build, so songs that reach the library
later are in it too. Each pass, Doctor makes each playlist once and keeps it filled:

- a playlist it hasn't made yet is created with Atlas's songs, under the playlist's name (with " (Spotify)" or a
  number added when Navidrome already has a playlist by that name);
- while nobody has changed it in Navidrome, it's rewritten to Atlas's list, so the order follows the playlist;
- once it has been changed in Navidrome (a song taken out, moved or added by hand), Doctor only adds songs it never
  put in before, and never takes anything out. A song it adds goes behind the one it follows in Atlas's list, which is
  where the desktop app kept its place (plgap1): added at the end first, then moved, so nothing is lost when the move
  fails;
- once it has been deleted in Navidrome, Doctor leaves it deleted, until Atlas imports it again.

A playlist's own cover (atlas/playlists/covers/<key>.jpg, what Atlas's page shows) goes along once (plcovers2): when the
playlist is made, or when the cover comes later. Never over a picture that is there already, and never a second time, so
one Joey takes off or changes in Navidrome or the desktop app stays that way.

Doctor never deletes a playlist and never touches one it didn't make. What it did goes to
library-doctor/nd-playlists.json, which Atlas shows on the playlist's page.
"""
import json
import os
import re
import threading
import time
import traceback

NOT_FOUND = 70          # Subsonic's "the requested data was not found"
PASS_EVERY = 900        # look at the playlists every 15 minutes even when Atlas's list hasn't changed
RETRY = 300             # sooner after something went wrong
KEY = re.compile(r"[A-Za-z0-9_-]{1,64}")


class Failed(Exception):
    pass


def load(path):
    try:
        with open(path, encoding="utf-8") as f:
            d = json.load(f)
    except (OSError, ValueError):
        return None
    return d if isinstance(d, dict) else None


def save(path, d):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False, indent=1)
    os.replace(path + ".tmp", path)


def stamp(t):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))


def ok(r):
    """Navidrome's answer, or Failed with its message."""
    if not isinstance(r, dict) or r.get("status") != "ok":
        err = (r or {}).get("error") or {} if isinstance(r, dict) else {}
        raise Failed(err.get("message") or "Navidrome said no")
    return r


def free_name(name, source, taken):
    """The playlist's name, or the first of "name (Spotify)", "name (Spotify) 2", … that Navidrome doesn't have yet."""
    name = (name or "Playlist").strip()[:200] or "Playlist"
    if name not in taken:
        return name
    alt = "%s (%s)" % (name, source) if source else "%s (imported)" % name
    if alt not in taken:
        return alt
    n = 2
    while "%s %d" % (alt, n) in taken:
        n += 1
    return "%s %d" % (alt, n)


def songs_of(p):
    out = []
    for s in p.get("songs") or []:
        if isinstance(s, str) and s and s not in out:
            out.append(s)
    return out


def spot(songs, new, there):
    """Where a new song goes in a changed playlist: in front of the place this gives, None for the end. `songs` is Atlas's
    list, `there` the playlist as [(place, song id), ...]."""
    at = songs.index(new)
    places = {}
    for place, s in there:
        places.setdefault(s, place)
    before = next((places[s] for s in reversed(songs[:at]) if s in places), None)
    if before is not None:
        return next((place for place, _ in there if place > before), None)
    return next((places[s] for s in songs[at + 1:] if s in places), None)


def put_in_place(tracks, move, pid, songs, new):
    """Move the songs that were just added at the end to where they belong. tracks(pid) gives [(place, song id), ...] from
    1, move(pid, place, before) puts the song at a place in front of another. Both are Navidrome's own API: a song whose
    file is away keeps its place there. What can't be moved stays at the end. Returns how many moved."""
    n = 0
    for s in new:
        there = tracks(pid)
        if not there or s not in songs:
            break
        mine = max((place for place, x in there if x == s), default=None)
        to = spot(songs, s, [(place, x) for place, x in there if place != mine])
        if mine is not None and to is not None and to < mine:
            move(pid, mine, to)
            n += 1
    return n


def cover_file(covers, key):
    """The JPEG Atlas keeps as this playlist's cover, or None when there is none."""
    if not covers or not KEY.fullmatch(key):
        return None
    try:
        with open(os.path.join(covers, key + ".jpg"), "rb") as f:
            data = f.read()
    except FileNotFoundError:
        return None
    return data if data.startswith(b"\xff\xd8\xff") else None


def give_cover(st, key, covers, pictured, picture, now):
    """Put the playlist's cover on it in Navidrome, once. pictured(pid) says whether it has a picture of its own,
    picture(pid, data) puts one on. st["cover"] is when that was settled, st["coverBy"] whose picture it has: "atlas",
    or "own" when there was one already. A failure is kept as "coverError" and tried again on the next pass; the songs
    are fine, so it isn't the playlist's error."""
    if st.get("cover") or st.get("gone") or not st.get("id"):
        return
    try:
        data = cover_file(covers, key)
        if data:
            by = "own"
            if not pictured(st["id"]):
                picture(st["id"], data)
                by = "atlas"
            st.update(cover=stamp(now), coverBy=by)
        st.pop("coverError", None)
    except (OSError, ValueError, KeyError, TypeError) as e:
        st["coverError"] = "%s %s" % (e.__class__.__name__, getattr(e, "code", "") or "")
        print("playlists: a cover didn't go to Navidrome (%s)" % st["coverError"].strip(), flush=True)


def sync(call, want, done, now=None, tracks=None, move=None, covers=None, pictured=None, picture=None):
    """One pass. call(method, params) gives Navidrome's subsonic-response, which may say "failed". want is Atlas's
    file, done is what Doctor did up to now (its own file). tracks and move are for put_in_place; covers (a folder),
    pictured and picture for give_cover. Returns the new done."""
    now = time.time() if now is None else now
    old = (done or {}).get("playlists") if isinstance((done or {}).get("playlists"), dict) else {}
    out = {}
    names = None
    for p in (want or {}).get("playlists") or []:
        if not isinstance(p, dict) or not p.get("key"):
            continue
        key, songs = str(p["key"]), songs_of(p)
        st = dict(old.get(key) or {})
        st.pop("stopped", None)
        if st.get("since") != p.get("since"):
            # Imported (again). A playlist Doctor made and that's still there is kept; one that was deleted in
            # Navidrome is made afresh.
            st = {"since": p.get("since")} if st.get("gone") or not st.get("id") else dict(st, since=p.get("since"))
        try:
            if st.get("gone"):
                pass
            elif not st.get("id"):
                if names is None:
                    lists = (ok(call("getPlaylists", {})).get("playlists") or {}).get("playlist") or []
                    names = {str(x.get("name")) for x in lists if isinstance(x, dict)}
                name = free_name(p.get("name"), p.get("source"), names)
                made = ok(call("createPlaylist", {"name": name, "songId": songs}))
                nid = (made.get("playlist") or {}).get("id")
                if not nid:
                    raise Failed("Navidrome made the playlist but didn't say its id")
                names.add(name)
                st.update(id=str(nid), name=name, made=stamp(now), wrote=songs, sent=list(songs))
                if p.get("comment"):
                    ok(call("updatePlaylist", {"playlistId": st["id"], "comment": str(p["comment"])[:500]}))
            else:
                r = call("getPlaylist", {"id": st["id"]})
                if isinstance(r, dict) and r.get("status") != "ok" and (r.get("error") or {}).get("code") == NOT_FOUND:
                    st["gone"] = stamp(now)
                else:
                    pl = ok(r).get("playlist") or {}
                    cur = [str(e.get("id")) for e in pl.get("entry") or [] if isinstance(e, dict)]
                    st["name"] = str(pl.get("name") or st.get("name") or "")
                    sent = list(st.get("sent") or [])
                    if not st.get("edited") and cur == st.get("wrote"):
                        if cur != songs:
                            ok(call("createPlaylist", {"playlistId": st["id"], "songId": songs}))
                        st["wrote"] = songs
                        sent += [s for s in songs if s not in sent]
                    else:
                        st["edited"] = True
                        new = [s for s in songs if s not in sent and s not in cur]
                        if new:
                            ok(call("updatePlaylist", {"playlistId": st["id"], "songIdToAdd": new}))
                            if tracks and move:
                                try:
                                    put_in_place(tracks, move, st["id"], songs, new)
                                except (OSError, ValueError, KeyError, TypeError) as e:
                                    print("playlists: %d new songs stay at the end (%s)" % (len(new), e.__class__.__name__), flush=True)
                        st["wrote"] = cur + new
                        sent += new
                    st["sent"] = sent
            st["count"] = len(st.get("wrote") or [])
            st.pop("error", None)
        except Failed as e:
            st["error"] = "Navidrome: %s" % e
        except (OSError, ValueError) as e:
            st["error"] = "Couldn't talk to Navidrome (%s)" % e.__class__.__name__
        if pictured and picture and not st.get("error"):
            give_cover(st, key, covers, pictured, picture, now)
        st["at"] = stamp(now)
        out[key] = st
    for key, st in old.items():
        if key not in out and isinstance(st, dict):
            # Atlas stopped keeping this one. Remember it, so importing it again carries on with the same playlist.
            out[key] = dict(st, stopped=st.get("stopped") or stamp(now))
    return {"v": 1, "at": stamp(now), "playlists": out}


def worker(call, logged_in, want_path, done_path, tracks=None, move=None, pictured=None, picture=None, sleep=time.sleep):
    """Run a pass when Atlas's list changes, every PASS_EVERY seconds anyway, and sooner after a failure. Nothing is
    asked of Navidrome until Atlas has written a list. The covers are beside that list."""
    covers = os.path.join(os.path.dirname(want_path), "playlists", "covers")
    last_mt, last_at, again = None, 0.0, PASS_EVERY
    while True:
        try:
            mt = os.path.getmtime(want_path) if os.path.exists(want_path) else None
            if mt is not None and (mt != last_mt or time.time() - last_at > again):
                done = load(done_path) or {}
                if not logged_in():
                    new = dict(done, v=1, off=True, at=stamp(time.time()))
                else:
                    new = sync(call, load(want_path) or {}, done, None, tracks, move, covers, pictured, picture)
                    new.pop("off", None)
                save(done_path, new)
                last_mt, last_at = mt, time.time()
                bad = any(isinstance(s, dict) and s.get("error") for s in (new.get("playlists") or {}).values())
                again = RETRY if bad else PASS_EVERY
        except Exception:
            traceback.print_exc()
            last_at, again = time.time(), RETRY
        sleep(30)


def start(call, logged_in, want_path, done_path, tracks=None, move=None, pictured=None, picture=None):
    threading.Thread(target=worker, args=(call, logged_in, want_path, done_path, tracks, move, pictured, picture), daemon=True).start()
