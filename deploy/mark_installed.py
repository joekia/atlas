"""Record what's on the NAS after Joey pastes the output of an install or a rollback.

  python3 deploy/mark_installed.py NAME                 the install of NAME went through
  python3 deploy/mark_installed.py NAME --rolled-back   NAME was rolled back on the NAS

Updates deploy/nas-state.json from release/NAME.json (the file make_release.py wrote). Commit the change afterwards.
Only run this when the pasted output shows the install (or rollback) finished: a STOP line means nothing changed on
the NAS, so nothing changes here either.
"""
import argparse
import datetime
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STATE = os.path.join(ROOT, "deploy", "nas-state.json")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("name")
    p.add_argument("--rolled-back", action="store_true")
    a = p.parse_args()
    rec_path = os.path.join(ROOT, "release", a.name + ".json")
    if not os.path.isfile(rec_path):
        sys.exit("mark_installed: no release/%s.json; was it made with make_release.py on this Mac?" % a.name)
    with open(rec_path) as f:
        rec = json.load(f)
    with open(STATE) as f:
        state = json.load(f)
    side = "before" if a.rolled_back else "after"
    other = "after" if a.rolled_back else "before"
    for row in rec["rows"]:
        now = state["app"] if row["kind"] == "app" else state["files"].get(row["dest"], "none")
        if now != row[other]:
            sys.exit("mark_installed: the record says %s is %s, but this release expects %s. "
                     "Run the fingerprint check before changing the record." % (row["dest"], now[:12], row[other][:12]))
    for row in rec["rows"]:
        if row["kind"] == "app":
            state["app"] = row[side]
        elif row[side] == "none":
            state["files"].pop(row["dest"], None)
        else:
            state["files"][row["dest"]] = row[side]
    state["versions"] = rec["versions_before"] if a.rolled_back else rec["versions_after"]
    today = datetime.date.today().isoformat()
    if a.rolled_back:
        state["release"] = rec.get("release_before") or "(before %s)" % a.name
    else:
        state["release"] = a.name
    state["installed"] = today
    state.setdefault("history", []).append({"release": a.name, "action": "rolled back" if a.rolled_back else "installed",
                                            "date": today, "commit": rec["commit"], "sha256": rec["sha256"],
                                            "note": rec.get("note", "")})
    with open(STATE, "w") as f:
        json.dump(state, f, indent=2)
        f.write("\n")
    print("deploy/nas-state.json now says the NAS has %s (%s). Commit it." % (
        state["release"], ", ".join("%s %s" % kv for kv in sorted(state["versions"].items()))))


if __name__ == "__main__":
    main()
