"""Report paired Classic roll sensitivity, treating each fresh map as one observation."""
import argparse
import csv
from math import sqrt
from pathlib import Path
from random import Random
from statistics import fmean, median, pvariance
import sys


METRICS = """
deposit_net_advantage net_advantage value_advantage deposited deposited_gold deposited_iron
enemy_deposited military_exchange land_combat_deaths enemy_land_combat_deaths lost_army
enemy_lost_army lost_buildings workers enemy_workers army enemy_army strength enemy_strength
epoch enemy_epoch hospital_starts hospital_well
""".split()


def blocks(rows, original, change):
    """Reject partial designs, mismatched seats or horizons, and duplicate records."""
    grouped = {}
    for row in rows:
        arm = row["policy"]
        if arm not in (original, change):
            continue
        seed, offset = int(row["seed"]), int(row["offset"])
        arms = grouped.setdefault(seed, {}).setdefault(offset, {})
        if arm in arms:
            raise ValueError(f"duplicate {arm} on {seed} with {offset} extra draws")
        arms[arm] = row
    if original == change or len(grouped) < 2:
        raise ValueError("expected two different policies across multiple maps")
    result = []
    offsets = sorted(next(iter(grouped.values())))
    if len(offsets) < 2 or offsets[0] != 0:
        raise ValueError("expected offset zero and at least one reroll")
    for seed, by_offset in sorted(grouped.items()):
        if sorted(by_offset) != offsets or any(set(g) != {original, change} for g in by_offset.values()):
            raise ValueError(f"missing pair or offset on {seed}")
        pairs = [(by_offset[i][original], by_offset[i][change]) for i in offsets]
        for key in ("sample_ms", "seat", "roll_ms"):
            if len({row[key] for pair in pairs for row in pair}) != 1:
                raise ValueError(f"mismatched {key} on {seed}")
        if any(a["draws"] != b["draws"] for a, b in pairs):
            raise ValueError(f"different draws on {seed}")
        result.append(pairs)
    return result


def percentiles(values):
    values = sorted(values)
    return tuple(values[round(q * (len(values)-1))] for q in (.025, .975))


def leave_one_out(values):
    """The range of estimated effects if one map had been left out."""
    return ((sum(values)-max(values))/(len(values)-1), (sum(values)-min(values))/(len(values)-1))


def budget_sd(groups, offsets, budget=16):
    """Draw maps with replacement and distinct paired offsets within each draw of a map."""
    width = len(groups[0])
    if (not 0 < offsets <= width or budget <= 0 or budget % offsets
            or any(len(group) != width for group in groups)):
        raise ValueError("expected a balanced design with a whole number of maps")
    maps = budget // offsets
    between = pvariance(list(map(fmean, groups)))
    # Population variance uses divisor width. A subset uses the corresponding
    # finite population correction. Including all offsets leaves only map variation.
    within = 0 if width == offsets else fmean(map(pvariance, groups)) * (width-offsets) / (offsets*(width-1))
    return sqrt((between + within) / maps)


def summarize(pairs, key, trials=10_000):
    """Measure sampling variation within these maps separately from variation across maps."""
    n, width = len(pairs), len(pairs[0])
    x = [[int(a[key]) for a, _ in group] for group in pairs]
    y = [[int(b[key]) for _, b in group] for group in pairs]
    deltas = [[b-a for a, b in zip(left, right, strict=True)] for left, right in zip(x, y, strict=True)]
    means = [fmean(group) for group in deltas]
    pooled = [v for group in deltas for v in group]
    # Compare two minima, even when a different offset is weakest after
    # the change. Maxima give the analogous check for casualties and costs.
    floors = [min(b)-min(a) for a, b in zip(x, y)]
    peaks = [max(b)-max(a) for a, b in zip(x, y)]
    omit_low, omit_high = leave_one_out(means)
    floor_low, floor_high = leave_one_out(floors)
    # Entire maps move together in the bootstrap. Rerolls are fixed repeated
    # measurements of a map, never independent new draws of the terrain.
    rng = Random(1194)
    low, high = percentiles(fmean(rng.choices(means, k=n)) for _ in range(trials))
    # Conditional on these fixed maps and offsets, what if we used one paired
    # offset per map? Randomize each map independently, with equal weights.
    scatter = [fmean(rng.choice(group) for group in deltas) for _ in range(trials)]
    single_low, single_high = percentiles(scatter)
    # Exact variance over observed offsets. Compare pairing to choosing
    # control and trial independently within each map.
    paired = fmean(map(pvariance, deltas))
    separate = fmean(map(pvariance, x)) + fmean(map(pvariance, y))
    row = dict(
        metric=key, seeds=n, offsets=width, zero_mean=fmean(g[0] for g in deltas),
        mean=fmean(means), median_map=median(means), positive_maps=sum(v > 0 for v in means),
        negative_maps=sum(v < 0 for v in means), positive_pairs=sum(v > 0 for v in pooled),
        negative_pairs=sum(v < 0 for v in pooled), sign_flips=sum(min(g) < 0 < max(g) for g in deltas),
        bootstrap_low=low, bootstrap_high=high, single_low=single_low, single_high=single_high,
        single_sd=sqrt(paired/n), unpaired_sd=sqrt(separate/n),
        original_mean=fmean(map(fmean, x)), change_mean=fmean(map(fmean, y)),
        original_min=fmean(map(min, x)), change_min=fmean(map(min, y)), delta_min=fmean(floors),
        original_max=fmean(map(max, x)), change_max=fmean(map(max, y)), delta_max=fmean(peaks),
        omit_low=omit_low, omit_high=omit_high, omit_min_low=floor_low, omit_min_high=floor_high,
    )
    for count in (1, 2, 4):
        if count <= width:
            row[f"sd_{16//count}x{count}"] = budget_sd(deltas, count)
    return {k: round(v, 3) if isinstance(v, float) else v for k, v in row.items()}


def read(paths):
    for path in paths:
        with path.open(newline="") as stream:
            yield from csv.DictReader(stream)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original")
    parser.add_argument("change")
    parser.add_argument("scores", type=Path, nargs="+")
    args = parser.parse_args()
    games = blocks(read(args.scores), args.original, args.change)
    records = [summarize(games, key) for key in METRICS]
    writer = csv.DictWriter(sys.stdout, fieldnames=list(records[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
