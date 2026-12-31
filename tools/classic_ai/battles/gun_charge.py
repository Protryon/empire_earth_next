"""Compare a deliberate charge at both guns with Classic's ordinary gun hunt."""

import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenarios as s
import score

SECONDS = 180
# Game eight, Yellow's group 23 at 102:08. The Catapults in
# slots 17 and 20 upgraded to Trebuchets on the way to contact.
CROSS = "arch05_cross_bow"
LINE = (CROSS, s.COMPOSITE, CROSS) + (s.BARBARIAN,) * 3 + (CROSS,) + (s.BARBARIAN,) * 2
LINE += (CROSS, s.BARBARIAN) + (CROSS,) * 4 + (s.COMPOSITE, s.TREBUCHET)
LINE += (s.COMPOSITE,) * 2 + (s.TREBUCHET,) + (s.COMPOSITE,) * 10


def schedule(trial=False, forward=False, equipment="", screen=False):
    if screen and (trial or forward):
        raise ValueError("change one factor at a time")
    cases = []
    for guards in (22, 32, 44):
        for towers in (0, 2):
            defense = (s.TOWER,) * towers + (s.BARRACKS,) + (s.PIKE,) * guards
            for seat, seed, gap, width in ((1, 2471, 16, 9), (2, 2412, 18, 11)):
                b = s.Battle(f"line_{guards}_{towers}", seed, LINE, defense,
                             seat=seat, start_epoch=5, facing=3-2*seat, gap=gap, width=width,
                             response="charge_gun", guard_upgrades=equipment)
                if forward or screen:
                    b = replace(b, gap=12 if seat == 1 else 14, battery_lead=4 if seat == 1 else 5,
                                label=b.label.replace("line_", "ahead_"))
                if screen:
                    rear = replace(b, battery_lead=0, label=b.label.replace("ahead_", "rear_"))
                    tiles = tuple(sorted({(x, y) for arm in (b, rear) for _, _, x, y in arm.slots()}))
                    cases.extend(replace(arm, footprint=tiles) for arm in (b, rear))
                    continue
                control = b if trial else replace(b, response="hunt")
                cases.extend((control, replace(b, order="pilot") if trial else b))
    return cases


def compare(root, trial=False, forward=False, equipment="", screen=False):
    games = schedule(trial, forward, equipment, screen)
    setup = json.loads((root / "setup.json").read_text())
    limit = SECONDS + (300 if equipment else 0)
    if [s.Battle.read(row) for row in json.loads((root / "cases.json").read_text())] != games or setup["seconds"] != limit:
        raise ValueError("unexpected defenses or duration")
    records = score.score(root, quiet=True)
    for i, (game, row) in enumerate(zip(games, records, strict=True)):
        if game.response == "charge_gun" and row["charged"] == 0:
            raise ValueError("the defenders never received a charge order")
        key = "site" if screen else "initial"
        if i % 2 and records[i-1][key] != row[key]:
            raise ValueError("different deployments")
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--trial", action="store_true")
    parser.add_argument("--forward", action="store_true")
    parser.add_argument("--screen", action="store_true", help="move just the guns behind their escort")
    parser.add_argument("--equipment", choices=["stock", "attack", "line"], default="")
    parser.add_argument("--score", type=Path)
    args = parser.parse_args()
    if args.score:
        score.csv_file(args.out, compare(args.score, args.trial, args.forward, args.equipment, args.screen))
    else:
        games = schedule(args.trial, args.forward, args.equipment, args.screen)
        args.out.write_text(json.dumps([b.record() for b in games]))


if __name__ == "__main__":
    main()
