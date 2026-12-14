"""Find retired numeric selector families in production ee_sim source.

Counts literal first arguments and match arm endings, as in unit_opcodes.py.
The check also covers other positions, imports and definitions by looking for
any remaining identifiers in these families. It cannot recognize a constant
renamed outside its family, a bare numeric literal or an alias alone.
"""
import argparse
import collections
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import unsafe_census as census
from unit_opcodes import COMMENTS

# Scope is explicit. Message IDs, capture records, masks, database and save
# values can share the old selector prefixes and must keep their numbers.
FAMILIES = {
    "AI": "UNITS_MSG",
    "ASTAR": "CM",
    "CALAMITY": "GET IO MEDIA PLAY RUN STEP",
    "COMBAT": "A GOAL H Q READ SEARCH_TEST SHOT STEP W WORLD",
    "CP": "CENTER HERD PLACE PLAYER SAVE STATE",
    "GOAL": "CTOR",
    "NETMSG": "ACT BODY CLASS OP PACT PLAYER SEL SESS SOUND TEXT UNIT WACT WORLD",
    "PATH": "APPLY AUTO AWAIT BLOCKED BM BOUNDED CAPTURE FREE GM GOAL GRAPH MAP PATH "
            "PENDING PM QUEUE REBUILD REQUEST SET SS SUB TM UNIT VIEW",
    "SCENARIO": "CA CAMERA CAP CLASS CU EN ENTRIES EV IO LIST LS MN NAMES OF READ ROUND RX "
                "STATS TILES TR TRM UNIT UV WC WK WORLD WRITE WX WY WZ",
    "TECH": "CIV CIVF HOST MEDIA",
    "UNITS": "CG",
    "UNIT": "FIELD",
}
PREFIXES = tuple(f"EE_{group}_{key}_" for group, keys in FAMILIES.items() for key in keys.split())
DATA = frozenset({
    "EE_ASTAR_CM_TABLES", "EE_TECH_CIV_DEFERRED_INDEX",
    "EE_NETMSG_PLAYER_INFORMATION", "EE_NETMSG_PLAYER_SLOT_INFO",
    "EE_CALAMITY_MEDIA_EFFECT1", "EE_CALAMITY_MEDIA_SOUND", "EE_CALAMITY_MEDIA_SECONDARY_SOUND",
    "EE_CALAMITY_RUN_SOUND", "EE_CALAMITY_RUN_SECONDARY_SOUND",
})
# The flag names Air and Sea also named distinct attribute selectors.
FLAGS = frozenset("EE_SCENARIO_CLASS_" + key for key in
                  "EXISTS AIR SEA PROJECTILE LAND_BUILDING ATTACKS MOVES FLIES_OVER NOT_LAND".split())
NAME = re.compile(r"\b(?:EE_([A-Z0-9]+)_\w+|TARGET_TEST_\w+)\b")
FIRST = re.compile(r"\(\s*(?:[a-zA-Z_]\w*::)*(\w+)\s*(?=[,)])")
ARM = re.compile(r"\b(\w+)\s*=>")


def sites(files):
    for crate, name, source in files:
        path = pathlib.PurePath(name)
        if crate != "ee_sim" or path.parts[1:2] != ("src",) or census.is_test(path):
            continue
        if "EE_" not in source and "TARGET_TEST_" not in source:
            continue
        code = COMMENTS.sub(lambda m: "\n" * m[0].count("\n"), census.strip_cfg_test(source))
        first = {m.start(1) for m in FIRST.finditer(code)}
        arms = {m.start(1) for m in ARM.finditer(code)}
        lineno, prev = 1, 0
        for match in NAME.finditer(code):
            symbol = match[0]
            if not symbol.startswith(PREFIXES) and not symbol.startswith("TARGET_TEST_"):
                continue
            if symbol in DATA or (symbol in FLAGS and path.name in {"effect.rs", "world_compose.rs"}):
                continue
            pos = match.start()
            lineno += code.count("\n", prev, pos)
            prev = pos
            yield match[1] or "TARGET", name, lineno, symbol, pos in first, pos in arms


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rev", help="git revision (default working tree)")
    parser.add_argument("--sites", action="store_true", help="show source locations")
    parser.add_argument("--check", action="store_true", help="show remaining sites and fail if any remain")
    args = parser.parse_args(argv)
    files = census.revision_files(args.rev) if args.rev else census.worktree_files()
    counts = collections.defaultdict(collections.Counter)
    for group, name, line, symbol, first, arm in sites(files):
        if args.sites or args.check:
            print(f"crates/{name}:{line}: {symbol}")
        for key in (group, "TOTAL"):
            counts[key].update(refs=1, first=int(first), arms=int(arm))
    print(f"{'family':12} {'references':>10} {'first args':>10} {'arm ends':>10}")
    for key in [*sorted(counts.keys() - {"TOTAL"}), "TOTAL"]:
        c = counts[key]
        print(f"{key:12} {c['refs']:10} {c['first']:10} {c['arms']:10}")
    return int(args.check and counts["TOTAL"]["refs"] > 0)


if __name__ == "__main__":
    sys.exit(main())
