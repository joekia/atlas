"""Prints what trial.js kept in the comparison build's own web storage: kept.py <identifier> <key>. Reads a copy."""
import glob, os, shutil, sqlite3, sys, tempfile
name, key = sys.argv[1:]
assert name.startswith("local.atlas.compare"), "only the comparison build's own storage"
found = glob.glob(os.path.expanduser(f"~/Library/WebKit/{name}/WebsiteData/Default/*/*/LocalStorage/localstorage.sqlite3"))
with tempfile.TemporaryDirectory() as room:
    for number, path in enumerate(found):
        for more in ("", "-wal"):
            if os.path.exists(path + more):
                shutil.copy(path + more, f"{room}/{number}{more}")
        for (value,) in sqlite3.connect(f"{room}/{number}").execute("select value from ItemTable where key = ?", (key,)):
            print(value.decode("utf-16-le") if isinstance(value, bytes) else value)
