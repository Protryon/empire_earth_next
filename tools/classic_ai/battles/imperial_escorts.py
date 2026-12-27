"""Compare Imperial escorts on one budget with the same mixed battery."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s


def escorts():
    line = (s.MUSKETEER,) * 18
    return ((s.HALBERDIER,) * 32, (s.MUSKETEER,) * 24, line + (s.ROYAL,) * 4,
            line + (s.SHARPSHOOTER, s.HAND_CANNONEER, s.HAND_CANNONEER))


def support():
    """Trade whole Musketeers for one or more field cannon without exceeding the budget."""
    price = s.prices()
    limit = s.cost(escorts()[1])
    return tuple((s.MUSKETEER,) * ((limit - count * price[s.CULVERIN]) // price[s.MUSKETEER])
                 + (s.CULVERIN,) * count for count in range(5))


def attacks(seed, draws, *, reverse=False, field=False):
    battery = (s.BASILISK, s.BOMBARD) * 2
    choices = support() if field else escorts()
    if not field and len({s.cost(escort) for escort in choices}) != 1:
        raise ValueError("different escort prices")
    for battle in s.cases("town-budget", seed, draws):
        if battle.epoch != 7 or battle.attack.count(s.BASILISK) != 4:
            continue
        options = [replace(battle, attack=battery + (escort[::-1] if reverse else escort), footprint=())
                   for escort in choices]
        tiles = tuple(sorted({(x, y) for b in options for _, _, x, y in b.slots()}))
        for seat in (1, 2):
            for option in options:
                yield replace(option, seat=seat, footprint=tiles)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    p.add_argument("--draws", type=int, default=8)
    p.add_argument("--reverse", action="store_true", help="place supporting troops first in each escort")
    p.add_argument("--field", action="store_true", help="vary field support from zero through four cannon")
    args = p.parse_args()
    if not 1 <= args.draws <= 256 or len(set(args.seeds)) != len(args.seeds):
        p.error("use distinct seeds and one through 256 formations")
    games = [case.record() for n in args.seeds for case in attacks(n, args.draws, reverse=args.reverse, field=args.field)]
    if not games:
        p.error("no Imperial cases")
    with args.output.open("x") as f:
        json.dump(games, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
