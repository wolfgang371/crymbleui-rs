"""Which glibc / libstdc++ an archive needs at the least: the release's check of the Linux engine set (every archive
the engine crate carries) against its baseline, Ubuntu 22.04.

    python3 glibc_need.py <archive>...
    python3 glibc_need.py --selftest

An object file carries no symbol versions: the version is chosen when a program is linked. So every undefined symbol
of each archive is looked up in this system's libc, libm, libstdc++ and libgcc_s, and a symbol is ABSENT ON THE
BASELINE when its OLDEST version there is newer than what Ubuntu 22.04's runtime defines: GLIBC_2.35, and from its
libstdc++6 / libgcc-s1 (built from GCC 12 there, though its default compiler is GCC 11) GLIBCXX_3.4.30, CXXABI_1.3.13,
GCC_12.0.0 - such a symbol cannot bind on Ubuntu 22.04. Versions compare padded with zeros (GCC_12.0.0 = GCC_12). `__isoc23_*` (glibc 2.38's C23 scanf/strtol family, which a newer compiler's
headers select) is listed by name. Symbols these four libraries do not define (X11, freetype, the other archives of
the set) are counted, not judged: the link on the baseline judges them.
Last line: `VERDICT: ...`; exit status 1 when any archive needs more than the baseline.
It runs on any system that has these four libraries (the baseline's versions are constants here); the
link on the baseline itself is the user's first build (.github/workflows/release.yml).
"""
import collections
import os
import re
import subprocess
import sys

DIRS = ["/lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu"]
NAMES = ["libc.so.6", "libm.so.6", "libstdc++.so.6", "libgcc_s.so.1"]
BASE = {"GLIBC": (2, 35, 0), "GLIBCXX": (3, 4, 30), "CXXABI": (1, 3, 13), "GCC": (12, 0, 0)}


def key(t):
    """A version tuple padded with zeros, so 12, 12.0 and 12.0.0 compare equal."""
    return tuple(t) + (0,) * (4 - len(t))


def beyond(fam, t):
    """True when version t of family fam is newer than the baseline defines."""
    return fam in BASE and key(t) > key(BASE[fam])


def parse(v):
    m = re.match(r"(GLIBC|GLIBCXX|CXXABI|GCC)_([0-9.]+)$", v)
    return (m.group(1), tuple(int(x) for x in m.group(2).split("."))) if m else None


def fmt(fam, t):
    return fam + "_" + ".".join(map(str, t))


def selftest():
    cases = [("GLIBC_2.35", False), ("GLIBC_2.34", False), ("GLIBC_2.38", True), ("GCC_12.0.0", False),
             ("GCC_12", False), ("GCC_13.2.0", True), ("GCC_3.0", False), ("GLIBCXX_3.4.29", False),
             ("GLIBCXX_3.4.30", False), ("GLIBCXX_3.4.32", True), ("CXXABI_1.3.13", False), ("CXXABI_1.3.15", True)]
    bad = [f"{v}: expected {'beyond' if want else 'within'}" for v, want in cases if beyond(*parse(v)) != want]
    print("selftest:", "; ".join(bad) if bad else f"all {len(cases)} cases right")
    sys.exit(1 if bad else 0)


if sys.argv[1:] == ["--selftest"]:
    selftest()

libs = []
for name in NAMES:
    path = next((os.path.join(d, name) for d in DIRS if os.path.exists(os.path.join(d, name))), None)
    if path is None:
        sys.exit(f"glibc_need: {name} not found under {DIRS}")
    libs.append(path)
print("looked up in:", " ".join(libs))

versions = collections.defaultdict(set)  # symbol -> {(family, version)}
default = {}  # symbol -> the version a link binds by default
for lib in libs:
    out = subprocess.run(["objdump", "-T", lib], capture_output=True, text=True, check=True).stdout
    for line in out.splitlines():
        f = line.split()
        if len(f) < 7 or f[3] == "*UND*":
            continue
        ver, sym = f[-2], f[-1]
        p = parse(ver.strip("()"))
        if not p:
            continue
        versions[sym].add(p)
        if not ver.startswith("("):
            default[sym] = p

failed = []
for archive in sys.argv[1:]:
    out = subprocess.run(["nm", "-u", archive], capture_output=True, text=True, check=True).stdout
    undefined = sorted({ln.split()[-1] for ln in out.splitlines() if ln.strip().startswith("U ")})
    newest, late, unknown = {}, [], 0
    for s in undefined:
        if s not in versions:
            unknown += 1
            continue
        d = default.get(s) or max(versions[s], key=lambda p: (p[0], key(p[1])))
        if key(d[1]) > key(newest.get(d[0], ())):
            newest[d[0]] = d[1]
        oldest = {}
        for fam, t in versions[s]:
            oldest[fam] = min(oldest.get(fam, t), t, key=key)
        late += [f"{s}@{fmt(fam, t)}" for fam, t in oldest.items() if beyond(fam, t)]
    isoc23 = [s for s in undefined if s.startswith("__isoc23")]
    print(f"== {os.path.basename(archive)} ({os.path.getsize(archive)} bytes)")
    print(f"   undefined: {len(undefined)}, of them not in these four libraries: {unknown}")
    print("   newest version a link here binds:", ", ".join(fmt(k, v) for k, v in sorted(newest.items())) or "none")
    print("   absent on the baseline:", " ".join(late) or "none")
    print("   __isoc23_*:", " ".join(isoc23) or "none")
    if late or isoc23:
        failed.append(os.path.basename(archive))

names = " ".join(os.path.basename(a) for a in sys.argv[1:])
if failed:
    print(f"VERDICT: NEEDS MORE THAN Ubuntu 22.04's glibc / libstdc++: {' '.join(failed)} (of {names})")
    sys.exit(1)
print(f"VERDICT: all {len(sys.argv) - 1} fit glibc 2.35 / GLIBCXX_3.4.30 / GCC_12.0.0, no __isoc23_*: {names}")
