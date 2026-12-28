"""Test support for a gun infantry line against an observed army at equal spending limits."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s

LIMIT = 2400
UNITS = {
    6: (s.ARQUEBUS, s.ROYAL, s.CARABINEER),
    7: (s.MUSKETEER, s.ROYAL, s.CARABINEER),
    8: (s.GRENADIER, s.IMPERIAL, s.DRAGOON),
}


def attackers(age):
    gun, rider, mounted = UNITS[age]
    yield "line", (gun,) * 30
    for count in (4, 6, 10):
        foot = (gun,) * (30 - 3*count//2)
        yield f"lead{count}", (rider,) * count + foot
        yield f"rear{count}", foot + (rider,) * count
    yield "mounted", (gun,) * 16 + (mounted,) * 8
    if age == 7:
        yield "hand", (gun,) * 21 + (s.HAND_CANNONEER,) * 8
        yield "sniper", (gun,) * 15 + (s.SHARPSHOOTER,) * 4


def guards(age):
    gun, rider, mounted = UNITS[age]
    yield "gun", (gun,) * 30
    yield "cavalry", (rider,) * 20
    yield "mixed", (rider,) * 10 + (gun,) * 15
    yield "horse", (mounted,) * 8 + (gun,) * 16
    if age in (6, 7):
        spear = s.PIKEMAN if age == 6 else s.HALBERDIER
        yield "spear", (spear,) * 12 + (gun,) * 21
    if age == 6:
        yield "archers", (s.KNIGHT,) * 6 + (s.LONGBOW,) * 24


def cases(seed, age, response="defend"):
    rng = random.Random(seed)
    facing, gap, width = rng.choice((-1, 1)), rng.randrange(12, 23, 2), rng.randrange(5, 13)
    for name, defense in guards(age):
        group = [s.Battle(f"{name}-{order}", seed, team, defense, start_epoch=age, response=response,
                          facing=facing, gap=gap, width=width) for order, team in attackers(age)]
        tiles = tuple(sorted({(x, y) for battle in group for _, _, x, y in battle.slots()}))
        for seat in (1, 2):
            for battle in group:
                yield replace(battle, seat=seat, footprint=tiles)


def screened(seed, age, response="defend"):
    """Only attacks with both a gun line and melee riders, paired with the same deployment."""
    for case in cases(seed, age, response):
        if UNITS[age][1] in case.attack:
            yield case
            yield replace(case, order="groups")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--ages", type=int, choices=UNITS, nargs="+", default=[7])
    parser.add_argument("--meeting", action="store_true", help="give both forces attack orders")
    parser.add_argument("--paired", action="store_true", help="compare Classic with --trial-groups in run.py")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or len(set(args.ages)) != len(args.ages):
        parser.error("give each seed and age once")
    response = "classic" if args.meeting else "defend"
    generate = screened if args.paired else cases
    records = [b.record() for age in args.ages for seed in args.seeds for b in generate(seed, age, response)]
    with args.output.open("x") as stream:
        json.dump(records, stream, indent=2)
        stream.write("\n")


if __name__ == "__main__":
    main()
