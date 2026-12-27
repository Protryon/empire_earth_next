"""Face the ordinary gun line with the counters named in game data and with Sharpshooters."""
from dataclasses import replace
from pathlib import Path
import argparse
import json
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s


def rivals(line, budget):
    rider, field = (s.ROYAL, s.CULVERIN) if line == s.MUSKETEER else (s.IMPERIAL, s.BRONZE_CANNON)
    prices = s.prices()
    for name in (line, rider, s.SHARPSHOOTER, field, s.HALBERDIER):
        yield (name,) * (budget // prices[name])
    if budget == 1200:
        return
    # Both common mixed forces have the exact price of the opposing infantry.
    for support in (s.SHARPSHOOTER, rider):
        count = budget // (2 * prices[support])
        foot = (budget - count * prices[support]) // prices[line]
        yield (line,) * foot + (support,) * count


def cases(seed, *, single=False, budget=2400, response="classic"):
    rng = random.Random(seed)
    for line, age in ((s.MUSKETEER, 7), (s.GRENADIER, 8)):
        facing, gap, width = rng.choice((-1, 1)), rng.randrange(12, 23, 2), rng.randrange(5, 13)
        defense = (line,) * (1 if single else budget // s.prices()[line])
        variants = []
        for party in rivals(line, budget):
            if single and len(set(party)) > 1:
                continue
            team = party[:1] if single else party
            variants.append(s.Battle("single" if single else "field", seed, team, defense, response=response,
                                     start_epoch=age, facing=facing, gap=gap, width=width))
        area = tuple(sorted({(x, y) for b in variants for _, _, x, y in b.slots()}))
        for seat in (1, 2):
            for battle in variants:
                yield replace(battle, seat=seat, footprint=area)


def charges(seed, infantry, *, response="defend"):
    """Fix the gun line and compare thin and broad formations as cavalry strength rises."""
    rng = random.Random(seed)
    facing, gap = rng.choice((-1, 1)), rng.randrange(12, 23, 2)
    variants = [s.Battle("charge", seed, (s.ROYAL,) * count, (s.MUSKETEER,) * infantry,
                         response=response, start_epoch=7, facing=facing, gap=gap, width=width)
                for width in (4, 10) for count in (4, 6, 8, 10, 12, 15, 20)]
    area = tuple(sorted({(x, y) for b in variants for _, _, x, y in b.slots()}))
    for seat in (1, 2):
        for battle in variants:
            yield replace(battle, seat=seat, footprint=area)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--single", action="store_true")
    mode.add_argument("--charge", type=int, choices=(24, 30), help="Musketeers defending against cavalry")
    p.add_argument("--hold", action="store_true", help="use the defender’s normal guard orders")
    p.add_argument("--budget", type=int, choices=(1200, 2400), default=2400)
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        p.error("duplicate seed")
    response = "defend" if args.hold else "classic"
    if args.charge:
        games = [case.record() for n in args.seeds for case in charges(n, args.charge, response=response)]
    else:
        games = [case.record() for n in args.seeds
                 for case in cases(n, single=args.single, budget=args.budget, response=response)]
    with args.output.open("x") as f:
        json.dump(games, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
