# covermatch1: the import hook puts the full name before the year (Dec 12, 2026)

A normal release: `scripts/animated_cover.py` and `scripts/fixcover.py` in the beets folder (Doctor restarts, as
for any script). Follows coverpick1, whose notes describe the problem under "Found on the way, not changed".
Joey: "Yes, fix it".

## What was wrong

When beets imports an album, its hook asks Apple Music for the animated cover (`find_album_id`). Every candidate got
a score: name 0.3, artist 0.2, the name in full (brackets included) 0.5, and 0.3 added for the album's year or 0.3
taken off for any other year. The year's swing of 0.6 is more than a full name is worth, and beets gives a deluxe
edition the year of the original. So for "Portal (The Otherside)" (beets: 2025), Apple's plain "Portal" (2025)
scored 1.03 and "Portal (The Otherside)" (2026) scored 0.70, and the deluxe album would get the plain album's cover
whenever Apple's search returned both.

## What changed

- `album_matches` puts a candidate named in full like the album first, whatever its year, when the album's name
  says which edition it is: text in brackets, or a disambiguation. The rest stay in score order.
- A bare name says nothing about the edition, so nothing changes there: for "Weezer" (2001) the Green Album still
  wins on its year, also against an album named exactly "Weezer" from another year.
- `fixcover.py` no longer has an order of its own: it lists the editions as the hook ranks them, and its mark on
  the first one now reads "closest match". It still takes one unasked only when the name is the same.

## Checked before installing

- The hook before and after, on 20,000 made-up albums against made-up Apple results: 19,799 answers the same, 201
  different. All 201 are a name with bracket text or a disambiguation where the edition named in full now wins
  over one that only had the year. None for a bare name, none that went from a match to nothing.
- On the real Portal albums, read-only, with Apple's real results: as Apple answers today both versions pick the
  right edition for both albums (its search for the deluxe name returns only the deluxe). Given both editions (the
  union of what it returns with and without the brackets), the installed hook picked "Portal" (1816613278) for the
  deluxe album and the new one picks "Portal (The Otherside)" (6832484725). The plain album gets "Portal" either way.
- `tests/test_fixcover.py`, 47 checks (6 on the hook: the deluxe with the plain album's year, a disambiguation
  against the year, a bare name still decided by the year, ambiguous names still skipped), `tests/beets/fixcover.sh`
  (7, real beets and a real terminal), `tests/run.py`, `tools/nas-check.sh`.

## Good to know

- Only albums imported from now on are affected. Nothing goes back over the library: an album that already has
  the wrong edition's animated cover keeps it until `fixanimcover <name>` is run for it.
- Rolling back covermatch1 alone puts back coverpick1's two files (the commands keep working, with their own
  order). To roll back further: covercmd1, then coverpick1.

## Checked after installing (Dec 12)

- Installed with the release path (`Done: covermatch1`): the scripts on the NAS are byte for byte the repo's; Atlas
  0.6.25 and Doctor 2.19.2 answer; `animated_cover.py` loads in Doctor (where Inbox imports run it) and in the
  beets container; nothing in Doctor's log.
- The installed hook, read-only, on the real Portal albums with Apple's real results: the deluxe album gets
  6832484725 ("Portal (The Otherside)") both as Apple answers today and given both editions; the plain album gets
  1816613278 ("Portal") both ways.
- `fixanimcover portal` in a pseudo-terminal, `2`, `s`: the deluxe edition is listed first, marked "closest match",
  and skipping changed nothing. The four cover files have the same sizes and dates as before.
- Not checked: a real import of a deluxe album through the Inbox on the NAS (the tests import with real beets, with
  Apple stood in for).
