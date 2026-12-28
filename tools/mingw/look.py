#!/usr/bin/env python3
"""Looks through a finished ATLAS.exe, or ATLAS Canary.exe, before anybody gets it: tools/mingw/look.py <ATLAS.exe> <Rust side> <version>

A program names the libraries it wants. One that Windows 11 does not have (MinGW's own, or the web view's loader) would keep
ATLAS from starting on the PC, though it starts here."""
import os
import struct
import sys

WINDOWS_HAS = {
    "advapi32", "avrt", "bcrypt", "bcryptprimitives", "combase", "comctl32", "credui", "crypt32", "dwmapi", "gdi32", "imm32", "kernel32", "mmdevapi", "msimg32",
    "msvcrt", "ntdll", "ole32", "oleaut32", "propsys", "rpcrt4", "secur32", "shell32", "shlwapi", "user32", "userenv", "uxtheme", "version", "winmm", "ws2_32",
}


def main(path, native, version):
    held = open(path, "rb").read()
    wrong = []
    at = struct.unpack_from("<I", held, 60)[0]
    if held[:2] != b"MZ" or held[at:at + 4] != b"PE\0\0":
        sys.exit(f"look: {path} is no program for Windows")
    machine, sections, _, _, _, extra = struct.unpack_from("<HHIIIH", held, at + 4)
    head = at + 24
    kind, window = struct.unpack_from("<H", held, head)[0], struct.unpack_from("<H", held, head + 68)[0]
    if (machine, kind) != (0x8664, 0x20B):
        wrong.append("it is not for a 64-bit PC")
    if window != 2:
        wrong.append("it would open a black window beside its own")
    places = [struct.unpack_from("<8sIIII", held, head + extra + 40 * one) for one in range(sections)]

    def lies(address):
        for _, size, start, on_disk, offset in places:
            if start <= address < start + max(size, on_disk):
                return offset + address - start
        raise ValueError(hex(address))

    def text(address):
        start = lies(address)
        return held[start:held.index(b"\0", start)].decode()

    directory = lambda number: struct.unpack_from("<II", held, head + 112 + 8 * number)
    # 1: what it wants at its start. 13: what it wants at the first use.
    for number, size, name in ((1, 20, 12), (13, 32, 4)):
        start = directory(number)[0]
        while start:
            entry = held[lies(start):lies(start) + size]
            if not any(entry):
                break
            wanted = text(struct.unpack_from("<I", entry, name)[0]).lower().removesuffix(".dll")
            if wanted not in WINDOWS_HAS and not wanted.startswith("api-ms-win-"):
                wrong.append(f"it needs {wanted}.dll, which is not known to be part of Windows")
            start += size
    # 3 and 14: its icon. 16: what the Properties of the file say. 24: what it tells Windows about itself.
    root = lies(directory(2)[0])
    kinds = [struct.unpack_from("<I", held, root + 16 + 8 * one)[0] for one in range(sum(struct.unpack_from("<HH", held, root + 12)))]
    for number, what in ((3, "icon"), (14, "icon"), (16, "version"), (24, "manifest")):
        if number not in kinds:
            wrong.append(f"it has no {what}")
    if version.encode("utf-16-le") not in held:
        wrong.append(f"it does not say that it is version {version}")
    # Its name in the Properties. One in the place of the other would share its settings and take its updates.
    if ("ATLAS Canary".encode("utf-16-le") in held) != (os.path.basename(path) == "ATLAS Canary.exe"):
        wrong.append("it is ATLAS under the name of ATLAS Canary, or the other way round")
    if native.encode() not in held:
        wrong.append(f"it was not built from the Rust side {native}")
    # What tools/nas-try-windows.sh builds in, for trying only.
    for way_in in (b"remote-debugging-port", b"127.0.0.1:4580"):
        if way_in in held:
            wrong.append(f"it is one for trying: it has {way_in.decode()} in it")
    if wrong:
        sys.exit("look: " + "\n      ".join(wrong))
    print(f"look: for a 64-bit PC, with its icon and version {version}, and it needs nothing that Windows 11 does not have", file=sys.stderr)


main(*sys.argv[1:])
