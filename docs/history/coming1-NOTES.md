# coming1: a download shows in the Inbox before it is checked (Dec 26, 2026; Doctor 2.25.0, Inbox 2.17.0, intake 2.7)

Joey, testing on the PC: "Song is fully here, but I'm not getting anything says its looking it up so I can't test the notification."

What it was: nothing was stuck. "Dogpark - September" was here at 14:15:25, passed the check at 14:17:13 and was looked up at 14:18:38.
Doctor waits 90 s for files that may still be coming and only looked every 20 s; the Inbox waits 45 s more and looked every 30 s.
Until the check was over nothing named the download, so the app said "Nothing waits".

- `GET /doctor/api/inbox` has a new list beside `items`: `coming`, `[{"name", "files", "size", "since", "state", "due"}]`, the last one
  first. `state` is `settling` (with `due`, when it is checked), `checking` or `failed`. Everything else in the answer is as before.
  A file that is to repair one song isn't named: it never gets to the Inbox.
- Doctor and the Inbox now wake up when a folder is due. The two waits themselves (90 s and 45 s) are as they were: folders are
  carried between datasets file by file, and songs of one album are put together before they are looked up.

To undo: `rollback-coming1.sh`. Tests: `tests/test_stuck.py`.
