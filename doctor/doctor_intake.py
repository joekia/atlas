"""Library Doctor intake gate (2.2.1).

slskd's to-beets.sh hook drops every finished download in INTAKE instead of the Inbox (REVIEW, /music/review). This module waits
for each folder to settle, decodes every audio file start to finish, and checks each FLAC against the audio
fingerprint (MD5) stored inside it. Clean folders move on to REVIEW; anything damaged is moved to HOLD and listed on
Doctor's Intake page, where Joey can let it through, check it again, or trash it.

Loaded by library_doctor.py, which runs as __main__; Doctor's helpers are reached through D() at call time.

Env vars:
  DOCTOR_INTAKE         where slskd drops finished downloads (default /music/intake)
  DOCTOR_REVIEW         the beets Review inbox that clean downloads move to (default /music/review)
  DOCTOR_QUARANTINE     where damaged downloads are held (default /music/quarantine)
  DOCTOR_INTAKE_SETTLE  seconds a folder must sit unchanged before it's checked (default 90)
"""
import errno
import filecmp
import json
import os
import re
import secrets
import shutil
import subprocess
import threading
import time
import traceback

INTAKE = os.environ.get("DOCTOR_INTAKE", "/music/intake")
REVIEW = os.environ.get("DOCTOR_REVIEW", "/music/review")
HOLD = os.environ.get("DOCTOR_QUARANTINE", "/music/quarantine")
SETTLE = int(os.environ.get("DOCTOR_INTAKE_SETTLE", "90"))
INTAKE_VERSION = "2.4"
POLL = 20
KEEP_PASSED = 150
LOSSLESS_TYPES = {"FLAC", "WAVE", "AIFF", "WAVPACK", "MONKEYSAUDIO", "TRUEAUDIO", "DSF", "DSDIFF"}
MD5_CODEC = {8: "pcm_s8", 16: "pcm_s16le", 24: "pcm_s24le", 32: "pcm_s32le"}

_st = {"lock": threading.Lock(), "move": threading.Lock(), "data": None, "busy": "", "kick": threading.Event(),
       "queue": [], "failed": {}}


def D():
    import __main__
    return __main__


def data_file():
    return os.path.join(D().DATA_DIR, "intake.json")


def data():
    with _st["lock"]:
        if _st["data"] is None:
            try:
                with open(data_file()) as f:
                    _st["data"] = json.load(f)
            except (OSError, ValueError):
                _st["data"] = {}
            _st["data"].setdefault("held", {})
            _st["data"].setdefault("passed", [])
            _st["data"].setdefault("files", 0)
            _st["data"].setdefault("allowed", [])
        return _st["data"]


def save():
    d = data()
    with _st["lock"]:
        text = json.dumps(d, indent=1)
    os.makedirs(D().DATA_DIR, exist_ok=True)
    tmp = data_file() + ".tmp"
    with open(tmp, "w") as f:
        f.write(text)
    os.replace(tmp, data_file())


def held_count():
    try:
        return len(data()["held"])
    except Exception:
        return 0


# ---------------------------------------------------------------- checking

def is_audio(name):
    return os.path.splitext(name)[1].lower() in D().AUDIO


def audio_files(unit):
    if os.path.isfile(unit):
        return [unit] if is_audio(unit) else []
    out = []
    for root, dirs, files in os.walk(unit):
        dirs[:] = sorted(d for d in dirs if not d.startswith("."))
        out += [os.path.join(root, f) for f in sorted(files) if is_audio(f) and not f.startswith(".")]
    return out


def newest_change(unit):
    """Latest change anywhere in a folder. ctime moves when something is renamed in, so it catches slskd's moves."""
    newest = 0.0
    for root, dirs, files in os.walk(unit) if os.path.isdir(unit) else [(os.path.dirname(unit), [], [os.path.basename(unit)])]:
        for n in [root] + [os.path.join(root, x) for x in dirs + files]:
            try:
                st = os.lstat(n)
            except OSError:
                continue
            newest = max(newest, st.st_mtime, st.st_ctime)
    return newest


def audio_info(path):
    try:
        import mutagen
        f = mutagen.File(path)
    except Exception:
        return None
    if f is None or getattr(f, "info", None) is None:
        return None
    i = f.info
    kind = type(f).__name__.upper()
    lossless = kind in LOSSLESS_TYPES or (kind == "MP4" and "alac" in str(getattr(i, "codec", "")).lower())
    return {"length": float(getattr(i, "length", 0) or 0), "lossy": not lossless,
            "md5": int(getattr(i, "md5_signature", 0) or 0) if kind == "FLAC" else 0,
            "bps": int(getattr(i, "bits_per_sample", 0) or 0), "kind": kind}


def md5_check(path, want, bps):
    """Decode a FLAC and compare its audio with the MD5 the encoder stored. True, False, or None (couldn't tell)."""
    codec = MD5_CODEC.get(bps)
    if not codec or not want:
        return None
    cmd = [D().FFMPEG, "-nostdin", "-hide_banner", "-v", "quiet", "-i", path, "-map", "0:a:0",
           "-c:a", codec, "-f", "md5", "-"]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=900, preexec_fn=D()._lower_priority)
    except (OSError, subprocess.TimeoutExpired):
        return None
    m = re.search(r"MD5=([0-9a-f]{32})", r.stdout)
    if not m:
        return None
    return m.group(1) == "%032x" % want


def check_file(path):
    """Returns (status, detail): ok or bad."""
    size = D().fsize(path)
    if size < 1024:
        return "bad", "Empty file (failed download)"
    info = audio_info(path)
    if info is None:
        return "bad", "Not a readable audio file"
    if not D().FFMPEG:
        return "ok", "Not decoded: ffmpeg is missing"
    status, detail, got = D().decode_check(path, info["length"], info["lossy"])
    if status == "bad":
        return "bad", detail
    if status == "short" and not info["lossy"]:
        return "bad", f"Ends early: {detail.lower()}"
    if info["md5"]:
        same = md5_check(path, info["md5"], info["bps"])
        if same is False:
            return "bad", "Audio doesn't match the checksum stored in the file, so it was damaged or changed after it was made"
        if same is True:
            return "ok", "Matches its stored checksum" + (f"; {detail}" if detail else "")
    return "ok", detail


def where_to(to):
    """Where a passed download went, in the app's words. Records keep the folder's name ("Review")."""
    if "let it through" in to:
        return "Inbox (you let it through)"
    return "stayed in the Inbox" if to.startswith("stayed") else "Inbox" if to else ""


def tag_names(files):
    for path in files[:3]:
        try:
            import mutagen
            f = mutagen.File(path, easy=True)
            tags = f.tags if f is not None else None
        except Exception:
            tags = None
        if not tags:
            continue
        artist = (tags.get("albumartist") or tags.get("artist") or [""])[0]
        album = (tags.get("album") or [""])[0]
        if artist or album:
            return artist, album
    return "", ""


def check_unit(path, origin, held_id=None):
    name = os.path.basename(path.rstrip("/"))
    files = audio_files(path)
    results = []
    for n, fp in enumerate(files):
        _st["busy"] = f"{name}: file {n + 1} of {len(files)}"
        try:
            status, detail = check_file(fp)
        except Exception as e:
            status, detail = "bad", f"Doctor couldn't check this file: {e}"
        results.append([os.path.relpath(fp, path) if os.path.isdir(path) else os.path.basename(fp), status, detail])
    _st["busy"] = ""
    bad = [r for r in results if r[1] == "bad"]
    artist, album = tag_names(files)
    rec = {"id": held_id or secrets.token_hex(4), "name": name, "from": origin, "when": int(time.time()),
           "total": len(results), "bad": len(bad), "files": results, "artist": artist, "album": album}
    with _st["move"]:
        if not os.path.exists(path):
            return
        with _st["lock"]:
            d = _st["data"]
            d["files"] = d.get("files", 0) + len(results)
        if bad:
            if origin == "held":
                rec["path"] = path
            else:
                os.makedirs(HOLD, exist_ok=True)
                rec["path"] = unique(os.path.join(HOLD, name))
                move_any(path, rec["path"])
            with _st["lock"]:
                _st["data"]["held"][rec["id"]] = rec
            print(time.strftime("%F %T"), f"intake: held {name} ({len(bad)} of {len(results)} files damaged)", flush=True)
        else:
            if origin == "review":
                rec["to"] = "stayed in Review"
            else:
                rec["to"] = "Review"
                merge_move(path, os.path.join(REVIEW, name))
            with _st["lock"]:
                _st["data"]["held"].pop(rec["id"], None)
                rec["files"] = [r for r in results if r[2] and not r[2].startswith("Matches its stored checksum")][:20]
                _st["data"]["passed"].insert(0, rec)
                del _st["data"]["passed"][KEEP_PASSED:]
            print(time.strftime("%F %T"), f"intake: passed {name} ({len(results)} files)", flush=True)
    save()


def unique(dest):
    if not os.path.exists(dest):
        return dest
    stem, ext = os.path.splitext(dest) if os.path.isfile(dest) else (dest, "")
    n = 2
    while os.path.exists(f"{stem} ({n}){ext}"):
        n += 1
    return f"{stem} ({n}){ext}"


def same_file(a, b):
    try:
        return os.path.getsize(a) == os.path.getsize(b) and filecmp.cmp(a, b, shallow=False)
    except OSError:
        return False


def partial_copy(dest, src):
    """True when dest is the cut-off start of src: what an interrupted copy leaves behind."""
    try:
        n = os.path.getsize(dest)
        if n >= os.path.getsize(src):
            return False
        with open(dest, "rb") as a, open(src, "rb") as b:
            while True:
                x = a.read(1 << 20)
                if not x:
                    return True
                if x != b.read(len(x)):
                    return False
    except OSError:
        return False


def copy_plain(src, dst):
    """Copy file contents (and the timestamp, if allowed). Never touches permissions: /music/review and the library are
    their own ZFS datasets shared over SMB, and they refuse the chmod that shutil.copy2 and shutil.move do."""
    shutil.copyfile(src, dst)
    try:
        st = os.stat(src)
        os.utime(dst, (st.st_atime, st.st_mtime))
    except OSError:
        pass
    if os.path.getsize(dst) != os.path.getsize(src):
        raise OSError(f"copy of {src} came out a different size")


def move_any(src, dest):
    """Move a file or folder, also between ZFS datasets. A cross-dataset move copies into a hidden folder next to the
    destination, checks every size, renames it into place in one step (so beets never sees half an album), and only
    then deletes the source."""
    try:
        os.rename(src, dest)
        return
    except OSError as e:
        if e.errno != errno.EXDEV:
            raise
    stage = os.path.join(os.path.dirname(dest), ".doctor-incoming-" + secrets.token_hex(4))
    try:
        if os.path.isdir(src):
            for root, dirs, files in os.walk(src):
                out = os.path.join(stage, os.path.relpath(root, src))
                os.makedirs(out, exist_ok=True)
                for f in files:
                    copy_plain(os.path.join(root, f), os.path.join(out, f))
        else:
            copy_plain(src, stage)
        os.rename(stage, dest)
    except BaseException:
        if os.path.isdir(stage):
            shutil.rmtree(stage, ignore_errors=True)
        elif os.path.exists(stage):
            os.remove(stage)
        raise
    if os.path.isdir(src):
        shutil.rmtree(src)
    else:
        os.remove(src)


def merge_move(src, dest):
    """Move src to dest. If dest already exists (the other disc of an album that arrived earlier, or a copy left by an
    interrupted move), merge into it: identical files are kept once, different ones get a (2) name."""
    if not os.path.exists(dest):
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        move_any(src, dest)
        return
    if os.path.isdir(src) and os.path.isdir(dest):
        for child in sorted(os.listdir(src)):
            merge_move(os.path.join(src, child), os.path.join(dest, child))
        try:
            os.rmdir(src)
        except OSError:
            pass
        return
    if os.path.isfile(src) and os.path.isfile(dest):
        if same_file(src, dest):
            os.remove(src)
            return
        if partial_copy(dest, src):
            move_any(src, dest)
            return
    move_any(src, unique(dest))


# ---------------------------------------------------------------- worker

def tick():
    data()
    if os.path.isdir(INTAKE):
        now = time.time()
        for e in sorted(os.listdir(INTAKE)):
            if e.startswith("."):
                continue
            path = os.path.join(INTAKE, e)
            changed = newest_change(path)
            if now - changed < SETTLE:
                continue
            if _st["failed"].get(path) == changed:
                continue
            try:
                check_unit(path, "slskd")
                _st["failed"].pop(path, None)
            except Exception as ex:
                traceback.print_exc()
                _st["failed"][path] = changed
                print(time.strftime("%F %T"), f"intake: couldn't process {e}: {ex}", flush=True)
    while _st["queue"]:
        path, origin, hid = _st["queue"].pop(0)
        try:
            if os.path.exists(path):
                check_unit(path, origin, hid)
        except Exception:
            traceback.print_exc()


def worker():
    for d in (INTAKE, HOLD):
        try:
            os.makedirs(d, exist_ok=True)
        except OSError as e:
            print(f"intake: can't create {d}: {e}", flush=True)
    while True:
        try:
            tick()
        except Exception:
            traceback.print_exc()
        _st["kick"].wait(POLL)
        _st["kick"].clear()


def start():
    threading.Thread(target=worker, daemon=True).start()
    print(f"Intake gate {INTAKE_VERSION}: {INTAKE} → checked → {REVIEW} (damaged → {HOLD})", flush=True)


# ---------------------------------------------------------------- actions

def action(f):
    op = f.get("op", "")
    d = data()
    if op == "intake_scan_review":
        if not os.path.isdir(REVIEW):
            return f"Can't find the Review inbox at {REVIEW}."
        allowed = set(d.get("allowed", []))
        items = [e for e in sorted(os.listdir(REVIEW)) if not e.startswith(".") and os.path.join(REVIEW, e) not in allowed]
        for e in items:
            _st["queue"].append((os.path.join(REVIEW, e), "review", None))
        _st["kick"].set()
        return f"Checking {len(items)} thing{'s' if len(items) != 1 else ''} in the Inbox. Damaged ones move here; clean ones stay put."
    rec = d["held"].get(f.get("id", ""))
    if not rec:
        return "That download isn't held any more."
    path = rec.get("path", "")
    if op == "intake_recheck":
        if not os.path.exists(path):
            return "The folder is gone from quarantine."
        _st["queue"].append((path, "held", rec["id"]))
        _st["kick"].set()
        return f"Checking {rec['name']} again. If it's clean now it moves to the Inbox."
    with _st["move"]:
        if op == "intake_release":
            dest = os.path.join(REVIEW, rec["name"])
            if os.path.exists(path):
                merge_move(path, dest)
            with _st["lock"]:
                d["held"].pop(rec["id"], None)
                d["allowed"] = ([dest] + [a for a in d.get("allowed", []) if a != dest])[:300]
                rec["to"] = "Review (you let it through)"
                rec["when"] = int(time.time())
                d["passed"].insert(0, rec)
                del d["passed"][KEEP_PASSED:]
            save()
            return f"Moved {rec['name']} to the Inbox."
        if op == "intake_trash":
            if os.path.exists(path):
                batch = D().new_batch("download " + rec["name"])
                os.makedirs(batch, exist_ok=True)
                move_any(path, os.path.join(batch, rec["name"]))
            with _st["lock"]:
                d["held"].pop(rec["id"], None)
            save()
            return f"Moved {rec['name']} to trash. Grab it again from a different user in slskd."
    return "Unknown action."


# ---------------------------------------------------------------- page

def copy_btn(text, label="Copy for slskd"):
    esc = D().esc
    return (f"<button type='button' onclick=\"navigator.clipboard.writeText(this.dataset.q);this.textContent='Copied'\" "
            f"data-q='{esc(text)}'>{esc(label)}</button>")


def view(r):
    Dm = D()
    esc, btn, when = Dm.esc, Dm.btn, Dm.when
    d = data()
    held = sorted(d["held"].values(), key=lambda x: -x["when"])
    week = [x for x in d["passed"] if time.time() - x["when"] < 7 * 86400]
    waiting = [e for e in (os.listdir(INTAKE) if os.path.isdir(INTAKE) else []) if not e.startswith(".")]
    if _st["busy"]:
        status = f"<b>Checking now:</b> {esc(_st['busy'])}"
    elif waiting:
        status = f"{len(waiting)} download{'s' if len(waiting) != 1 else ''} waiting to settle (checked {SETTLE} s after they stop changing)"
    else:
        status = "Watching for new downloads from slskd."
    notes = []
    if not Dm.FFMPEG:
        notes.append("ffmpeg isn't installed here, so downloads pass through unchecked.")
    if not os.path.isdir(INTAKE):
        notes.append(f"The intake folder {esc(INTAKE)} doesn't exist yet.")
    extra = "".join(f"<div class='why'>{n}</div>" for n in notes)
    tiles = [("Held", len(held), "bad" if held else "ok", "damaged downloads"), ("Passed", len(week), "", "last 7 days"),
             ("Waiting", len(waiting), "", "settling in intake"), ("Files checked", f"{d.get('files', 0):,}", "", "since 2.2")]
    tile_html = "".join(f'<div class="tile {c}"><div class="lbl">{l}</div><div class="big">{v}</div><div class="hint">{h}</div></div>'
                        for l, v, c, h in tiles)
    out = [f"""<h2>Intake</h2><p class="sub">Every download from slskd stops here first. Doctor decodes each file start to finish
and checks every FLAC against the checksum stored inside it. Clean albums move on to your beets Review inbox; damaged ones are held
in <code>{esc(HOLD)}</code> so they never reach beets.</p>
<div class="panel hl"><div><div class="lbl">Intake gate</div>{status}{extra}</div>
{btn('intake_scan_review', 'Check the Inbox too', '', 'Check everything already in the Inbox? Damaged albums move here; clean ones stay where they are. Avoid this while an import is running.')}</div>
<div class="tiles" style="margin-top:12px">{tile_html}</div>"""]
    out.append(f"<h2>Held <span class='cnt'>{len(held)}</span></h2>")
    if held:
        for x in held:
            bad = [f for f in x["files"] if f[1] == "bad"]
            rows = "".join(f"<tr><td class='path' style='color:var(--text)'>{esc(f[0])}</td><td>{esc(f[2])}</td></tr>" for f in bad[:30])
            more = f"<p class='why'>+{len(bad) - 30} more</p>" if len(bad) > 30 else ""
            search = " ".join(s for s in (x.get("artist"), x.get("album")) if s) or x["name"]
            title = f"{x['artist']} — {x['album']}" if x.get("artist") and x.get("album") else x["name"]
            src = {"slskd": "from slskd", "review": "from the Inbox", "held": "checked again"}.get(x["from"], "")
            out.append(f"""<div class="group"><div class="ghead"><div><div class="t">{esc(title)}</div>
<div class="why">{x['bad']} of {x['total']} files damaged · held {esc(when(x['when']))} {esc(src)} · folder <code>{esc(x.get('path', ''))}</code></div></div>
<div class="row">{copy_btn(search)}{Dm.want_btn('Add to wishlist', Dm.on_wishlist(x.get('artist'), x.get('album')), id=x['id']) if hasattr(Dm, 'want_btn') and x.get('artist') and x.get('album') else ''}
{btn('intake_recheck', 'Check again', '', id=x['id'])}
{btn('intake_release', 'Let it through', '', 'Send this to the Inbox even though some files are damaged?', id=x['id'])}
{btn('intake_trash', 'Trash', 'danger', 'Move this download to trash?', id=x['id'])}</div></div>
<table><tr><th>File</th><th>Problem</th></tr>{rows}</table>{more}</div>""")
    else:
        out.append('<div class="empty">Nothing held. Every download so far was clean.</div>')
    if d["passed"]:
        rows = "".join(f"<tr><td>{esc(x['name'])}</td><td>{x['total']}</td><td>{esc(where_to(x.get('to', '')))}</td><td>{esc(when(x['when']))}</td></tr>"
                       for x in d["passed"][:40])
        out.append(f"<h2>Recently passed</h2><div class='panel'><table><tr><th>Download</th><th>Files</th><th>Went to</th><th>When</th></tr>{rows}</table></div>")
    return "".join(out)
