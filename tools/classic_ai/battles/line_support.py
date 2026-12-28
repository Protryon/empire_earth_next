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


def deployment(seed, age, response, order, defense, attacks):
    """Both seats and all armies for one matchup share the same placement area."""
    rng = random.Random(seed)
    facing, gap, width = rng.choice((-1, 1)), rng.randrange(12, 23, 2), rng.randrange(5, 13)
    group = [s.Battle(name, seed, team, defense, start_epoch=age, response=response, order=order,
                      facing=facing, gap=gap, width=width) for name, team in attacks]
    tiles = tuple(sorted({(x, y) for battle in group for _, _, x, y in battle.slots()}))
    for seat in (1, 2):
        for battle in group:
            yield replace(battle, seat=seat, footprint=tiles)


def cases(seed, age, response="defend"):
    for name, defense in guards(age):
        armies = [(f"{name}-{order}", team) for order, team in attackers(age)]
        yield from deployment(seed, age, response, "classic", defense, armies)


def screened(seed, age, response="defend"):
    """Only attacks with both a gun line and melee riders, paired with the same deployment."""
    for case in cases(seed, age, response):
        if UNITS[age][1] in case.attack:
            yield case
            yield replace(case, order="groups")


def formation(age, close, mounted):
    """Fund the support first, then spend the rest of the same budget on the gun line."""
    gun, rider, shooter = UNITS[age]
    escort = (rider,) * close + (shooter,) * mounted
    count = (LIMIT - s.cost(escort)) // s.prices()[gun]
    if count < 0:
        raise ValueError("support exceeds the budget")
    return (gun,) * count + escort


def cavalry_cases(seed, age, response="defend", order="classic", heavy=False):
    """Compare whole forces while varying how much buys each type of cavalry."""
    if heavy:
        choices = [(n, 0) for n in (0, 4, 8, 10, 12, 14, 16, 20)] + [(4, 8), (10, 6)]
    else:
        choices = [(c, m) for c in (0, 4) for m in (0, 2, 4, 6, 8)]
    for riders in (0, 4, 10, 14, 20):
        foe = formation(age, riders, 0)[::-1]
        armies = [(f"r{riders:02}-c{c:02}m{m:02}", formation(age, c, m)) for c, m in choices]
        yield from deployment(seed, age, response, order, foe, armies)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--ages", type=int, choices=UNITS, nargs="+", default=[7])
    parser.add_argument("--meeting", action="store_true", help="give both forces attack orders")
    parser.add_argument("--paired", action="store_true", help="compare Classic with --trial-groups in run.py")
    parser.add_argument("--cavalry", choices=("mounted", "heavy"), help="vary mounted shooters or melee riders")
    parser.add_argument("--groups", action="store_true", help="use --trial-groups for all cavalry cases")
    args = parser.parse_args()
    if args.paired and args.cavalry or args.groups and not args.cavalry:
        parser.error("--cavalry permits --groups and excludes --paired")
    if len(set(args.seeds)) != len(args.seeds) or len(set(args.ages)) != len(args.ages):
        parser.error("give each seed and age once")
    response = "classic" if args.meeting else "defend"
    generate = screened if args.paired else cases
    options = {}
    if args.cavalry:
        generate = cavalry_cases
        options.update(order="groups" if args.groups else "classic", heavy=args.cavalry == "heavy")
    records = [b.record() for age in args.ages for seed in args.seeds
               for b in generate(seed, age, response, **options)]
    with args.output.open("x") as stream:
        json.dump(records, stream, indent=2)
        stream.write("\n")


if __name__ == "__main__":
    main()
