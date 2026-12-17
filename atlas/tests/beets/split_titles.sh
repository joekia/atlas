#!/bin/sh
# docs/examples/split1-titles.py on a scratch library, with real beets in a throwaway copy of Doctor's container (no
# network): preview, apply, a second apply refused, rollback, and the two things that must stop it with nothing changed.
# /src holds the repo. Prints one line per check and exits 1 if any failed.
#   sudo docker run --rm --network none --entrypoint sh -v "$PWD:/src:ro" metasauce/beets-flask /src/tests/beets/split_titles.sh
set -e
T=$(mktemp -d)
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
plugins: [inline]
per_disc_numbering: true
item_fields:
  disc_and_track: '''%02i-%02i'' % (disc, track) if disctotal > 1 else ''%02i'' % track'
paths:
  default: \$albumartist/(\$year) \$album%aunique{}/\$disc_and_track \$title
import:
  write: yes
  copy: yes
  quiet: yes
CFG
mkdir -p $T/in/a
for n in 01 02 03 04 05 06 07 08 09 10 11; do ffmpeg -loglevel error -f lavfi -i "sine=frequency=4$n:duration=1" $T/in/a/$n.flac; done
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
T = sys.argv[1]
titles = ["爱人错过 Somewhere In Time", "法兰西多士 Pain Toast", "跳海", "红 Love", "果然你还是 Fly To The Flame",
          "夜里无星 Look For A Star", "骄傲的鲸鱼 Pride And A Whale", "从没去过巴塞隆纳 Let’s Go To Barcelona",
          "不具名的花 Anonymous Flower", "简答题 The Answer",
          "披星戴月的想你(Bonus track) Missing You Over Night And Night(Bonus track)"]
for n, title in enumerate(titles, 1):
    f = mutagen.File("%s/in/a/%02d.flac" % (T, n))
    f.update(album="我肯定在幾百年前就說過愛你", albumartist="告五人", artist="告五人", title=title, tracknumber=str(n),
             date="2019", musicbrainz_albumid="8a92f23c-27f7-4180-ba83-e04f3bff0065",
             barcode="4710000000000")                      # a tag beets doesn't keep: must survive
    f.save()
PY
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/a >/dev/null 2>&1
D="$T/lib/告五人/(2019) 我肯定在幾百年前就說過愛你"
: > "$D/cover.jpg"
run() { BEETSDIR=$T SPLIT1_BACKUP=$T/backup /venv/bin/python - "$@" < /src/docs/examples/split1-titles.py 2>/dev/null; }
bad=0
check() { if [ "$2" = "$3" ]; then echo "  ok   $1"; else echo "  FAIL $1: got '$2', wanted '$3'"; bad=1; fi; }
names() { ls "$D" | sort | tr '\n' '|'; }
tags() { /venv/bin/python - "$D" <<'PY'
import os, sys, mutagen, hashlib
out = []
for n in sorted(os.listdir(sys.argv[1])):
    if n.endswith(".flac"):
        f = mutagen.File(os.path.join(sys.argv[1], n))
        out.append((n, sorted((k, list(v)) for k, v in f.tags.items()), f.info.md5_signature))
print(hashlib.sha256(repr(out).encode()).hexdigest())
PY
}
db() { /venv/bin/python - "$T" <<'PY'
import sqlite3, sys
con = sqlite3.connect(sys.argv[1] + "/lib.db")
print("|".join("%s~%s~%s" % (t, s or "", p.decode().rsplit("/", 1)[-1]) for t, s, p in con.execute("select title, subtitle, path from items order by track")))
PY
}
names0=$(names); tags0=$(tags); db0=$(db)
check "the scratch album is filed like the real one" "$(ls "$D" | head -1)" "01 爱人错过 Somewhere In Time.flac"

out=$(run) && rc=0 || rc=$?
check "preview: finds the ten songs, nothing in the way" "$(echo "$out" | tail -1)" "10 song(s) would change, 0 thing(s) in the way."
check "preview: exit 0" "$rc" "0"
check "preview: changes nothing" "$(names)$(tags)$(db)" "$names0$tags0$db0"
check "preview: no backup yet" "$(ls $T/backup 2>/dev/null | wc -l | tr -d ' ')" "0"

# something in the way: a file already where a song would go
: > "$D/04 红.flac"
out=$(run --apply) && rc=0 || rc=$?
check "a file in the way: apply stops" "$rc" "1"
check "a file in the way: it says which" "$(echo "$out" | grep -c '^IN THE WAY: track 4: a file is already at')" "1"
rm "$D/04 红.flac"
check "a file in the way: nothing changed" "$(names)$(tags)$(db)" "$names0$tags0$db0"
check "a file in the way: no record left behind" "$(ls $T/backup 2>/dev/null | wc -l | tr -d ' ')" "0"

# a title that isn't the expected one any more
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml modify -y -M -W track:2 title="something else" >/dev/null 2>&1
out=$(run --apply) && rc=0 || rc=$?
check "a title changed by hand: apply stops" "$rc" "1"
check "a title changed by hand: the other nine untouched" "$(names)" "$names0"
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml modify -y -M -W track:2 title="法兰西多士 Pain Toast" >/dev/null 2>&1
check "back to the start" "$(names)$(tags)$(db)" "$names0$tags0$db0"

out=$(run --apply) && rc=0 || rc=$?
check "apply: exit 0" "$rc" "0"
check "apply: says ten" "$(echo "$out" | grep -c '^Split 10 song(s)')" "1"
check "apply: read back clean" "$(echo "$out" | tail -1)" "Read back 10 song(s): all as meant, every other tag and the sound untouched."
check "apply: the files are renamed, track 3 and the cover stay" "$(names)" "01 爱人错过.flac|02 法兰西多士.flac|03 跳海.flac|04 红.flac|05 果然你还是.flac|06 夜里无星.flac|07 骄傲的鲸鱼.flac|08 从没去过巴塞隆纳.flac|09 不具名的花.flac|10 简答题.flac|11 披星戴月的想你(Bonus track).flac|cover.jpg|"
check "apply: beets has the titles, English names and paths" "$(db)" "爱人错过~Somewhere In Time~01 爱人错过.flac|法兰西多士~Pain Toast~02 法兰西多士.flac|跳海~~03 跳海.flac|红~Love~04 红.flac|果然你还是~Fly To The Flame~05 果然你还是.flac|夜里无星~Look For A Star~06 夜里无星.flac|骄傲的鲸鱼~Pride And A Whale~07 骄傲的鲸鱼.flac|从没去过巴塞隆纳~Let’s Go To Barcelona~08 从没去过巴塞隆纳.flac|不具名的花~Anonymous Flower~09 不具名的花.flac|简答题~The Answer~10 简答题.flac|披星戴月的想你(Bonus track)~Missing You Over Night And Night~11 披星戴月的想你(Bonus track).flac"
check "apply: the file's tags say so, the barcode is still there" "$(/venv/bin/python - "$D" <<'PY'
import sys, mutagen
f = mutagen.File(sys.argv[1] + "/08 从没去过巴塞隆纳.flac")
print(f["title"], f["subtitle"], f["barcode"], f["tracknumber"])
PY
)" "['从没去过巴塞隆纳'] ['Let’s Go To Barcelona'] ['4710000000000'] ['8']"
check "apply: beets itself agrees the files are where they should be" "$(BEETSDIR=$T /venv/bin/beet -c $T/config.yaml move -p 2>/dev/null | grep -c flac || true)" "0"
check "apply: the library and the record are backed up" "$(ls $T/backup | sort | tr '\n' ' ')" "before.json library.db "

out=$(run --apply) && rc=0 || rc=$?
check "a second apply is refused" "$rc" "1"
out=$(run) && rc=0 || rc=$?
check "preview afterwards: all ten in the way, exit 1" "$(echo "$out" | tail -1)|$rc" "0 song(s) would change, 10 thing(s) in the way.|1"

out=$(run --rollback) && rc=0 || rc=$?
check "rollback: exit 0" "$rc" "0"
check "rollback: says ten" "$(echo "$out" | grep -c '^Put back 10 song(s)')" "1"
check "rollback: names, every tag, the sound and beets are as they were" "$(names)$(tags)$(db)" "$names0$tags0$db0"
check "rollback: the record is set aside" "$(ls $T/backup | grep -c 'before.json.rolled-back-')" "1"
out=$(run --rollback) && rc=0 || rc=$?
check "a second rollback is refused" "$rc" "1"

out=$(run --apply) && rc=0 || rc=$?
check "apply works again after a rollback" "$rc|$(ls "$D" | head -1)" "0|01 爱人错过.flac"
exit $bad
