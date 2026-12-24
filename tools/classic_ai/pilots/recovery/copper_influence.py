"""Report typical gains and how much a matched strategy comparison depends on one pair or map."""
import argparse
from collections import Counter, defaultdict
import csv
from dataclasses import dataclass
from fractions import Fraction
from pathlib import Path
from statistics import median

# Freeze the set of published trials at 09fffe0cfc. Order subsets after
# their full panels, verify every shared outcome, then count each pair once.
SCREENS = {
    "maps": "base ward",
    "riders": "ward horse",
    "screen": "home nearby support spend call half hold",
    "panel_games": "home third call hold",
    "metals_games": "home third quarry",
    "crews_games": "home cluster",
    "guards_fresh_games": "home garrison",
    "retreat_fresh_games": "home remember",
    "offerings_games": "home offerings",
    "launch_90": "home passage",
    "launch_180": "home late",
    "substitute_games": "home landguard standin",
    "training_games": "home recruit measured",
    "narrow_games": "home eight pressure",
    "cover_games": "home shade breaker",
    "cover_next_games": "home shade",
    "mining_full_games": "home ore",
    "mining_games": "home ore",
}
METRICS = ("deposit_net_advantage", "land_combat_deaths", "deposited", "deposited_iron",
           "deposited_gold", "military_exchange", "workers", "army", "strength", "lost_buildings",
           "enemy_land_combat_deaths", "enemy_army", "enemy_workers")
SMALLER = {"land_combat_deaths", "lost_buildings", "enemy_army", "enemy_workers",
           "enemy_metal", "loss", "completed_non_barriers", "completed_farm", "military_to_tower",
           "dog_lost_45"}


@dataclass(frozen=True)
class Pair:
    base: dict
    trial: dict
    acted: bool | None


def intervention(screen, a, b):
    # Both old files measured order divergence from offset zero in the
    # same arm. A different favorite can be observed directly on riders.
    if screen == "maps":
        return None
    if screen == "riders":
        if not b.get("used") or not b.get("rolled"):
            raise ValueError("missing observed land preference")
        return b["used"] != b["rolled"]
    if a.get("order_ms"):
        raise ValueError("expected order differences relative to this control")
    return bool(b.get("order_ms")) and int(b["order_ms"]) < int(b["sample_ms"])


def read_pairs(rows, original, change, screen=""):
    """Reject duplicate or missing runs and comparisons at unequal clocks."""
    pairs = defaultdict(dict)
    for row in rows:
        if row["policy"] in (original, change):
            key = tuple(int(row[k]) for k in ("seed", "seat", "offset"))
            if row["policy"] in pairs[key]:
                raise ValueError(f"duplicate game at {key}")
            pairs[key][row["policy"]] = row
    design = defaultdict(set)
    for seed, seat, offset in pairs:
        design[seed, seat].add(offset)
    if (not design or len({tuple(sorted(v)) for v in design.values()}) != 1
            or len(set(Counter(seed for seed, _ in design).values())) != 1):
        raise ValueError("unbalanced map, seat or offset design")
    for key, players in pairs.items():
        if len(players) != 2:
            raise ValueError(f"incomplete pair at {key}")
        a, b = players[original], players[change]
        if key[1] not in (1, 2) or key[2] < 0:
            raise ValueError(f"bad seat or offset at {key}")
        if a["sample_ms"] != b["sample_ms"]:
            raise ValueError(f"unmatched cutoff at {key}")
        if screen in ("launch_90", "launch_180"):
            # This intervention changes the Stone opening before the Copper offset.
            for g in (a, b):
                count = len(g["draws"].split("/")) if g["draws"] else 0
                if not b["order_ms"] or int(b["order_ms"]) >= int(g["roll_ms"]) or count != key[2]:
                    raise ValueError(f"bad opening intervention at {key}")
        elif any(a[k] != b[k] for k in ("roll_ms", "draws")):
            raise ValueError(f"unmatched roll at {key}")
        yield key, Pair(a, b, intervention(screen, a, b))


def archive(root):
    all_pairs = defaultdict(dict)
    records = []
    for name, names in SCREENS.items():
        path = root/("classic_roll_"+name+".csv")
        with path.open() as f:
            rows = list(csv.DictReader(f))
        original, *trials = names.split()
        if {r["policy"] for r in rows} != set(names.split()):
            raise ValueError(f"unexpected controls on {path}")
        seeds = {r["seed"] for r in rows}
        offsets = {r["offset"] for r in rows}
        if (len(seeds) < 8 or len(offsets) < 2 or "0" not in offsets or
                len(rows) != len(seeds)*len(offsets)*(1+len(trials))):
            raise ValueError(f"incomplete historical design on {path}")
        for trial in trials:
            repeated = 0
            for key, item in read_pairs(rows, original, trial, name):
                if key in all_pairs[trial]:
                    earlier = all_pairs[trial][key]
                    for old, new in ((earlier.base, item.base), (earlier.trial, item.trial)):
                        # A wider draw panel can end its common clock earlier.
                        fixed = ("end_ms", "result", "draws", "roll_ms", "order_ms")
                        if int(old["sample_ms"]) > int(new["sample_ms"]):
                            raise ValueError("expected the larger panel first")
                        shared = METRICS if old["sample_ms"] == new["sample_ms"] else ()
                        if any(old[k] != new[k] for k in fixed + shared):
                            raise ValueError(f"inconsistent overlap at {name} {key}")
                    repeated += 1
                else:
                    all_pairs[trial][key] = item
            records.append(dict(source=path.name, baseline=original, trial=trial, maps=len(seeds),
                                offsets="/".join(sorted(offsets, key=int)), pairs=len(seeds)*len(offsets),
                                already_in_larger_panel=repeated))
    return all_pairs, records


def avg(values):
    return Fraction(sum(values), len(values))


def direction(estimate, lo, hi):
    if not estimate:
        return "zero"
    sign = lo if estimate > 0 else hi
    if sign == 0:
        return "tie"
    return "flip" if sign*estimate < 0 else "same"


def number(x):
    return round(float(x), 4) if x is not None else None


def totals(name, pairs, metric):
    """Weight maps equally, both seats equally within a map and offsets equally within a seat."""
    by_seat = defaultdict(dict)
    changed = []
    which = set()
    for (seed, seat, off), pair in pairs.items():
        a, b = int(pair.base[metric]), int(pair.trial[metric])
        by_seat[seed, seat][off] = b-a
        if pair.acted is True:
            which.add(seed)
            changed.append(b-a)
    maps = defaultdict(list)
    weakest = defaultdict(list)
    ordinary = defaultdict(list)
    direction_fn = max if metric in SMALLER else min
    for (seed, seat), ds in by_seat.items():
        if 0 not in ds or len(ds) < 2:
            raise ValueError("need an ordinary draw and at least one reroll in each seat")
        maps[seed].append(avg(ds.values()))
        ordinary[seed].append(ds[0])
        games = [pairs[seed, seat, i] for i in ds]
        weakest[seed].append(direction_fn(int(p.trial[metric]) for p in games)
                             - direction_fn(int(p.base[metric]) for p in games))
    n = len(maps)
    if n < 2:
        raise ValueError("at least two maps required")
    means = {k: avg(v) for k, v in maps.items()}
    estimate = avg(means.values())
    drop_map = {k: (estimate*n-x)/(n-1) for k, x in means.items()}
    drop_pair = {}
    neutral = {}
    values = []
    for (seed, seat), ds in by_seat.items():
        total = sum(ds.values())
        for off, value in ds.items():
            # Removing one observation changes its own seat's average.
            # Reweight the remaining offsets without changing the weight of that map.
            diff = Fraction(total-value, len(ds)-1) - Fraction(total, len(ds))
            label = f"{seed}/p{seat}/+{off}"
            drop_pair[label] = estimate + diff/(n*len(maps[seed]))
            neutral[label] = estimate - Fraction(value, n*len(maps[seed])*len(ds))
            values.append(value)
    missing = any(p.acted is None for p in pairs.values())
    ordered = sorted(means.values())
    trim = len(ordered)//10
    stats = dict(trial=name, metric=metric, maps=n, pairs=len(pairs),
                 acted_maps=None if missing else len(which), acted_pairs=None if missing else len(changed),
                 mean=number(estimate), median_map=number(median(ordered)), median_pair=number(median(values)),
                 median_acted=number(median(changed)) if changed and not missing else None,
                 mean_acted=number(avg(changed)) if changed and not missing else None,
                 trimmed=number(avg(ordered[trim:n-trim])),
                 ordinary=number(avg([avg(v) for v in ordinary.values()])),
                 weakest=number(avg([avg(v) for v in weakest.values()])),
                 positive_maps=sum(x > 0 for x in ordered), negative_maps=sum(x < 0 for x in ordered),
                 positive_pairs=sum(x > 0 for x in values), negative_pairs=sum(x < 0 for x in values))
    for unit, result in (("pair", drop_pair), ("map", drop_map), ("neutral", neutral)):
        lo, hi = min(result.values()), max(result.values())
        stats[unit+"_test"] = direction(estimate, lo, hi)
        for suffix, value in (("_low", lo), ("_high", hi)):
            stats[unit+suffix] = number(value)
            stats[unit+suffix+"_without"] = next(k for k, x in result.items() if x == value)
    return stats


def write(path, rows):
    rows = list(rows)
    with path.open("w") as f:
        out = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
        out.writeheader()
        out.writerows(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    inputs = parser.add_mutually_exclusive_group(required=True)
    inputs.add_argument("--archive", type=Path, help="results directory containing the frozen 18 tables")
    inputs.add_argument("--games", type=Path, help="one regular or mirrored matched game table")
    parser.add_argument("--base", default="home")
    parser.add_argument("--trial", action="append")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    if args.archive:
        groups, sources = archive(args.archive)
        write(args.output/"screens.csv", sources)
    else:
        if not args.trial:
            parser.error("--games needs at least one --trial")
        with args.games.open() as stream:
            data = list(csv.DictReader(stream))
        groups = {k: dict(read_pairs(data, args.base, k)) for k in args.trial}
    write(args.output/"influence.csv", (totals(k, pairs, metric) for k, pairs in sorted(groups.items())
                                        for metric in METRICS))
