"""Audit fishing losses and deliveries through a shared cutoff on completed Classic games."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import boat_responses
import copper_fishing as fishing
import copper_growth as growth
import copper_panel as panel
import copper_temple as temple


def measure(lines, seat, end):
    """Compare independent readings of paid orders, losses and food at the same clock."""
    totals = boat_responses.losses_from_start(lines, seat, end)
    other = fishing.fisheries.summary(lines, seat, end)
    if (other["boats_ordered"] != totals["boats_ordered"]
            or (other["fishing_food"] or 0) != totals["fishing_food"]
            or other["sunk_by_ship"] > totals["lost_boats"]):
        raise ValueError("inconsistent naval report")
    return totals | {k: other[k] for k in ("sunk_by_ship", "warships_ordered", "first_sunk_ms")}


def check(row, totals):
    if (int(row["paid"]) != totals["boats_ordered"] or int(row["lost_boats"]) != totals["lost_boats"]
            or totals["fishing_food"] < int(row["fish_60"] or 0)):
        raise ValueError("different fleet, deposit or loss total")
    return {k: row[k] for k in ("seed", "seat", "policy", "offset", "sample_ms")} | totals


def land_forces(lines, seat, end):
    """Use Classic's view of armed land units. The game sample also includes ships."""
    views = []
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.view " not in line:
            continue
        ms = int(line.split(" ", 2)[1])
        if ms > end:
            continue
        m = temple.SOLDIERS.search(line)
        if not m or (views and ms < views[-1][0]):
            raise ValueError("invalid or unordered view")
        data = panel.audit.LOG.kv(line)
        views.append((ms, int(data["epoch"]), int(data["cit"]), int(data["boats"]), *map(int, m.groups())))
    actions = growth.history(lines, seat, 0, end)
    for minute in range(60, end//60_000+1, 15):
        start, stop = (minute-15)*60_000, minute*60_000
        period = [v for v in views if start <= v[0] < stop]
        if not period:
            raise ValueError("missing land strength reports")
        ms, age, workers, boats, units, power, threat = period[-1]
        events = growth.counts([item for item in actions if item[0] >= start], stop-1)
        yield dict(minute=minute, view_ms=ms, age=age, citizens=workers, boats=boats,
                   soldiers=units, soldier_strength=power, threat=threat, views=len(period),
                   exposed=sum(1 for v in period if v[4] == 0 and v[6] > 0),
                   outmatched=sum(1 for v in period if v[5] < v[6]),
                   citizens_paid=events["citizen"], raiders=events["raiders"], push_units=events["push_units"],
                   fish=events["fish"], boats_lost=events["boats_lost"])


def report(root, rows, *, snapshots=None):
    seen = set()
    for r in rows:
        arm = r["policy"]
        seed, seat, offset, end = (int(r[k]) for k in ("seed", "seat", "offset", "sample_ms"))
        if arm not in ("home", "late", "passage") or (seed, offset, arm) in seen:
            raise ValueError("unexpected arm or duplicate trial")
        seen.add((seed, offset, arm))
        folder = root / f"rng{arm}{offset:02d}" / str(seed)
        lines = list(panel.audit.LOG.path_lines(folder/"game.log"))
        result = check(r, measure(lines, seat, end))
        if snapshots is not None:
            key = {k: r[k] for k in ("seed", "seat", "policy", "offset", "sample_ms")}
            snapshots.extend(key | v for v in land_forces(lines, seat, end))
        yield result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("table", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--land", type=Path, help="also trace soldiers and sorties every fifteen minutes")
    args = parser.parse_args()
    checks = [] if args.land else None
    panel.write(args.output, list(report(args.root, panel.stats.read([args.table]), snapshots=checks)))
    if args.land:
        panel.write(args.land, checks)
