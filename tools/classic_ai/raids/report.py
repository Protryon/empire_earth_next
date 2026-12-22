"""Compare full-game raid scorecards, keeping the discovery seeds separate."""
import argparse
from collections import Counter
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from overnight import report
from raids import metrics


TOTALS = (
    "raids", "response_raids", "ended", "ended_no_damage", "raid_damage", "raid_worker_kills",
    "fled", "released_within_5s", "stopped_within_5s", "stopped_at_home_5s", "stopped_retreating_5s",
    "complete_flee_windows", "flee_tower_deaths", "flee_worker_kills", "low_progress_raids",
    "naval_tasks", "low_progress_naval_tasks",
    *metrics.HELM_FIELDS,
    "mine_warnings", "gold_tower_deaths", "tower_citizen", "lost_citizens", "land_tower_deaths",
    "worker_deaths", "boat_deaths", "enemy_worker_deaths", "enemy_boat_deaths",
    "naval_worker_kills", "naval_boat_kills",
    "land_deaths", "lost_buildings", "gold_income", "income", "military_exchange", "net_advantage",
    "counter_raids", "counter_first_orders", "counter_first_refused", "counter_attackers",
    "counter_hits", "counter_damage", "counter_cleared",
)


def summarize(rows, pilot):
    # Validate seat coverage, matched cutoffs, unique positions and policy names.
    report.summarize(rows)
    # Reports can predate the move observer or the later per-task flags.
    # Never fill missing measurements with zero or mix observer versions.
    complete = frozenset(metrics.HELM_FIELDS)
    coverage = {complete.intersection(row) for row in rows}
    supported = {frozenset(), complete, complete.difference(metrics.FLAG_FIELDS)}
    if len(coverage) != 1 or not coverage <= supported:
        raise ValueError("inconsistent fleet observer coverage")
    missing = complete.difference(coverage.pop())
    totals = [k for k in TOTALS if k not in missing]
    seeds = {r["seed"] for r in rows}
    if not pilot <= seeds:
        raise ValueError("pilot seeds missing from the scorecard")
    groups = [("all", seeds)]
    if pilot and pilot != seeds:
        groups[:0] = [("pilot", pilot), ("fresh", seeds - pilot)]
    for label, subset in groups:
        batch = [r for r in rows if r["seed"] in subset]
        changes = report.summarize(batch)
        # Two seats from one world share the same opening. Assess outlier
        # sensitivity by removing a whole seed, including both seats.
        by_seed = Counter()
        for control, trial in zip(batch[::2], batch[1::2]):
            by_seed[trial["seed"]] += trial["net_advantage"] - control["net_advantage"]
        changes["net_excluding_worst"] = sum(by_seed.values()) - min(by_seed.values())
        changes["median_seed_diff"] = median(by_seed.values())
        for i in (0, 1):
            side = batch[i::2]
            row = dict(sample=label, seeds=len(subset), policy=side[0]["policy"], positions=len(side))
            for outcome in ("win", "loss", "cap"):
                row[outcome] = sum(r["result"] == outcome for r in side)
            row["idle_pct"] = round(100 * sum(r["idle_samples"] for r in side)
                                    / max(1, sum(r["citizen_samples"] for r in side)), 3)
            row.update({key: sum(r[key] for r in side) for key in totals})
            for key in ("net_advantage_diff", "net_advantage_up", "net_advantage_down",
                        "median_seed_diff", "net_excluding_best", "net_excluding_worst"):
                row[key] = changes[key] if i else ""
            yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path)
    parser.add_argument("files", nargs="+", type=Path, help="paired scorecards from raids/metrics.py")
    parser.add_argument("--pilot", nargs="+", type=int, default=[])
    args = parser.parse_args()
    rows = [row for path in args.files for row in report.load(path)]
    summary = list(summarize(rows, set(args.pilot)))
    report.write(args.prefix.with_suffix(".csv"), summary)
    report.write(args.prefix.with_suffix(".positions.csv"), rows)


if __name__ == "__main__":
    main()
