"""Generate matched Middle Age battery orders and equipment choices for battles/run.py."""
import argparse
from dataclasses import replace
from itertools import product
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s


def mixed():
    """Test one formation with and without a wall or an escort for the towers."""
    soldiers = (s.CATAPHRACT,)*6 + (s.COMPOSITE,)*4 + (s.PIKE,)*5
    for guns, wall, guard, facing, seat in product((2, 4, 6), (0, 1), (0, 1), (-1, 1), (1, 2)):
        town = (s.TOWERS[1],)*2 + (s.WALLS[1],)*(9*wall) + (s.BARRACKS,) + soldiers*guard
        yield s.Battle(f"mid_{guns}_{wall}_{guard}_{facing+1}", 911, (s.GUN,)*guns + (s.PIKE,)*30,
                       town, width=10, gap=20, facing=facing, seat=seat)


def guarded():
    """Face the same fifteen defenders, either standing guard or pursuing the attackers."""
    soldiers = (s.KNIGHT,)*6 + (s.LONGBOW,)*4 + (s.PIKEMAN,)*5
    for seed, width, gap in ((1279, 8, 18), (1283, 10, 20), (1289, 12, 22)):
        for guns, wall, response, facing, seat in product((4, 6), (0, 9), ("defend", "hunt"), (-1, 1), (1, 2)):
            town = (s.TOWERS[1],)*3 + (s.WALLS[1],)*wall + (s.BARRACKS,) + soldiers
            yield s.Battle(f"guard_{guns}_{wall}_{response}_{facing+1}", seed, (s.GUN,)*guns + (s.PIKE,)*35,
                           town, response=response, width=width, gap=gap, facing=facing, seat=seat)


def positions(battle):
    return [(seat, x, y) for seat, _, x, y in battle.slots()]


def cases(panel):
    if panel in ("mixed", "guarded"):
        for battle in mixed() if panel == "mixed" else guarded():
            yield battle
            yield replace(battle, order="pilot")
    elif panel == "upgrades":
        # The preceding guarded panel already contains the unconverted controls.
        for battle in guarded():
            for weapon, foot in ((s.TREBUCHET, s.PIKE), (s.GUN, s.PIKEMAN), (s.TREBUCHET, s.PIKEMAN)):
                convert = {s.GUN: weapon, s.PIKE: foot}
                trial = replace(battle, attack=tuple(convert[u] for u in battle.attack))
                if positions(trial) != positions(battle) or trial.epoch != battle.epoch:
                    raise ValueError("conversion changed deployment or epoch")
                yield trial
    else:
        raise ValueError("unknown battery comparison")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", choices=("mixed", "guarded", "upgrades"))
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    records = [battle.record() for battle in cases(args.panel)]
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(records, stream)
