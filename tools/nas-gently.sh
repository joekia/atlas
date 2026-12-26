# Read by the checks that run in a container on the NAS. Navidrome plays from the same machine, so they run one at a time,
# whichever folder or session they are started from, and give way to everything else: they get what is left of the
# processor, and never the last eight of its twenty threads.
gently() {
  waits="$HOME/.cache/atlas-desktop-client/one-check-at-a-time"
  mkdir -p "$(dirname "$waits")"
  flock -n "$waits" true || echo "waits for another check on this NAS to end" >&2
  flock "$waits" sudo -n docker run --cpu-shares 64 --cpus 12 --rm --init "$@"
}
