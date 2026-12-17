"""Hashes that the Mac side and the NAS side both compute the same way.

  python3 nashash.py file PATH        sha256 of one file, or "none" if it doesn't exist
  python3 nashash.py tree DIR         sha256 of a whole folder, or "none" if it doesn't exist
  python3 nashash.py check SUMS DIR   checks a SHA256SUMS file ("<sha256>  ./path" lines) against DIR; exit 1 on any mismatch

A folder's hash is the sha256 of the lines "<sha256 of file>  ./<path>\n" for every file in it, sorted bytewise by
"./<path>". That's what `find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum` prints on Linux,
so a pasted read-only check on the NAS gives the same value.

Runs on Python 3.9 (macOS) and the TrueNAS host's Python. Standard library only.
"""
import hashlib
import os
import sys


def file_sha(path):
    if not os.path.isfile(path):
        return "none"
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def tree_lines(root):
    rels = []
    for d, dirs, files in os.walk(root):
        for name in files:
            full = os.path.join(d, name)
            rels.append("./" + os.path.relpath(full, root).replace(os.sep, "/"))
    rels.sort(key=lambda r: r.encode("utf-8", "surrogateescape"))
    return ["%s  %s\n" % (file_sha(os.path.join(root, r[2:])), r) for r in rels]


def tree_sha(root):
    if not os.path.isdir(root):
        return "none"
    return hashlib.sha256("".join(tree_lines(root)).encode("utf-8", "surrogateescape")).hexdigest()


def check(sums, root):
    bad = 0
    with open(sums, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line:
                continue
            want, _, rel = line.partition("  ")
            got = file_sha(os.path.join(root, rel[2:] if rel.startswith("./") else rel))
            if got != want:
                print("checksum mismatch:", rel)
                bad += 1
    return bad == 0


def main(argv):
    if len(argv) == 3 and argv[1] == "file":
        print(file_sha(argv[2]))
    elif len(argv) == 3 and argv[1] == "tree":
        print(tree_sha(argv[2]))
    elif len(argv) == 4 and argv[1] == "check":
        return 0 if check(argv[2], argv[3]) else 1
    else:
        print(__doc__.strip())
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
