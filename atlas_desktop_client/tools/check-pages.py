#!/usr/bin/env python3
"""A rough check of the app's pages (app/ui/), for the NAS, which has nothing that can run them.

    tools/check-pages.py

It catches slips, not bugs. It checks that:
  - in each script, brackets and quotes pair up;
  - each page has unique ids and each id used by a script exists on a page;
  - every command a script calls is one the Rust side has (app/src/main.rs);
  - no two scripts give the same name to something of their own: the later one would take the other's place;
  - every file a page or a stylesheet names is there;
  - each release in news.js is whole, and its place and its drawing exist.
Whether a page looks right and works is seen on the Mac only.

It does not know what a regular expression written between slashes is, and takes `//` inside one for a
comment. Write such a thing another way, or with `new RegExp("...")`.
"""
import datetime, json, os, re, sys
from html.parser import HTMLParser

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "app")
UI = os.path.join(HERE, "ui")
wrong = []


class PageIds(HTMLParser):
    def __init__(self, page):
        super().__init__()
        self.page = page
        self.ids = set()

    def handle_starttag(self, tag, attrs):
        for name, value in attrs:
            if name == "id" and value:
                if value in self.ids:
                    wrong.append(f"{self.page}, line {self.getpos()[0]}: duplicate id {value}")
                self.ids.add(value)


def pairs_up(name, js):
    """Walks a script once, stepping over comments, strings and templates."""
    stack, closes, i, line = [], {")": "(", "]": "[", "}": "{"}, 0, 1
    templates = []  # for each open template: how many of its ${ are open
    while i < len(js):
        c = js[i]
        if c == "\n":
            line += 1
        if templates and templates[-1] == 0:
            # Inside a template's text.
            if c == "\\":
                i += 2
                continue
            if js.startswith("${", i):
                templates[-1] = 1
                stack.append(("${", line))
                i += 2
                continue
            if c == "`":
                templates.pop()
            i += 1
            continue
        if js.startswith("//", i):
            i = js.find("\n", i)
            if i < 0:
                break
            continue
        if js.startswith("/*", i):
            end = js.find("*/", i)
            if end < 0:
                wrong.append(f"{name}, line {line}: a comment is never closed")
                return
            line += js.count("\n", i, end)
            i = end + 2
            continue
        if c in "\"'":
            j = i + 1
            while j < len(js) and js[j] != c:
                if js[j] == "\\":
                    j += 1
                if j < len(js) and js[j] == "\n":
                    wrong.append(f"{name}, line {line}: a string runs past the end of its line")
                    return
                j += 1
            i = j + 1
            continue
        if c == "`":
            templates.append(0)
        elif c in "([{":
            stack.append((c, line))
        elif c in ")]}":
            if c == "}" and stack and stack[-1][0] == "${":
                stack.pop()
                templates[-1] = 0
            elif not stack or stack[-1][0] != closes[c]:
                wrong.append(f"{name}, line {line}: {c} closes nothing")
                return
            else:
                stack.pop()
        i += 1
    for what, at in stack:
        wrong.append(f"{name}, line {at}: {what} is never closed")
    if templates:
        wrong.append(f"{name}: a template string is never closed")


def read(path):
    with open(path, encoding="utf-8") as file:
        return file.read()


def names_in(script, table):
    """The names in a table of a script: each at the start of its line, two spaces in."""
    held = re.search(r"^const " + table + r" = \{\n(.*?)^\};", read(os.path.join(UI, script)), re.M | re.S)
    return {one or other for one, other in re.findall(r'^  (?:"([^"]+)"|(\w+))\s*[:(]', held[1], re.M)} if held else set()


def is_day(date):
    try:
        return datetime.date.fromisoformat(date).isoformat() == date
    except (TypeError, ValueError):
        return False


def no_twice(pairs):
    """A part that stands twice in an entry: Python and the page would both take the last one without a word."""
    names = [name for name, _ in pairs]
    twice = sorted({name for name in names if names.count(name) > 1})
    if twice:
        raise ValueError(f"{', '.join(twice)} stands twice in one entry")
    return dict(pairs)


words = lambda said: isinstance(said, str) and said.strip() != ""
all_words = lambda one: isinstance(one, list) and all(words(small) for small in one)


def read_list(file, name):
    """The list in a script that is comments, then this list as plain JSON. Its entries, and its words."""
    held = re.fullmatch(r"(?://[^\n]*\n|\n)*const " + name + r" = (.*);\s*", read(os.path.join(UI, file)), re.S)
    try:
        entries = json.loads(held[1], object_pairs_hook=no_twice) if held else None
    except ValueError as why:
        wrong.append(f"{file}: the list cannot be read as plain JSON: {why}")
        return None, ""
    if not isinstance(entries, list):
        wrong.append(f'{file}: is not comments, then "const {name} = ", a list and ";"')
        return None, ""
    return entries, held[1]


def each_is_whole(file, entries, key, parts, may=()):
    """Every entry has each of these parts, as it should be, and nothing else. The newest goes first. `parts`: for each
    whether it fits, and what it has to be. `key` is the part with the number, and `may` are the ones it can be without."""
    before = after = None
    for at, one in enumerate(entries):
        if not isinstance(one, dict):
            wrong.append(f"{file}: entry {at + 1} is not {'an' if key == 'update' else 'a'} {key}")
            continue
        which = f"{file}: {key} {one.get(key, f'at place {at + 1}')}"
        for part, (fits, wanted) in parts.items():
            if part not in one:
                if part not in may:
                    wrong.append(f"{which}: has no {part}")
            elif not fits(one[part]):
                wrong.append(f"{which}: its {part} is {json.dumps(one[part], ensure_ascii=False)}, not {wanted}")
        for part in sorted(set(one) - set(parts)):
            wrong.append(f"{which}: has a {part}, which nothing reads")
        number = one.get(key)
        if parts[key][0](number):
            if before is not None and number >= before:
                wrong.append(f"{which}: stands after {key} {before}. " + ("Two have the same number" if number == before else "The newest goes first"))
            before = number
        date = one.get("date")
        if is_day(date):
            if after and date > after:
                wrong.append(f"{which}: went out on {date}, after the newer one of {after}")
            after = date


A_NUMBER = (lambda one: type(one) is int and one > 0, "a number from 1")
A_DAY = (lambda one: one is None or is_day(one), 'null or a day like "2026-12-25"')
WORDS, LINES = (words, "words"), (all_words, "a list of words")


def news_is_whole():
    """What each release brought (news.js): comments, then a list that is plain JSON, the newest release first."""
    news, held = read_list("news.js", "NEWS")
    if news is None:
        return
    places, drawings = names_in("news-screen.js", "NEWS_PLACES"), names_in("news-drawings.js", "NEWS_DRAWINGS")
    each_is_whole("news.js", news, "release", {
        "release": A_NUMBER, "date": A_DAY, "name": WORDS, "line": WORDS, "where": WORDS,
        "go": (lambda one: words(one) and one in places, "a name in NEWS_PLACES (news-screen.js)"),
        "drawing": (lambda one: words(one) and one in drawings, "a name in NEWS_DRAWINGS (news-drawings.js)"), "fixed": LINES,
    })
    # tools/release.py writes the day over exactly these words.
    if held.count('"date": null') != sum(isinstance(one, dict) and "date" in one and one["date"] is None for one in news):
        wrong.append('news.js: a date without a day is written "date": null, with one space')


def changes_are_whole():
    """The changelog (changes.js), in the same way: what each update brought. Only the newest can be one that is not out."""
    changes, _ = read_list("changes.js", "CHANGES")
    if changes is None:
        return
    releases = [one.get("release") for one in read_list("news.js", "NEWS")[0] or [] if isinstance(one, dict)]
    each_is_whole("changes.js", changes, "update", {
        "update": A_NUMBER, "version": (lambda one: isinstance(one, str) and bool(re.fullmatch(r"\d+\.\d+\.\d+", one)), 'a version like "0.4.0"'), "date": A_DAY, "name": WORDS,
        "new": LINES, "better": LINES, "release": (lambda one: one in releases, "a release in news.js"),
    }, may=["release"])
    for at, one in enumerate(changes):
        if isinstance(one, dict) and not one.get("new") and not one.get("better"):
            wrong.append(f"changes.js: update {one.get('update')}: says nothing of what is in it")
        if at and isinstance(one, dict) and "date" in one and one["date"] is None:
            wrong.append(f"changes.js: update {one.get('update')}: has no day, and a newer one stands on it")


pages = sorted(name for name in os.listdir(UI) if name.endswith(".html"))
scripts = sorted(name for name in os.listdir(UI) if name.endswith(".js"))
sheets = sorted(name for name in os.listdir(UI) if name.endswith(".css")) + sorted(f"refresh/{name}" for name in os.listdir(os.path.join(UI, "refresh")) if name.endswith(".css"))
rust = read(os.path.join(HERE, "src", "main.rs"))
# Nearly all of them are answered in shared/, the app's own in main.rs.
commands = set(re.findall(r'"(\w+)"', re.search(r"pub const NAMES: &\[&str\] = &\[([^\]]+)\]", read(os.path.join(HERE, "..", "shared", "src", "commands.rs"))).group(1)))
for handlers in re.findall(r"generate_handler!\[([^\]]+)\]", rust):
    commands |= {name.strip().split("::")[-1] for name in handlers.split(",") if name.strip()}

ids = set()
for page in pages:
    html = read(os.path.join(UI, page))
    parser = PageIds(page)
    parser.feed(html)
    parser.close()
    ids |= parser.ids
    for named in re.findall(r'(?:href|src)="([^"]+)"', html):
        if "://" not in named and not os.path.exists(os.path.join(UI, named)):
            wrong.append(f"{page}: names {named}, which is not there")
    if re.search(r"<script(?![^>]*\bsrc=)", html) or re.search(r'\sstyle="', html) or re.search(r"\son[a-z]+=", html):
        wrong.append(f"{page}: has a script, a style= or an on...= written into the page. The content security policy blocks those")
for sheet in sheets:
    css = read(os.path.join(UI, sheet))
    for named in re.findall(r'url\("?([^")]+)"?\)', css):
        if named.startswith(("http:", "https:", "//")):
            wrong.append(f"{sheet}: fetches {named} from the network. The app fetches nothing")
        elif not named.startswith("data:") and not os.path.exists(os.path.join(UI, os.path.dirname(sheet), named)):
            wrong.append(f"{sheet}: names {named}, which is not there")
    if "@import" in css:
        wrong.append(f"{sheet}: has an @import. Link the stylesheet from the page instead")
# The Mac's three buttons stand in the page's top row: both sides have to say the same of how high it is and where it begins.
looks, rule = read(os.path.join(UI, "orbits.css")), read(os.path.join(HERE, "..", "engine", "src", "window.rs"))
for named, sized, held in (("--header", "vh", "HEADER"), ("--edge", "vw", "EDGE")):
    page = re.search(named + r": clamp\(([\d.]+)px, ([\d.]+)" + sized + r", ([\d.]+)px\)", looks)
    told = re.search(r"^const " + held + r": \(f64, f64, f64\) = \(([\d.]+), ([\d.]+), ([\d.]+)\);", rule, re.M)
    if not page or not told or [float(n) for n in page.groups()] != [float(n) for n in told.groups()]:
        wrong.append(f"orbits.css: {named} is not what {held} in engine/src/window.rs says. The Mac's buttons would stand beside the row's middle")
given = {}
for script in scripts:
    js = read(os.path.join(UI, script))
    pairs_up(script, js)
    # Every script puts its names in one place, which they all share. A function that comes later wins.
    for name in sorted(set(re.findall(r"^(?:async )?function (\w+)|^(?:const|let|class) (\w+)", js, re.M))):
        name = name[0] or name[1]
        if name in given:
            wrong.append(f"{script}: {name} is the name of something in {given[name]} too")
        given[name] = script
    for used in sorted(set(re.findall(r'(?:byId|said|getElementById)\("([^"]+)"', js)) - ids):
        wrong.append(f"{script}: asks for the id {used}, which no page has")
    for called in sorted(set(re.findall(r'invoke\("([^"]+)"', js)) - commands):
        wrong.append(f"{script}: calls the command {called}, which the Rust side does not have")
news_is_whole()
changes_are_whole()

for line in wrong:
    print(line)
print(f"check-pages: {len(pages)} pages, {len(scripts)} scripts, {len(sheets)} stylesheets: " + ("nothing found." if not wrong else f"{len(wrong)} found."))
sys.exit(1 if wrong else 0)
