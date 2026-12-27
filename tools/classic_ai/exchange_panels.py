"""Rescore archived Classic panels by map, using both sides' production."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
from statistics import mean, median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from exchange import strategic_exchange

PRICE = ("deposited", "enemy_deposited", "military_cost", "enemy_military_cost")
OTHER = ("deposit_net_advantage", "land_combat_deaths", "workers", "army", "enemy_workers",
         "enemy_army", "lost_buildings", "epoch")
REQUIRED = {"seed", "seat", "policy", "result", "military_exchange", *PRICE, *OTHER}
CLOCKS = ("first_sample_ms", "last_sample_ms", "sample_ms", "roll_ms")


class Unpaired(ValueError):
    """A panel cannot supply comparable policy effects."""


def score(row):
    try:
        values = {k: int(row[k]) for k in (*PRICE, *OTHER)}
        trade = strategic_exchange(*(values[k] for k in PRICE))
        if int(row["military_exchange"]) != trade["military_exchange"]:
            raise Unpaired("raw mismatch")
    except Unpaired:
        raise
    except (ValueError, TypeError) as exc:
        raise Unpaired("invalid measurement") from exc
    if trade["relative_military_exchange"] is None:
        raise Unpaired("zero deposits")
    if row["result"] not in ("win", "loss", "cap"):
        raise Unpaired("unknown result")
    return dict(values, raw=trade["military_exchange"], relative=trade["relative_military_exchange"],
                gap_pp=trade["military_loss_gap_pp"], win=row["result"] == "win", loss=row["result"] == "loss")


def index(rows, minimum):
    try:
        keyed = {(int(r["seed"]), int(r["seat"]), int(r.get("offset", 0))): r for r in rows}
    except (ValueError, TypeError) as exc:
        raise Unpaired("invalid key") from exc
    if len({k[0] for k in keyed}) < minimum:
        raise Unpaired("few maps")
    if len(keyed) != len(rows):
        raise Unpaired("duplicate key")
    return keyed


def compare(reference, trial, minimum):
    first, second = (index(r, minimum) for r in (reference, trial))
    if first.keys() != second.keys():
        raise Unpaired("different games")
    seats = defaultdict(list)
    for key in sorted(first):
        a, b = first[key], second[key]
        if (not (a.get("last_sample_ms") or a.get("sample_ms"))
                or any(a.get(k) != b.get(k) for k in CLOCKS)):
            raise Unpaired("different clocks")
        x, y = score(a), score(b)
        seats[key[:2]].append({k: y[k] - x[k] for k in x})
    # Offsets are repeats of a seat. Swapping seats repeats the same
    # map. Average within each level before comparing maps.
    maps = defaultdict(list)
    for (seed, _), rows in seats.items():
        maps[seed].append({k: mean(r[k] for r in rows) for k in rows[0]})
    out = dict(maps=len(maps), games=len(first))
    for k in next(iter(seats.values()))[0]:
        diffs = [mean(r[k] for r in rows) for rows in maps.values()]
        out[k + "_mean"] = mean(diffs)
        out[k + "_median"] = median(diffs)
        if k in ("raw", "relative"):
            out[k + "_up"] = sum(d > 0 for d in diffs)
            out[k + "_down"] = sum(d < 0 for d in diffs)
            out[k + "_omit_best"] = (sum(diffs) - max(diffs)) / (len(diffs) - 1)
            out[k + "_omit_worst"] = (sum(diffs) - min(diffs)) / (len(diffs) - 1)
    return out


def panels(folder, minimum, counts):
    for path in sorted(folder.glob("*.csv")):
        groups = defaultdict(lambda: defaultdict(list))
        with path.open(newline="") as stream:
            reader = csv.DictReader(stream)
            if not REQUIRED <= set(reader.fieldnames or ()):
                continue
            for r in reader:
                groups[r.get("panel", ""), r.get("trial", "")][r["policy"]].append(r)
        for (panel, trial), arms in groups.items():
            if len({r["seed"] for rows in arms.values() for r in rows}) < minimum:
                continue
            # Keep file order and report both policy names. A table may
            # be comparing two pilots, with no arm named "control".
            base = next(iter(arms))
            for label, rows in list(arms.items())[1:]:
                try:
                    result = compare(arms[base], rows, minimum)
                except Unpaired as exc:
                    counts[str(exc)] += 1
                    continue
                counts["paired"] += 1
                yield dict(source=path.name, panel=panel, trial=trial, reference=base, candidate=label,
                           **{k: round(v, 4) if isinstance(v, float) else v for k, v in result.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--minimum-seeds", type=int, default=16)
    args = parser.parse_args()
    if args.minimum_seeds < 2:
        parser.error("need at least two maps")
    counts = Counter()
    rows = list(panels(args.folder, args.minimum_seeds, counts))
    print(dict(counts))
    if not rows:
        parser.error("no eligible pairs")
    for k in ("mean", "median"):
        negative = sum(r["raw_"+k] > 0 > r["relative_"+k] for r in rows)
        positive = sum(r["raw_"+k] < 0 < r["relative_"+k] for r in rows)
        print(k, "turned negative", negative, "turned positive", positive)
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
