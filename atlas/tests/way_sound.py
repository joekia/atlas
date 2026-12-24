"""From here to there (way1), the numbers: which songs lie between two others, and what is said about them.

  bash tools/nas-check.sh      (it needs numpy, so it runs in Atlas's image with Atlas's packages)

The libraries here are made up by tools/way_numbers.py: their shape is known, so it is known what a good way is.
"""
import os
import shutil
import sqlite3
import sys
import tempfile
import time

os.environ["OPENBLAS_NUM_THREADS"] = "2"            # as in Atlas itself
import numpy as np  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path[:0] = [os.path.join(ROOT, "server"), os.path.join(ROOT, "tools")]
import atlas_vibe as V  # noqa: E402
import atlas_way as W  # noqa: E402
import way_numbers as N  # noqa: E402

bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


HOME = tempfile.mkdtemp(prefix="atlas-way-sound-")
os.makedirs(os.path.join(HOME, "vibe"))
PLACE, ND = os.path.join(HOME, "vibe", "songs.npz"), os.path.join(HOME, "navidrome.db")
told = []
log = lambda *a: told.append(" ".join(map(str, a)))
vibe = V.Vibe(HOME, ND, log)
way = W.Way(vibe, ND, log)


def navidrome(songs):
    """Navidrome's database as far as it is read here: {id: (title, whether its file is away)}."""
    for end in ("", "-wal", "-shm"):
        if os.path.exists(ND + end):
            os.remove(ND + end)
    con = sqlite3.connect(ND)
    con.execute("pragma journal_mode=wal")
    con.execute("create table media_file (id text, title text, missing bool)")
    con.executemany("insert into media_file values (?, ?, ?)", [(i, *x) for i, x in songs.items()])
    con.commit()
    con.close()


def opened(changed=lambda rows, clap, tone: None):
    """The library that was made last, with something changed in it, and in Navidrome too."""
    facts, clap, tone = V.opened_songs(PLACE)
    changed(facts["songs"], clap, tone)
    N.write(PLACE, facts["songs"], clap, tone)
    os.utime(PLACE, ns=(time.time_ns(), time.time_ns()))
    navidrome({r[0]: (r[1], False) for r in facts["songs"]})
    return way.open()


def ask(first, last, code=200, **more):
    got, d = way.post(dict(more, **{"from": "s%d" % first, "to": "s%d" % last}))
    if got != code:
        raise SystemExit("asked %s, got %s %s, %s" % ((first, last, more), got, d, told[-3:]))
    return (d, [int(s["id"][1:]) for s in d["songs"]]) if code == 200 else d


def goes_there(got):
    """Whether each of these songs sounds more like the last one than the song before it does."""
    x = W.alike(way.open()[0], got[:-1], [got[-1]])[:, 0]
    return bool((np.diff(x) > 0).all())


def rules_hold(got, rows):
    near = [set(rows[a][3]) & set(rows[b][3]) for a, b in zip(got, got[1:])]
    albums = [rows[i][4] for i in got]
    return len({V.once(rows[i]) for i in got}) == len(got) and not any(near) and max(map(albums.count, albums)) <= 2


# ---- how good it is, against songs at random and the straight line
print("around a ring")
N.shape(PLACE, 3000, "ring")
m = N.compare(PLACE, 15, 40, graph=False)
check("its largest step is far smaller than the straight line's", m["Atlas"]["largest"] < .5 * m["straight line"]["largest"], m)
check("and it never goes back, which that does", m["Atlas"]["back"] == 0 < m["straight line"]["back"])
check("no step goes far along at once", m["Atlas"]["along"] < .2 < m["straight line"]["along"], m["Atlas"])
check("its steps are about alike", m["Atlas"]["spread"] < .1 and m["Atlas"]["spread"] < m["straight line"]["spread"], m["Atlas"])
print("like a real library")
N.genres(PLACE, 4000)
m = N.compare(PLACE, 15, 40, graph=False)
check("half as large at the most, and few jumps", m["Atlas"]["largest"] < .6 * m["straight line"]["largest"] and m["Atlas"]["jumps"] < .5 * m["straight line"]["jumps"], m)
check("no song comes in every fourth way", m["Atlas"]["often"] <= 10, m["Atlas"])

# ---- the rules, on many pairs
songs, ground = opened()
rows, ways = songs.rows, []
for a, b in N.pairs(ground, 25, seed=9):
    d, got = ask(a, b, count=25)
    ways.append((a, b, d, got))
check("the first and the last are the ones picked", all((g[0], g[-1]) == (a, b) for a, b, _, g in ways))
whole = [w for w in ways if len(w[3]) == 25]
check("nearly all have as many as asked for, and the others say so", len(whole) >= 21 and all("Only" in d["word"] for *_, d, g in ways if len(g) < 25), [len(g) for *_, g in ways])
fifteen = [ask(a, b, count=15)[1] for a, b, *_ in ways]
check("all of them do with fifteen", all(len(g) == 15 and goes_there(g) for g in fifteen), [len(g) for g in fifteen])
check("no song twice, nobody twice in a row, two of an album at most", all(rules_hold(g, rows) for *_, g in ways))
check("each is further along than the one before", all(x["along"] < y["along"] for _, _, d, _ in ways for x, y in zip(d["songs"], d["songs"][1:])))
check("and sounds more like the last song than the one before", all(goes_there(g) for *_, g in ways), sum(not goes_there(g) for *_, g in ways))
check("from 0 to 1", all((d["songs"][0]["along"], d["songs"][-1]["along"]) == (0, 1) for _, _, d, _ in ways))
most = lambda ways: sorted(max(map([rows[i][2] for i in g].count, [rows[i][2] for i in g])) for g in ways)
check("two by one artist, and more only where it would be shorter", most(fifteen)[-3] <= 2 and most(g for *_, g in whole)[-4] <= 2, (most(fifteen), most(g for *_, g in whole)))
check("good is what has no jump", all(d["good"] == (not any(s.get("jump") for s in d["songs"])) for _, _, d, _ in ways))
check("the length is all of it", all(d["seconds"] == sum(rows[i][8] for i in g) for _, _, d, g in ways))
a, b, d, got = whole[0]
check("the same question has the same answer", ask(a, b, count=25)[0] == d)
other = ask(a, b, count=25, **{"not": ["s%d" % i for i in got]})[1]
check("another way has none of those, and the same ends", set(got) & set(other) == {a, b} and len(other) == 25 and rules_hold(other, rows))
check("back again is a way too", len(ask(b, a, count=25)[1]) == 25)
check("so do the other way, a long one and one of an hour", all(goes_there(g) for g in (other, ask(a, b, count=60)[1], ask(a, b, minutes=60)[1])))

# ---- one step changed, all else kept
keep = ["s%d" % i for i in got]
d, new = ask(a, b, keep=keep[:7] + [None] + keep[8:], **{"not": [keep[7]]})
check("one step changed: the others stay where they are", new[:7] + new[8:] == got[:7] + got[8:] and new[7] != got[7] and rules_hold(new, rows), new)
check("and the new one lies between its neighbors", d["songs"][6]["along"] < d["songs"][7]["along"] < d["songs"][8]["along"])
d, new = ask(a, b, keep=keep[:3] + [None] * 4 + keep[7:12] + [None] + keep[13:])
check("two gaps", len(new) == 25 and new[:3] + new[7:12] + new[13:] == got[:3] + got[7:12] + got[13:] and rules_hold(new, rows))
check("nothing to fill: the same way", ask(a, b, keep=keep)[1] == got)
# A song taken out: what is left is asked for once more, for how large the step over its place is.
for x, y, _, g in whole[:8]:
    for k in range(1, 24, 5):
        d, new = ask(x, y, keep=["s%d" % i for i in g[:k] + g[k + 1:]])
        size = max(0, 1 - float(W.alike(songs, [g[k - 1]], [g[k + 1]])[0, 0]) / ground.near)
        if new != g[:k] + g[k + 1:] or abs(d["songs"][k]["step"] - min(1, size)) > .002 or bool(d["songs"][k].get("jump")) != (d["songs"][k]["step"] > W.JUMP):
            check("one taken out: the step over its place is the true one", False, (k, d["songs"][k], size))
            break
    else:
        continue
    break
else:
    check("one taken out: the step over its place is the true one", True)
d, new = ask(a, b, keep=["s%d" % a, "s%d" % b])
check("also when only the two ends are left", new == [a, b] and d["songs"][1]["step"] is not None)
turned, same = keep[::-1], []
for k in range(1, 24):
    there = ask(a, b, keep=keep[:k] + [None] + keep[k + 1:], **{"not": [keep[k]]})[1]
    same.append(ask(b, a, keep=turned[:24 - k] + [None] + turned[25 - k:], **{"not": [keep[k]]})[1][::-1] == there)
check("a way that was turned round has the same step changed as the way it was", all(same), same)
near = [int(i) for i in np.argsort(W.alike(songs, [a], slice(None))[0])[::-1] if ground.fits[i] and rows[i][2] not in (rows[a][2], rows[b][2])][:2]
search = W.Search(songs, ground, a, b, [], np.ones(len(rows), bool))
back = sorted(near, key=lambda i: -search.along[i])
d, new = ask(a, b, keep=["s%d" % a, "s%d" % back[0], None, "s%d" % back[1], None, "s%d" % b])
check("kept songs that go back: nothing fits between them, and that is said", new[:3] == [a, *back] and "Only" in d["word"], (new, d["word"]))

late, soon = "s%d" % got[18], "s%d" % got[6]
new = ask(a, b, keep=["s%d" % a] + [None] * 26 + [late, soon] + [None] * 26 + ["s%d" % b])[1]
check("and no song comes twice, though both gaps go over the same ground", len(set(new)) == len(new) > 40 and rules_hold(new, rows), len(new) - len(set(new)))

# ---- how many, how long
for n in (3, 4, 60):
    d, new = ask(a, b, count=n)
    check("%d songs" % n, (len(new) == n or n == 60 and len(new) > 40 and "Only" in d["word"]) and (new[0], new[-1]) == (a, b) and rules_hold(new, rows), len(new))
check("a number that is too small or too large is taken as the nearest", [len(ask(a, b, count=n)[1]) for n in (-5, 0, 2, 1000)] == [3, 3, 3, len(new)])
check("without a number there are %d" % W.COUNT, len(ask(a, b)[1]) == W.COUNT)
for minutes in (30, 60, 100):
    d, new = ask(a, b, minutes=minutes)
    check("%d minutes, to within a song" % minutes, abs(d["seconds"] - minutes * 60) <= ground.usual and rules_hold(new, rows), d["seconds"] / 60)
check("a minute is the shortest there is", len(ask(a, b, minutes=1)[1]) == 3)

# ---- what is not a song for this, or not there
usual = set(ask(a, b, count=12)[1][1:-1])


def odd(rows, clap, tone):
    one, two, three, four, five = sorted(usual)[:5]
    rows[one][8], rows[two][8], rows[three][1], clap[four], tone[five, 3] = 20, 3600, "Interlude", 0, np.nan
    rows[a][1] = "Undertow"


songs, ground = opened(odd)
new = ask(a, b, count=60)[1]
check("no scrap, no whole set, no interlude, none that nobody has listened to, none that isn't a number", not set(sorted(usual)[:5]) & set(new))
check("one that isn't a number spoils nothing else", np.isfinite(songs.close[1]).all() and songs.known.sum() == len(rows) - 2)
four = sorted(usual)[3]
for x, y in ((four, b), (a, four)):
    d = ask(x, y, 409)
    check("an end nobody has listened to is said by its name", "“Song %d”" % four in d["error"] and "AudioMuse" in d["error"] and d["id"] == "s%d" % four, d)
check("the ends are the ones picked, also a scrap", ask(sorted(usual)[0], b)[1][0] == sorted(usual)[0])
rows = songs.rows
away = ask(a, b, count=12)[1]
navidrome({**{r[0]: (r[1], int(r[0][1:]) in away[1:-1]) for r in rows if r[0] != "s%d" % away[1]}, "new1": ("Brand New", False)})
new = ask(a, b, count=12)[1]
check("a song whose file is away, or that left Navidrome, isn't used", not set(away[1:-1]) & set(new) and len(new) == 12)
check("such an end is said", "file is away" in ask(away[2], b, 409)["error"])
code, d = way.post({"from": "s%d" % a, "to": "new1"})
check("a song that is newer than the last build is said by its name", code == 404 and "“Brand New” is new" in d["error"], d)
check("one that is nowhere", way.post({"from": "s%d" % a, "to": "nowhere"})[0] == 404)
check("the same song twice", "Undertow" in ask(a, a, 409)["error"])
os.rename(ND, ND + ".away")
check("without Navidrome's database there is a way still", len(ask(a, b, count=12)[1]) == 12 and "couldn't be read" in told[-1], told[-1:])


def twins(rows, clap, tone):
    for i in away[1:-1]:                            # the way there was, once more on other albums, and an end as well
        rows[i + 1][1:4], clap[i + 1], tone[i + 1] = [rows[i][1] + " (2011 remaster)"] + rows[i][2:4], clap[i], tone[i]
    rows[b + 1][1:4], clap[b + 1], tone[b + 1] = [rows[b][1] + " (live)"] + rows[b][2:4], clap[b], tone[b]


songs, ground = opened(twins)
new = ask(a, b, count=60)[1]
check("the same recording on another album is the same song", rules_hold(new, songs.rows) and b + 1 not in new)
check("also when it is asked for", "twice" in ask(b, b + 1, 409)["error"])
gone = [i for i in new[1:-1] if i in away or i - 1 in away]
again = ask(a, b, count=60, **{"not": ["s%d" % i for i in gone]})[1]
check("and when it isn't wanted", gone and not {V.once(songs.rows[i]) for i in gone} & {V.once(songs.rows[i]) for i in again})

# ---- where there is nothing between
t = N.shape(PLACE, 3000, "gap")
songs, ground = opened()
low, high = [[int(i) for i in np.flatnonzero((t > x) & (t < x + .02))[:6]] for x in (.05, .93)]
right = []
for a, b in zip(low, high):
    d, got = ask(a, b, count=15)
    jumps = [k for k, s in enumerate(d["songs"]) if s.get("jump")]
    over = next(k for k in range(1, 15) if t[got[k - 1]] < .5 < t[got[k]])
    right.append(not d["good"] and over in jumps and "jump" in d["word"] and d["songs"][over]["step"] == max(s["step"] or 0 for s in d["songs"]))
check("two crowds with nothing between: a jump, and where it is", all(right), right)
same = [ask(low[0], int(i), count=8)[0] for i in np.flatnonzero((t > .27) & (t < .29))[:8]]
check("in one of them the way is good", sum(d["good"] for d in same) >= 7 and not any(d["good"] and d["word"] for d in same), [d["word"] for d in same])

# ---- small and odd libraries
N.genres(PLACE, 5, many=5)
songs, ground = opened(lambda rows, clap, tone: [r.__setitem__(slice(2, 5), ["Artist %d" % i, ["a%d" % i], "l%d" % i]) for i, r in enumerate(rows)])
told_of = [ask(a, b, count=25) for a in range(5) for b in range(5) if a != b]
check("a library of 5: no more than there are, and it is said", all(2 <= len(g) <= 5 and d["word"] and rules_hold(g, songs.rows) for d, g in told_of), [d["word"] for d, _ in told_of])
check("none of these is called good", not any(d["good"] for d, _ in told_of), [d["word"] for d, _ in told_of if d["good"]])
opened(lambda rows, clap, tone: [r.__setitem__(slice(2, 4), ["One", ["a1"]]) for r in rows])
loose = [ask(a, b, count=5) for a in range(5) for b in range(5) if a != b]
check("a library by one artist: they come in a row, and it is said", all(len(g) == 2 or "more often than it should" in d["word"] for d, g in loose) and any(len(g) > 2 for _, g in loose))
check("and marked, there only", all(d["loose"] == ("more often" in d["word"]) for d, _ in loose + told_of) and not any(d["loose"] for d, _ in told_of) and any(d["loose"] for d, _ in loose))
N.genres(PLACE, 2, many=2)
opened(lambda rows, clap, tone: [r.__setitem__(slice(2, 4), ["Artist %d" % i, ["a%d" % i]]) for i, r in enumerate(rows)])
d, got = ask(0, 1, count=10)
check("two songs are two songs", got == [0, 1] and not d["good"] and "nothing" in d["word"], d)
N.genres(PLACE, 300, many=6)
songs, ground = opened(lambda rows, clap, tone: tone.__setitem__(slice(None), 0))
a, b = N.pairs(ground, 1)[0]
check("with one of the two fingerprints there is a way too", len(ask(a, b, count=10)[1]) == 10)
opened(lambda rows, clap, tone: (clap.__setitem__(slice(None), 0), tone.__setitem__(slice(None), 0)))
check("without any, nothing false", "AudioMuse" in ask(a, b, 409)["error"])
os.remove(PLACE)
check("no songs yet: it says so", way.view()["ready"] is False and "next builds" in ask(a, b, 503)["error"])
open(PLACE, "w").close()
check("a file that can't be read", "next builds" in ask(a, b, 503)["error"])
rng = np.random.default_rng(1)
N.write(PLACE, songs.rows, rng.normal(size=(300, 512)), rng.normal(size=(300, 200)), v=V.SONGS_V - 1)
check("one of an older version", "next builds" in ask(a, b, 503)["error"])

# ---- a large one, how quick it is, and what it leaves in memory
N.genres(PLACE, 20000, seed=4)
songs, ground = opened()
took, least = [], []
for k, (a, b) in enumerate(N.pairs(ground, 24)):
    start = time.perf_counter()
    d, got = ask(a, b, **({"count": (15, 25, 60)[k % 3]} if k % 4 else {"minutes": 90}))
    took.append(time.perf_counter() - start)
print("  20,000 songs: an answer takes %.2f s, the longest %.2f s" % (sorted(took)[12], max(took)))
check("an answer from 20,000 songs takes well under a second", sorted(took)[12] < .8, took)
check("the songs are the ones of Talk a vibe, not a second copy", way.open()[0] is vibe.songs and vibe.model is None)
kept = sum(v.nbytes for v in vars(ground).values() if isinstance(v, np.ndarray))
check("and all it keeps for itself is small", kept < 40 * len(songs.rows), kept)
del songs
vibe.songs = None
check("they go when Talk a vibe lets go of them", way.of() is None)
check("no song's name is in the log", not any("Song " in x or "Undertow" in x for x in told), told)
shutil.rmtree(HOME, ignore_errors=True)
print("%d wrong" % len(bad) if bad else "Every way leads there.")
sys.exit(1 if bad else 0)
