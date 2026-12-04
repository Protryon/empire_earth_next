"""stmtcheck.py BASE [ROOT]: every C++ statement case deleted since BASE has a Rust arm.

The screens' C++ statement hosts (ee_screenscpp_*: `switch (inOp) { case EE_SCREENS_...: }`) answer 0 for an op with
no case, and the link is fine either way: a case deleted before its Rust answer is reached is silent. opcheck.py and
hostcheck.py do not see these ops. This lists the `case` names (EE_SCREENS_*, an `A + B` case by its last name) that
BASE's C++ had and the working tree's has not, and for each looks for a Rust arm in rust/crates/ee_game/src (tests
left out): `NAME =>`, `NAME |`, `| NAME`, a comparison with NAME, or a constant made from NAME that an arm names.

It proves an arm exists, not that it is reached: an answer chained at the tail of the wrong function passes here
(UI round 14 did that once). For that, read every direct `sys::ee_screenscpp_*` call, and run the editor checks
with a trap at the end of each C++ host (PORT_LEARNINGS, "The UI lane, round 14").

  python -I tools/port/stmtcheck.py origin/rust
"""
import os
import re
import subprocess
import sys

CASE = re.compile(r"\bcase ((?:[\w:]+ \+ )*EE_SCREENS_\w+):")
SAME = re.compile(r"\binOp [=!]= (EE_SCREENS_\w+)")   # a host with one op left compares


def cases(text):
    return {c.split("+")[-1].strip() for c in CASE.findall(text)} | set(SAME.findall(text))


def main():
    base = sys.argv[1]
    root = sys.argv[2] if len(sys.argv) > 2 else "."
    files = subprocess.run(["git", "-C", root, "ls-tree", "-r", "--name-only", base, "src", "include/ee"],
                           capture_output=True, text=True, check=True).stdout.split("\n")
    old, new = set(), set()
    for f in files:
        if not f.endswith((".cpp", ".h", ".inl")):
            continue
        old |= cases(subprocess.run(["git", "-C", root, "show", f"{base}:{f}"], capture_output=True, check=True)
                     .stdout.decode("latin-1"))
    for d in ("src", "include/ee"):
        for dp, _, fs in os.walk(os.path.join(root, d)):
            for f in fs:
                if f.endswith((".cpp", ".h", ".inl")):
                    new |= cases(open(os.path.join(dp, f), encoding="latin-1").read())
    rust = ""
    for dp, _, fs in os.walk(os.path.join(root, "rust", "crates", "ee_game", "src")):
        for f in fs:
            if f.endswith(".rs") and not f.endswith("_tests.rs"):
                rust += open(os.path.join(dp, f), encoding="utf-8").read()
    gone = sorted(old - new)
    bad = []
    for n in gone:
        arm = r"\b%s\b\s*(=>|\|)|\|\s*%s\b|[=!]=\s*(crate::[\w:]+::)?%s\b|\.\.=?\s*%s\b" % (n, n, n, n)
        if re.search(arm, rust):
            continue
        made = re.search(r"const (\w+): u32 = [^;]*\b%s\b" % n, rust)
        if made and re.search(r"\b%s\b\s*(=>|\|)|\|\s*%s\b" % (made.group(1), made.group(1)), rust):
            continue
        bad.append(n)
    print(f"stmtcheck: {len(gone)} cases deleted since {base}, {len(bad)} without a Rust arm")
    for n in bad:
        print("  ", n)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
