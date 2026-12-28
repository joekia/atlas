"""Talk a vibe (vibe1), the numbers: what a build writes down, how songs are scored and picked, and the model itself.

  bash tools/nas-check.sh      (it needs numpy, so it runs in Atlas's image with Atlas's packages)

The songs here lie on a small made-up map: its first number says sad (+) or happy (-), its second slow or fast, and a text
is put there by its words. With the real model's files at /model (atlas/vibe/model on the NAS) it is held against what
AudioMuse's own copy of it says.
"""
import json
import os
import sqlite3
import sys
import tempfile
import time

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_vibe as V  # noqa: E402

bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


rng = np.random.default_rng(7)
HOME = tempfile.mkdtemp(prefix="atlas-vibe-sound-")
os.makedirs(os.path.join(HOME, "vibe", "model"))
open(os.path.join(HOME, "vibe", "model", "words.bin"), "w").close()
LANDS = {"a0": "GB", "a1": "GB", "a2": "US", "a3": "US", "a4": "JP", "a5": "SE", "a6": "US", "a7": "GB", "a8": "FR", "a9": "US"}
PAGES = {a: {"country": c, "area": {"name": c}, "begin-area": {"name": "Leeds"} if a == "a1" else None} for a, c in LANDS.items()}
PAGES["a3"]["gender"] = "Female"
PAGES["p1"], PAGES["p2"] = {"gender": "Female"}, {"gender": "Male"}
tracks, albums, prints = {}, {}, {}
for n in range(300):                    # 10 artists, 3 albums each, 10 songs on each
    a, alb = "a%d" % (n // 30), "l%d" % (n // 10)
    mood, pace = (1 if n % 2 else -1), (1 if n % 4 < 2 else -1)
    albums.setdefault(alb, {"key": alb, "nd": "ND" + alb, "title": "Album " + alb, "artist": "Artist " + a, "artists": [(a, "Artist " + a)],
                            "year": 1990 + n // 10, "addedTs": 5})
    tracks["t%d" % n] = {"key": "t%d" % n, "nd": "s%d" % n, "title": "Song %d" % n, "artist": "Artist " + a, "artists": [(a, "Artist " + a)], "album": alb,
                         "genres": ["Shoegaze"] if n // 30 == 4 else ["Rock"], "len": 200.0, "credits": []}
    v = rng.normal(0, .15, 512).astype("<f4")
    v[0], v[1], v[10 + n // 30] = mood, pace, .6
    prints["s%d" % n] = (v, rng.normal(0, 1, 200).astype("<f4"))
artists = {a: {"id": a, "name": "Artist " + a, "en": ""} for a in LANDS}
artists["a4"]["name"] = "Panchiko"
tracks["t5"]["credits"] = [["p1", "Ann", "Vocals", "lead vocals"], ["p2", "Bob", "Vocals", "background vocals"]]
tracks["t6"]["credits"] = [["p2", "Bob", "Vocals", ""]]
tracks["t7"]["credits"] = [["p1", "Ann", "Vocals", ""], ["p2", "Bob", "Vocals", ""]]
tracks["t9"]["title"], tracks["t11"]["title"] = "Song 1 (live)", "Interlude"       # t9 is another version of t1
tracks["t13"]["len"] = 20.0
tracks["t299"]["nd"] = ""               # Navidrome doesn't have this one
del prints["s15"]
told = []


def build(heard):
    V.gather(HOME, tracks, albums, artists, lambda i: PAGES.get(i, {}), heard, lambda *a: told.append(" ".join(map(str, a))))
    return V.Songs(os.path.join(HOME, "vibe", "songs.npz"))


def away():
    raise OSError("permission denied for table clap_embedding")


songs = build(lambda: prints)
at = {r[0]: i for i, r in enumerate(songs.rows)}
check("a build writes down every song Navidrome has", len(songs.rows) == 299 and "s299" not in at, len(songs.rows))
check("and says how many it knows by their sound", "298 of them by their sound" in told[-1], told[-1])
check("who sings: the lead's word, not the choir's", songs.rows[at["s5"]][10] == "woman", songs.rows[at["s5"]])
check("a man, and both", (songs.rows[at["s6"]][10], songs.rows[at["s7"]][10]) == ("man", "both"))
check("an artist who is a woman sings her own songs", songs.rows[at["s95"]][10] == "woman")
check("a song nobody has listened to sounds like its album", not songs.heard[at["s15"]] and float(songs.clap[at["s15"]] @ songs.clap[at["s16"]]) > 0)
again = build(away)
check("when AudioMuse is silent the sounds stay", again.heard.sum() == 298 and np.allclose(again.clap, songs.clap, atol=1e-3), told[-2:])
check("and the log says why", any("permission denied" in t for t in told))
tracks["t0"]["title"] = "Song 0 new name"
check("a new build has new names", build(lambda: {}).rows[0][1] == "Song 0 new name")
PLACE = os.path.join(HOME, "vibe", "songs.npz")
check("no copy is left lying about", os.listdir(os.path.join(HOME, "vibe")).count("songs.tmp.npz") == 0)
V.gather(HOME, {}, albums, artists, PAGES.get, lambda: {}, lambda *a: None)
check("a build without songs changes nothing", len(V.Songs(PLACE).rows) == 299)


# ---- asked, with a made-up model

class Toy:
    asked = 0

    def __init__(self, folder):
        pass

    def common(self, word):
        return True

    def __call__(self, text):
        Toy.asked += 1
        v = np.zeros(512, np.float32)
        v[0] = sum(w in text for w in ("sad", "sorrow", "gloomy")) - sum(w in text for w in ("happy", "joyful", "cheerful"))
        v[1] = sum(w in text for w in ("slow", "downtempo")) - sum(w in text for w in ("fast", "uptempo"))
        v[500] = .1
        return v / np.linalg.norm(v)


V.Model, REAL = Toy, V.Model
ND = os.path.join(HOME, "navidrome.db")
con = sqlite3.connect(ND)
con.execute("create table annotation (user_id text, item_id text, item_type text, play_count integer, play_date datetime, rating integer, starred bool, starred_at datetime)")
now = time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime())
con.executemany("insert into annotation values ('u', ?, 'media_file', ?, ?, 0, ?, null)",
                [("s%d" % n, 5 if n < 100 else 0, ("2025-01-02 03:04:05.123456+00:00", 1735787045123)[n % 4 > 1] if n < 50 else (now, int(time.time() * 1000))[n % 4 > 1],
                  n % 10 == 0) for n in range(200)])               # text up to Navidrome 0.65, milliseconds since 0.66
con.commit()
con.close()
vibe = V.Vibe(HOME, ND, lambda *a: told.append(" ".join(map(str, a))))


def ask(words, **more):
    code, d = vibe.post(dict(more, words=words))
    assert code == 200, (code, d, told[-3:])
    return d, [int(s["id"][1:]) for s in d["songs"]]


by = lambda got: [n // 30 for n in got]
d, got = ask("sad")
check("sad gives 25 sad songs", len(got) == 25 and all(n % 2 for n in got), got)
check("two by an artist, or three", max(map(by(got).count, set(by(got)))) <= 3, by(got))
check("never two by one artist in a row", all(a != b for a, b in zip(by(got), by(got)[1:])), by(got))
check("the same words give the same songs", ask("sad")[1] == got)
check("more of it is other songs", not set(ask("sad", seen=["s%d" % n for n in got])[1]) & set(got))
check("no scrap, nothing too short, one version of a song", not {11, 13} & set(ask("sad", count=60)[1]) and len({1, 9} & set(ask("sad", count=60)[1])) < 2)
check("happy and slow has both", all(n % 2 == 0 and n % 4 < 2 for n in ask("happy, slow")[1]))
d, got = ask("not sad")
check("not sad is happy here", d["parts"][0]["not"] and all(n % 2 == 0 for n in got))
d, got = ask("British, sad, slow", off=[":mood:sad"])
check("only from Britain", set(by(got)) <= {0, 1, 7}, by(got))
check("a part that is switched off is told and not used", d["parts"][1].get("off") and any(n % 2 == 0 for n in got), d["parts"])
check("either of two countries will do", set(by(ask("Japanese or Swedish, sad")[1])) == {4, 5})
check("not from there", not set(by(ask("sad, not American")[1])) & {2, 3, 6, 9})
check("where somebody was born counts for a town", set(by(ask("sad songs from Leeds")[1])) == {1})
d, got = ask("Brazilian, sad")
check("a country nobody is from is passed over and said", d["parts"][0].get("none") and len(got) == 25, d["parts"])
check("alone it gives nothing", ask("Brazilian")[1] == [])
d, got = ask("like Panchiko")
check("like a band has some of theirs and others", d["parts"][0]["label"] == "Panchiko" and by(got).count(4) in (2, 3, 4, 5) and len(set(by(got))) > 4, by(got))
check("by a band is theirs only", set(by(ask("songs by Panchiko")[1])) == {4})
d, got = ask("like The Smiths")
check("a band that isn't here is named", d["missing"] == ["The Smiths"] and got == [], d)
check("not like a band leaves theirs out", 4 not in by(ask("sad, nothing like Panchiko")[1]))
d, got = ask("shoegaze")
check("a genre: the songs tagged with it first", by(got).count(4) >= 3, by(got))
check("not a genre: none of them", 4 not in by(ask("no shoegaze, sad", count=60)[1]))
check("a genre nobody is tagged with is a guess, and says so", ask("reggae")[0]["parts"][0].get("guess") is True)
check("years are the album's", {1990 + n // 10 for n in ask("sad, 1994 to 1998")[1]} <= set(range(1994, 1999)))
check("a woman sings: nobody known to be a man", 6 not in ask("a woman singing", count=60)[1] and 3 in by(ask("a woman singing")[1]))
check("each song's length: over 3 minutes is most of them", len(ask("sad, over 3 minutes")[1]) == 25 and ask("sad, over 3 minutes")[0]["parts"][1]["label"] == "Over 3 minutes")
check("never heard", all(n >= 100 for n in ask("sad songs I've never heard")[1]))
check("not heard for long", all(n < 50 for n in ask("sad songs I haven't heard in a while")[1]))
check("when a song was last played is read in both of Navidrome's ways", {when for i, (_n, when, _l) in vibe.heard().items() if int(i[1:]) < 50} == {1735787045})
check("loved", all(n % 10 == 0 for n in ask("songs I love")[1]) and ask("songs I love")[1])
check("20 songs are 20", len(ask("20 sad songs")[1]) == 20)
check("an hour is an hour", 3400 <= 200 * len(ask("an hour of sad songs")[1]) <= 3800)
check("as many as asked for", len(ask("sad", count=7)[1]) == 7)
check("nothing said, nothing given", ask("")[1] == [] and ask("a playlist")[1] == [])
d, got = ask("sad, slow")
check("each song says what it fits best", all(set(s["fits"]) <= {0, 1} for s in d["songs"]) and any(len(s["fits"]) == 2 for s in d["songs"]))
os.rename(ND, ND + ".away")
check("without Navidrome's database the sounds still work", len(ask("sad")[1]) == 25)
n = Toy.asked
ask("sad")
check("a description is worked out once", Toy.asked == n, Toy.asked - n)
build(lambda: prints)
check("a new build is picked up", len(ask("sad")[1]) == 25 and vibe.stamp == os.stat(PLACE).st_mtime_ns)
for n in (21, 51, 81):
    tracks["t%d" % n]["len"] = 150.0
build(lambda: prints)
check("under 3 minutes is only what is shorter", sorted(ask("sad songs under 3 minutes")[1]) == [21, 51, 81] and ask("sad songs under 3 minutes")[0]["left"] == 0, ask("sad songs under 3 minutes")[1])
check("and none of it when that is refused", not {21, 51, 81} & set(ask("sad, no short songs", count=60)[1]))
check("nobody's words are in the log", not any("Panchiko" in t or "Brazilian" in t for t in told))

# ---- the real one
FILES = "/model"
if not os.path.exists(os.path.join(FILES, "words.bin")):
    print("  skipped the model itself: its files aren't at", FILES)
else:
    model = REAL(FILES)
    for text, ids, first in json.loads(open(os.path.join(ROOT, "tests", "vibe_words.json"), encoding="utf-8").read()):
        got = model(text)
        check("the model reads %s as AudioMuse's does" % ascii(text[:40]), model.ids(text) == ids and np.allclose(got[:len(first)], first, atol=6e-4),
              (model.ids(text) == ids, got[:len(first)]))
    near = lambda a, b: float(model(a) @ model(b))
    check("sad is nearer to sorrow than to joy", near("a sad song", "a sorrowful, melancholic song") > near("a sad song", "a joyful, cheerful song"))
    check("palace is an everyday word, Lovejoy's name isn't", model.common("palace") and not model.common("panchiko"))
print("%d wrong" % len(bad) if bad else "Talk a vibe picks well.")
sys.exit(1 if bad else 0)
