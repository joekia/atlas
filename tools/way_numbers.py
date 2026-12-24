"""How good the ways between two songs are (server/atlas_way.py), in numbers, against other ways of choosing them.

  python3 tools/way_numbers.py [songs.npz] [how many songs in a way] [how many pairs]

It needs numpy, so it runs in Atlas's image with Atlas's packages, as tools/nas-check.sh runs tests/way_sound.py. Without a
songs.npz it makes up libraries whose shape is known. It writes nothing beside those and prints no song's name.

For each rule: how large the largest step of a way is (0 like neighbors, 1 like two songs picked at random) and how many
ways have a jump, how much the steps differ (their spread by their mean), the most that one step goes along (an even way of
15 songs has .07), how many steps go back (to a song that sounds less like the last one than the song before it does), and
how often the same songs come between other pairs.
"""
import heapq
import json
import os
import sys
import tempfile
import time
from collections import Counter

os.environ.setdefault("OPENBLAS_NUM_THREADS", "2")
import numpy as np  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_vibe as V  # noqa: E402
import atlas_way as W  # noqa: E402


# ---------------------------------------------------------------- libraries that are made up

def save(path, places, artist, album, rng, noise=.5, odd=0):
    """songs.npz with these songs: `places` on a small map, bent into both fingerprints, and what is each song's own on top.
    With `odd` some have far less of their own than others, and those are the ones that come near to everything."""
    n, wide = places.shape
    own, tables = noise * np.exp(rng.normal(0, odd, n))[:, None], []
    for size in (512, 200):
        table = np.tanh(1.2 * places @ rng.normal(0, wide ** -.5, (wide, size)) + rng.uniform(-1, 1, size)) + rng.uniform(-2, 2, size)
        tables.append((table + rng.normal(0, 1, table.shape) * own * table.std(0).mean()).astype("<f2"))
    rows = [["s%d" % i, "Song %d" % i, "Artist %d" % artist[i], ["a%d" % artist[i]], "l%d" % album[i], "Album %d" % album[i], 2000, [], 170 + i * 37 % 120, 0, ""]
            for i in range(n)]
    write(path, rows, *tables)


def write(path, rows, clap, tone, v=V.SONGS_V):
    who = {a: {"name": r[2], "en": "", "land": "", "places": []} for r in rows for a in r[3]}
    np.savez(path, facts=np.frombuffer(json.dumps({"v": v, "songs": rows, "artists": who}).encode(), np.uint8), clap=clap, tone=tone)


def genres(path, n, seed=1, many=40, odd=.6):
    """Like a real one: genres of very different sizes, artists in one or between two of them, albums of about ten songs."""
    rng, wide = np.random.default_rng(seed), 10
    centers, size = rng.normal(0, 1.6, (many, wide)), 1 / np.arange(1, many + 1) ** .8
    bands = max(4, n // 14)
    one, two = (rng.choice(many, bands, p=size / size.sum()) for _ in range(2))
    mix = np.where(rng.random(bands) < .3, rng.random(bands), 0)[:, None]
    band = centers[one] * (1 - mix) + centers[two] * mix + rng.normal(0, .5, (bands, wide))
    much = rng.pareto(1.2, bands) + .3
    artist = np.sort(rng.choice(bands, n, p=much / much.sum()))
    first = np.flatnonzero(np.r_[True, artist[1:] != artist[:-1]])
    nth = np.arange(n) - np.repeat(first, np.diff(np.r_[first, n]))
    album = np.unique(artist * 100000 + nth // 10, return_inverse=True)[1]
    places = band[artist] + rng.normal(0, .3, (album.max() + 1, wide))[album] + rng.normal(0, .45, (n, wide))
    save(path, places, artist, album, rng, odd=odd)


def shape(path, n, kind, seed=2):
    """Songs in a known order, 0 to 1, which comes back: along a line, around a ring, in two crowds with a thin chain
    between them, or in two crowds with nothing between."""
    rng = np.random.default_rng(seed)
    t, places = rng.random(n), np.zeros((n, 10))
    if kind == "chain":
        t = np.where(np.arange(n) < .04 * n, t, np.where(t < .5, t * .4, .6 + t * .4))
    if kind == "gap":
        t = np.where(t < .5, t * .6, .4 + t * .6)
    places[:, 0] = 8 * t - 4
    if kind == "ring":
        places[:, 0], places[:, 1] = 3 * np.cos(2 * np.pi * t), 3 * np.sin(2 * np.pi * t)
    artist = rng.integers(0, max(3, n // 12), n)
    save(path, places + rng.normal(0, .25, places.shape), artist, artist * 3 + rng.integers(0, 3, n), rng)
    return t


# ---------------------------------------------------------------- other rules

def at_random(songs, ground, a, b, n, rng):
    return [a] + [int(i) for i in rng.permutation(np.setdiff1d(np.flatnonzero(ground.fits), [a, b]))[:n - 2]] + [b]


def straight(songs, ground, a, b, n):
    """The song nearest to each point on the line between the two, none twice and nobody twice in a row."""
    way = [a]
    for k in range(1, n - 1):
        t = k / (n - 1)
        x = sum(c @ ((1 - t) * c[a] + t * c[b]) for c in songs.close)
        x[~ground.fits | (ground.lead == ground.lead[way[-1]])] = -9
        x[way + [b]] = -9
        way.append(int(x.argmax()))
    return way + [b]


class Neighbors:
    """The shortest way from neighbor to neighbor, ten by others for each song. It has as many songs as it has."""

    def __init__(self, songs, ground):
        n = len(songs.rows)
        self.near = [{} for _ in range(n)]
        for start in range(0, n, 1000):
            some = np.arange(start, min(n, start + 1000))
            x = W.alike(songs, some, slice(None))
            x[ground.lead[some][:, None] == ground.lead] = -9
            for i, row in zip(some.tolist(), np.argpartition(-x, 10, axis=1)[:, :10]):
                for j in row.tolist():
                    self.near[i][j] = self.near[j][i] = float(W.apart(np, x[i - start, j])) ** 2

    def __call__(self, a, b):
        far, before, heap = {a: 0}, {}, [(0, a)]
        while heap and heap[0][1] != b:
            d, i = heapq.heappop(heap)
            for j, step in self.near[i].items():
                if d + step < far.get(j, 1e9):
                    far[j], before[j] = d + step, i
                    heapq.heappush(heap, (d + step, j))
        way = [b]
        while way[-1] in before and way[-1] != a:
            way.append(before[way[-1]])
        return way[::-1] if way[-1] == a else None


# ---------------------------------------------------------------- the numbers

def pairs(ground, many, seed=5):
    rng, out = np.random.default_rng(seed), []
    fit = np.flatnonzero(ground.fits)
    while len(out) < many:
        a, b = (int(i) for i in rng.choice(fit, 2, replace=False))
        if ground.lead[a] != ground.lead[b]:
            out.append((a, b))
    return out


def measured(songs, ground, ways):
    here = np.ones(len(songs.rows), bool)
    largest, spread, most, back, came = [], [], [], [], Counter()
    for way in ways:
        search = W.Search(songs, ground, way[0], way[-1], [], here)
        steps, far = search.steps(way), W.apart(np, np.array([float(W.alike(songs, [a], [b])[0, 0]) for a, b in zip(way, way[1:])]))
        ahead = np.diff(search.along[way])
        largest.append(max(steps))
        spread.append(far.std() / far.mean())
        most.append(ahead.max())
        back.append((np.diff(W.alike(songs, way, [way[-1]])[:, 0]) < 0).mean())
        came.update(way[1:-1])
    return {"largest": np.mean(largest), "jumps": np.mean(np.array(largest) > W.JUMP), "spread": np.mean(spread), "along": np.mean(most), "back": np.mean(back),
            "often": came.most_common(1)[0][1] if came else 0, "others": len(came) / max(1, sum(came.values()))}


def compare(path, n=15, many=100, graph=True):
    """{rule: its numbers}, printed as they come."""
    songs = V.Songs(path)
    t = time.time()
    ground = W.Ground(songs)
    took = time.time() - t
    asked, rng, here = pairs(ground, many), np.random.default_rng(3), np.ones(len(songs.rows), bool)
    print("  %d songs, neighbors are %.2f alike, the ground took %.2f s" % (len(songs.rows), ground.near, took))
    next_to = Neighbors(songs, ground) if graph else None
    rules = [("at random", lambda a, b: at_random(songs, ground, a, b, n, rng)), ("straight line", lambda a, b: straight(songs, ground, a, b, n))]
    rules += [("neighbors", next_to)] if graph else []
    rules += [("Atlas", lambda a, b: W.Search(songs, ground, a, b, [], here).fill([a] + [None] * (n - 2) + [b])[0])]
    out = {}
    for name, rule in rules:
        t = time.time()
        ways = [rule(a, b) for a, b in asked]
        took = (time.time() - t) / many
        there = [w for w in ways if w]
        m = out[name] = dict(measured(songs, ground, there), seconds=took)
        sizes = sorted({len(w) for w in there})
        print("  %-14s largest step %.2f, jump in %3.0f%%, spread %.2f, most along %.2f, back %2.0f%%, one song in %3.0f%% of ways, %.2f different, %3.0f ms%s"
              % (name, m["largest"], 100 * m["jumps"], m["spread"], m["along"], 100 * m["back"], 100 * m["often"] / many, m["others"], 1000 * took,
                 (", %d to %d songs" % (sizes[0], sizes[-1]) if len(sizes) > 1 else "") + (", no way for %d pairs" % (many - len(there)) if len(there) < many else "")),
              flush=True)
    return out


def main(args):
    n, many = int(args[1]) if len(args) > 1 else 15, int(args[2]) if len(args) > 2 else 100
    if args and args[0] != "-":
        return compare(args[0], n, many)
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "songs.npz")
        for name, make in [("like a real library", lambda: genres(path, 5000)), ("a large one", lambda: genres(path, 20000, 4)), ("a small one", lambda: genres(path, 400)),
                           *[(k, lambda k=k: shape(path, 5000, k)) for k in ("line", "ring", "chain", "gap")]]:
            make()
            print("==", name)
            compare(path, n, many)


if __name__ == "__main__":
    main(sys.argv[1:])
