"""What there is to read about an album and an artist: Apple Music's note or biography, and the Wikipedia article.

Joey, Dec 22, 2026: "I want indepth descriptions about each album and then each artist".

- Apple's words come from the same catalogue as the artists' videos (atlas_looks.py): an album's from the artist's own
  list of albums, matched by title, never from a search. It is not an official service: when it stops answering, what
  was saved stays.
- Which Wikipedia article is an album's or an artist's comes from Wikidata, by the MusicBrainz ids in the tags. A name
  is never searched for, so a namesake's article is never taken. English only. The text is CC BY-SA: the page that
  shows it says where it is from.
- Nothing is made up. An album nobody has written about has no story.

Each story is a file in atlas/stories/, named by what is in it, and stories.json says whose is which. A story is
{"facts": {...}, "parts": [{"by", "page"?, "url"?, "text": [block]}]}. A block is {"p": [run]}, {"li": [run]}, {"h2": ""}
or {"h3": ""}, and a run is a string or {"i": "in italics"}: never HTML, so nothing that shows it has to trust it.
Standard library only.
"""
import hashlib
import json
import os
import re
import threading
import time
import unicodedata
import urllib.error
import urllib.parse
from html.parser import HTMLParser

import atlas_looks
from atlas_looks import Gone, alike, fetch, write

STORIES_V = 1                     # raise it when the way a story is made changes: everything is then read again
AGAIN = 60 * 86400                # a story is read again after this long
LATER = 21 * 86400                # one with nothing written about it yet, after this long
SOON = 86400                      # and one that could not be read, the next day
WIKIDATA = "https://www.wikidata.org/w/api.php"        # not its query service, which lets a home ask next to nothing
WIKIPEDIA = "https://en.wikipedia.org/w/api.php"
MOST = 60000                      # letters of one article. The longest are bands of fifty years.
NAME = re.compile(r"[0-9a-f]{20}\.json")
MBID = re.compile(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")

# Parts of an article that are lists and tables, not reading. The rest of Atlas and the players show those better.
LISTS = re.compile(r"^(track ?list(ing)?s?|songs?|personnel|credits( and personnel)?|charts?|chart (performance|positions|history)|"
                   r"(weekly|monthly|year-end|decade-end|all-time) charts|certifications?.*|sales.*|references|notes( and references)?|"
                   r"footnotes|citations|sources|bibliography|works cited|see also|external links|further reading|release history|"
                   r"releases|(selected |solo |studio )?discography|filmography|videography|awards?.*|accolades|honou?rs.*|"
                   r"(concert )?tours?( dates)?|(band |former |current |touring )?members|(band |touring )?line-?up.*|timeline|"
                   r"samples?( credits)?|formats?|equipment|gear)$", re.I)
# Words in brackets that make it another recording, not another edition.
OTHER = re.compile(r"\b(live|remix(es|ed)?|instrumentals?|acoustic|demos?|unplugged|karaoke|sessions?|commentary|sped up|slowed)\b", re.I)


# ---------------------------------------------------------------- from HTML to blocks

class Reader(HTMLParser):
    """The paragraphs, headings and list rows of a piece of HTML. Tables, notes and anything unknown are left out."""
    SKIP = {"table", "style", "script", "sup", "math", "figure", "gallery"}
    KINDS = {"p": "p", "blockquote": "p", "dd": "p", "li": "li", "h2": "h2", "h3": "h3", "h4": "h3", "h5": "h3"}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.blocks, self.runs, self.kind, self.slant, self.off = [], [], "p", 0, 0

    def handle_starttag(self, tag, attrs):
        if tag in self.SKIP:
            self.off += 1
        elif tag in self.KINDS:
            self.end()
            self.kind = self.KINDS[tag]
        elif tag in ("i", "em", "cite"):
            self.slant += 1
        elif tag == "br":
            self.handle_data(" ")

    def handle_endtag(self, tag):
        if tag in self.SKIP:
            self.off = max(0, self.off - 1)
        elif tag in self.KINDS:
            self.end()
            self.kind = "p"
        elif tag in ("i", "em", "cite"):
            self.slant = max(0, self.slant - 1)

    def handle_data(self, data):
        if not self.off and data:
            slanted = self.slant > 0
            if self.runs and self.runs[-1][0] == slanted:
                self.runs[-1][1] += data
            else:
                self.runs.append([slanted, data])

    def end(self):
        block = tidy(self.kind, self.runs)
        if block:
            self.blocks.append(block)
        self.runs = []


# "; French pronunciation: [ɛm katʁ]": the signs say little to a reader, and few fonts can draw them.
SAID = re.compile(r"[,;]?\s*(?:(?:[A-Z][a-z]+ )?pronunciation:|pronounced|IPA:|[A-Z][a-z]+:)?\s*\[[^\[\]]*[ˈˌɐəɪʊɛɔɑæʃʒðŋɾʁɕʂʑɯʐː͡][^\[\]]*\]")


def tidy(kind, runs):
    """One block of what was read, its spaces and leftovers put right, or None when nothing is left."""
    out, before = [], " "
    for slanted, words in runs:
        words = re.sub(r"\s+", " ", words.replace("\u200b", "").replace("\ufeff", ""))
        if not slanted:       # what is left of a pronunciation that was taken out: "( ; born 1992)", "()"
            words = SAID.sub("", words)
            words = re.sub(r"\(\s*(?:[;,]\s*)*", "(", words)
            words = re.sub(r"\s*\(\s*\)", "", words)
        if before.endswith(" "):
            words = words.lstrip(" ")
        if words:
            before = words
            out.append([slanted, words])
    while out and not out[-1][1].rstrip():
        out.pop()
    if not out:
        return None
    out[-1][1] = out[-1][1].rstrip()
    if kind in ("h2", "h3"):
        return {kind: "".join(words for _, words in out)}
    return {kind: [{"i": words} if slanted else words for slanted, words in out]}


def words_of(block):
    return "".join(run if isinstance(run, str) else run["i"] for run in block.get("p") or block.get("li") or [])


def apple_blocks(note):
    """Apple's notes are lines of text with a little HTML in them. A line is a paragraph, or a point after a dot."""
    blocks = []
    for line in re.split(r"\n|<br\s*/?>|</?p>", str(note or "")):
        point = re.match(r"\s*[•∙·‣●◦]\s*", line)
        reader = Reader()
        reader.kind = "li" if point else "p"
        reader.feed(line[point.end():] if point else line)
        reader.close()
        reader.end()
        blocks += reader.blocks
    return blocks


def article_blocks(html):
    """The reading of a Wikipedia article: its opening, then the sections that are not lists or tables."""
    reader = Reader()
    reader.feed(html or "")
    reader.close()
    reader.end()
    parts, part = [], []
    for block in reader.blocks:
        if "h2" in block:
            parts.append(part)
            part = []
        part.append(block)
    parts.append(part)
    out, count = [], 0
    for at, part in enumerate(parts):
        if at and LISTS.match(part[0]["h2"].strip()):
            continue
        kept, skip = [], False
        for block in part:
            if "h3" in block:
                skip = bool(LISTS.match(block["h3"].strip()))
            if not skip:
                kept.append(block)
        # A heading with nothing under it goes.
        kept = [b for i, b in enumerate(kept) if not ("h3" in b and (i + 1 == len(kept) or "h3" in kept[i + 1]))]
        size = sum(len(words_of(b)) for b in kept)
        if at and sum(len(words_of(b)) for b in kept if "p" in b) < 80:
            continue
        if out and count + size > MOST:
            break
        out += kept
        count += size
    return out


# ---------------------------------------------------------------- Apple Music

def marks(title):
    return {m.group(0).lower().rstrip("s") for m in OTHER.finditer(" ".join(re.findall(r"[\(\[](.*?)[\)\]]", title or "")))}


def note_of(title, theirs):
    """Apple's note about the album of this title among an artist's albums: the longest kind there is. Another edition's
    will do, another recording's (live, remixes) never."""
    best = None
    for one in theirs:
        name, notes = one.get("name") or "", one.get("editorialNotes") or {}
        like = alike(title, name)
        words = notes.get("standard") or notes.get("short")
        if like > 0.9 and words and marks(title) == marks(name):
            rank = (bool(notes.get("standard")), like, title.lower() == name.lower(), len(words))
            if best is None or rank > best[0]:
                best = (rank, words)
    return best and best[1]


def tongue(front):
    """Shops outside the US are asked for English."""
    return {} if front == "us" else {"l": "en-GB"}


def apple_albums(apple, front, aid):
    """What Apple lists as an artist's albums, with the notes. At most 300."""
    out = []
    for offset in (0, 100, 200):
        got = apple.ask("/v1/catalog/%s/artists/%s/albums" % (front, aid), limit=100, offset=offset, extend="editorialNotes", **tongue(front)) or {}
        out += [one.get("attributes") or {} for one in got.get("data") or []]
        if not got.get("next"):
            break
    return out


def apple_artist(apple, front, aid):
    """Apple's biography of an artist and the facts beside it: (words, {"group", "since", "from"})."""
    got = apple.ask("/v1/catalog/%s/artists/%s" % (front, aid), extend="artistBio,bornOrFormed,origin,isGroup", **tongue(front))
    found = ((got or {}).get("data") or [{}])[0].get("attributes") or {}
    facts = {}
    since = str(found.get("bornOrFormed") or "").strip()
    if since:
        # The first of January is Apple's way of knowing only the year.
        facts["since"] = re.sub(r"^January 1, (?=\d{4}$)", "", since)
        facts["group"] = bool(found.get("isGroup"))
    if found.get("origin"):
        facts["from"] = str(found["origin"]).strip()
    return found.get("artistBio"), facts


# ---------------------------------------------------------------- Wikipedia

class Wiki:
    """Wikidata and Wikipedia, one question at a time and no more than one a second. They ask programs to say who they
    are, and to wait when told to. Told to wait longer than two minutes, this asks nothing more until the next run."""

    def __init__(self, get=fetch, ua=None, pause=1.1, sleep=time.sleep):
        self.get, self.pause, self.sleep, self.shut = get, pause, sleep, None
        self.ua = {"User-Agent": ua} if ua else {}

    def ask(self, api, **q):
        url = api + "?" + urllib.parse.urlencode({**q, "format": "json", "formatversion": 2})
        for attempt, wait in enumerate((5, 20, 60, 120, 0)):
            if self.shut:
                raise Gone(self.shut)
            self.sleep(self.pause)
            try:
                got = json.loads(self.get(url, {**self.ua, "Accept": "application/json"}, 60))
                if "error" not in got:
                    return got
                why = str((got["error"] or {}).get("code"))[:60]      # it says so with a 200
                if attempt == 4 or not re.search("busy|limit|lag|timeout|internal", why):
                    raise Gone("Wikipedia answered: %s" % why)
            except urllib.error.HTTPError as e:
                if e.code not in (429, 503):
                    raise Gone("Wikipedia answered HTTP %d" % e.code) from None
                told = (e.headers or {}).get("Retry-After") or ""
                wait = int(told) if told.isdigit() else wait
                if wait > 120 or attempt == 4:
                    self.shut = "Wikipedia asked for a pause (HTTP %d)" % e.code
                    raise Gone(self.shut) from None
                self.pause = min(self.pause * 3, 7)      # too fast for it: slower from here on. It is about ten a minute.
            except (urllib.error.URLError, OSError, ValueError, TypeError) as e:
                raise Gone("Wikipedia can't be reached (%s)" % type(e).__name__) from None
            self.sleep(wait)

    def pages(self, prop, ids):
        """The English article of each MusicBrainz id Wikidata has under this property: {id: title}."""
        out, ids = {}, sorted({i for i in ids if MBID.fullmatch(i or "")})
        for at in range(0, len(ids), 20):
            some = ids[at:at + 20]
            found = self.ask(WIKIDATA, action="query", list="search", srnamespace=0, srlimit=50, srprop="",
                             srsearch="haswbstatement:" + "|".join("%s=%s" % (prop, i) for i in some))["query"]["search"]
            if not found:
                continue
            items = self.ask(WIKIDATA, action="wbgetentities", ids="|".join(row["title"] for row in found), props="claims|sitelinks", sitefilter="enwiki")["entities"]
            for item in items.values():
                title = ((item.get("sitelinks") or {}).get("enwiki") or {}).get("title")
                for claim in (item.get("claims") or {}).get(prop) or [] if title else []:
                    i = ((claim.get("mainsnak") or {}).get("datavalue") or {}).get("value")
                    if i in some and claim.get("rank") != "deprecated":
                        out[i] = min(out.get(i, title), title)
        return out

    def article(self, title):
        """An article's reading: {"by", "page", "url", "text"}, or None when it says nothing."""
        got = self.ask(WIKIPEDIA, action="query", prop="extracts|info", inprop="url", redirects=1, titles=title)
        page = got["query"]["pages"][0]
        text = article_blocks(page.get("extract"))
        if sum(len(words_of(b)) for b in text) < 120:
            return None
        return {"by": "Wikipedia", "page": page.get("title") or title, "url": page.get("canonicalurl") or page.get("fullurl") or "", "text": text}


def about_it(name, part, artist=None):
    """Whether an article is about the album or artist of this name: its title or its opening says the name, or the two
    names begin the same ("OK Computer OKNOTOK 1997 2017" is in OK Computer's article, "Part 2" is "pt2" there).
    With `artist` it is an album's, and the article about the artist, where Wikipedia sends some titles, is not."""
    def flat(s):
        s = unicodedata.normalize("NFKD", s or "").lower()
        return re.sub(r"[\W_]+", "", "".join(c for c in s if not unicodedata.combining(c)))
    def bare(s):
        return flat(re.sub(r"\s*[\(\[].*?[\)\]]", "", s)) or flat(s)
    name, page = bare(name), bare(part["page"])
    if artist and page == bare(artist) and (name != page or re.search(r"\((band|group|duo|musician|singer|rapper|producer|artist|DJ)\)$", part["page"])):
        return False
    first = "".join(words_of(b) for b in part["text"][:3])[:1200]
    alike = len(os.path.commonprefix([name, page]))
    return not name or name in flat(part["page"]) or name in flat(first) or (alike >= 4 and alike >= .75 * min(len(name), len(page)))


# ---------------------------------------------------------------- the stories

class Keeper:
    """The folder of stories and its list."""

    def __init__(self, home):
        self.home, self.folder = home, os.path.join(home, "stories")
        os.makedirs(self.folder, exist_ok=True)
        self.list = load(home)

    def read(self, row):
        """The parts a story was made of, by who wrote them, and its facts."""
        try:
            with open(os.path.join(self.folder, (row or {}).get("f") or ""), encoding="utf-8") as f:
                story = json.load(f)
            return {part["by"]: part for part in story["parts"]}, story.get("facts") or {}
        except (OSError, ValueError, KeyError, TypeError):
            return {}, {}

    def keep(self, kind, key, parts, facts, trouble, now):
        story = {"facts": facts, "parts": [part for part in parts if part]}
        row = {"v": STORIES_V, "next": int(now + (SOON if trouble else AGAIN if story["parts"] else LATER))}
        if story["parts"] or facts:
            data = json.dumps(story, ensure_ascii=False, sort_keys=True).encode()
            row["f"] = hashlib.sha1(data).hexdigest()[:20] + ".json"
            if not os.path.exists(os.path.join(self.folder, row["f"])):
                write(os.path.join(self.folder, row["f"]), data)
        self.list[kind][key] = row
        self.save()

    def save(self):
        write(os.path.join(self.home, "stories.json"), json.dumps(self.list).encode())

    def sweep(self, albums, artists):
        """Forgets who is no longer in the library, and removes files nobody has any more."""
        for kind, rows in (("albums", albums), ("artists", artists)):
            ids = {row["id"] for row in rows}
            if ids and set(self.list[kind]) - ids:
                self.list[kind] = {k: v for k, v in self.list[kind].items() if k in ids}
                self.save()
        used = {row.get("f") for kind in self.list.values() for row in kind.values()}
        for f in os.listdir(self.folder):
            if f not in used:
                os.remove(os.path.join(self.folder, f))


def part_of(words):
    text = apple_blocks(words)
    return {"by": "Apple Music", "text": text} if text else None


_busy = {"lock": threading.Lock(), "again": False}


def refresh(home, library, log=print, get=fetch, ua=None, pause=1.1, now=time.time, sleep=time.sleep):
    """Reads the stories that are missing or old. `library` gives, when asked, (albums, artists): albums as [{"id",
    "title", "artist", "group"}] with MusicBrainz's release group, artists as [{"id", "name", "mb", "apple", "front"}]
    with the Apple artist atlas_looks found. The list is saved after each one."""
    _busy["again"] = True
    if not _busy["lock"].acquire(blocking=False):
        return
    try:
        while _busy["again"]:
            _busy["again"] = False
            albums, artists = library()
            keeper, apple, wiki = Keeper(home), atlas_looks.Apple(get), Wiki(get, ua, pause, sleep)

            def due(kind, row):
                was = keeper.list[kind].get(row["id"]) or {}
                return was.get("v") != STORIES_V or now() >= was.get("next", 0)
            new_albums = [row for row in albums if due("albums", row)]
            new_artists = [row for row in artists if due("artists", row)]
            if not new_albums and not new_artists:
                keeper.sweep(albums, artists)
                continue
            said, titles = [], {}
            try:
                titles = {"albums": wiki.pages("P436", [row.get("group") for row in new_albums]),
                          "artists": wiki.pages("P434", [row.get("mb") for row in new_artists])}
            except (Gone, KeyError, IndexError, AttributeError, TypeError, ValueError) as e:
                said.append("Wikidata: %s" % e)

            def read(kind, row, key, name, words, trouble, artist=None):
                """One story put together: `words` is what Apple said, or a part kept from before."""
                old, _ = keeper.read(keeper.list[kind].get(row["id"]))
                page, part = (titles.get(kind) or {}).get(row.get(key)), None
                if not titles:
                    trouble, part = trouble or said[0], old.get("Wikipedia")
                elif page:
                    try:
                        part = wiki.article(page)
                        if part and not about_it(name, part, artist):
                            log("stories: %s has the article %s, which doesn't name it: left out" % (name, part["page"]))
                            part = None
                    except (Gone, KeyError, IndexError, AttributeError, TypeError, ValueError) as e:
                        trouble, part = trouble or str(e), old.get("Wikipedia")
                return [words, part], trouble

            shops, lists = {row["id"]: (row.get("front"), row.get("apple")) for row in artists}, {}
            who = {row["id"]: row["name"] for row in artists}
            for row in new_albums:
                front, aid = shops.get(row["artist"]) or (None, None)
                trouble, words = None, None
                if aid:
                    if aid not in lists:
                        try:
                            lists[aid] = apple_albums(apple, front, aid)
                        except (Gone, AttributeError, KeyError, TypeError, ValueError) as e:
                            lists[aid] = e
                    if isinstance(lists[aid], Exception):
                        trouble = str(lists[aid])
                        words = keeper.read(keeper.list["albums"].get(row["id"]))[0].get("Apple Music")
                    else:
                        words = part_of(note_of(row["title"], lists[aid]))
                parts, trouble = read("albums", row, "group", row["title"], words, trouble, who.get(row["artist"]))
                keeper.keep("albums", row["id"], parts, {}, trouble, now())
                said += [trouble] if trouble else []
            for row in new_artists:
                trouble, words, facts = None, None, {}
                if row.get("apple"):
                    try:
                        words, facts = apple_artist(apple, row["front"], row["apple"])
                        words = part_of(words)
                    except (Gone, AttributeError, KeyError, TypeError, ValueError) as e:
                        trouble = str(e)
                        old, facts = keeper.read(keeper.list["artists"].get(row["id"]))
                        words = old.get("Apple Music")
                parts, trouble = read("artists", row, "mb", row["name"], words, trouble)
                keeper.keep("artists", row["id"], parts, facts, trouble, now())
                said += [trouble] if trouble else []
            keeper.sweep(albums, artists)
            for one in sorted(set(said)):
                log("stories: %s (%d times)" % (one, said.count(one)))
            log("stories: read about %d albums and %d artists, %d to try again tomorrow; now %d of %d albums and %d of %d artists have one" % (
                len(new_albums), len(new_artists), len(said), *(n for kind, rows in (("albums", albums), ("artists", artists))
                                                                for n in (sum("f" in v for v in keeper.list[kind].values()), len(rows)))))
    finally:
        _busy["lock"].release()


def load(home):
    try:
        with open(os.path.join(home, "stories.json"), encoding="utf-8") as f:
            got = json.load(f)
        return {kind: dict(got[kind]) for kind in ("albums", "artists")}
    except (OSError, ValueError, KeyError, TypeError):
        return {"albums": {}, "artists": {}}


def view(home, albums, names):
    """What GET /api/stories answers: the story of each album by Navidrome's id, and of each artist by Navidrome's ids of
    their albums, which is how a player knows whose it is. `albums` are lib.json's rows, `names` the artists' by id."""
    kept, mine, out = load(home), {}, {}
    for row in albums:
        if len(row) > 13 and row[13]:
            mine.setdefault(row[3], []).append(row[13])
            story = (kept["albums"].get(row[0]) or {}).get("f")
            if story:
                out[row[13]] = story
    artists = [{"id": aid, "name": names.get(aid) or "", "albums": sorted(mine[aid]), "f": row["f"]}
               for aid, row in kept["artists"].items() if row.get("f") and mine.get(aid)]
    return {"albums": out, "artists": sorted(artists, key=lambda one: one["name"].lower())}
