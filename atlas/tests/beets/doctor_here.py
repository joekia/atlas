"""Doctor as it runs on the NAS, for the checks in this folder: `ld` is library_doctor.py (`ld.inbox` the Inbox), loaded from
/doctor with the environment of the script that asks. `check` says how one thing went, and `done` ends the script with it.
tools/nas-check.sh puts this folder where Python finds it."""
import importlib.util
import sys

sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
wrong = []


def check(name, ok, detail=""):
    if not ok:
        wrong.append(name)
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))


def done():
    sys.exit(1 if wrong else 0)
