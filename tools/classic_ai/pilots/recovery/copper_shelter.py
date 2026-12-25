"""Follow an escort's position even when shelter means withholding an order."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_tower_hits as contacts

cf = contacts.siege.cf
OBSERVERS = {"safeplant": "traceLeg", "standoff": "traceHold"}


def observe(root, seed, seat, offset, policy):
    files, shared = cf.BASELINES[policy], {}
    old, new = (cf.audit.load(root, seed, name, files, offset, shared, keep_openings=True)
                for name in (policy, OBSERVERS[policy]))
    if any(x.seat != seat or x.seconds != 9000 for x in (old, new)):
        raise ValueError("wrong shelter observation")
    cf.check_reference(tuple(m for m in files if m != "siege.lua"),
                       *(cf.audit.verified_modules(x.path/"scripts", seat) for x in (old, new)))
    ticks = cf.escort.duel.copper.compare(old.path, new.path)
    count, reports = contacts.trace(*(cf.audit.LOG.path_lines(x.path/"game.log") for x in (old, new)),
                                    seat, "reposition")
    if not reports:
        raise ValueError("no recorded shelter decisions")
    for r in reports:
        yield dict(seed=seed, seat=seat, offset=offset, policy=policy, ticks=ticks, events=count, **r)


def holds(positions):
    """Identify an existing move or rest at cover at the exact first decision."""
    decisions = {}
    for p in positions:
        if p["policy"] not in OBSERVERS or int(p["ticks"]) <= 0 or int(p["events"]) <= 0:
            raise ValueError("missing shelter observation checks")
        if int(p["covered"]) and p["incoming"] == p["target"]:
            key = (int(p["seed"]), int(p["seat"]), int(p["offset"]), p["policy"], int(p["ms"]))
            decisions.setdefault(key, []).append(p)
    return decisions


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", nargs=2, type=Path)
    parser.add_argument("games", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--policy", required=True, choices=tuple(OBSERVERS))
    args = parser.parse_args()
    with args.games.open(newline="") as source:
        rows = [r for n, s, i in cf.cases(csv.DictReader(source))
                for r in observe(args.root[s-1], n, s, i, args.policy)]
    cf.panel.write(args.output, rows)
    print(len(rows), "positions")
