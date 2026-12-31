#!/usr/bin/env python3
"""Names the Rust side of the app: 16 letters and digits that change when anything it is built from changes.

    tools/native-id.py              for the files as they stand here
    tools/native-id.py <commit>     for a commit

Pages fit the Rust side they were written for. The app is built with this name in it (tools/package-mac.sh),
an update carries it (tools/publish.py), and the app takes only pages that carry its own
(engine/src/updates.rs). The pages (app/ui) are not part of it: they can change without a new app.
"""
import ast, hashlib, os, subprocess, sys

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
BUILT_FROM = ["app/Cargo.lock", "app/Cargo.toml", "app/build.rs", "app/canary.conf.json", "app/capabilities", "app/icons", "app/mac",
              "app/rust-toolchain.toml", "app/src", "app/tauri.conf.json", "app/update-key.pub",
              "engine/Cargo.toml", "engine/src", "shared/Cargo.toml", "shared/src", "tools/package-mac.sh"]


def git(*what):
    return subprocess.run(["git", "-c", f"safe.directory={ROOT}", "-C", ROOT, *what], check=True, capture_output=True).stdout


def built_from(commit):
    """The list as that commit has it: a branch can be built from more than main is, and is sent from main's folder."""
    for line in ast.parse(git("show", f"{commit}:tools/native-id.py")).body:
        if isinstance(line, ast.Assign) and line.targets[0].id == "BUILT_FROM":
            return ast.literal_eval(line.value)
    sys.exit(f"native-id: {commit} does not say what it is built from")


def here():
    for path in BUILT_FROM:
        full = os.path.join(ROOT, path)
        if os.path.isfile(full):
            yield path
        elif not os.path.isdir(full):
            sys.exit(f"native-id: {path} is not there")
        for folder, _, names in os.walk(full):
            for name in names:
                if not name.startswith("."):
                    yield os.path.relpath(os.path.join(folder, name), ROOT).replace(os.sep, "/")


def native_id(commit=None):
    whole = hashlib.sha256()
    if commit:
        names = git("ls-tree", "-r", "--name-only", "-z", commit, "--", *built_from(commit)).decode().split("\0")
        names = [name for name in names if name and not os.path.basename(name).startswith(".")]
    else:
        names = list(here())
    for name in sorted(names):
        if commit:
            held = git("show", f"{commit}:{name}")
        else:
            with open(os.path.join(ROOT, name), "rb") as file:
                held = file.read()
        whole.update(f"{name} {hashlib.sha256(held).hexdigest()}\n".encode())
    return whole.hexdigest()[:16]


if __name__ == "__main__":
    print(native_id(*sys.argv[1:2]))
