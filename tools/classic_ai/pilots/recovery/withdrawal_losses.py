"""Count losses after a withdrawal order, distinguishing first hit from death."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import copper
import extension_rows
import game_log
import worker_orders


COUNTS = ("deaths", "moving_when_hit", "moving_at_death", "moving_without_soldier",
          "ordered", "militia", "ordered_moving_when_hit", "ordered_moving_at_death",
          "within_5s", "over_15s", "later_order", "sent_16", "near_destination",
          "near_town", "near_tower", "no_soldier", "neither", "cavalry")


def summarize(report):
    """Measure exposure among known casualties. This has no count of survivors."""
    cases = report.get("casualties", [])
    if len(cases) != report["combat_deaths"]:
        raise ValueError("missing worker identity or commands")
    counts = Counter(deaths=len(cases))
    for row in cases:
        if row["contact_ms"] is None:
            raise ValueError("missing first hit")
        moving = row["now"] == "move"
        counts["moving_when_hit"] += row["doing"] == "move"
        counts["moving_at_death"] += moving
        counts["moving_without_soldier"] += moving and row["own"] == 0
        order = row["before_contact"] or {}
        if not order.get("withdrawal"):
            continue
        delta = row["contact_ms"] - order["ms"]
        if order["action"] != "move" or delta < 0 or row["contact_ms"] > row["ms"]:
            raise ValueError("inconsistent withdrawal")
        counts["ordered"] += 1
        counts["militia"] += order["withdrawal"] == "militia"
        counts["ordered_moving_when_hit"] += row["doing"] == "move"
        counts["ordered_moving_at_death"] += moving
        counts["within_5s"] += delta <= 5000
        counts["over_15s"] += delta > 15000
        counts["later_order"] += row["before_death"]["ms"] > order["ms"]
        counts["sent_16"] += order["n"] >= 16
        dist = (row["x"] - order["a"]) ** 2 + (row["y"] - order["b"]) ** 2
        counts["near_destination"] += dist <= 64
        # The simulator records integer distances to town and nearest
        # armed tower, and the count of soldiers within ten tiles.
        tower = 0 <= row["tower"] <= 8
        counts["near_town"] += 0 <= row["d"] <= 14
        counts["near_tower"] += tower
        counts["no_soldier"] += row["own"] == 0
        counts["neither"] += not tower and row["own"] == 0
        counts["cavalry"] += ":cav" in (row["killer"] or "")
    return {k: counts[k] for k in COUNTS}


def read(directories):
    seen = set()
    for folder in directories:
        cfg = json.loads((folder / "config.json").read_text())
        seed, = cfg["seeds"]
        label = folder.parent.name
        result = copper.read_result(folder)
        if result["setup"]["seed"] != seed or (seed, label) in seen:
            raise ValueError(f"mismatched or duplicate game in {folder}")
        seen.add((seed, label))
        extension_rows.checked_ticks(folder, result, cfg["seconds"])
        for seat in (1, 2):
            lines = game_log.path_lines(folder / "game.log")
            report = worker_orders.order_summary(lines, seat, per_death=True, include_evacuations=True)
            yield dict(seed=seed, policy=label, seat=seat, end_ms=result["game_ms"], **summarize(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("duels", nargs="+", type=Path, help="complete local_duel.py folders")
    args = parser.parse_args()
    rows = list(read(args.duels))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
