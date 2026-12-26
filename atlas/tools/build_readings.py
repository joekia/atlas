"""Makes server/atlas_readings.dat: what atlas_readings.py knows of Japanese and Chinese, in one file.

  python3 tools/build_readings.py IPADIC CEDICT PINYIN

  IPADIC   the folder mecab-ipadic of github.com/taku910/mecab (NAIST and ICOT, free to use and to pass on)
  CEDICT   cedict_1_0_ts_utf-8_mdbg.txt from mdbg.net (CC-CEDICT, CC BY-SA 4.0)
  PINYIN   kMandarin.txt of github.com/mozillazg/pinyin-data (MIT)

The file is packed with lzma. Unpacked it is one line of JSON that says how long each part is, then the parts:

  notes    who made the dictionaries, and on what terms
  words    Japanese: "surface TAB id TAB cost TAB sound", in the order of their bytes. `sound` is in katakana, as the word
           is said where that differs from how it is written (the particles ha, he and wo). Empty when it is the surface.
  joins    how willingly one word follows another: ids x ids numbers of two bytes
  kinds    one letter for each id: does such a word stand by itself (see kind_of)
  signs    Chinese: a sign and its sound, without the tone
  runs     Chinese words in which a sign sounds otherwise than by itself: "word TAB sound sound"

Only run again to take newer dictionaries. Standard library only.
"""
import array
import csv
import glob
import io
import json
import lzma
import os
import re
import sys
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "server", "atlas_readings.dat")

NOTES = """Japanese: IPADIC 2.7.0 for MeCab. Copyright 2000, 2001, 2002, 2003 Nara Institute of Science and Technology. All Rights Reserved.
Use, reproduction, and distribution of this software is permitted. Any copy of this software, whether in its original form or modified, must include both the above copyright notice and the following paragraphs.
Nara Institute of Science and Technology (NAIST), the copyright holders, disclaims all warranties with regard to this software, including all implied warranties of merchantability and fitness, in no event shall NAIST be liable for any special, indirect or consequential damages or any damages whatsoever resulting from loss of use, data or profits, whether in an action of contract, negligence or other tortuous action, arising out of or in connection with the use or performance of this software.
A large portion of the dictionary entries originate from ICOT Free Software: each user may freely distribute it, in its original form or modified, with no warranty whatsoever.
Chinese words: CC-CEDICT, https://cc-cedict.org, CC BY-SA 4.0. Changed: only the words whose signs sound otherwise than by themselves, without tones.
Chinese signs: pinyin-data, https://github.com/mozillazg/pinyin-data, Copyright (c) 2016 mozillazg, MIT License. Changed: one sound for each sign, without its tone.
"""

# ---------------------------------------------------------------- Japanese

# What a word does with the words around it, by what IPADIC says of it. "g" is written on to the one before it (nai + ta), "p" on
# to the one after it, "v" is a verb that goes with another, "a" is a particle, "." stands by itself.
GLUED = {"て", "で", "ば", "ちゃ", "ちゃあ", "じゃ", "つつ", "ながら", "たって"}
APART = ("特殊・ダ", "特殊・デス", "特殊・ヤ", "特殊・ジャ", "五段", "形容詞")


def kind_of(row):
    a, b, form = row[4], row[5], row[8]
    if a == "助詞":
        return "g" if b == "接続助詞" and row[0] in GLUED else "a"
    if a == "助動詞":
        return "." if form.startswith(APART) else "g"
    if b == "接尾":
        return "g"
    if a == "動詞" and b == "非自立":
        return "v"
    return "p" if a == "接頭詞" else "."


# Words IPADIC would rather take apart: ichi + nin for hitori. As plain nouns, and cheaper than their parts.
OWN = dict(zip("一人 二人 二日 三日 四日 五日 六日 七日 八日 九日 十日 二十歳".split(), "ヒトリ フタリ フツカ ミッカ ヨッカ イツカ ムイカ ナノカ ヨウカ ココノカ トオカ ハタチ".split()))
NOUN, CHEAP = 1285, -1500


def said(surface, reading, spoken):
    """How a word is written in katakana, but with the particles ha, he and wo as they are said."""
    if len(reading) == len(spoken):
        reading = "".join(y if (x, y) in (("ハ", "ワ"), ("ヘ", "エ"), ("ヲ", "オ")) else x for x, y in zip(reading, spoken))
    kana = "".join(chr(ord(c) + 0x60) if "\u3041" <= c <= "\u3096" else c for c in surface)
    return "" if kana == reading else reading


def japanese(folder):
    best, kinds = {}, {}
    for path in sorted(glob.glob(os.path.join(folder, "*.csv"))):
        with open(path, encoding="euc-jp") as f:
            for row in csv.reader(io.StringIO(f.read())):
                surface, left, right, cost = row[0], int(row[1]), int(row[2]), int(row[3])
                assert left == right, row
                kinds[left] = kind_of(row)
                # A name in hiragana is mostly no name in a song, but the start of one word and the end of another.
                if row[5] == "固有名詞" and re.fullmatch("[\u3041-\u3096ー]+", surface):
                    continue
                surface = unicodedata.normalize("NFKC", surface)
                key = (surface, left)
                if key not in best or cost < best[key][0]:
                    best[key] = (cost, said(surface, row[11], row[12]))
    best.update({(word, NOUN): (CHEAP, sound) for word, sound in OWN.items()})
    with open(os.path.join(folder, "matrix.def"), encoding="ascii") as f:
        wide, high = map(int, f.readline().split())
        joins = array.array("h", bytes(2 * wide * high))
        for line in f:
            a, b, cost = map(int, line.split())
            joins[a * high + b] = cost
    if sys.byteorder == "big":
        joins.byteswap()
    rows = sorted((surface.encode("utf-8"), one, cost, sound) for (surface, one), (cost, sound) in best.items())
    words = b"".join(b"%s\t%d\t%d\t%s\n" % (s, one, cost, sound.encode("utf-8")) for s, one, cost, sound in rows)
    return words, joins.tobytes(), "".join(kinds.get(i, ".") for i in range(wide)).encode("ascii")


# ---------------------------------------------------------------- Chinese

TONES = {"\u0300", "\u0301", "\u0304", "\u030c"}


def toneless(sound):
    """lǜ -> lü, zhōng -> zhong"""
    return unicodedata.normalize("NFC", "".join(c for c in unicodedata.normalize("NFD", sound) if c not in TONES))


# Signs whose first sound in the table is not the one they mostly have in a song.
SIGNS = {"着": "zhe", "著": "zhe", "谁": "shei", "誰": "shei", "妳": "ni", "长": "chang", "長": "chang", "嗯": "en", "地": "de"}
# Words that are left out: in a song the same signs are mostly the end of one word and the start of another (wan shang +
# dou, not Shangdu), or the word has its everyday sound (dao le, not dao liao).
NOT = set("""着地 着处 着手 着数 着法 着然 着花 着衣 着边 着棋 着笔 着力 着劲 着床 着墨 着意 着重 着装 吸着 得着 引着 点着 花着 要着 身着 水着 正着 猜着 穿着 失着 找着 无着
了得 了事 了当 了局 得了 到了 公了 私了 必得 的款 美的 中的 准的 寻的 破的 端的 面的 打的 地和 天和 和面 和牌 要地 对地 开地 填地 吸地 分地""".split())
# Of the names of places with two signs, only these: the others are swallowed parts of a sentence.
PLACES = set("重庆 重慶 成都 京都 西藏 厦门 廈門 柏林 长安 長安 长江 長江 长城 長城".split())
# The simplified and the old way to write a sign that words are left out by.
OLD = str.maketrans("着处数边笔劲点无当准寻面对开", "著處數邊筆勁點無當準尋麵對開")


def chinese(cedict, pinyin):
    signs = {}
    with open(pinyin, encoding="utf-8") as f:
        for line in f:
            m = re.match(r"U\+([0-9A-F]+):\s*([^\s,#]+)", line)
            if m:
                signs[chr(int(m.group(1), 16))] = toneless(m.group(2))
    signs.update(SIGNS)
    runs, plain = {}, set()
    with open(cedict, encoding="utf-8") as f:
        for line in f:
            m = re.match(r"(\S+) (\S+) \[([^\]]+)\]", line)
            if not m or line.startswith("#"):
                continue
            is_place = m.group(3)[:1].isupper() and len(m.group(1)) == 2
            sounds = [re.sub(r"\d$", "", s).replace("u:", "ü").lower() for s in m.group(3).split()]
            for word in {m.group(1), m.group(2)}:
                if len(word) < 2 or len(word) != len(sounds) or not all(c in signs for c in word):
                    continue
                if [signs[c] for c in word] == sounds:
                    plain.add(word)
                elif not is_place or word in PLACES:
                    runs.setdefault(word, " ".join(sounds))
    runs["太行"] = "tai hang"        # the mountains, without the word for mountains
    # A word that has both sounds has the everyday one: ba le, wen he.
    for word in plain | NOT | {word.translate(OLD) for word in NOT}:
        runs.pop(word, None)
    return ("".join("%s%s\n" % (c, s) for c, s in sorted(signs.items())).encode("utf-8"),
            "".join("%s\t%s\n" % (w, s) for w, s in sorted(runs.items())).encode("utf-8"))


def main():
    ipadic, cedict, pinyin = sys.argv[1:4]
    words, joins, kinds = japanese(ipadic)
    signs, runs = chinese(cedict, pinyin)
    parts = [("notes", NOTES.encode("utf-8")), ("words", words), ("joins", joins), ("kinds", kinds), ("signs", signs), ("runs", runs)]
    head = json.dumps({"v": 1, "parts": [[name, len(body)] for name, body in parts]}).encode("ascii") + b"\n"
    packed = lzma.compress(head + b"".join(body for _, body in parts), preset=9 | lzma.PRESET_EXTREME)
    with open(sys.argv[4] if len(sys.argv) > 4 else OUT, "wb") as f:
        f.write(packed)
    print({name: len(body) for name, body in parts}, "packed", len(packed))


if __name__ == "__main__":
    main()
