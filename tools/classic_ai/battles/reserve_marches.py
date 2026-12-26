"""Compare equal-price reserves against attacks that actually left Classic towns."""
import argparse
import csv
from dataclasses import replace
import json
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reserve_choice as choice
import scenarios as s

WATCH = {
    3: choice.BRONZE,
    4: (s.TOWER, s.PIKE, s.CATAPHRACT, s.COMPOSITE, s.PILUM),
    5: choice.MIDDLE,
}


def cases(path):
    """Match mobile spending to the attackers, rounded to packs of three line and one rider."""
    with path.open() as stream:
        records = list(csv.DictReader(stream))
    seen = set()
    for index, row in enumerate(records):
        era = int(row["epoch"])
        if era not in WATCH:
            continue
        column = tuple(row["troops"].split())
        if (len(column) != int(row["size"]) or sum(u in s.GUNS for u in column) != int(row["guns"])
                or tuple(sorted(column)) in seen):
            raise ValueError("incomplete, unrecognized or duplicated attack")
        seen.add(tuple(sorted(column)))
        force = (f"march{index}", column, *WATCH[era])
        size = max(4, min(10, (s.cost(column)+150)//300))
        for meta, battle in choice.guards.guard_cases((2203, (16,), 9, 1), (force,), (size,)):
            yield dict(panel="march", **meta), replace(battle, start_epoch=era)


def front(battle):
    """First visible rank in deployment order, without the guns behind it."""
    return tuple(u for u in battle.attack if u not in s.GUNS)[:battle.width]


def battery(battle):
    """Also spot a single gun in the rear, without knowing how many are present."""
    return front(battle) + tuple(u for u in battle.attack if u in s.GUNS)[:1]


def partial(entries):
    # Use the same glimpses for every alternative and seat. Do not extrapolate
    # a known group size or infer a siege weapon where none was observed.
    line = choice.plans(entries, front)
    gun = choice.plans(entries, battery)
    samples = [0] * len(entries)
    for draw in range(32):
        def glance(battle):
            rng = random.Random(f"watch-{battle.label}-{draw}")
            return rng.sample(battle.attack, min(6, len(battle.attack)))
        for i, option in enumerate(choice.plans(entries, glance)):
            samples[i] += option["picked"]
    return [dict(front=a["picked"], battery=b["picked"], samples=n)
            for a, b, n in zip(line, gun, samples, strict=True)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rosters", type=Path)
    parser.add_argument("decisions", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--report", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    entries = list(cases(args.rosters))
    choices = [a | b for a, b in zip(choice.plans(entries), partial(entries), strict=True)]
    if args.prepare:
        args.prepare.write_text(json.dumps([b.record() for _, b in entries], indent=2)+"\n")
        args.decisions.write_text(json.dumps(choices, indent=2)+"\n")
        return
    if not args.out:
        parser.error("report needs --out")
    if json.loads(args.decisions.read_text()) != choices:
        raise ValueError("the planned choices changed")
    games = choice.checked(args.report, entries)
    selected = choice.results(entries, games)
    rows = [row | plan for row, plan in zip(selected, choices, strict=True)]
    choice.score.csv_file(args.out, rows)


if __name__ == "__main__":
    main()
