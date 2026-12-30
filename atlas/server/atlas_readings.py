"""How lyrics in another script sound, in our letters (readings1): "machibouke sa oikakete mo" under the Japanese line.

Joey, Dec 25, 2026: "Can we add romanji lyrics under Japanese lyrics like in Apple Music? Same with Chinese/Russian?"
Navidrome hands some songs' readings over with the words (kind "pronunciation"). The desktop app takes those first and
asks here for the rest. Nothing leaves the NAS and nothing is kept: a song takes a tenth of a second.

  Japanese   A kanji has several readings, so the words have to be found first: the cheapest way through the line, by the
             costs of MeCab's dictionary (IPADIC), as MeCab does it. The spelling is the one Navidrome's readings have:
             kyou, not kyō; the particles wa, e and o. Endings are written on to their word.
  Chinese    Mandarin pinyin without the tones, a sign at a time. Where a sign sounds otherwise within a word, the word
             decides (CC-CEDICT). A song in Cantonese gets none: Mandarin would be wrong for every word of it.
  Cyrillic   Russian, Ukrainian, Belarusian, Serbian, Macedonian and Bulgarian letters by a table, and the few Russian
             words that are said otherwise than they are written: chto is shto, and -ogo is -ovo.
  Korean     Hangul is an alphabet: a table, with the changes between two syllables (Revised Romanization).
  Greek      By a table.

Arabic and Hebrew leave their vowels out, and Thai needs a dictionary of its own: those get none.

Which it is, is told by the whole song: a Japanese line can be kanji only. A line in our letters has no reading.

GET api/readings: {"can": [the languages]}.
POST api/readings {"lines": [the lines of one song]}: {"of": "ja" | "zh" | "ru" | "uk" | ... | "", "lines": for each
  [[from, to, "sound"], ...] or null}. `from` and `to` are places in the line, counted in letters (code points): what a
  piece of the sound belongs to, so that it can light up with it.

What the dictionaries are and who made them is in tools/build_readings.py and inside atlas_readings.dat.
Tests: tests/test_readings.py.
"""
import array
import json
import lzma
import os
import re
import sys
import threading
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
MOST_LINES, LONGEST = 2000, 500       # what one song may have: the desktop app keeps no more either
FAR = 1 << 60


# ---------------------------------------------------------------- which script

def is_kana(c):
    return "\u3041" <= c <= "\u3096" or "\u30a1" <= c <= "\u30fa" or c in "ーゝゞヽヾ"


def is_han(c):
    return "\u3400" <= c <= "\u9fff" or "\uf900" <= c <= "\ufaff" or "\U00020000" <= c <= "\U0003ffff" or c in "々〇"


def is_hangul(c):
    return "\uac00" <= c <= "\ud7a3"


def is_cyrillic(c):
    return "\u0400" <= c <= "\u052f"


def is_greek(c):
    return "\u0370" <= c <= "\u03ff" and c.isalpha()


SCRIPTS = (("kana", is_kana), ("han", is_han), ("hangul", is_hangul), ("cyrillic", is_cyrillic), ("greek", is_greek))
# Signs that written Mandarin does not use and written Cantonese can't do without.
CANTONESE = set("嘅咗唔喺嗰冇佢咁嘢啲乜嚟")


# Cyrillic letters that look like Latin ones. Lyric pages hide them in English words ("thе"), to know their text again.
ALIKE = str.maketrans("АВЕЅІЈКМНОРСТХҮаеѕіјорсухԁһ", "ABESIJKMHOPCTXYaesijopcyxdh")
MIXED = re.compile(r"(?=[^\W\d_]*[A-Za-z])(?=[^\W\d_]*[\u0400-\u052f])[^\W\d_]+")


def latin(line):
    """English words with such letters in them, spelled right again. A Russian word stays as it is."""
    def right(word):
        word = word.group()
        theirs = [c for c in word if is_cyrillic(c)]
        return word.translate(ALIKE) if len(theirs) * 2 <= len(word) and all(ord(c) in ALIKE for c in theirs) else word
    return MIXED.sub(right, line)


def plain(line):
    """The same letters in their usual form, none more and none fewer: a mountain that was typed as the sign for a part of
    a sign, and letters as wide as a kanji."""
    line = latin(line)
    return "".join(c if len(usual) != 1 else usual for c, usual in ((c, unicodedata.normalize("NFKC", c)) for c in line))


def count(line):
    return {name: sum(1 for c in line if fits(c)) for name, fits in SCRIPTS}


def cyrillic_of(text):
    """Which language Cyrillic letters are, by the ones only it has."""
    has = set(text.lower())
    for one, letters in (("mk", "ѓќѕ"), ("sr", "ђћљњџј"), ("be", "ў"), ("uk", "їєґі")):
        if has & set(letters):
            return one
    # Bulgarian has no letter of its own, but it has ъ as a vowel, and neither ы nor э.
    words = re.findall(r"[а-я]+", text.lower())
    if words and not has & set("ыэё") and sum("ъ" in w for w in words) * 12 > len(words):
        return "bg"
    return "ru"


# ---------------------------------------------------------------- the dictionaries

class Book:
    """atlas_readings.dat, unpacked. Half a second, once, when the first song asks."""

    def __init__(self, path):
        with open(path, "rb") as f:
            blob = lzma.decompress(f.read())
        end = blob.index(b"\n")
        at, part = end + 1, {}
        for name, size in json.loads(blob[:end])["parts"]:
            part[name] = blob[at:at + size]
            at += size
        self.words = part["words"]
        self.kinds = part["kinds"].decode("ascii")
        self.wide = len(self.kinds)
        self.joins = array.array("h")
        self.joins.frombytes(part["joins"])
        if sys.byteorder == "big":
            self.joins.byteswap()
        self.signs = {line[0]: line[1:] for line in part["signs"].decode("utf-8").splitlines()}
        self.runs = dict(line.split("\t") for line in part["runs"].decode("utf-8").splitlines())
        self.longest = max(map(len, self.runs), default=0)

    def starting(self, text):
        """The words `text` starts with: [(how long, id, cost, sound)]."""
        out, words, low = [], self.words, 0
        for long in range(1, len(text) + 1):
            head = text[:long].encode("utf-8")
            # The first line that is not before `head`: halved until it is found.
            high = len(words)
            while low < high:
                middle = words.rfind(b"\n", 0, (low + high) // 2) + 1
                if middle < low:
                    middle = low
                stop = words.find(b"\n", middle) + 1 or len(words)
                if words[middle:words.index(b"\t", middle)] < head:
                    low = stop
                else:
                    high = middle
            if not words.startswith(head, low):
                break
            at = low
            while words.startswith(head + b"\t", at):
                stop = words.index(b"\n", at)
                _, one, cost, sound = words[at:stop].split(b"\t")
                out.append((long, int(one), int(cost), sound.decode("utf-8")))
                at = stop + 1
        return out


# ---------------------------------------------------------------- Japanese

ROMAJI = {}
for row, sounds in (("アイウエオ", "a i u e o"), ("カキクケコ", "ka ki ku ke ko"), ("サシスセソ", "sa shi su se so"), ("タチツテト", "ta chi tsu te to"),
                    ("ナニヌネノ", "na ni nu ne no"), ("ハヒフヘホ", "ha hi fu he ho"), ("マミムメモ", "ma mi mu me mo"), ("ヤユヨ", "ya yu yo"),
                    ("ラリルレロ", "ra ri ru re ro"), ("ワヰヱヲ", "wa i e o"), ("ガギグゲゴ", "ga gi gu ge go"), ("ザジズゼゾ", "za ji zu ze zo"),
                    ("ダヂヅデド", "da ji zu de do"), ("バビブベボ", "ba bi bu be bo"), ("パピプペポ", "pa pi pu pe po"), ("ヴ", "vu"), ("ァィゥェォ", "a i u e o"),
                    ("ャュョヮ", "ya yu yo wa"), ("ヵヶ", "ka ke")):
    ROMAJI.update(zip(row, sounds.split()))
SMALL = {"ャ": "a", "ュ": "u", "ョ": "o", "ァ": "a", "ィ": "i", "ゥ": "u", "ェ": "e", "ォ": "o", "ヮ": "a"}
# What stands before a small vowel, without its own: ki + ya = kya, te + i = ti, fu + a = fa.
STEMS = {"シ": "sh", "チ": "ch", "ジ": "j", "ヂ": "j", "テ": "t", "デ": "d", "ト": "t", "ド": "d", "ツ": "ts", "フ": "f", "ヴ": "v", "ウ": "w", "ク": "kw", "グ": "gw", "ス": "sw"}
STOPS = {"、": ",", "，": ",", "。": ".", "．": ".", "！": "!", "？": "?", "「": '"', "」": '"', "『": '"', "』": '"', "（": "(", "）": ")", "…": "...", "：": ":", "；": ";",
         "“": '"', "”": '"', "‘": "'", "’": "'"}
# Words that a song reads otherwise than IPADIC does: the word, what stands before it, what comes after it, its sound.
SUNG = [(word, re.compile("(?:%s)$" % before), re.compile(after), sound) for word, before, after, sound in (
    ("娘", "[あこそ]の", "", "コ"),
    ("他", "", "なら|[のにはも]", "ホカ"),
    ("後", "(?:^|[^\u3400-\u9fff0-9０-９])", "から|[でにのはをも]", "アト"),
    ("日", "", "ごと", "ヒ"),
)]


def katakana(text):
    return "".join(chr(ord(c) + 0x60) if "\u3041" <= c <= "\u3096" or c in "ゝゞ" else c for c in text)


def romaji(kana):
    """トウキョウ -> toukyou. What is no kana stays as it is."""
    out, at, double = "", 0, False
    while at < len(kana):
        c, nxt = kana[at], kana[at + 1:at + 2]
        at += 1
        if c == "ッ":
            double = True
            continue
        if c == "ン":
            sound = "n'" if nxt and nxt in "アイウエオヤユヨ" else "n"
        elif c == "ー":
            sound = out[-1] if out[-1:] in tuple("aiueo") else ""
        elif c in ROMAJI:
            sound = ROMAJI[c]
            if nxt in SMALL and nxt and c not in SMALL:
                stem, tail = STEMS.get(c, sound[:-1]), SMALL[nxt]
                if nxt in "ァィゥェォ" and tail == sound[-1]:       # nee, naa: the same vowel goes on
                    stem = sound
                if nxt in "ャュョ" and stem not in ("sh", "ch", "j"):
                    stem += "y"
                if stem and not (c in "アイエオ" or (c == "ウ" and nxt == "ゥ")):
                    sound = stem + tail
                    at += 1
        else:
            sound = c
        if double and sound[:1].isalpha() and sound[0] not in "aiueon":
            sound = ("t" if sound.startswith("ch") else sound[0]) + sound
        double = False
        out += sound
    return out


# Letters of one kind in a row that no dictionary has: how much such a word costs, by kind (unk.def of IPADIC). A row of
# katakana is most likely a name or a word from abroad; hiragana is mostly a sound or a word stretched out.
STRANGE = {"katakana": (1285, 9461), "hiragana": (1285, 13069), "han": (1285, 11426), "other": (1285, 9000)}


def kind_of(c):
    if is_han(c):
        return "han"
    if "\u3041" <= c <= "\u3096" or c in "ゝゞ":
        return "hiragana"
    return "katakana" if is_kana(c) else "other"


def words_of(book, text):
    """The cheapest way through a text without spaces: [(from, to, id, sound in katakana)]."""
    count_ = len(text)
    ends = [[] for _ in range(count_ + 1)]            # at each place, the words that end there: (id, cost so far, from, which before, sound)
    ends[0] = [(0, 0, 0, -1, "")]
    joins, wide = book.joins, book.wide
    for at in range(count_):
        before = ends[at]
        if not before:
            continue
        found = [(long, one, cost, sound or katakana(text[at:at + long])) for long, one, cost, sound in book.starting(text[at:at + 24])]
        kind = kind_of(text[at])
        stop = at + 1
        while stop < count_ and kind_of(text[stop]) == kind:
            stop += 1
        if kind == "katakana" or not found:
            one, cost = STRANGE[kind]
            sizes = {stop - at} if kind in ("katakana", "other") else set(range(1, min(4, stop - at) + 1))
            have = {size for size, _, _, _ in found}
            found += [(size, one, cost, katakana(text[at:at + size])) for size in sizes if size not in have]
        for long, one, cost, sound in found:
            best, which = FAR, -1
            for nth, (left, so_far, _, _, _) in enumerate(before):
                all_ = so_far + joins[left * wide + one]
                if all_ < best:
                    best, which = all_, nth
            ends[at + long].append((one, best + cost, at, which, sound))
    last = min(range(len(ends[count_])), key=lambda nth: ends[count_][nth][1] + joins[ends[count_][nth][0] * wide])
    out, at, nth = [], count_, last
    while at > 0:
        one, _, start, which, sound = ends[at][nth]
        for word, before, after, sung in SUNG:
            if text[start:at] == word and before.search(text[:start]) and after.match(text[at:]):
                sound = sung
        out.append((start, at, one, sound))
        at, nth = start, which
    return out[::-1]


JAPANESE = "\u3041-\u3096\u30a1-\u30fa\u30fc-\u30feゝゞ々〇\u3400-\u9fff\uf900-\ufaff"
PARTS = re.compile("[%s]+|[^%s]+" % (JAPANESE, JAPANESE))
# A verb that goes with another and has lost its first sound: mi + teru, itte + shimau -> itchau.
SHORT = tuple("てでちじとどたる")


def japanese(book, line):
    """[[from, to, sound]] of a line with kana or kanji in it."""
    out = Row(line)
    for run in re.finditer(r"[^\s\u3000]+", line):
        # What is Japanese in it, and letters and signs, one after the other: the dictionary is for the first.
        for part in PARTS.finditer(run.group()):
            at, text = run.start() + part.start(), part.group()
            if not (is_kana(text[0]) or is_han(text[0])):
                out.signs(at, at + len(text))
                continue
            word, last, hold = None, "", False
            for start, stop, one, sound in words_of(book, text):
                kind, own = book.kinds[one], text[start:stop]
                joined = word and (hold or word[2].endswith("ッ") or own[0] in SMALL_ONES
                                   or kind == "g" and last != "a" or kind == "v" and (own.startswith(SHORT) or text[start - 1] not in "てで"))
                if joined:
                    word[1], word[2] = at + stop, word[2] + sound
                else:
                    if word:
                        out.word(word[0], word[1], romaji(word[2]))
                    word = [at + start, at + stop, sound]
                last, hold = kind, kind == "p"
            out.word(word[0], word[1], romaji(word[2]))
    return out.told()


SMALL_ONES = set("ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮー")


class Row:
    """A line's pieces, with the signs between the words where they belong: a comma goes with the word before it, a
    bracket with the one after."""
    AFTER = set("、，。．！？」』）】》〉”’…：；・,.!?):;~〜～-—–♪%")
    BEFORE = set("「『（【《〈“‘(")

    def __init__(self, line):
        self.line, self.out, self.waits = line, [], None

    def word(self, start, stop, text):
        if self.waits:
            start, text, self.waits = self.waits[0], self.waits[1] + text, None
        if text:
            self.out.append([start, stop, text])

    def signs(self, start, stop):
        """What is no word of the language: signs, numbers, and words in our letters."""
        for part in re.finditer(r"[\w'’&]+|([^\w\s])\1*|.", self.line[start:stop]):
            at, end, text = start + part.start(), start + part.end(), "".join(STOPS.get(c, c) for c in part.group())
            c = part.group()
            touches = self.out and self.out[-1][1] == at
            if not c[0].isalnum() and (c[0] in self.BEFORE or c[0] == '"' and not touches):
                self.waits = (self.waits[0], self.waits[1] + text) if self.waits else (at, text)
            elif not c[0].isalnum() and touches and not self.waits and (c[0] in self.AFTER or c[0] == '"'):
                self.out[-1][1], self.out[-1][2] = end, self.out[-1][2] + text
            else:
                self.word(at, end, text)

    def told(self):
        if self.waits and self.out:
            self.out[-1][2] += self.waits[1]
        return self.out


# ---------------------------------------------------------------- Chinese

# "Must" is dei: ye dei zhan. After these, and not before those: ye de dao is "gets, too".
# 地 is di, the ground, at the start and after these. Elsewhere by itself it makes an adverb: man man de.
GROUND = ("", " ", "\u3000", "和", "与", "與", "天")
MUST, ENOUGH = re.compile("[也就还還都又总總]是?$"), tuple("到了很太不起")


def chinese(book, line):
    out, at = Row(line), 0
    while at < len(line):
        if not is_han(line[at]):
            stop = at + 1
            while stop < len(line) and not is_han(line[stop]):
                stop += 1
            for run in re.finditer(r"\S+", line[at:stop]):
                out.signs(at + run.start(), at + run.end())
            at = stop
            continue
        sounds = "dei" if line[at] == "得" and MUST.search(line[:at]) and not line.startswith(ENOUGH, at + 1) else None
        for long in range(0 if sounds else min(book.longest, len(line) - at), 1, -1):
            sounds = book.runs.get(line[at:at + long])
            if sounds:
                break
        if line[at] == "地" and not sounds and line[max(0, at - 1):at] in GROUND:
            sounds = "di"
        for nth, sound in enumerate(sounds.split() if sounds else [book.signs.get(line[at], line[at])]):
            if sound == "r" and out.out and out.out[-1][1] == at + nth:       # na + r
                out.out[-1][1], out.out[-1][2] = at + nth + 1, out.out[-1][2] + sound
            else:
                out.word(at + nth, at + nth + 1, sound)
        at += len(sounds.split()) if sounds else 1
    return out.told()


# ---------------------------------------------------------------- letters by a table

RU = dict(zip("абвгдеёжзийклмнопрстуфхцчшщъыьэюя", "a b v g d e yo zh z i y k l m n o p r s t u f kh ts ch sh shch  y  e yu ya".split(" ")))
CYRILLIC = {
    "ru": RU,
    "be": dict(RU, **{"г": "h", "і": "i", "ў": "w", "ё": "yo"}),
    "uk": dict(RU, **{"г": "h", "ґ": "g", "е": "e", "є": "ye", "и": "y", "і": "i", "ї": "yi", "щ": "shch", "'": "", "’": ""}),
    "bg": dict(RU, **{"щ": "sht", "ъ": "a", "ь": "y"}),
    "sr": dict(zip("абвгдђежзијклљмнњопрстћуфхцчџш", "a b v g d đ e ž z i j k l lj m n nj o p r s t ć u f h c č dž š".split())),
}
CYRILLIC["mk"] = dict(CYRILLIC["sr"], **{"ѓ": "gj", "ќ": "kj", "ѕ": "dz"})
VOWELS = set("аеёиоуыэюяіїєў")
# Said otherwise than written. The endings -ogo and -ego of "whose, which" have a v, but these words have none.
SAID = {"что": "shto", "чтобы": "shtoby", "чтоб": "shtob", "ничто": "nishto", "конечно": "koneshno", "скучно": "skushno", "его": "yevo", "сегодня": "sevodnya", "нечто": "nechto"}
NO_V = {"много", "немного", "намного", "строго", "нестрого", "дорого", "недорого", "убого", "полого", "отлого", "лого", "ого-го"}


def cyrillic(line, of):
    table, out = CYRILLIC[of], []
    for run in re.finditer(r"\S+", line):
        text, at = "", 0
        for part in re.finditer(r"[\u0400-\u052f'’]+|[^\u0400-\u052f'’]+", run.group()):
            text += word_of(unicodedata.normalize("NFC", part.group().lower()), table, of) if is_cyrillic(part.group().strip("'’")[:1] or " ") else part.group().lower()
        text = "".join(STOPS.get(c, c) for c in text)
        if text:
            out.append([run.start(), run.end(), text])
    return out


def word_of(word, table, of):
    if of == "ru":
        if word in SAID:
            return SAID[word]
        if len(word) > 3 and word.endswith(("ого", "его")) and word not in NO_V:
            word = word[:-2] + "во"
    out = ""
    for at, c in enumerate(word):
        before = word[at - 1] if at else ""
        sound = table.get(c, c)
        # ye at the start of a word, after a vowel and after the signs that part them; e after a consonant.
        if of in ("ru", "be") and c == "е" and (not before or before in VOWELS or before in "ъь"):
            sound = "ye"
        if of == "ru" and c in "ыи" and word[at + 1:] == "й":
            return out + "y" if c == "ы" else out + "iy"
        out += sound
    return out


GREEK_PAIRS = {"αι": "ai", "ει": "ei", "οι": "oi", "ου": "ou", "αυ": "av", "ευ": "ev", "μπ": "b", "ντ": "nt", "γγ": "ng", "γκ": "gk", "τσ": "ts", "τζ": "tz"}
GREEK = dict(zip("αβγδεζηθικλμνξοπρσςτυφχψω", "a v g d e z i th i k l m n x o p r s s t y f ch ps o".split()))


def greek(line):
    out = []
    for run in re.finditer(r"\S+", line):
        plain = "".join(c for c in unicodedata.normalize("NFD", run.group().lower()) if not unicodedata.combining(c))
        text, at = "", 0
        while at < len(plain):
            pair = GREEK_PAIRS.get(plain[at:at + 2])
            if pair == "b" and at:
                pair = "mp"
            text += pair or GREEK.get(plain[at], plain[at])
            at += 2 if pair else 1
        out.append([run.start(), run.end(), text])
    return out


# ---------------------------------------------------------------- Korean

FIRST = "g kk n d tt r m b pp s ss  j jj ch k t p h".split(" ")
MIDDLE = "a ae ya yae eo e yeo ye o wa wae oe yo u wo we wi yu eu ui i".split()
# How a syllable ends before a consonant, and what goes over to the next one when that starts with a vowel.
LAST = " k k k n n n t l k m l l l p l m p p t t ng t t k t p t".split(" ")
OVER = [("", ""), ("", "g"), ("", "kk"), ("k", "s"), ("", "n"), ("n", "j"), ("", "n"), ("", "d"), ("", "r"), ("l", "g"), ("l", "m"), ("l", "b"), ("l", "s"), ("l", "t"), ("l", "p"),
        ("", "r"), ("", "m"), ("", "b"), ("p", "s"), ("", "s"), ("", "ss"), ("ng", ""), ("", "j"), ("", "ch"), ("", "k"), ("", "t"), ("", "p"), ("", "")]
NASAL = {"k": "ng", "t": "n", "p": "m"}


def korean(line):
    out = []
    for run in re.finditer(r"\S+", line):
        text, word, carry = "", run.group(), None
        for at, c in enumerate(word):
            if not is_hangul(c):
                text, carry = text + STOPS.get(c, c), None
                continue
            first, rest = divmod(ord(c) - 0xAC00, 588)
            middle, last = divmod(rest, 28)
            head = FIRST[first] if carry is None else carry
            nxt = word[at + 1:at + 2]
            carry, end = None, LAST[last]
            if last and nxt and is_hangul(nxt):
                follows = (ord(nxt) - 0xAC00) // 588
                if FIRST[follows] == "":
                    end, carry = OVER[last]
                    # d and t before i are j and ch: gachi, not gati
                    if carry in ("d", "t") and (ord(nxt) - 0xAC00) % 588 // 28 == 20:
                        carry = {"d": "j", "t": "ch"}[carry]
                elif FIRST[follows] == "h" and end in ("k", "t", "p"):
                    end, carry = "", {"k": "k", "t": "ch" if last == 22 else "t", "p": "p"}[end]
                elif last in (6, 15, 27) and FIRST[follows] in ("g", "d", "j"):      # an h that ends a syllable hardens what comes
                    end, carry = {6: "n", 15: "l", 27: ""}[last], {"g": "k", "d": "t", "j": "ch"}[FIRST[follows]]
                elif FIRST[follows] in ("n", "m") and end in NASAL:
                    end = NASAL[end]
                elif FIRST[follows] == "r":
                    end, carry = (NASAL.get(end, end), "n") if end in ("k", "t", "p", "m", "ng") else ("l", "l") if end in ("n", "l") else (end, None)
                elif FIRST[follows] == "n" and end == "l":
                    carry = "l"
            text += head + MIDDLE[middle] + end
        out.append([run.start(), run.end(), text])
    return out


# ---------------------------------------------------------------- a song

class Readings:
    def __init__(self, path=None, log=print):
        self.path = path or os.path.join(HERE, "atlas_readings.dat")
        self.log, self.lock, self.book = log, threading.Lock(), None

    def dictionaries(self):
        with self.lock:
            if self.book is None:
                self.book = Book(self.path)
            return self.book

    def view(self):
        return {"can": ["ja", "zh", "ko", "el"] + sorted(CYRILLIC)}

    def post(self, body):
        lines = body.get("lines") if isinstance(body, dict) else None
        if not isinstance(lines, list) or len(lines) > MOST_LINES or not all(isinstance(line, str) and len(line) <= LONGEST for line in lines):
            return 400, {"error": "Send the lines of one song."}
        try:
            return 200, self.song(lines)
        except (OSError, lzma.LZMAError, ValueError) as e:
            self.log("readings: the dictionaries can't be read", e)
            return 503, {"error": "Atlas can't read its dictionaries right now."}

    def song(self, lines):
        """What a song is in, and each line's reading."""
        lines = [plain(line) for line in lines]
        counts = [count(line) for line in lines]
        all_ = {name: sum(one[name] for one in counts) for name, _ in SCRIPTS}
        signs_ = all_["kana"] + all_["han"]
        if not sum(all_.values()):
            return {"of": "", "lines": [None] * len(lines)}
        text = "\n".join(lines)
        # A song in Chinese can have a line of kana in it, and one in Japanese has kana all over.
        is_japanese = signs_ and all_["kana"] * 10 >= signs_
        cantonese = not is_japanese and sum(c in CANTONESE for c in text) * 50 > all_["han"]
        letters = cyrillic_of(text) if all_["cyrillic"] else ""
        most = max(all_, key=all_.get)
        of = {"kana": "ja", "han": "ja" if is_japanese else "yue" if cantonese else "zh", "hangul": "ko", "cyrillic": letters, "greek": "el"}[most]
        told = []
        for line, has in zip(lines, counts):
            if has["kana"] or has["han"] and is_japanese:
                told.append(japanese(self.dictionaries(), line))
            elif has["han"]:
                told.append(None if cantonese else chinese(self.dictionaries(), line))
            elif has["hangul"]:
                told.append(korean(line))
            elif has["cyrillic"]:
                told.append(cyrillic(line, letters))
            elif has["greek"]:
                told.append(greek(line))
            else:
                told.append(None)
        return {"of": of, "lines": [line or None for line in told]}
