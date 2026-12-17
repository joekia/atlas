# slskdscan1: slskd rescans its shares once a day (Dec 13, 2026)

Joey replaced An Awesome Wave with a higher-resolution rip, and every Soulseek upload of it timed out ("The wait
timed out after 15000 milliseconds", 0 bytes sent). He asked: "how do i get it to stop pulling older files?" Then:
"Yes, daily rescan".

## What was wrong

- slskd keeps the list of what it shares in memory and rescans only when told to. It last scanned on Nov 19
  (three scans that day, its share database says). Every start since then restored that list from its backup
  (`data/shares.local.bak.db`): 46 directories and 538 files, while the library had 340 album folders and 4,758
  files by Dec 13.
- Doctor replaced the album on Dec 9 at 21:28. slskd went on offering the old files: Taro at 41.7 MB, where the new
  file is 102.3 MB, and the interludes under their old names.
- Someone who queued the old size got an offer of the new size, didn't answer, and slskd gave up after 15 seconds;
  their client queued it again. 1,934 timeouts from 12 people between Dec 10 and Dec 14, all on this album (one
  person 1,296 times). The interludes' old names were refused as "File not shared". slskd's log said so itself:
  "The length of shared file ... differs between the share (16963499) and disk (55663202). A share scan should be
  performed". Doolittle 25, Blurryface, Relaxer, Drill and Trench had the same warnings.
- Not the connection: other albums uploaded normally all along, including to one of the same 12 people.

## The change

One-off package (`docs/examples/slskdscan1-install.sh`, `slskdscan1-rollback.sh`), because slskd's config is outside
the releases. It adds this at the end of `/mnt/Main/apps/slskd/data/slskd.yml`:

```yaml
# slskdscan1: rescan the shared folders when the last scan is more than a day old (slskd checks every hour).
shares:
  cache:
    retention: 1440
```

- slskd watches slskd.yml and reads it again by itself (it logged "Options updated successfully" for Joey's Dec 2
  edit and for this one), so nothing restarts. Its source has the hourly check (`Clock.EveryHour` calls
  `MaybeRescanShares`, which reads the live options) and no `[RequiresRestart]` on `Retention`. The minimum is 60
  minutes; slskd refuses less and keeps its old settings.
- slskd.yml holds deepcrate's API key, so the backup stays beside it in slskd's folder
  (`slskd.yml.before-slskdscan1`, with `slskd.yml.slskdscan1` as the installed copy), and nothing prints the file.
  The rollback script is in the beets folder: `scripts/rollback-slskdscan1.sh`.
- If slskd refuses the setting, the installer puts the old file back by itself. An invalid slskd.yml would stop
  slskd at its next start.

## Checked before installing

- Throwaway slskd containers from the same image (0.26.2, no network) with a fake library:
  - A scan skips folders starting with a dot: the copy in `.doctor-trash` wasn't shared.
  - `retention: 1` was refused ("must be between 60 and 2147483647") and slskd kept its old settings.
  - Restarted with `retention: 60` and a backup two hours old: slskd called the backup out of date, rescanned at
    once and picked up the file added since.
  - The package on a made-up slskd.yml shaped like the real one (same sections, dummy key), 26 checks:
    - It stops with nothing changed when the file isn't the expected one, or the container isn't running.
    - When slskd refuses the setting, the old file is back byte for byte.
    - A clean install appends only the block, keeps owner and mode (568:568 744), and slskd takes it.
    - Installing a second time says it's already installed.
    - The rollback refuses after a hand edit and otherwise puts the file back byte for byte, and slskd rereads it.
    - Reinstalling after the rollback works.
    - The key appears in nothing printed.

## Installed

`Done: slskdscan1` on Dec 13 at 23:38. slskd.yml is the old file plus the block (572 bytes, still apps:apps 744),
and the backup's sha256 is the one the package was made for (42ad15b4…). slskd logged "Options updated
successfully" and stayed up.

At its next hourly check (Dec 14, 00:05:02; its clock ticks at five past, counted from its start on Nov 26 at
15:05) it logged "Beginning scheduled re-scan of shares (previous scan is older than 1440 minutes)". The scan took 25
seconds: 448 directories and 4,752 files, up from 46 and 538. Its share backup was rewritten at 00:05:28. In it,
Taro is 102,275,125 bytes, the interludes have their new names, and nothing from `.doctor-trash` is shared.
slskd logged no "A share scan should be performed" warnings after the scan.

## The History chart counts failed uploads

slskd's History page (Joey's screenshot, Dec 13: up 298.7 GB, down 241.0 GB, ratio 1.24) adds up the file size of
every upload attempt. In `transfers.db` on Dec 13:

| Uploads | Size counted | Actually sent |
|---|---|---|
| All | 320.8 GB | 125.1 GB |
| Timed out (1,995) | 136.1 GB | 0.3 GB |

Downloads actually received: 217.8 GB, so the real ratio was about 0.57. The chart's hills on Dec 10 and 11 are the
An Awesome Wave timeouts. The Dec 8–9 hill was real: An Awesome Wave was 59.4 GB, half of everything ever sent.
Most of it went to one person, who finished 1,725 copies of the same files (394 different person-and-file pairs
across 33 people). Before that, with about 40 albums shared, uploads were about 2.3 GB a day to about 9 people
(Nov 20 – Dec 7).

## Not done

- People who queued the old files still have the old sizes saved and will keep timing out until they search again.
  slskd can't change their queues.
- Atlas's imports don't ask slskd to rescan. A replaced album is out of date on Soulseek for up to a day. slskd's web
  page has a "Rescan Shares" button (System, then Shares) for sooner.
