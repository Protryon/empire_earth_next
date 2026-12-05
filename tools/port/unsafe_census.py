"""The unsafe census and ratchet: counts each unsafe form per crate (comments and strings not excluded; a trend
measure, not an audit).

    python -I tools/port/unsafe_census.py                 # the table
    python -I tools/port/unsafe_census.py --json OUT      # also write the counts
    python -I tools/port/unsafe_census.py --ratchet BASE  # fail if any crate's count of any form went up vs BASE
                                                          # (a JSON from --json, or a git revision)

Forms: `unsafe {` blocks, `unsafe fn`, `unsafe impl`, `extern "C" fn` definitions, `#[no_mangle]`, `extern "C" {`
import blocks, `static mut`, `#[repr(C)]`, and the total of the word `unsafe`. Test files (`*_tests.rs`,
`tests/`) are counted apart (`test_unsafe`).
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
FORMS = {
    "unsafe_blocks": re.compile(r"\bunsafe\s*\{"),
    "unsafe_fn": re.compile(r"\bunsafe\s+(?:extern\s+\"C\"\s+)?fn\b"),
    "unsafe_impl": re.compile(r"\bunsafe\s+impl\b"),
    "extern_c_fn": re.compile(r"\bextern\s+\"C\"\s+fn\s+\w+\s*\("),
    "no_mangle": re.compile(r"#\[(?:unsafe\()?no_mangle\)?\]"),
    "extern_c_blocks": re.compile(r"\bextern\s+\"C\"\s*\{"),
    "static_mut": re.compile(r"\bstatic\s+mut\b"),
    "repr_c": re.compile(r"#\[repr\(\s*C\b"),
    "unsafe_total": re.compile(r"\bunsafe\b"),
}


def is_test(p: pathlib.Path) -> bool:
    return p.name.endswith("_tests.rs") or "tests" in p.parts or p.name == "tests.rs"


def census_of(files) -> dict:
    """files: iterable of (crate, path_str, text)."""
    out = {}
    for crate, path, text in files:
        c = out.setdefault(crate, {k: 0 for k in FORMS} | {"test_unsafe": 0})
        if is_test(pathlib.PurePath(path)):
            c["test_unsafe"] += len(FORMS["unsafe_total"].findall(text))
            continue
        for k, rx in FORMS.items():
            c[k] += len(rx.findall(text))
    return out


def worktree_files():
    for p in sorted((ROOT / "crates").glob("*/**/*.rs")):
        rel = p.relative_to(ROOT / "crates")
        yield rel.parts[0], str(rel), p.read_text(encoding="utf-8", errors="replace")


def revision_files(rev: str):
    names = subprocess.run(["git", "-C", str(ROOT), "ls-tree", "-r", "--name-only", rev, "crates"],
                           capture_output=True, text=True, check=True).stdout.split()
    for n in names:
        if not n.endswith(".rs"):
            continue
        text = subprocess.run(["git", "-C", str(ROOT), "show", f"{rev}:{n}"], capture_output=True).stdout
        parts = pathlib.PurePosixPath(n).parts
        yield parts[1], "/".join(parts[1:]), text.decode("utf-8", errors="replace")


def table(c: dict) -> str:
    cols = list(FORMS) + ["test_unsafe"]
    w = max(len(k) for k in c) if c else 5
    lines = [f"{'crate':<{w}} " + " ".join(f"{k:>15}" for k in cols)]
    tot = {k: 0 for k in cols}
    for crate in sorted(c, key=lambda k: -c[k]["unsafe_total"]):
        lines.append(f"{crate:<{w}} " + " ".join(f"{c[crate][k]:>15}" for k in cols))
        for k in cols:
            tot[k] += c[crate][k]
    lines.append(f"{'TOTAL':<{w}} " + " ".join(f"{tot[k]:>15}" for k in cols))
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--json", help="write the counts here")
    ap.add_argument("--ratchet", help="a JSON from --json or a git revision: fail if any count went up")
    a = ap.parse_args()
    now = census_of(worktree_files())
    print(table(now))
    if a.json:
        pathlib.Path(a.json).write_text(json.dumps(now, indent=1, sort_keys=True), encoding="utf-8")
    if a.ratchet:
        p = pathlib.Path(a.ratchet)
        base = json.loads(p.read_text(encoding="utf-8")) if p.is_file() else census_of(revision_files(a.ratchet))
        worse = [(cr, k, base.get(cr, {}).get(k, 0), v) for cr, cs in now.items() for k, v in cs.items()
                 if k != "test_unsafe" and v > base.get(cr, {}).get(k, 0)]
        for cr, k, b, v in worse:
            print(f"RATCHET: {cr} {k} {b} -> {v}")
        print("unsafe ratchet: " + ("FAIL" if worse else "PASS"))
        return 1 if worse else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
