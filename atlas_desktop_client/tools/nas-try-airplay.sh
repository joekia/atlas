#!/usr/bin/env bash
# Plays to a real AirPlay receiver (shairport-sync), and compares what came out with what was sent:
#   tools/nas-try-airplay.sh            a receiver of AirPlay's first form
#   tools/nas-try-airplay.sh both       one that has both, as HomePods and Sonos do
#
# Both stand on a network of their own that leads nowhere: nobody in the house sees this speaker, and nothing here can reach
# one of theirs. Only the first run fetches something, the receiver (mikebrady/shairport-sync).
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
CACHE="${ATLAS_CARGO_CACHE:-$HOME/.cache/atlas-desktop-client}"
IMAGE="$("$HERE/tools/rust-image.sh")"
OUT="$CACHE/airplay"; NAME="atlas-airplay-$$"; RECEIVER=mikebrady/shairport-sync:latest
rm -rf "$CACHE/airplay"; mkdir -p "$OUT"
WAY=(--service-type=classic); [ "${1:-}" != both ] || WAY=()
cat > "$OUT/shairport.conf" <<'CONF'
general = { name = "Pretend Kitchen"; output_backend = "pipe"; ignore_volume_control = "yes"; interpolation = "basic"; };
pipe = { name = "/out/heard"; output_rate = 44100; output_format = "S16_LE"; output_channels = 2; };
CONF
mkfifo "$OUT/heard"
( cat "$OUT/heard" > "$OUT/heard.raw" ) & READS=$!
# So that the pipe has a reader and a writer all the time, whatever the receiver does between songs.
exec 9<>"$OUT/heard"
trap 'sudo -n docker rm -f "$NAME" >/dev/null 2>&1 || true; sudo -n docker network rm "$NAME" >/dev/null 2>&1 || true; exec 9>&-; kill $READS 2>/dev/null || true' EXIT
sudo -n docker network create --internal "$NAME" >/dev/null
sudo -n docker run -d --rm --name "$NAME" --network "$NAME" -v "$OUT":/out "$RECEIVER" -c /out/shairport.conf "${WAY[@]}" --statistics -v >/dev/null
sleep 6
CARGO=(-u "$(id -u):$(id -g)" -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e CARGO_NET_OFFLINE=true -v "$CACHE/cargo":/cargo -v "$CACHE/target":/target -v "$HERE/engine":/work -v "$OUT":/out -w /work)
. "$HERE/tools/nas-gently.sh"
gently --label "atlas=$HERE" --network "$NAME" "${CARGO[@]}" "$IMAGE" cargo test --test airplay -- --ignored --nocapture 2>&1 | grep -v "^ *Compiling" | tail -n 15 || true
sudo -n docker logs "$NAME" > "$OUT/receiver.log" 2>&1 || true
sleep 1
python3 - "$OUT" <<'PY'
import array, sys
read = lambda name: array.array("h", open(f"{sys.argv[1]}/{name}", "rb").read()[: 1 << 28])
sent, heard = read("sent.raw"), read("heard.raw")
# The receiver may write 32 bits for each sample. Then its upper half is what was sent.
def look(heard, how):
    want = sent.tobytes(); had = heard.tobytes()
    first = had.find(want[4000 : 4000 + 400])
    if first < 0:
        return False
    began = first - 4000
    same = whole = 0
    for at in range(0, len(want) - 352 * 4, 352 * 4):
        whole += 1
        same += had.find(want[at : at + 352 * 4], max(0, began)) >= 0
    print(f"{how}: {same} of {whole} packets came out bit for bit, {len(had) / 176400:.1f} s were heard in all, {len(want) / 176400:.1f} s were sent")
    return same > whole * 0.97
ok = look(heard, "16 bits") or look(heard[1::2], "32 bits")
print("nas-try-airplay:", "all as it should be" if ok else "WRONG: the music did not come out")
sys.exit(not ok)
PY
