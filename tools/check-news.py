#!/usr/bin/env python3
"""Checks that tools/check-pages.py refuses a news.js or a changes.js that is not right, with made-up ones on a copy of the pages.

    python3 tools/check-news.py
"""
import importlib.util, json, os, shutil, subprocess, sys, tempfile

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


def drop(number, **other):
    return {"update": number, "version": "0.4.0", "date": None, "name": "A name", "new": ["A line."], "better": [], **other}


def changes(*entries):
    return f"// Words.\nconst CHANGES = {json.dumps(entries, indent=2)};\n"


def check(what, words, wanted=None, file="news.js"):
    """`wanted`: what check-pages has to say of it, or None when it is to pass."""
    global bad
    write(file, words)
    done = subprocess.run([sys.executable, os.path.join(TMP, "tools/check-pages.py")], capture_output=True, text=True)
    good = done.returncode == 0 if wanted is None else done.returncode == 1 and wanted in done.stdout
    print(f"{'ok ' if good else 'BAD'}  {what}{'' if good else f'  {done.stdout}{done.stderr}'}")
    bad += not good


try:
    os.makedirs(os.path.join(TMP, "tools"))
    shutil.copy(os.path.join(ROOT, "tools/check-pages.py"), os.path.join(TMP, "tools"))
    shutil.copytree(os.path.join(ROOT, "app/ui"), UI)
    shutil.copytree(os.path.join(ROOT, "app/src"), os.path.join(TMP, "app/src"))
    os.makedirs(os.path.join(TMP, "engine/src"))
    shutil.copy(os.path.join(ROOT, "engine/src/window.rs"), os.path.join(TMP, "engine/src"))
    os.makedirs(os.path.join(TMP, "shared/src"))
    shutil.copy(os.path.join(ROOT, "shared/src/commands.rs"), os.path.join(TMP, "shared/src"))
    write("news-drawings.js", '"use strict";\n\nconst NEWS_DRAWINGS = {\n  made_up() {},\n};\n')

    write("changes.js", changes(drop(1)))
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

    write("news.js", news(entry(1)))
    of = lambda what, words, wanted=None: check(f"the changelog{', ' if wanted is None else ' refused: '}{what}", words, wanted, "changes.js")
    of("whole entries pass", changes(drop(9), drop(8, date="2027-01-01", release=1), drop(6, date="2027-01-01", new=[], better=["Small"])))
    for part in drop(1):
        of(f"no {part}", changes({name: held for name, held in drop(1).items() if name != part}), f"has no {part}")
    for part, held in (("update", "9"), ("version", "4"), ("version", None), ("date", "today"), ("name", ""), ("new", "A line."), ("better", [" "]), ("release", 7)):
        of(f"{part} is {json.dumps(held)}", changes(drop(1, **{part: held})), f"its {part} is")
    of("one that says nothing", changes(drop(1, new=[])), "says nothing of what is in it")
    of("the oldest first", changes(drop(1), drop(2)), "The newest goes first")
    of("an open one under a newer one", changes(drop(2, date="2027-01-01"), drop(1)), "has no day, and a newer one stands on it")
    of("two with one number", changes(drop(2, date="2027-01-01"), drop(2, date="2027-01-01")), "Two have the same number")
    of("not plain JSON", "const CHANGES = [oops];\n", "plain JSON")

    # What tools/publish.py writes has to pass too, however much of it was waiting.
    write("news.js", news(entry(2), entry(1, date="2027-01-01")))
    spec = importlib.util.spec_from_file_location("publish", os.path.join(ROOT, "tools/publish.py"))
    publish = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(publish)
    out, still, top = drop(1, date="2026-12-25"), drop(2, date="2027-01-01", name="An idea", new=["Its line."], release=1), drop(3, name="Later", new=[], better=["It says \u201cé\u201d."])
    idea = {"release": 2, "name": "Another", "line": "Another line.", "fixed": ["Small."]}
    day = {"version": "0.4.0", "date": "2027-01-02"}
    for what, waiting, news_too, wanted in (
        ("one that waits", [top], None, {**top, "update": 2, **day}),
        ("two that wait: the release leads", [top, still], None, {**still, **day, "better": top["better"]}),
        ("a release and two that wait", [top, drop(2, date="2027-01-01")], idea, {"update": 2, **day, "name": "Another", "new": ["Another line.", "A line."], "better": ["Small.", *top["better"]], "release": 2}),
        ("a release alone", [], idea, {"update": 2, **day, "name": "Another", "new": ["Another line."], "better": ["Small."], "release": 2}),
    ):
        for older in ([out], []):
            words = publish.entered(changes(*waiting, *older), 2, "0.4.0", "2027-01-02", news_too)
            of(f"what publish.py makes of {what}{'' if older else ', the first ever'}", words)
            if publish.read_changes(words) != [wanted, *older] or publish.entered(words, 2, "0.4.0", "2027-01-02", news_too) != words:
                bad += 1
                print(f"BAD  it is not what it was to be: {words}")
finally:
    shutil.rmtree(TMP)
print("check-news: all good" if not bad else f"check-news: {bad} wrong")
sys.exit(1 if bad else 0)
