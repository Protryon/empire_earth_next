"""Audit fishing losses and deliveries through a shared cutoff on completed Classic games."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import boat_responses
import copper_fishing as fishing
import copper_panel as panel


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


def report(root, rows):
    seen = set()
    for r in rows:
        arm = r["policy"]
        seed, seat, offset, end = (int(r[k]) for k in ("seed", "seat", "offset", "sample_ms"))
        if arm not in ("home", "late", "passage") or (seed, offset, arm) in seen:
            raise ValueError("unexpected arm or duplicate trial")
        seen.add((seed, offset, arm))
        folder = root / f"rng{arm}{offset:02d}" / str(seed)
        lines = list(panel.audit.LOG.path_lines(folder/"game.log"))
        yield check(r, measure(lines, seat, end))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("table", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    panel.write(args.output, list(report(args.root, panel.stats.read([args.table]))))
