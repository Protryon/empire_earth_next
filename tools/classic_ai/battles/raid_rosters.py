"""Test the same 36 raiders with equal-price replacements in the same slots."""

import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_contact as raid
import scenarios as s
import score

MOUNTED = raid.PARTIES["mounted"]
FOOT = MOUNTED.index(raid.V)
HORSE = MOUNTED.index(raid.C)


def schedule():
    """Change one or both obsolete lines. Keep the Pikemen and lone Longbow."""
    cases = []
    for old in raid.panel():
        if old.attack != MOUNTED:
            continue
        for foot in (raid.V, s.COMPOSITE, s.LONGBOW):
            for horse in (s.CATAPHRACT, s.KNIGHT):
                troops = tuple({raid.V: foot, raid.C: horse}.get(name, name) for name in old.attack)
                if s.cost(troops) != s.cost(old.attack):
                    raise ValueError("replacement changes total list price")
                cases.append(replace(old, attack=troops, retreat_tiles=18))
    return cases


def compare(root):
    cases = schedule()
    actual = [s.Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    setup = json.loads((root / "setup.json").read_text())
    if actual != cases or setup["seconds"] != raid.SECONDS:
        raise ValueError("unexpected raid roster schedule or time limit")
    records = score.score(root, quiet=True)
    for i, (b, row) in enumerate(zip(cases, records, strict=True)):
        lines = (root / f"{i:05d}" / "trace").read_text().splitlines()
        result = raid.withdrawal(lines, b.seat, len(b.attack))
        if result["recalled_ms"] is not None:
            raise ValueError("unexpected change to the raid controller")
        row.update(result, foot=b.attack[FOOT], horse=b.attack[HORSE], price=s.cost(b.attack))
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--score", type=Path)
    args = parser.parse_args()
    if args.score:
        score.csv_file(args.out, compare(args.score))
    else:
        args.out.write_text(json.dumps([g.record() for g in schedule()]))


if __name__ == "__main__":
    main()
