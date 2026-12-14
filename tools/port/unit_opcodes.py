"""Inventory EE_UNITS_* first-argument sites in production ee_sim unit code.

This is a source metric. It counts each literal first argument, including
helper calls, once. A variable opcode, aliases, arguments in other positions,
and match arms are outside its scope. Some constants are data, so inspect
the sites before treating a family as dispatch. Removing a constant alone
is not evidence that an integer dispatch interface was retired.
"""
import argparse
import collections
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import unsafe_census as census

FIRST = re.compile(r"\(\s*(?:[a-zA-Z_]\w*::)*(EE_UNITS_([A-Z0-9]+)_\w+)\s*[,)]")
COMMENTS = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:[^"\\]|\\.)*"', re.S)


def sites(files):
    for crate, name, source in files:
        path = pathlib.PurePath(name)
        if crate != "ee_sim" or path.parts[1:3] != ("src", "units") or census.is_test(path):
            continue
        source = COMMENTS.sub(lambda m: "\n" * m[0].count("\n"), census.strip_cfg_test(source))
        for match in FIRST.finditer(source):
            yield match[2], name, source.count("\n", 0, match.start(1)) + 1, match[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rev", help="git revision (default working tree)")
    parser.add_argument("--sites", action="store_true", help="show file and line for each site")
    parser.add_argument("families", nargs="*", help="restrict to families, e.g. UC CU PLAYER DOP ACT")
    args = parser.parse_args()
    counts = collections.Counter(dict.fromkeys(args.families, 0))
    files = census.revision_files(args.rev) if args.rev else census.worktree_files()
    for family, name, line, symbol in sites(files):
        if args.families and family not in args.families:
            continue
        counts[family] += 1
        if args.sites:
            print(f"crates/{name}:{line}: {symbol}")
    for family, count in counts.most_common():
        print(f"{family:12} {count:5}")
    print(f"{'TOTAL':12} {sum(counts.values()):5}")


if __name__ == "__main__":
    main()
