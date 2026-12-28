#!/usr/bin/env python3
"""Give Atlas your ListenBrainz token, so that it can ask for an artist's best known songs (topsongs1).

  sudo python3 /mnt/Main/apps/beets/config/beets/scripts/lb_token.py            asks for the token; it isn't shown
  sudo python3 /mnt/Main/apps/beets/config/beets/scripts/lb_token.py --clear    takes it out again

ListenBrainz shows the token on https://listenbrainz.org/settings/ when you are signed in. This asks ListenBrainz whether
it is right before it is kept, in atlas/listenbrainz-token.txt, which only Atlas reads. Atlas sends it to ListenBrainz
and to nobody else. It is never printed. Standard library only.
"""
import getpass
import json
import os
import re
import sys
import urllib.error
import urllib.request

ATLAS = os.environ.get("ATLAS_HOME", "/mnt/Main/apps/beets/config/beets/atlas")
FILE = os.path.join(ATLAS, "listenbrainz-token.txt")
ASK = "https://api.listenbrainz.org/1/validate-token"


def whose(token):
    """Whose token it is, as ListenBrainz says, or None when it is nobody's."""
    req = urllib.request.Request(ASK, headers={"User-Agent": "AtlasMusicCompanion (self-hosted, personal library)"})
    req.add_unredirected_header("Authorization", "Token " + token)
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            d = json.loads(r.read())
    except urllib.error.HTTPError as e:
        if e.code == 401:
            return None
        raise
    return (d.get("user_name") or None) if d.get("valid") else None


def keep(token):
    """Written beside the old one first, for Atlas alone, and with the owner Atlas's own files have."""
    own = os.stat(ATLAS)
    fd = os.open(FILE + ".tmp", os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(token + "\n")
    if os.geteuid() == 0:
        os.chown(FILE + ".tmp", own.st_uid, own.st_gid)
    os.replace(FILE + ".tmp", FILE)


def main(asked=getpass.getpass):
    if not os.path.isdir(ATLAS):
        return "Atlas's folder isn't here (%s). Run this on the NAS." % ATLAS
    if sys.argv[1:] == ["--clear"]:
        if os.path.exists(FILE):
            os.remove(FILE)
        print("The token is out. Atlas asks for no best known songs any more.")
        return 0
    if sys.argv[1:]:
        return "Run it without anything behind it and paste the token when it asks, or with --clear."
    token = asked("Paste the token and press Enter (it isn't shown): ").strip()
    if not re.fullmatch(r"[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}", token):
        return "That isn't a ListenBrainz token: one looks like 8-4-4-4-12 letters and numbers. Nothing changed."
    try:
        name = whose(token)
    except (OSError, ValueError) as e:
        return "ListenBrainz didn't answer (%s). Nothing changed. Try again in a minute." % type(e).__name__
    if not name:
        return "ListenBrainz doesn't know this token. Nothing changed. Copy it once more from your settings page there."
    try:
        with open(os.path.join(ATLAS, "settings.json"), encoding="utf-8") as f:
            known = json.load(f).get("listenbrainz") or ""
    except (OSError, ValueError, AttributeError):
        known = ""
    keep(token)
    print("Done. Atlas has the token and uses it from now on; nothing has to be restarted.")
    if known and known.lower() != name.lower():
        print("(It belongs to another ListenBrainz account than the one Atlas reads your listens from. That works too.)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
