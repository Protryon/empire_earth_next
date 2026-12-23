"""Match replacement purchases to the next regular land report and the next age."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import copper_seats as stats


def key(row):
    return tuple(int(row[k]) for k in ("seed", "seat", "offset", "sample_ms")) + (row["policy"],)


def first_sample(start, left, right):
    """Use one quarter hour ending after the first paid order, with both views after it."""
    if set(left) != set(right):
        raise ValueError("different observation clocks")
    return next((m for m in sorted(left) if min(int(v[m]["view_ms"]) for v in (left, right)) > start), None)


def compare(rows, purchases, snapshots, original, change, offsets, *, mirrored=False):
    """Keep all matched rolls, recording where effects are censored or absent."""
    groups = stats.maps(rows, original, change, offsets, mirrored=mirrored)
    observations, paid = defaultdict(dict), defaultdict(list)
    accepted = {key(r) for r in rows if r["policy"] in (original, change)}
    for record in snapshots:
        k = key(record)
        if k[-1] not in (original, change):
            continue
        minute = int(record["minute"])
        if (k not in accepted or minute in observations[k] or minute % 15 or minute < 60
                or not (minute-15)*60000 <= int(record["view_ms"]) < minute*60000 <= k[3]):
            raise ValueError("invalid land report")
        observations[k][minute] = record
    for receipt in purchases:
        k = key(receipt)
        if k[-1] != change:
            continue
        if (k not in accepted or not 0 < int(receipt["ms"]) <= k[3]
                or (paid[k] and int(receipt["ms"]) <= int(paid[k][-1]["ms"]))):
            raise ValueError("invalid or unordered training orders")
        paid[k].append(receipt)
    for seats in groups:
        for pairs in seats:
            for a, b in pairs:
                if any(a[k] != b[k] for k in ("roll_ms", "draws")):
                    raise ValueError("different draw or opening")
                ai, bi = key(a), key(b)
                n, seat, off, end, _ = ai
                if set(observations[ai]) != set(range(60, end//60000+1, 15)):
                    raise ValueError("incomplete land reports")
                buys = paid[bi]
                at = int(b["order_ms"] or 0)
                if ((buys and at != int(buys[0]["ms"])) or (not buys and 0 < at <= end)):
                    raise ValueError("missing or unexpected purchase")
                minute = first_sample(at, observations[ai], observations[bi])
                if not buys:
                    minute = None
                next_age = None
                if buys:
                    next_age = {3:"dark", 4:"middle", 5:"renaissance"}[int(buys[0]["age"])]
                for row in (a, b):
                    k = key(row)
                    seen = observations[k]
                    first = seen.get(minute, {})
                    final = seen[max(seen)] if seen else {}
                    reached = row[next_age+"_ms"] if next_age else None
                    if reached and not at < int(reached) <= end:
                        raise ValueError("inconsistent age clock")
                    totals = {f: sum(int(r[f]) for r in seen.values()) for f in
                              ("views", "outmatched", "exposed", "citizens_paid", "raiders", "push_units")}
                    yield dict(seed=n, seat=seat, offset=off, policy=k[-1], sample_ms=end,
                               roll_ms=row["roll_ms"], draws=row["draws"], first_ms=at or None,
                               activated=int(bool(buys)), paid=len(paid[k]), next_age=next_age, reached_ms=reached,
                               waited_ms=(int(reached or end)-at if buys else None),
                               minute=minute, first_soldiers=first.get("soldiers"), first_power=first.get("soldier_strength"),
                               first_threat=first.get("threat"), last_soldiers=final.get("soldiers"),
                               last_power=final.get("soldier_strength"), **totals)


def read(path):
    with path.open() as f:
        return list(csv.DictReader(f))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("original")
    parser.add_argument("changes", nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0, 1, 5, 10])
    parser.add_argument("--mirrored", action="store_true")
    args = parser.parse_args()
    data = [read(args.folder / (name + ".csv")) for name in ("games", "payments", "land")]
    for change in args.changes:
        matched = list(compare(*data, args.original, change, args.offsets, mirrored=args.mirrored))
        panel.write(args.folder / (change + "_windows.csv"), matched)
