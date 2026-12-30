"""How lyrics in another script sound (readings1).

  python3 tests/test_readings.py

The sentences are made up. How well it does on real songs was measured on Dec 25, 2026 against the readings Navidrome has
of 23 songs: docs/history/readings1-NOTES.md. Standard library only.
"""
import http.client
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import threading
import time
from http.server import ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "server"))
import atlas_readings as R  # noqa: E402

bad = []


def check(what, ok, more=""):
    print("  %s %s%s" % ("ok  " if ok else "BAD ", what, "" if ok or more == "" else "  %s" % (more,)))
    if not ok:
        bad.append(what)


READ = R.Readings(log=lambda *a: None)


def sounds(*lines):
    """The readings of a song's lines, as somebody would read them."""
    return [line and " ".join(piece[2] for piece in line) for line in READ.song(list(lines))["lines"]]


def all_are(what, pairs, *with_):
    """Each line sounds as it should. `with_` are lines of the same song, which say what it is in."""
    got = sounds(*[line for line, _ in pairs], *with_)
    wrong = [(line, mine, right) for (line, right), mine in zip(pairs, got) if mine != right]
    check(what, not wrong, wrong)


# ---- Japanese
all_are("the particles ha, he and wo are said wa, e and o", [("私は海へ行く", "watashi wa umi e iku"), ("歌を歌う", "uta o utau"), ("母の花", "haha no hana")])
all_are("a kanji is read as its word is", [("今日の一日", "kyou no ichinichi"), ("一人と二人", "hitori to futari"), ("今と今日", "ima to kyou"), ("空を見上げた", "sora o miageta")])
all_are("long sounds are written as they are in kana", [("東京と大阪", "toukyou to oosaka"), ("コーヒー", "koohii"), ("ねぇ、もういいよ", "nee, mou ii yo")])
all_are("endings are written on to their word, and words that say something of their own are not",
        [("待っていた", "matte ita"), ("待ってる", "matteru"), ("食べなかった", "tabenakatta"), ("行きたいから", "ikitai kara"), ("静かな夜だった", "shizuka na yoru datta"), ("忘れてしまった", "wasurete shimatta")])
all_are("small kana", [("ちょっと待って", "chotto matte"), ("マッチ", "matchi"), ("パーティーのチェロ", "paatii no chero"), ("フィルムとヴァイオリン", "firumu to vaiorin")])
all_are("a word that is read otherwise beside others", [("他ならぬ", "hoka naranu"), ("あの娘が後から来る", "ano ko ga ato kara kuru"), ("三日後", "mikkago")])
all_are("signs go with the words they belong to, and our letters stay", [("「海へ」と言った！", '"umi e" to itta!'), ("夢を見る baby, oh yeah", "yume o miru baby, oh yeah"), ("春（はる）、夏", "haru (haru), natsu")])
check("a line of kanji only is Japanese in a Japanese song", sounds("東京", "ここにいる")[0] == "toukyou" and sounds("東京", "我在这里")[0] == "dong jing", sounds("東京", "ここにいる"))
check("a stretched out word nobody wrote down is still read", sounds("ああああー", "ランララン")[0].replace(" ", "") == "aaaaa", sounds("ああああー", "ランララン"))

# ---- Chinese
all_are("a sign at a time, without the tones", [("我的朋友", "wo de peng you"), ("绿色的月亮", "lü se de yue liang")])
all_are("the old signs too", [("我們聽著歌", "wo men ting zhe ge"), ("誰還記得", "shei hai ji de")])
all_are("a word decides how its signs sound", [("银行", "yin hang"), ("不行", "bu xing"), ("音乐", "yin yue"), ("快乐", "kuai le"), ("还给我", "huan gei wo"), ("还在这里", "hai zai zhe li"), ("重庆", "chong qing"), ("睡觉", "shui jiao"),
                                               ("感觉", "gan jue"), ("长大", "zhang da"), ("很长", "hen chang")])
all_are("the end of one word and the start of another are no word", [("晚上都在", "wan shang dou zai"), ("我到了", "wo dao le"), ("牵着手", "qian zhe shou"), ("完美的", "wan mei de"), ("天和地", "tian he di")])
all_are("must, and what only looks like it", [("也得去", "ye dei qu"), ("我也得到了", "wo ye de dao le"), ("说得好", "shuo de hao")])
all_are("signs in it", [("你好，世界！", "ni hao, shi jie!"), ("（再见）", "(zai jian)"), ("那儿", "nar"), ("唱 la la la", "chang la la la")])
check("a mountain typed as the sign for a part of a sign", sounds("⼭上")[0] == "shan shang", sounds("⼭上"))
yue = READ.song(["佢哋喺度唔知做乜嘢", "我愛你"])
check("a song in Cantonese has none: Mandarin would be wrong", yue == {"of": "yue", "lines": [None, None]}, yue)

# ---- letters by a table
all_are("Russian", [("Я ещё жду, моя весна", "ya yeshchyo zhdu, moya vesna"), ("День и ночь", "den i noch"), ("Большой съезд", "bolshoy syezd"), ("Старый синий дом", "stary siniy dom"), ("Что это?", "shto eto?")])
all_are("-ogo is -ovo, but not in every word", [("ничего другого", "nichevo drugovo"), ("его", "yevo"), ("много дорогого", "mnogo dorogovo"), ("Того", "tovo")])
check("Ukrainian by its own letters", sounds("Її голос, і хліб")[0] == "yiyi holos, i khlib", sounds("Її голос, і хліб"))
check("Serbian too", sounds("Ђорђе, љубав и њен џем")[0] == "đorđe, ljubav i njen džem", sounds("Ђорђе, љубав и њен џем"))
check("Bulgarian", READ.song(["Къде си, българска ръка", "Тъмна е нощта"])["of"] == "bg")
all_are("Korean, with what two syllables do to each other", [("사랑해", "saranghae"), ("독립문", "dongnimmun"), ("신라", "silla"), ("같이", "gachi"), ("먹는", "meongneun"), ("좋아", "joa"), ("한국어", "hangugeo"), ("않다", "anta"), ("밖에", "bakke"), ("있어요", "isseoyo")])
all_are("Greek", [("Η θάλασσα μου", "i thalassa mou"), ("μπαμπάς", "bampas")])

# ---- the song as a whole
song = READ.song(["Hello again", "君が好き (so much)", "", "la la la"])
check("lines in our letters have none", [line is not None for line in song["lines"]] == [False, True, False, False] and song["of"] == "ja", song)
line = "君が 好き。Baby"
check("each piece says which letters it belongs to", [(line[a:b], text) for a, b, text in READ.song([line])["lines"][0]] == [("君", "kimi"), ("が", "ga"), ("好き。", "suki."), ("Baby", "Baby")], READ.song([line]))
check("Arabic leaves its vowels out: none", READ.song(["مرحبا يا صديقي"]) == {"of": "", "lines": [None]})
check("a song in our letters is nothing to read", READ.song(["One", "Two"]) == {"of": "", "lines": [None, None]})
start = time.time()
READ.song(["忘れられない夏の終わりの帰り道で二人は手をつないでいた"] * 200)
check("200 lines are read in under three seconds", time.time() - start < 3, time.time() - start)
check("the dictionaries say who made them", all(name in R.lzma.open(READ.path).read(4000).decode("utf-8", "replace") for name in ("Nara Institute", "CC-CEDICT", "mozillazg")))

# ---- over HTTP
TMP = tempfile.mkdtemp(prefix="atlas-readings-test-")
os.makedirs(os.path.join(TMP, "atlas", "app6"))
os.environ.update(ATLAS_HOME=os.path.join(TMP, "atlas"), ATLAS_DOCTOR_DIR=os.path.join(TMP, "doctor"), ATLAS_TMP=os.path.join(TMP, "tmp"),
                  ATLAS_ND_DB=os.path.join(TMP, "navidrome.db"))
spec = importlib.util.spec_from_file_location("atlas", os.path.join(ROOT, "server", "atlas.py"))
atlas = importlib.util.module_from_spec(spec)
try:
    spec.loader.exec_module(atlas)
except SyntaxError as e:
    print("  skipped the server: server/atlas.py needs a newer Python than %d.%d (%s)" % (sys.version_info[0], sys.version_info[1], e))
    atlas = None
if atlas:
    check("the dictionaries are not opened before a song asks", atlas.READINGS.book is None)
    said = []
    atlas.READINGS.log = lambda *a: said.append(a)
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), atlas.Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    def ask(method, body=None):
        con = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=20)
        con.request(method, "/atlas/api/readings", body if body is None or isinstance(body, str) else json.dumps(body))
        r = con.getresponse()
        return r.status, json.loads(r.read())

    check("English with Russian letters hidden in it has no reading", ask("POST", {"lines": ["I like th\u0435 moon", "Hi"]}) == (200, {"of": "", "lines": [None, None]}))
    check("  and a Russian word with one of ours in it keeps its own", ask("POST", {"lines": ["\u043f\u0440\u0438\u0432eт"]})[1]["of"] == "ru")
    check("it says what it can read", ask("GET") == (200, READ.view()) and {"ja", "zh", "ru"} <= set(READ.view()["can"]))
    check("a song is read", ask("POST", {"lines": ["海へ", "Hi"]}) == (200, {"of": "ja", "lines": [[[0, 1, "umi"], [1, 2, "e"]], None]}), ask("POST", {"lines": ["海へ", "Hi"]}))
    for what, body in (("no song", {}), ("no lines", {"lines": "海"}), ("something else in it", {"lines": [1]}), ("too long a line", {"lines": ["海" * 501]}), ("too many lines", {"lines": [""] * 2001}), ("no JSON", "{")):
        check("%s is refused" % what, ask("POST", body)[0] == 400)
    atlas.READINGS.book, atlas.READINGS.path = None, os.path.join(TMP, "gone.dat")
    status, answer = ask("POST", {"lines": ["海へ"]})
    check("without the dictionaries it says so, and in the log", status == 503 and "dictionaries" in answer["error"] and len(said) == 1, (status, answer, said))
    check("and still reads what needs none", ask("POST", {"lines": ["Да"]}) == (200, {"of": "ru", "lines": [[[0, 2, "da"]]]}))
    httpd.shutdown()
shutil.rmtree(TMP, ignore_errors=True)

print("%d problem(s)" % len(bad) if bad else "All good.")
sys.exit(1 if bad else 0)
