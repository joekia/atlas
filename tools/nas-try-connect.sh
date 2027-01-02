#!/usr/bin/env bash
# Two players of the engine, with Atlas's own server/atlas_connect.py between them, and the Daily mix that they share with its
# atlas_mix.py, where there is one beside it. Says how long it takes until the other device has a song, a pause, a jump:
#   tools/nas-try-connect.sh                         the one in ../atlas
#   tools/nas-try-connect.sh path/atlas_connect.py   another one, such as the one that is installed
#
# Both stand on a network of their own that leads nowhere. Joey's Atlas and Joey's devices are never asked.
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
IMAGE="$("$HERE/tools/rust-image.sh")"
FILE="$(readlink -f "${1:-/mnt/Main/documents/code/atlas_app/atlas/server/atlas_connect.py}")"
NAME="atlas-connect-$$"
trap 'sudo -n docker rm -f "$NAME" >/dev/null 2>&1 || true; sudo -n docker network rm "$NAME" >/dev/null 2>&1 || true' EXIT
sudo -n docker network create --internal "$NAME" >/dev/null
MIX="$(dirname "$FILE")/atlas_mix.py"
if [ -f "$MIX" ]; then MIX="-v $MIX:/atlas/atlas_mix.py:ro"; else MIX=; fi
# shellcheck disable=SC2086
sudo -n docker run -d --rm --name "$NAME" --network "$NAME" -v "$HERE/tools/connect":/t:ro -v "$FILE":/atlas/atlas_connect.py:ro $MIX python:3.12-slim python -B /t/real.py 8031 >/dev/null
. "$HERE/tools/nas-gently.sh"
set +e
gently --label "atlas=$HERE" --network "$NAME" -u "$(id -u):$(id -g)" -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e CARGO_NET_OFFLINE=true \
  -e ATLAS_REAL="http://$NAME:8031" -v "$CACHE/cargo":/cargo -v "$CACHE/target":/target -v "$HERE/engine":/work -w /work \
  "$IMAGE" cargo test --test connect_real --test daily -- --ignored --nocapture 2>&1 | grep -v "^ *Compiling\|^ *Finished\|^ *Running"
CAME=${PIPESTATUS[0]}
echo "refused by Atlas:"; sudo -n docker logs "$NAME" 2>&1 | grep "^/api" | sort | uniq -c | head -n 5
exit "$CAME"
