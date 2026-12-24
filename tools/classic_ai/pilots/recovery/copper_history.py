"""Screen older single-draw Classic results without averaging different versions of a rule."""
import argparse
from collections import Counter, defaultdict
import csv
from fractions import Fraction
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_influence import avg, direction, number, write

METRICS = ("deposit_net_advantage", "land_combat_deaths", "deposited", "military_exchange",
           "workers", "army", "lost_buildings")
COLUMNS = {"seed", "seat", "first_sample_ms", "last_sample_ms", "policy", *METRICS}


def index(rows, policy):
    players = {}
    for r in rows:
        if r["policy"] != policy:
            continue
        key = (int(r["seed"]), int(r["seat"]))
        if key in players:
            return None
        if key[1] not in (1, 2):
            raise ValueError(f"unexpected seat {key}")
        players[key] = r
    return players


def match(rows, policy):
    """Do not select control rows from a screen with several windows or an unequal roster."""
    a, b = index(rows, "control"), index(rows, policy)
    if a is None or b is None:
        return "multiple_windows", []
    if a.keys() != b.keys():
        return "different_rosters", []
    seats = Counter(n for n, _ in a)
    if len(seats) < 8:
        return "small", []
    if len(set(seats.values())) > 1:
        return "uneven_seats", []
    for k in a:
        if any(int(a[k][f]) != int(b[k][f]) for f in ("first_sample_ms", "last_sample_ms")):
            return "unmatched_clock", []
    return "matched", [(a[k], b[k]) for k in sorted(a)]


def compare(pairs, metric):
    """Signed treatment minus control. Hold the map weights fixed when removing one of two seats."""
    grouped = defaultdict(dict)
    for a, b in pairs:
        n, s = int(a["seed"]), int(a["seat"])
        grouped[n][s] = int(b[metric]) - int(a[metric])
    by_map = {n: avg(d.values()) for n, d in grouped.items()}
    count = len(by_map)
    mean = avg(by_map.values())
    omitted = {n: (mean * count - v) / (count - 1) for n, v in by_map.items()}
    changes = []
    one = {}
    for n, d in grouped.items():
        for seat, change in d.items():
            changes.append(change)
            if len(d) == 1:
                one[f"{n}/p{seat}"] = omitted[n]
            else:
                other = Fraction(sum(d.values()) - change, len(d)-1)
                one[f"{n}/p{seat}"] = mean + (other - by_map[n]) / count
    stats = dict(metric=metric, mean=number(mean), median_map=number(median(by_map.values())),
                 median_pair=number(median(changes)), positive_maps=sum(d > 0 for d in by_map.values()),
                 negative_maps=sum(d < 0 for d in by_map.values()))
    for level, values in (("map", omitted), ("pair", one)):
        lo, hi = min(values.values()), max(values.values())
        stats[level+"_test"] = direction(mean, lo, hi)
        for side, value in (("_low", lo), ("_high", hi)):
            stats[level+side] = number(value)
            stats[level+side+"_without"] = next(k for k, v in values.items() if v == value)
    return stats


def historical(root):
    studies, records = [], []
    for path in sorted(root.glob("classic_*.csv")):
        if path.name.startswith("classic_roll_"):
            continue
        with path.open(newline="") as stream:
            reader = csv.DictReader(stream)
            if not COLUMNS <= set(reader.fieldnames or ()):
                continue
            rows = list(reader)
        policies = set(r["policy"] for r in rows)
        if "control" not in policies or len({r["seed"] for r in rows}) < 8:
            continue
        for policy in sorted(policies - {"control"}):
            verdict, pairs = match(rows, policy)
            ident = dict(source=path.name, trial=policy,
                         maps=len({a["seed"] for a, _ in pairs}), pairs=len(pairs))
            studies.append(ident | dict(status=verdict))
            if pairs:
                records.extend(ident | compare(pairs, k) for k in METRICS)
    return studies, records


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    panels, results = historical(args.archive)
    if not panels or not results:
        parser.error("no matched historical panels")
    args.output.mkdir(parents=True, exist_ok=True)
    write(args.output/"screens.csv", panels)
    write(args.output/"influence.csv", results)
