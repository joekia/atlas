"""Lift named top-level functions out of a Python file without importing the file.

library_doctor.py needs Python 3.12, beets and the NAS to import, so its tests take only the functions they check and
run them with stand-ins for everything those functions call. Standard library only, Python 3.9 compatible.
"""
import re


def lift(path, names, ns):
    """exec each named function from path into the dict ns (which holds the stand-ins), and return ns."""
    lines = open(path, encoding="utf-8").read().split("\n")
    starts = {m.group(1): i for i, m in ((i, re.match(r"def (\w+)\(", l)) for i, l in enumerate(lines)) if m}
    for name in names:
        if name not in starts:
            raise SystemExit("can't find def %s in %s" % (name, path))
        body, in_string = [lines[starts[name]]], False
        for line in lines[starts[name] + 1:]:
            # The function ends at the next line that starts in column 0, unless it's inside a """ string.
            if not in_string and line and not line[0].isspace() and not line.startswith("#"):
                break
            body.append(line)
            if line.count('"""') % 2:
                in_string = not in_string
        exec("\n".join(body), ns)
    return ns
