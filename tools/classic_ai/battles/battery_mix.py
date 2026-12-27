"""Generate equal-price Imperial attacks for the Classic battle runner's replay input."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s


def attacks(seed, draws, *, long_first=False):
    """One 400-cost Bombard trades for a 340-cost Basilisk and a 60-cost Halberdier."""
    for battle in s.cases("town-budget", seed, draws):
        if battle.epoch != 7 or battle.attack.count(s.BASILISK) != 4:
            continue
        budget = s.cost(battle.attack)
        variants = []
        for long_range in (0, 2, 4):
            guns = (s.BASILISK,) * (4 - long_range) + (s.BOMBARD,) * long_range
            if long_first:
                guns = guns[::-1]
            escorts, remainder = divmod(budget - s.cost(guns), s.prices()[s.HALBERDIER])
            if remainder or escorts < 1:
                raise ValueError("cannot match the original force budget")
            variants.append(replace(battle, attack=guns + (s.HALBERDIER,) * escorts, footprint=()))
        tiles = tuple(sorted({(x, y) for b in variants for _, _, x, y in b.slots()}))
        for seat in (1, 2):
            for case in variants:
                yield replace(case, seat=seat, footprint=tiles)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--seeds", type=int, nargs="+", required=True)
    p.add_argument("--draws", type=int, default=8)
    p.add_argument("--long-first", action="store_true", help="put Bombards first in each mixed row")
    args = p.parse_args()
    if not 1 <= args.draws <= 256 or len(set(args.seeds)) != len(args.seeds):
        p.error("use distinct seeds and one through 256 formations")
    games = [case.record() for n in args.seeds for case in attacks(n, args.draws, long_first=args.long_first)]
    if not games:
        p.error("no Imperial cases")
    with args.output.open("x") as f:
        json.dump(games, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
