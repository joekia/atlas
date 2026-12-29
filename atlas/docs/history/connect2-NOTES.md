# connect2 (Dec 28, 2026, server 0.6.79)

Joey: "my macbook pro wasn't pulling the latest song playing and was stuck on the first song paid at 3:58/3:58", and "Currently 40 seconds into a
song and it hasn't pulled to the other apps".

Navidrome's cover id for a disc has a colon (`dc-<album>:2_<when>`). `read_song` let none through, so Atlas answered a device's whole report with
400. The app took that for said. The others kept the last song that was taken, and counted it to its end. In the queue Joey's Mac had, 35 of 50
songs were like that.

Now `cover` takes the colon. A `cover` or `albumId` that is no id is left out, and the rest of the report counts, because both are only shown. An address still
never reaches another device. The apps' half (a refused report is sent again without what is only shown) goes out with their own updates. This release
needs none: the ATLAS that is installed works with it again.

Tests: "A song of an album with several discs" in `tests/test_connect.py`.
Undo: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-connect2.sh`.
