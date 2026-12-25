#!/usr/bin/env python3
"""Checks that tools/check-pages.py refuses a news.js that is not right, with made-up ones on a copy of the pages.

    python3 tools/check-news.py
"""
import json, os, shutil, subprocess, sys, tempfile

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
TMP = tempfile.mkdtemp(prefix="check-news-")
UI = os.path.join(TMP, "app/ui")
bad = 0


def write(name, words):
    with open(os.path.join(UI, name), "w", encoding="utf-8") as file:
        file.write(words)


def entry(number, **other):
    return {"release": number, "date": None, "name": "A name", "line": "A line.", "where": "Over there.", "go": "albums", "drawing": "made_up", "fixed": [], **other}


def without(part):
    return {name: held for name, held in entry(1).items() if name != part}


def news(*entries):
    return f"// Words.\nconst NEWS = {json.dumps(entries, indent=2)};\n"


def check(what, words, wanted=None):
    """`wanted`: what check-pages has to say of it, or None when it is to pass."""
    global bad
    write("news.js", words)
    done = subprocess.run([sys.executable, os.path.join(TMP, "tools/check-pages.py")], capture_output=True, text=True)
    good = done.returncode == 0 if wanted is None else done.returncode == 1 and wanted in done.stdout
    print(f"{'ok ' if good else 'BAD'}  {what}{'' if good else f'  {done.stdout}{done.stderr}'}")
    bad += not good


try:
    os.makedirs(os.path.join(TMP, "tools"))
    shutil.copy(os.path.join(ROOT, "tools/check-pages.py"), os.path.join(TMP, "tools"))
    shutil.copytree(os.path.join(ROOT, "app/ui"), UI)
    shutil.copytree(os.path.join(ROOT, "app/src"), os.path.join(TMP, "app/src"))
    write("news-drawings.js", '"use strict";\n\nconst NEWS_DRAWINGS = {\n  made_up() {},\n};\n')

    check("an empty list passes", news())
    check("whole entries pass", news(entry(3), entry(2, date="2027-01-01", fixed=["Small"]), entry(1, date="2026-12-25")))
    check("so do two of one day, and a number that was left out", news(entry(3, date="2027-01-01"), entry(1, date="2027-01-01")))
    for part in entry(1):
        check(f"refused: no {part}", news(without(part)), f"has no {part}")
    for part, held in (("release", 0), ("release", True), ("date", "2027-02-30"), ("name", " "), ("line", None), ("where", ""), ("go", "nowhere"), ("drawing", "none"), ("fixed", "Small"), ("fixed", [""])):
        check(f"refused: {part} is {json.dumps(held)}", news(entry(1, **{part: held})), f"its {part} is")
    check("refused: a part that nothing reads", news(entry(1, more="x")), "which nothing reads")
    check("refused: two with the same number", news(entry(1), entry(1)), "Two have the same number")
    check("refused: the oldest first", news(entry(1), entry(2)), "The newest goes first")
    check("refused: an older one with a later day", news(entry(2, date="2027-01-01"), entry(1, date="2027-01-08")), "went out on 2027-01-08, after")
    check("refused: a name that stands twice", news(entry(1)).replace('"name"', '"name": "Another", "name"'), "name stands twice")
    check("refused: a day that stands twice", news(entry(1)).replace('"date"', '"date": "2027-01-01", "date"'), "date stands twice")
    check("refused: a date that release.py would not find", news(entry(1)).replace('"date": null', '"date":null'), "with one space")
    check("refused: not plain JSON", "const NEWS = [oops];\n", "plain JSON")
    check("refused: something else after the list", news() + "let more = 1;\n", "Extra data")
finally:
    shutil.rmtree(TMP)
print("check-news: all good" if not bad else f"check-news: {bad} wrong")
sys.exit(1 if bad else 0)
