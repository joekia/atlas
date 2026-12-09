"""Live lyrics for Atlas's Lyrics page (Doctor 2.19): what Navidrome says is playing, and that song's lyrics.

  GET api/playing       every player with a song on, from Navidrome's getNowPlaying. A player that sends OpenSubsonic's
                        reportPlayback (Feishin does) has its position, state and speed in the answer, and Navidrome
                        keeps that position moving between the player's reports. A player that doesn't is timed here
                        from when its song was first seen: exact only if this was being asked while the song started,
                        and a pause or a seek can't be followed.
  GET api/lyrics?id=…   that song's lyrics from getLyricsBySongId (songLyrics 2, enhanced=true). Word-timed and
                        line-timed lyrics come back as the TTML Apple Music uses, which is what the am-lyrics component
                        in the page reads; lyrics with no timing come back as plain lines.

Nothing here asks anything outside the NAS and nothing is written: `seen` is kept in memory by library_doctor.py.
"""
import hashlib
import re
from xml.sax.saxutils import escape, quoteattr

WATCHED = 6.0    # seconds: asked again within this, a song change was seen as it happened
ROUGH = 30       # seconds: Navidrome only says how many whole minutes ago a song started, so guess the middle


def _int(v, default=None):
    try:
        return int(v)
    except (TypeError, ValueError):
        return default


# ---------------------------------------------------------------- what is playing
def players(entries, now, seen):
    """getNowPlaying's entries -> rows for the page, playing ones first. `seen` ({player key: {id, start, exact, at}})
    remembers the song of each player that reports no position, from one call to the next."""
    rows = []
    for e in entries or []:
        if e.get("isDir") or (e.get("mediaType") or "song") != "song" or not e.get("id"):
            continue
        who = "%s|%s|%s" % (e.get("username"), e.get("playerId"), e.get("playerName"))
        key = hashlib.sha1(who.encode("utf-8")).hexdigest()[:10]    # the page never sees the user's name
        length = (_int(e.get("duration"), 0) or 0) * 1000
        row = {"key": key, "player": e.get("playerName") or "A player", "id": e["id"], "title": e.get("title") or "",
               "artist": e.get("displayArtist") or e.get("artist") or "", "album": e.get("album") or "",
               "albumId": e.get("albumId") or "", "length": length, "rate": 1.0}
        pos = _int(e.get("positionMs"))
        if pos is not None:
            try:
                row["rate"] = float(e.get("playbackRate") or 1) or 1.0
            except (TypeError, ValueError):
                pass
            row.update(pos=pos, state=e.get("state") or "playing", reported=True, exact=True)
            seen.pop(key, None)
        else:
            ago = (_int(e.get("minutesAgo"), 0) or 0) * 60
            was = seen.get(key)
            again = bool(was) and was["id"] == e["id"] and length and (now - was["start"]) * 1000 > length + 3000 \
                and ago + 60 < now - was["start"]           # past its end, and Navidrome heard from the player since
            if not was or was["id"] != e["id"] or again:
                live = bool(was) and not again and now - was["at"] <= WATCHED
                was = seen[key] = {"id": e["id"], "exact": live,
                                   "start": (was["at"] + now) / 2 if live else now - ago - ROUGH}
            was["at"] = now
            pos = max(0, int((now - was["start"]) * 1000))
            over = bool(length) and pos > length + 3000
            row.update(pos=min(pos, length) if length else pos, state="stopped" if over else "playing",
                       reported=False, exact=was["exact"])
        rows.append(row)
    for k in [k for k, v in seen.items() if now - v["at"] > 6 * 3600]:
        del seen[k]
    order = {"playing": 0, "starting": 0, "paused": 1}
    rows.sort(key=lambda r: order.get(r["state"], 2))
    return rows


# ---------------------------------------------------------------- lyrics as TTML
def _t(ms):
    return "%.3f" % (max(0, ms) / 1000.0)


def _words(cl, begin, end):
    """A cueLine's words as [[text, begin, end, space after]]. Text between two cues that has no timing of its own
    (the spec allows it) is kept: joined on to the word it touches, or timed across the gap when it stands alone."""
    raw = (cl.get("value") or "").encode("utf-8")
    cues = sorted((c for c in cl.get("cue") or [] if _int(c.get("start")) is not None),
                  key=lambda c: (_int(c.get("byteStart"), 0), _int(c.get("start"))))
    parts, at = [], 0                      # [text, begin or None, end or None]
    for c in cues:
        bs, be = _int(c.get("byteStart")), _int(c.get("byteEnd"))
        if bs is None or be is None or bs < at or be < bs or be >= len(raw):
            parts = None                   # offsets that don't fit the line: go by the cues' own text
            break
        if bs > at:
            parts.append([raw[at:bs].decode("utf-8", "replace"), None, None])
        parts.append([raw[bs:be + 1].decode("utf-8", "replace"), _int(c["start"]), _int(c.get("end"))])
        at = be + 1
    if parts is None:
        spaced = "".join(str(c.get("value") or "") for c in cues) != (cl.get("value") or "")
        parts = [[str(c.get("value") or "") + (" " if spaced else ""), _int(c["start"]), _int(c.get("end"))] for c in cues]
    elif at < len(raw):
        parts.append([raw[at:].decode("utf-8", "replace"), None, None])
    out, prefix = [], ""
    for i, (text, b, e) in enumerate(parts):
        if b is not None:
            body = text.strip()
            if text[:1].isspace() and out:
                out[-1][3] = True
            if body:
                out.append([prefix + body, b, e, text[-1:].isspace()])
                prefix = ""
            elif out:
                out[-1][3] = True
            continue
        head, mid, tail = re.match(r"(\S*)(.*?)(\S*)$", text, re.S).groups()
        if head and out:
            out[-1][0] += head             # "Hello" + "," : it belongs to the word before
            head = ""
        later = [p[1] for p in parts[i + 1:] if p[1] is not None]
        alone = (head + mid).strip() if later else (head + mid + tail).strip()
        if (mid[:1].isspace() or (not head and not out)) and out:
            out[-1][3] = True
        if alone:
            b0 = out[-1][2] if out and out[-1][2] is not None else out[-1][1] if out else begin
            out.append([alone, b0, max(b0, later[0] if later else end), True])
        prefix = tail if later else ""     # "(" + "ooh" : it belongs to the word after
    for i, w in enumerate(out):
        if w[2] is None:
            w[2] = out[i + 1][1] if i + 1 < len(out) else end
        w[2] = max(w[1], w[2])
    return out


def _spans(words, shift):
    return "".join("<span begin=%s end=%s>%s</span>%s" % (quoteattr(_t(b - shift)), quoteattr(_t(e - shift)), escape(t),
                                                         " " if sp else "") for t, b, e, sp in words).rstrip()


def _pick(lists):
    """The main layer with the finest timing: 3 words, 2 lines, 1 plain text."""
    best, rank = None, 0
    for s in lists or []:
        if (s.get("kind") or "main") != "main":
            continue
        r = 3 if any(c.get("cue") for c in s.get("cueLine") or []) else \
            2 if s.get("synced") and any(_int(x.get("start")) is not None for x in s.get("line") or []) else \
            1 if any((x.get("value") or "").strip() for x in s.get("line") or []) else 0
        if r > rank:
            best, rank = s, r
    return best, rank


def lyrics(lists):
    """getLyricsBySongId's structuredLyrics -> {"timing": "words" | "lines" | "plain" | "none", "ttml", "text", "lang",
    "backing": lines with backing vocals, "voices": singers besides the lead}."""
    s, rank = _pick(lists)
    out = {"timing": ("none", "plain", "lines", "words")[rank], "ttml": None, "text": None,
           "lang": (s or {}).get("lang") or "", "backing": 0, "voices": 0}
    if not s:
        return out
    plain = [(x.get("value") or "").strip() for x in s.get("line") or []]
    if rank == 1:
        out["text"] = plain
        return out
    shift = _int(s.get("offset"), 0) or 0          # positive: the lyrics come sooner
    lines = s.get("line") or []
    rows = []                                      # [begin, end, agent or None, inner xml]
    if rank == 2:
        timed = [(_int(x.get("start")), _int(x.get("end")), (x.get("value") or "").strip()) for x in lines]
        timed = [x for x in timed if x[0] is not None]
        for i, (b, e, text) in enumerate(timed):
            if not text:
                continue
            if e is None or e < b:
                e = timed[i + 1][0] if i + 1 < len(timed) else b + 5000
            rows.append([b, max(b, e), None, escape(text)])
    else:
        role = {a.get("id"): a.get("role") or "main" for a in s.get("agents") or []}
        ids = {}                                   # the source's singer ids -> v1, v2 …; v1 is the lead
        for aid in [a for a, r in role.items() if r == "main"] + [a for a, r in role.items() if r in ("voice", "group")]:
            ids[aid] = "v%d" % (len(ids) + 1)
        out["voices"] = max(0, len(ids) - 1)
        by_index = {}
        for cl in s.get("cueLine") or []:
            by_index.setdefault(_int(cl.get("index"), -1), []).append(cl)
        for idx in sorted(by_index):
            main, back = [], []
            for cl in by_index[idx]:
                (back if role.get(cl.get("agentId")) == "bg" else main).append(cl)
            made = []
            for cl in main or back:                # backing vocals with no lead line stand as a line of their own
                cues = [c for c in cl.get("cue") or [] if _int(c.get("start")) is not None]
                b = _int(cl.get("start"), _int(cues[0]["start"]) if cues else None)
                if b is None:
                    continue
                e = _int(cl.get("end"))
                if e is None:
                    ends = [_int(c.get("end"), _int(c["start"])) for c in cues]
                    e = max(ends) if ends else b + 5000
                words = _words(cl, b, max(b, e))
                inner = _spans(words, shift) if words else escape((cl.get("value") or "").strip())
                if inner:
                    made.append([b, max(b, e), ids.get(cl.get("agentId")), inner])
            if main and made:
                for cl in back:
                    cues = [c for c in cl.get("cue") or [] if _int(c.get("start")) is not None]
                    b = _int(cl.get("start"), _int(cues[0]["start"]) if cues else made[0][0])
                    e = _int(cl.get("end"), max([_int(c.get("end"), _int(c["start"])) for c in cues] or [made[0][1]]))
                    words = _words(cl, b, max(b, e)) or [[(cl.get("value") or "").strip(), b, max(b, e), False]]
                    if words[0][0]:
                        made[0][3] += ' <span ttm:role="x-bg">%s</span>' % _spans(words, shift)
                        made[0][1] = max(made[0][1], e)
                        out["backing"] += 1
            rows += made
    if not rows:
        out.update(timing="plain" if any(plain) else "none", text=plain if any(plain) else None)
        return out
    rows.sort(key=lambda r: r[0])
    lang = out["lang"] if re.fullmatch(r"[A-Za-z]{2,3}(-[A-Za-z0-9]+)*", out["lang"]) and out["lang"].lower() not in ("xxx", "und") else ""
    agents = "".join('<ttm:agent type="%s" xml:id="%s"/>' % ("group" if role.get(a) == "group" else "person", v)
                     for a, v in ids.items()) if rank == 3 else ""
    body = "".join("<p begin=%s end=%s%s>%s</p>" % (quoteattr(_t(b - shift)), quoteattr(_t(e - shift)),
                                                   ' ttm:agent="%s"' % a if a else "", inner) for b, e, a, inner in rows)
    out["ttml"] = ('<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"%s>'
                   "<head><metadata>%s</metadata></head><body><div>%s</div></body></tt>"
                   % (" xml:lang=%s" % quoteattr(lang) if lang else "", agents, body))
    return out
