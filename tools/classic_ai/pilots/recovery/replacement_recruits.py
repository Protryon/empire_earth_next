"""Trace payments, first sightings and fighting after a producer was lost."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_rolls as rolls
import defense_recruits as recruits

PAYMENT = b"""        if view.era >= ERA.copper and R.class_of(q.class).category == "soldier" then
            local b = units[j]
            print(string.format("classic_lua recruits.paid class=%s producer=%d x=%d y=%d", q.class, b.id, b.x, b.y))
        end
"""
SIGHTING = b"""    if view.era >= ERA.copper then
        local opening = not um.observed
        um.observed = um.observed or {}
        for _, id in ipairs(ai.units{category="soldier"}) do
            if not um.observed[id] then
                local s = ai.unit(id)
                if s then
                    print(string.format("classic_lua recruits.seen class=%s unit=%d x=%d y=%d initial=%d",
                        s.type, id, s.x, s.y, opening and 1 or 0))
                    um.observed[id] = true
                end
            end
        end
    end
"""
HOOKS = ((b"        R.touch(units[j].id)\n", PAYMENT),
         (b"function M.update(view, memory)\n    local um = M.state(memory)\n", SIGHTING))


def observe(source):
    if b"classic_lua recruits." in source:
        raise ValueError("not a clean template")
    for hook, tag in HOOKS:
        if source.count(hook) != 1:
            raise ValueError("missing or ambiguous hook")
        source = source.replace(hook, hook + tag)
    return source


def observation(root, seed, seat, label):
    game, files, _ = rolls.template(root, seed, seat, label)
    source = {k: rolls.source(game, seat, k) for k in sorted(files | {"units.lua"})}
    source["units.lua"] = observe(source["units.lua"])
    return game, label+"Born", source


def inspect(root, seed, seat, label, start, end, names):
    original, arm, source = observation(root, seed, seat, label)
    game, files, _ = rolls.template(root, seed, seat, arm)
    if files != set(source) or any(rolls.source(game, seat, k) != v for k, v in source.items()):
        raise ValueError("wrong observer")
    recruits.exact(original, game, seat)
    lines = recruits.m.economy.log.path_lines(game / "game.log")
    # Include the last common sample, even if the other side continues to play.
    return recruits.roster(lines, seat, start, names, end - start + 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path, help="copper_counterfire.py scores")
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("--only", type=int, nargs=2, metavar=("SEED", "SEAT"), action="append", default=[])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--score", type=Path)
    args = parser.parse_args()
    with args.games.open() as f:
        jobs = list(rolls.cases(list(csv.DictReader(f)), set(map(tuple, args.only))))
    if not jobs:
        parser.error("no changed orders")
    totals, troops = [], []
    names = recruits.m.budget_orders.priority.units()
    for seed, seat, start, a, b in jobs:
        root = args.roots[seat-1]
        for game in (a, b):
            label, end = game["policy"], int(game["sample_ms"])
            if args.prepare:
                _, arm, source = observation(root, seed, seat, label)
                rolls.write_arm(args.prepare, arm, source)
                continue
            brief, rows = inspect(root, seed, seat, label, start, end, names)
            tag = dict(seed=seed, seat=seat, policy=label, start_ms=start, sample_ms=end)
            totals.append(tag | brief)
            troops.extend(tag | row for row in rows)
    if args.score:
        if not troops:
            parser.error("no new soldiers observed")
        rolls.cf.panel.write(args.score, totals)
        rolls.cf.panel.write(args.score.with_suffix(".troops.csv"), troops)
        print(len(totals), "histories,", len(troops), "soldier observations")


if __name__ == "__main__":
    main()
