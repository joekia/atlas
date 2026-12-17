#!/bin/sh
# fixanimcover [-c] <album name>: put the right animated cover on an album (the alias runs this with sudo).
# The work is scripts/fixcover.py in the beets folder: it asks which album when the name matches several, and which
# edition when Apple Music has several. This file lives in /mnt/Main/apps/navidrome; its source is scripts/ in the
# Atlas repo, installed by the one-off covercmd1 (releases don't reach this folder).
T=""; [ -t 0 ] && T="-t"
docker exec -i $T -u beetle -e BEETSDIR=/config/beets ix-navidrome-beets-1 /venv/bin/python3 /config/beets/scripts/fixcover.py --animated "$@" || exit $?
echo y | docker exec -i ix-navidrome-navidrome-1 navidrome artwork reprocess --all
