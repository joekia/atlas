"""Live lyrics (doctor/doctor_lyrics.py): what is playing and where in the song, and Navidrome's lyrics as TTML.

  python3 tests/test_lyrics.py

The now-playing entries and lyrics here are made up, in the shapes Navidrome 0.65 answers with (OpenSubsonic
playbackReport 1 and songLyrics 2). The TTML is read back the way the am-lyrics component reads it: <p> lines with
begin and end, <span> words where a space after a span ends the word, backing vocals inside <span ttm:role="x-bg">,
singers as ttm:agent. Standard library only.
"""
import importlib.util
import os
import sys
import xml.dom.minidom

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("doctor_lyrics", os.path.join(ROOT, "doctor", "doctor_lyrics.py"))
dl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dl)

PASSED, FAILED = [], []


def check(name, cond, detail=""):
    (PASSED if cond else FAILED).append(name)
    print("  %s %s%s" % ("ok  " if cond else "FAIL", name, "" if cond else "  " + str(detail)))


def cue(line, word, start, end=None, nth=0):
    """A cue for the nth time `word` appears in `line`, with the byte offsets the spec asks for."""
    at = -1
    for _ in range(nth + 1):
        at = line.index(word, at + 1)
    bs = len(line[:at].encode("utf-8"))
    c = {"start": start, "value": word, "byteStart": bs, "byteEnd": bs + len(word.encode("utf-8")) - 1}
    if end is not None:
        c["end"] = end
    return c


def read(ttml):
    """[{begin, end, agent, words: [(text, begin, end)], back: [...]}] the way the component's parser takes it."""
    doc = xml.dom.minidom.parseString(ttml)
    ms = lambda v: int(round(float(v) * 1000))
    out = []

    def words(parent):
        got, cur = [], None
        for n in parent.childNodes:
            if n.nodeType == n.ELEMENT_NODE and n.tagName == "span" and n.getAttribute("ttm:role") != "x-bg":
                text = "".join(c.data for c in n.childNodes if c.nodeType == c.TEXT_NODE)
                if cur is None:
                    cur = [text, ms(n.getAttribute("begin")), ms(n.getAttribute("end"))]
                else:
                    cur[0] += text
                    cur[2] = ms(n.getAttribute("end"))
                nxt = n.nextSibling
                if nxt is None or (nxt.nodeType == nxt.TEXT_NODE and nxt.data[:1].isspace()) or text[-1:].isspace():
                    got.append(tuple(cur))
                    cur = None
        if cur:
            got.append(tuple(cur))
        return got

    for p in doc.getElementsByTagName("p"):
        back = [s for s in p.getElementsByTagName("span") if s.getAttribute("ttm:role") == "x-bg"]
        plain = "".join(c.data for c in p.childNodes if c.nodeType == c.TEXT_NODE).strip()
        out.append({"begin": ms(p.getAttribute("begin")), "end": ms(p.getAttribute("end")),
                    "agent": p.getAttribute("ttm:agent") or None, "words": words(p), "text": plain,
                    "back": [w for b in back for w in words(b)]})
    return out, {a.getAttribute("xml:id"): a.getAttribute("type") for a in doc.getElementsByTagName("ttm:agent")}


# ---------------------------------------------------------------- what is playing
def entry(**kw):
    e = {"id": "song1", "title": "Paper Boats", "artist": "The Tin Kites", "album": "Low Tide", "albumId": "alb1",
         "duration": 200, "username": "someone", "minutesAgo": 0, "playerId": 1, "playerName": "Feishin", "mediaType": "song"}
    e.update(kw)
    return e


seen = {}
rows = dl.players([entry(positionMs=16748, state="playing", playbackRate=1)], 1000.0, seen)
r = rows[0]
check("a player that reports its position: Navidrome's position, state and speed are passed on",
      (r["pos"], r["state"], r["rate"], r["reported"], r["exact"], r["length"]) == (16748, "playing", 1.0, True, True, 200000), r)
check("the page gets the song and the player's name, never the user's name",
      r["player"] == "Feishin" and r["id"] == "song1" and r["albumId"] == "alb1" and "someone" not in str(r) and len(r["key"]) == 10, r)
check("nothing is remembered for a player that reports", seen == {}, seen)
rows = dl.players([entry(positionMs=90000, state="paused", playerName="Feishin"),
                   entry(positionMs=5, state="playing", playerId=2, playerName="Narjo", id="song2")], 1000.0, seen)
check("the playing one comes first, and each player has its own key",
      [x["player"] for x in rows] == ["Narjo", "Feishin"] and rows[0]["key"] != rows[1]["key"], rows)
check("a paused player stays paused at its place", rows[1]["state"] == "paused" and rows[1]["pos"] == 90000, rows[1])

# a player with no position: timed from when the song was first seen
seen = {}
r = dl.players([entry(playerName="Narjo", minutesAgo=1)], 5000.0, seen)[0]
check("no position reported, song already on when first asked: a rough guess from Navidrome's whole minutes",
      r["reported"] is False and r["exact"] is False and r["state"] == "playing" and r["pos"] == 90000, r)
r = dl.players([entry(playerName="Narjo", minutesAgo=1)], 5002.0, seen)[0]
check("asked again two seconds later: two seconds further on", r["pos"] == 92000 and r["exact"] is False, r)
r = dl.players([entry(playerName="Narjo", id="song2", duration=180)], 5004.0, seen)[0]
check("the song changes while being watched: timed from the change, and that is exact",
      r["exact"] is True and r["pos"] == 1000 and r["id"] == "song2", r)
r = dl.players([entry(playerName="Narjo", id="song2", duration=180)], 5064.0, seen)[0]
check("a minute later it is a minute in", r["pos"] == 61000 and r["exact"] is True, r)
r = dl.players([entry(playerName="Narjo", id="song3", duration=100, minutesAgo=0)], 5164.0, seen)[0]
check("a change nobody was watching (asked again after a long gap) is a rough guess again",
      r["exact"] is False and r["pos"] == 30000, r)
r = dl.players([entry(playerName="Narjo", id="song3", duration=100, minutesAgo=2)], 5164.0 + 80, seen)[0]
check("past the song's end with no word from the player: stopped, held at the end",
      r["state"] == "stopped" and r["pos"] == 100000, r)
r = dl.players([entry(playerName="Narjo", id="song3", duration=100, minutesAgo=0)], 5164.0 + 200, seen)[0]
check("past its end but Navidrome heard from the player since: the same song started again",
      r["state"] == "playing" and r["exact"] is False and r["pos"] == 30000, r)
check("folders, podcasts and entries with no id are left out",
      dl.players([entry(isDir=True), entry(mediaType="podcast"), entry(id="")], 1.0, {}) == [])
old = {"k": {"id": "x", "start": 0, "exact": True, "at": 0}}
dl.players([], 7 * 3600.0, old)
check("players not heard of for hours are forgotten", old == {}, old)

# ---------------------------------------------------------------- lyrics
L1, L2, L3 = "Paper boats on the tide", "Hold on, hold on (to me)", "수면 위로"
words = {"kind": "main", "lang": "en", "synced": True,
         "agents": [{"id": "lead", "role": "main"}, {"id": "guest", "role": "voice"}, {"id": "all", "role": "group"},
                    {"id": "backing", "role": "bg"}],
         "line": [{"start": 1000, "value": L1}, {"start": 5000, "value": L2}, {"start": 9000, "value": L3}],
         "cueLine": [
             {"index": 0, "start": 1000, "end": 4000, "value": L1, "agentId": "lead",
              "cue": [cue(L1, "Pa", 1000, 1200), cue(L1, "per", 1200, 1500), cue(L1, "boats", 1600, 2200),
                      cue(L1, "on", 2300, 2500), cue(L1, "the", 2500, 2700), cue(L1, "tide", 2800, 4000)]},
             {"index": 1, "start": 5000, "end": 8000, "value": L2, "agentId": "guest",
              "cue": [cue(L2, "Hold", 5000, 5400), cue(L2, "on", 5400, 5800), cue(L2, "hold", 6000, 6400),
                      cue(L2, "on", 6400, 7000, nth=1), cue(L2, "to", 7200, 7500), cue(L2, "me", 7500, 8000)]},
             {"index": 1, "start": 6100, "end": 8600, "value": "ooh, hold on", "agentId": "backing",
              "cue": [cue("ooh, hold on", "ooh", 6100, 6900), cue("ooh, hold on", "hold", 7000, 7600),
                      cue("ooh, hold on", "on", 7600, 8600)]},
             {"index": 2, "start": 9000, "end": 11000, "value": L3, "agentId": "all",
              "cue": [cue(L3, "수", 9000), cue(L3, "면", 9400), cue(L3, "위", 9900), cue(L3, "로", 10300)]},
         ]}
out = dl.lyrics([{"kind": "translation", "lang": "fr", "synced": True, "line": [{"start": 0, "value": "Bateaux"}]}, words])
check("word-timed lyrics: the main layer is used, not the translation",
      out["timing"] == "words" and out["lang"] == "en" and out["text"] is None and out["ttml"], out)
lines, agents = read(out["ttml"])
check("each line keeps its start and end", [(x["begin"], x["end"]) for x in lines] == [(1000, 4000), (5000, 8600), (9000, 11000)],
      [(x["begin"], x["end"]) for x in lines])
check("syllables with no space between them make one word, timed from the first to the last",
      lines[0]["words"] == [("Paper", 1000, 1500), ("boats", 1600, 2200), ("on", 2300, 2500), ("the", 2500, 2700), ("tide", 2800, 4000)],
      lines[0]["words"])
check("text with no timing of its own stays with the word it touches: the comma and the brackets",
      [w[0] for w in lines[1]["words"]] == ["Hold", "on,", "hold", "on", "(to", "me)"], lines[1]["words"])
check("a word said twice is timed by its place in the line, not by its text",
      lines[1]["words"][1][1:] == (5400, 5800) and lines[1]["words"][3][1:] == (6400, 7000), lines[1]["words"])
check("backing vocals sit inside the line they belong to, with their own timing",
      lines[1]["back"] == [("ooh,", 6100, 6900), ("hold", 7000, 7600), ("on", 7600, 8600)] and out["backing"] == 1
      and not lines[0]["back"], lines[1]["back"])
check("the lead is the first singer, a second voice the second, a choir a group; backing vocals are not a singer",
      [x["agent"] for x in lines] == ["v1", "v2", "v3"] and agents == {"v1": "person", "v2": "person", "v3": "group"}
      and out["voices"] == 2, (agents, [x["agent"] for x in lines]))
check("cues with no end run to the next cue, the last to the end of the line; bytes are counted, not letters",
      lines[2]["words"] == [("수면", 9000, 9900), ("위로", 9900, 11000)], lines[2]["words"])

# the cue's text ends in a space, or the space is a cue of its own
A = "You and I"
sp = {"synced": True, "line": [{"start": 1000, "value": A}],
      "cueLine": [{"index": 0, "start": 1000, "end": 4000, "value": A,
                   "cue": [{"start": 1000, "end": 1800, "value": "You ", "byteStart": 0, "byteEnd": 3},
                           {"start": 1800, "end": 2400, "value": "and", "byteStart": 4, "byteEnd": 6},
                           {"start": 2400, "end": 2500, "value": " ", "byteStart": 7, "byteEnd": 7},
                           {"start": 2500, "end": 3200, "value": "I", "byteStart": 8, "byteEnd": 8}]}]}
lines, agents = read(dl.lyrics([sp])["ttml"])
check("a space inside a cue, or as a cue of its own, ends the word and is never drawn as a word",
      lines[0]["words"] == [("You", 1000, 1800), ("and", 1800, 2400), ("I", 2500, 3200)] and agents == {} and lines[0]["agent"] is None,
      lines[0])
bad = {"synced": True, "line": [{"start": 0, "value": "Low tide"}],
       "cueLine": [{"index": 0, "start": 0, "end": 2000, "value": "Low tide",
                    "cue": [{"start": 0, "end": 900, "value": "Low", "byteStart": 0, "byteEnd": 40},
                            {"start": 1000, "end": 2000, "value": "tide", "byteStart": 4, "byteEnd": 7}]}]}
lines, _ = read(dl.lyrics([bad])["ttml"])
check("byte offsets that don't fit the line: the cues' own text is used, a word each",
      lines[0]["words"] == [("Low", 0, 900), ("tide", 1000, 2000)], lines[0]["words"])
alone = {"synced": True, "agents": [{"id": "m", "role": "main"}, {"id": "b", "role": "bg"}], "line": [{"start": 0, "value": ""}],
         "cueLine": [{"index": 0, "start": 500, "end": 1500, "value": "la la", "agentId": "b",
                      "cue": [cue("la la", "la", 500, 900), cue("la la", "la", 1000, 1500, nth=1)]}]}
out = dl.lyrics([alone])
lines, _ = read(out["ttml"])
check("backing vocals with no lead line stand as a line of their own",
      len(lines) == 1 and lines[0]["words"] == [("la", 500, 900), ("la", 1000, 1500)] and out["backing"] == 0, lines)
sharp = {"synced": True, "line": [{"start": 0, "value": "<Tom & Jerry>"}],
         "cueLine": [{"index": 0, "start": 0, "end": 1000, "value": "<Tom & Jerry>",
                      "cue": [cue("<Tom & Jerry>", "<Tom", 0, 300), cue("<Tom & Jerry>", "Jerry>", 600, 1000)]}]}
lines, _ = read(dl.lyrics([sharp])["ttml"])
check("angle brackets and ampersands in a lyric stay text; a word with no timing is timed across the gap",
      lines[0]["words"] == [("<Tom", 0, 300), ("&", 300, 600), ("Jerry>", 600, 1000)], lines[0]["words"])

# line-timed, offset, plain, none
by_line = {"lang": "xxx", "synced": True, "offset": -250,
           "line": [{"start": 1000, "value": "First"}, {"start": 3000, "value": ""}, {"start": 6000, "end": 7000, "value": "Second"},
                    {"start": 9000, "value": "Last"}]}
out = dl.lyrics([by_line])
lines, _ = read(out["ttml"])
check("line-timed lyrics: each line runs to the next one's start (or its own end), empty lines are gaps",
      out["timing"] == "lines" and [(x["text"], x["begin"], x["end"]) for x in lines]
      == [("First", 1250, 3250), ("Second", 6250, 7250), ("Last", 9250, 14250)] and not any(x["words"] for x in lines),
      [(x["text"], x["begin"], x["end"]) for x in lines])
check("an offset moves every time (negative: later), and a made-up language code is not passed on",
      lines[0]["begin"] == 1250 and "xml:lang" not in out["ttml"], out["ttml"][:120])
out = dl.lyrics([{"synced": False, "line": [{"value": "No clock here"}, {"value": ""}, {"value": "Just words"}]}])
check("lyrics with no timing come back as plain lines, verse breaks kept",
      out["timing"] == "plain" and out["ttml"] is None and out["text"] == ["No clock here", "", "Just words"], out)
check("a song with no lyrics", dl.lyrics([])["timing"] == "none" and dl.lyrics(None)["ttml"] is None
      and dl.lyrics([{"synced": True, "line": []}])["timing"] == "none")
check("word-timed wins over line-timed when both are there",
      dl.lyrics([by_line, sp])["timing"] == "words" and dl.lyrics([sp, by_line])["timing"] == "words")

print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)
