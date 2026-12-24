"""From here to there (way1): the way between two songs, through the songs of the library.

Somebody picks a first song and a last one, and each song in between sounds a little more like the last. It goes by what
AudioMuse heard, both of its fingerprints alike, out of the songs.npz Talk a vibe has (atlas_vibe.py reads it, and there
is one copy of it in Atlas's memory). Nothing is written anywhere, and no word leaves the NAS.

How far along a song is: where it falls on the straight line from the first song to the last, 0 to 1. Songs are taken in
that order, so each one is further along than the one before it, and none comes twice. That alone is not enough: a song
can be further along because it is less like the first one, and less like the last one too. So each one also has to
sound more like the last than the one before it does. Among all ways like that Atlas takes the one with the least
trouble (`road`): a step that is larger than one to a neighbor costs its size many times over, so one large step is
worse than many small ones. Going far along at once costs too, and so does a song that is near to everything. Tempo, key
and loudness are not in it: songs.npz has none of them. What else was tried, with numbers: docs/history/way1-NOTES.md.

The rules of the list: the first and the last song are the ones picked. No song twice, and another version of it or the
same one on another album is the same song. Nobody twice in a row, the two ends counted too. Two songs of an album at
most, the ends counted too, and few by one artist when that can be helped. No interludes and no whole sets. Only when all
there is between the two is by the artist beside it do these give way, and the answer says so.

GET api/way: {"ready": can it be asked, "why": why not}. It also has the songs read in, so the first answer is quick.
POST api/way {"from", "to": Navidrome's ids of the first and the last song, "count": how many songs, those two counted, 3 to
  60, or "minutes": how long all of it is to be, "not": [ids of songs that are not wanted, for another way or another step],
  "keep": [the way there is, an id or null for each place]}. With "keep" only the places that are null are filled, and
  its length is the count, 2 to 60. With no null in it the answer is how large the steps of that way are, as after a
  song was taken out. A way that was turned round, so that its songs don't each sound more like the last, is filled as
  the way it was: each one less like the first than the one before it. The same question has the same answer.
  {"songs": [{"id", "along": 0 to 1, "step": how large the step to it is, 0 like songs that are neighbors here, 1 like two
  songs picked at random, null for the first, "jump": true when it is more than half of that}], "seconds": how long it
  all is, "good": false when a step is a jump or nothing lies between, "loose": true when the rules for artists and albums had
  to give way, "word": what there is to say about it, or ""}. A jump says that the step is large, and not that no song of the
  library lies there: it may be one that isn't wanted, or that a rule keeps out.
  There can be fewer songs than were asked for, "word" says so.
  An answer that can't be given is {"error": words}: 400 for a bad question, 404 for a song Atlas doesn't have, 409 for one
  whose file is away, one AudioMuse hasn't listened to yet, or the same song twice (all three with "id" and the song's
  name in the words), 503 when the songs can't be read.

Tests: tests/test_way.py (what is served) and tests/way_sound.py (the numbers, in Atlas's own image from
tools/nas-check.sh). tools/way_numbers.py measures the rule on a library.
"""
import os
import threading
import weakref
from zipfile import BadZipFile

from atlas_memory import Unsure, reading
from atlas_vibe import MINUTES, SCRAPS, SHORT, once, plain

COUNT, FEWEST, MOST = 20, 3, 60     # songs in a way, the two ends counted
LONG = MINUTES * 60                 # seconds: over it a track is a whole set
POOL = 800                          # songs a way is looked for among, out of all there are
TURNS = 2                           # times the songs beside a way are looked at for a better one
STEEP = 8                           # a step twice as large costs 2 ** 8 times as much
ENOUGH = 1.1                        # a step up to this many times a neighbor's is as good as any smaller one
COMMON = .3                         # what a song costs that is near to more songs than most are
AT_ONCE = .07                       # this much further along costs as much as the step to a neighbor
JUMP = .5                           # a step larger than this is a jump
NEAR = .6                           # how alike neighbors are at least, or in a tiny library any two would be neighbors
SAMPLE = 500                        # songs the library is measured by


class Refused(Exception):
    """This question has no answer: (the answer's status, why in words, the id of the song that is to blame)."""


# ---------------------------------------------------------------- what the library is like

class Ground:
    """What a way has to know of each song, worked out once for each songs.npz. It holds no fingerprints."""

    def __init__(self, songs):
        np, rows = songs.np, songs.rows
        n = len(rows)
        self.at = {nd: i for i, nd in enumerate(songs.ids)}
        number = lambda names: np.unique(np.array(names), return_inverse=True)[1] if names else np.zeros(0, int)
        self.people = [frozenset(r[3] or (plain(r[2]),)) for r in rows]
        self.lead = number([r[3][0] if r[3] else plain(r[2]) for r in rows])
        self.album = number([r[4] for r in rows])
        self.song = number(["\n".join(once(r)) for r in rows])
        self.long = np.array([r[8] for r in rows], float)
        self.fits = songs.known & (self.long >= SHORT) & (self.long <= LONG)
        self.fits &= np.array([not SCRAPS.search(plain(r[1])) for r in rows], bool)
        self.usual = float(np.median(self.long[self.fits])) if self.fits.any() else 200.0
        # Every few songs, one: near to how many of them a song is, and how alike two neighbors by different artists are.
        known = np.flatnonzero(songs.known)
        some = np.unique(known[np.linspace(0, len(known) - 1, min(len(known), SAMPLE)).astype(int)]) if len(known) else known
        self.near, self.common = NEAR, np.zeros(n, np.float32)
        if len(known) > 1:
            x = alike(songs, slice(None), some)
            x[some, np.arange(len(some))] = -1
            most = max(1, len(some) // 100)
            top = np.partition(x, len(some) - most, axis=1)[:, -most:].mean(1)
            self.common = np.maximum(0, (top - top[known].mean()) / (top[known].std() + 1e-9)).astype(np.float32)
            x[(self.lead[:, None] == self.lead[some]) | ~songs.known[:, None]] = -1
            self.near = max(NEAR, float(np.median(x.max(0))))
        self.step = apart(np, self.near)


def alike(songs, a, b):
    """How alike the songs `a` sound to the songs `b`: 1 is the same, 0 is like two picked at random."""
    return sum(t[a] @ t[b].T for t in songs.close) / max(1, songs.told)


def apart(np, x):
    return np.sqrt(np.maximum(2 - 2 * x, 0))


# ---------------------------------------------------------------- the way itself

class Search:
    """One question: from `first` to `last`, by the songs that are `here` and never by the ones in `no`. `kept` are the ones
    of a way there is, in their order. All songs are numbers of rows."""

    def __init__(self, songs, ground, first, last, no, here, kept=()):
        np = self.np = songs.np
        self.s, self.g = songs, ground
        x = alike(songs, slice(None), [first, last])
        self.beside = x.sum(1)                                  # near to both of them: near the straight line
        self.along = .5 + (x[:, 1] - x[:, 0]) / (2 * max(1e-6, 1 - float(x[first, 1])))
        self.along[[first, last]] = 0, 1
        # What no step may go back in: how like the last song a song is. A way that was turned round went from the last to the
        # first, so there it is how little like the first.
        rises = lambda v: bool((np.diff(v[list(kept)]) > 0).all())
        self.toward = -x[:, 0] if not rises(x[:, 1]) and rises(-x[:, 0]) else x[:, 1]
        may = ground.fits & here & (self.along > 0) & (self.along < 1) & (self.toward > self.toward[first]) & (self.toward < self.toward[last]) & ~np.isin(ground.song, ground.song[list({first, last, *no})])
        # Of a song that is there more than once, the first one.
        self.may = np.zeros(len(may), bool)
        rows = np.flatnonzero(may)
        self.may[rows[np.unique(ground.song[rows], return_index=True)[1]]] = True

    def fill(self, places):
        """`places` has a song or None for each place. The same with the places filled, without the ones for which there
        is nothing, and whether the rules had to give way."""
        want = len(places)
        few = max(2, want // 10)
        way = self.settle(places, few)
        for more in (2 * few, None):                            # few by one artist, but not at the price of a shorter way
            if len(way) < want:
                way = max(way, self.settle(places, more), key=len)
        if len(way) == sum(p is not None for p in places) < want:
            loose = self.settle(places, None, rules=False)
            return loose, len(loose) > len(way)
        return way, False

    def settle(self, places, few, rules=True):
        np, g = self.np, self.g
        may = self.may.copy()
        kept = [p for p in places if p is not None]
        may[np.isin(g.song, g.song[kept])] = False
        gaps, last = [], 0                                      # (the song before, how many are missing, the song after)
        for k, p in enumerate(places):
            if k and p is not None:
                gaps.append((places[last], k - last - 1, p))
                last = k
        limits = [(g.album, 2)] * rules + [(g.lead, few)] * bool(rules and few)
        for of, most in limits:
            full = [c for c in set(of[kept].tolist()) if (of[kept] == c).sum() >= most]
            may[np.isin(of, full)] = False
        pools = [self.first_look(may, *gap) for gap in gaps]
        looked = 0
        while True:
            parts, way = [], [places[0]]
            for gap, pool in zip(gaps, pools):
                # Between kept songs that go back and forth, two gaps can want the same song.
                parts.append(self.road(gap, pool[may[pool] & ~np.isin(pool, way)], rules))
                way += parts[-1] + [gap[2]]
            if self.too_many(way, set(kept), limits, may):
                continue                                        # each time an album or an artist is settled for good
            if looked == TURNS:
                return way
            looked += 1
            pools = [self.look_beside(may, gap, part) for gap, part in zip(gaps, parts)]

    def too_many(self, way, kept, limits, may):
        """Whether an album or an artist is in the way too often. The ones that fit best stay, no other of theirs may come."""
        np, step, found = self.np, self.steps(way), False
        trouble = {i: step[k] + step[k + 1] for k, i in enumerate(way[1:-1])}
        for of, most in limits:
            for c in set(of[way].tolist()):
                own = [i for i in way if of[i] == c]
                if len(own) > most and not set(own) <= kept:
                    mine = [i for i in own if i in kept]
                    rest = sorted((i for i in own if i not in kept), key=lambda i: (trouble[i], i))
                    stay = [i for i in rest[:max(0, most - len(mine))] if may[i]]
                    may[of == c] = False
                    may[stay] = True
                    found = True
        return found

    def between(self, left, right):
        """Which songs are further along than one and less far than the other, and more like the last song in the same way."""
        rows = (self.along > self.along[left]) & (self.along < self.along[right])
        # Kept songs may still go back, when the library was built again since. Then only how far along counts between them.
        if self.toward[left] < self.toward[right]:
            rows &= (self.toward > self.toward[left]) & (self.toward < self.toward[right])
        return rows

    def first_look(self, may, left, gap, right):
        """Songs to look for a way among: in each stretch the ones nearest the straight line, and as many from all over, or a
        way that has to bend is never found."""
        np = self.np
        lo, hi = float(self.along[left]), float(self.along[right])
        rows = np.flatnonzero(may & self.between(left, right)) if gap else np.zeros(0, int)
        if len(rows) <= POOL:
            return rows
        some = [rows[np.linspace(0, len(rows) - 1, POOL // 2).astype(int)]]
        at = np.minimum(19, ((self.along[rows] - lo) / (hi - lo) * 20).astype(int))
        for k in range(20):
            own = rows[at == k]
            some.append(own[np.argsort(-self.beside[own], kind="stable")[:POOL // 40]])
        return np.unique(np.concatenate(some))

    def look_beside(self, may, gap, part):
        """The songs of the way so far, and of all there are the ones that sound nearest to the middle of each step."""
        np = self.np
        rows = may & self.between(gap[0], gap[2])
        if not gap[1] or rows.sum() <= POOL:
            return np.flatnonzero(rows) if gap[1] else np.zeros(0, int)
        a, b = [gap[0]] + part, part + [gap[2]]
        x = sum(t @ (t[a] + t[b]).T for t in self.s.close)
        x[~rows] = -9
        most = max(6, POOL // len(a))
        near = np.argpartition(-x, most, axis=0)[:most].ravel()
        near = near[rows[near]]
        return np.unique(np.concatenate([near, np.array(part, int)]))

    def road(self, gap, rows, rules):
        """The songs between two others, as many as are asked for or as there are, by the way with the least trouble."""
        np, g = self.np, self.g
        left, many, right = gap
        if not many or not len(rows):
            return []
        rows = np.concatenate([[left], rows[np.argsort(self.along[rows], kind="stable")], [right]])
        at, n = self.along[rows], len(rows)
        # Were smaller always better, the few songs that sound most like all others would be in every way.
        cost = np.maximum(ENOUGH, apart(np, alike(self.s, rows, rows)) / g.step) ** STEEP
        ahead = at[None, :] - at[:, None]
        cost += (ahead / AT_ONCE) ** 2 + COMMON * g.common[rows]
        cost[ahead <= 0] = np.inf
        toward = self.toward[rows]
        if toward[0] < toward[-1]:
            cost[toward[None, :] <= toward[:, None]] = np.inf
        if rules:
            cost[self.same(rows)] = np.inf
        cost = cost.T.copy()                                    # by where a step leads to, which is quicker
        # least[j]: the least trouble there is on the way to song j with so many songs before it
        least, back, best = cost[:, 0].copy(), [], 0
        for k in range(1, min(many, n - 2) + 1):
            trouble = cost + least
            back.append(trouble.argmin(1))
            least = trouble[np.arange(n), back[-1]]
            if np.isfinite(least[-1]):
                best = k
        out, j = [], n - 1
        for k in range(best, 0, -1):
            j = int(back[k - 1][j])
            out.append(int(rows[j]))
        return out[::-1]

    def same(self, rows):
        """For each two of these songs, whether an artist is on both."""
        np, code = self.np, {}
        own = [[code.setdefault(p, len(code)) for p in self.g.people[i]] for i in rows]
        on = np.zeros((len(rows), len(code)), np.float32)
        for k, people in enumerate(own):
            on[k, people] = 1
        return on @ on.T > 0

    def steps(self, way):
        """How large each step is: 0 like neighbors, 1 like two songs picked at random."""
        x = [float(alike(self.s, [a], [b])[0, 0]) for a, b in zip(way, way[1:])]
        return [min(1.0, max(0.0, 1 - v / self.g.near)) for v in x]


# ---------------------------------------------------------------- asked by the desktop app

def question(body):
    """(first, last, count, minutes, songs not to use, places) out of what was sent. Raises ValueError or TypeError."""
    first, last = body["from"], body["to"]
    count, minutes, no, keep = (body.get(k) for k in ("count", "minutes", "not", "keep"))
    ids = lambda v, most: isinstance(v, list) and len(v) <= most and all(isinstance(x, str) and x.isprintable() for x in v)
    if not ids([first, last], 2) or not ids(no or [], 5000) or count is not None and type(count) is not int:
        raise ValueError
    if minutes is not None and (type(minutes) not in (int, float) or not 0 < minutes <= 24 * 60):
        raise ValueError
    if keep is not None:
        if not isinstance(keep, list) or not 2 <= len(keep) <= MOST or not ids([x for x in keep if x is not None], MOST):
            raise ValueError
        if keep[0] not in (None, first) or keep[-1] not in (None, last):
            raise ValueError
        keep = [first] + keep[1:-1] + [last]
    return first, last, max(FEWEST, min(MOST, COUNT if count is None else count)), minutes, no or [], keep


class Way:
    """Everything above, behind GET and POST api/way. `vibe` is the open Talk a vibe: the songs are its."""

    def __init__(self, vibe, nd_db, log):
        self.vibe, self.nd_db, self.log = vibe, nd_db, log
        self.lock, self.of, self.ground = threading.Lock(), lambda: None, None

    def why_not(self):
        if not os.path.exists(os.path.join(self.vibe.folder, "songs.npz")):
            return "Atlas hasn't put the songs together yet. That happens when it next builds the library."
        return ""

    def open(self):
        """(the songs, the ground). The songs are the vibe's own, and go from memory when it lets go of them."""
        with self.vibe.lock:
            songs = self.vibe.sounds()
        with self.lock:
            if self.of() is not songs:
                self.ground, self.of = Ground(songs), weakref.ref(songs)
            return songs, self.ground

    def view(self):
        why = self.why_not()
        if not why and self.of() is None:
            threading.Thread(target=self.warm, daemon=True).start()
        return {"ready": not why, "why": why}

    def warm(self):
        try:
            self.open()
        except Exception as e:
            self.log("way: the songs couldn't be read:", type(e).__name__, e)

    def there(self):
        """{song id: (its title, whether its file is away)} as Navidrome has it now, None when it can't be read."""
        try:
            with reading(self.nd_db) as con:
                return {i: (title, bool(away)) for i, title, away in con.execute("select id, title, missing from media_file")} or None
        except Unsure as e:
            self.log("way: Navidrome's songs couldn't be read:", e)
            return None

    def post(self, body):
        """(status, answer)."""
        try:
            asked = question(body)
        except (TypeError, ValueError, KeyError, AttributeError):
            return 400, {"error": "bad request"}
        why = self.why_not()
        if why:
            return 503, {"error": why}
        try:
            return 200, self.answer(*self.open(), *asked)
        except Refused as e:
            code, why, song = e.args
            return code, {"error": why, "id": song}
        except (BadZipFile, ValueError, KeyError, EOFError) as e:
            self.log("way: songs.npz couldn't be read:", type(e).__name__, e)
            return 503, {"error": "Atlas can't read the songs it put together. It makes them anew when it next builds the library."}
        except Exception as e:
            self.log("way: an answer failed:", type(e).__name__, e)
            return 503, {"error": "Atlas couldn't work that out. Its log says why."}

    def answer(self, songs, ground, first, last, count, minutes, no, keep):
        np, rows, now = songs.np, songs.rows, self.there()
        here = np.array([now is None or not now.get(nd, ("", True))[1] for nd in songs.ids], bool)

        def row(nd):
            """A song somebody picked. Raises Refused when it can't be used."""
            i = ground.at.get(nd)
            if i is None:
                if now and nd in now:
                    raise Refused(404, "“%s” is new. Atlas knows it once it has built the library again." % now[nd][0], nd)
                raise Refused(404, "Atlas doesn't have that song.", nd)
            if not here[i]:
                raise Refused(409, "“%s” can't be played now: its file is away." % rows[i][1], nd)
            if not songs.known[i]:
                raise Refused(409, "AudioMuse hasn't listened to “%s” yet, so Atlas can't say what sounds like it." % rows[i][1], nd)
            return i
        places = [nd if nd is None else row(nd) for nd in keep or [first] + [None] * (count - 2) + [last]]
        met = set()
        for i in places:
            if i is not None and ground.song[i] in met:
                raise Refused(409, "“%s” is there twice. A way needs two different songs." % rows[i][1], songs.ids[i])
            met.add(None if i is None else ground.song[i])
        search = Search(songs, ground, places[0], places[-1], [ground.at[nd] for nd in no if nd in ground.at], here, [i for i in places if i is not None])
        if minutes and not keep:
            want, way, loose = self.as_long_as(search, ground, places[0], places[-1], minutes * 60)
        else:
            want, (way, loose) = len(places), search.fill(places)
        steps = [round(x, 3) for x in search.steps(way)]
        out = [{"id": songs.ids[i], "along": round(min(1.0, max(0.0, float(search.along[i]))), 6), "step": step, **({"jump": True} if step and step > JUMP else {})}
               for i, step in zip(way, [None] + steps)]
        jumps = [k for k, step in enumerate(steps, 1) if step > JUMP]
        between, word, searched = len(way) - 2, [], "" if keep else ": Atlas found nothing closer"
        if not between:
            word.append("Atlas found nothing that lies between these two.")
        elif len(way) < want:
            word.append("Only %d song%s between these two." % (between, " fits" if between == 1 else "s fit"))
        if between and len(jumps) == 1:
            word.append("The step to “%s” is a jump%s." % (rows[way[jumps[0]]][1], searched))
        elif between and jumps:
            word.append("%d of the %d steps are jumps%s." % (len(jumps), len(steps), searched))
        if loose:
            word.append("There is little else there, so one artist or album comes more often than it should.")
        if between and not jumps and float(alike(songs, [way[0]], [way[-1]])[0, 0]) >= ground.near:
            word.append("These two sound alike already, so the way is a short one.")
        return {"songs": out, "seconds": int(ground.long[way].sum()), "good": bool(between) and not jumps, "loose": loose, "word": " ".join(word)}

    def as_long_as(self, search, ground, first, last, seconds):
        """The way whose length comes nearest to this: (how many songs that took, the way, whether the rules gave way)."""
        ends = ground.long[first] + ground.long[last]
        n, best = 2 + round((seconds - ends) / ground.usual), None
        for _ in range(4):
            n = max(FEWEST, min(MOST, n))
            if best and n in tried:
                break
            way, loose = search.fill([first] + [None] * (n - 2) + [last])
            tried = {n} if not best else tried | {n}
            off = seconds - float(ground.long[way].sum())
            if not best or abs(off) < best[0]:
                best = (abs(off), n, way, loose)
            if len(way) < n:
                break
            n += round(off / ground.usual)
        return best[1:]
