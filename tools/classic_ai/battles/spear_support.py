"""Compare Dark Age responses to a spear army, including a one-age disadvantage."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import line_support as line

s = line.s
BUDGET = 1680
CHARIOT = "arch04_chariot_archer"
CROSSBOW = "arch05_cross_bow"


def defenders():
    yield "phalanx", (s.PIKE,) * 28
    yield "standing", (s.PIKE,) * 14 + (s.CATAPHRACT,) * 7
    yield "foot", (s.PIKE,) * 14 + (s.COMPOSITE,) * 12
    yield "cart", (s.PIKE,) * 14 + (CHARIOT,) * 8
    yield "cross", (s.PIKE,) * 14 + (CROSSBOW,) * 4
    yield "bow", (s.COMPOSITE,) * 24
    yield "wheels", (CHARIOT,) * 16
    yield "sniper", (CROSSBOW,) * 8


def enemies(age):
    spear, cavalry = (s.PIKE, s.CATAPHRACT) if age == 4 else (s.PIKEMAN, s.KNIGHT)
    yield "spear", (spear,) * 28
    yield "mixed", (spear,) * 14 + (s.PILUM,) * 12
    yield "horse", (cavalry,) * 14


def battles(seeds, ages):
    for seed in seeds:
        for age in ages:
            for response, troops in defenders():
                attacks = [(f"{kind}-{response}", army) for kind, army in enemies(age)]
                yield from line.deployment(seed, age, "defend", "groups", troops, attacks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--ages", type=int, choices=(4, 5), nargs="+", default=[4, 5])
    args = parser.parse_args()
    if len(args.seeds) != len(set(args.seeds)) or len(args.ages) != len(set(args.ages)):
        parser.error("duplicate seed or epoch")
    cases = [b.record() for b in battles(args.seeds, args.ages)]
    with args.output.open("x") as f:
        json.dump(cases, f)
    print(len(cases), "encounters")


if __name__ == "__main__":
    main()
