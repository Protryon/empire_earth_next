"""Summarize comparisons that change the opening, with repeated rolls or mirrored seats."""
import argparse
import csv
from pathlib import Path
from random import Random
from statistics import fmean, median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_stability as stats


def maps(rows, original, change, offsets, *, mirrored=False):
    """Require a balanced design. Keep both seats and all draws nested in a map."""
    design = {}
    if original == change or not offsets or offsets[0] or sorted(set(offsets)) != list(offsets):
        raise ValueError("expected distinct policies and increasing offsets from zero")
    for r in rows:
        arm = r["policy"]
        if arm not in (original, change):
            continue
        n, s, i = (int(r[k]) for k in ("seed", "seat", "offset"))
        pair = design.setdefault(n, {}).setdefault(s, {}).setdefault(i, {})
        if s not in (1, 2) or arm in pair:
            raise ValueError(f"unexpected seat or duplicate on {n} P{s} offset {i}")
        pair[arm] = r
    if len(design) < 2:
        raise ValueError("expected several independent maps")
    result = []
    for n, seats in sorted(design.items()):
        if len(seats) != 1 + mirrored:
            raise ValueError(f"unexpected seat count on {n}")
        groups = []
        for seat, records in sorted(seats.items()):
            if sorted(records) != list(offsets) or any(set(v) != {original, change} for v in records.values()):
                raise ValueError(f"missing pair or offset on {n} P{seat}")
            pairs = [(records[i][original], records[i][change]) for i in offsets]
            if len({int(r["sample_ms"]) for p in pairs for r in p}) != 1:
                raise ValueError(f"different sample times on {n} P{seat}")
            # A pre-Copper decision can change the time of the transition and
            # the random stream. Require the same opening within each arm.
            for arm in zip(*pairs, strict=True):
                if len({r["roll_ms"] for r in arm}) != 1:
                    raise ValueError(f"inconsistent opening on {n} P{seat}")
                prefix = []
                for i, r in zip(offsets, arm, strict=True):
                    draws = r["draws"].split("/") if r["draws"] else []
                    if len(draws) != (i if r["roll_ms"] else 0) or draws[:len(prefix)] != prefix:
                        raise ValueError(f"inconsistent draw sequence on {n} P{seat}")
                    prefix = draws
            groups.append(pairs)
        result.append(groups)
    return result


def value(row, key):
    if key in ("win", "loss", "cap", "draw"):
        result = row.get("final_result") or row["result"]
        if result not in ("win", "loss", "cap", "draw"):
            raise ValueError(f"unexpected result {result}")
        return int(result == key)
    if key in ("copper", "bronze", "dark", "middle", "renaissance"):
        return int(bool(row["got_"+key+"_ms"]))
    if key in ("metal", "enemy_metal"):
        prefix = key.removesuffix("metal")
        return int(row[prefix+"deposited_gold"]) + int(row[prefix+"deposited_iron"])
    if key == "dog_lost_45":
        return int(bool(row["died_ms"]) and int(row["died_ms"]) <= 2_700_000)
    return int(row[key])


def summarize(groups, key, trials=10_000):
    """Compare the worst roll per seat before averaging seats, then bootstrap whole maps."""
    means, floors, peaks, zero = [], [], [], []
    left, right, deltas = [], [], []
    reversals = opposite = 0
    for seats in groups:
        m, lo, hi, z = [], [], [], []
        for pairs in seats:
            x = [value(a, key) for a, _ in pairs]
            y = [value(b, key) for _, b in pairs]
            diff = [b-a for a, b in zip(x, y, strict=True)]
            left.extend(x)
            right.extend(y)
            deltas.extend(diff)
            m.append(fmean(diff))
            lo.append(min(y)-min(x))
            hi.append(max(y)-max(x))
            z.append(diff[0])
            reversals += min(diff) < 0 < max(diff)
        opposite += min(m) < 0 < max(m)
        means.append(fmean(m))
        floors.append(fmean(lo))
        peaks.append(fmean(hi))
        zero.append(fmean(z))
    rng = Random(1194)
    n = len(groups)
    draws = range(n)
    sampled = [[] for _ in range(3)]
    for _ in range(trials):
        indices = rng.choices(draws, k=n)
        for target, data in zip(sampled, (means, floors, peaks), strict=True):
            target.append(fmean(data[i] for i in indices))
    row = dict(metric=key, maps=n, seats_per_map=len(groups[0]), offsets=len(groups[0][0]),
               original_mean=fmean(left), change_mean=fmean(right), zero_mean=fmean(zero),
               median_map=median(means), positive_maps=sum(v > 0 for v in means),
               negative_maps=sum(v < 0 for v in means), positive_pairs=sum(v > 0 for v in deltas),
               negative_pairs=sum(v < 0 for v in deltas), opposite_seats=opposite, reversals=reversals)
    for name, values, sample in zip(("mean", "delta_min", "delta_max"), (means, floors, peaks), sampled, strict=True):
        row[name] = fmean(values)
        row[name+"_low"], row[name+"_high"] = stats.percentiles(sample)
        row[name+"_omit_low"], row[name+"_omit_high"] = stats.leave_one_out(values)
    return {k: round(v, 4) if isinstance(v, float) else v for k, v in row.items()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original")
    parser.add_argument("change")
    parser.add_argument("reports", type=Path, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0])
    parser.add_argument("--mirrored", action="store_true")
    parser.add_argument("--extra", nargs="+", default=[])
    args = parser.parse_args()
    games = maps(stats.read(args.reports), args.original, args.change, args.offsets, mirrored=args.mirrored)
    metrics = stats.METRICS + ["buildings", "enemy_buildings", "copper", "bronze", "win", "loss", "cap"]
    writer = None
    for metric in dict.fromkeys(metrics + args.extra):
        record = summarize(games, metric)
        if writer is None:
            writer = csv.DictWriter(sys.stdout, fieldnames=list(record), lineterminator="\n")
            writer.writeheader()
        writer.writerow(record)
