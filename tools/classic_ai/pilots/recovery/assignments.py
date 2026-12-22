"""Compare farm orders or inspect a traced seat at the common duel cutoff."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from field_orders import assignment_report
import supply
import worker_orders


def decisions(log, seat, end):
    events = list(supply.records(supply.game_log.path_lines(log), seat, stop=end))
    plants = sum(event == "granary" and int(values["planted"]) > 0 for _, event, values in events)
    rings = list(supply.granaries(events))
    blocked = [g for g in rings if not g["open"]]

    def through():
        for line in supply.game_log.path_lines(log):
            match = worker_orders.EVENT.match(line)
            if match and int(match[1]) <= end:
                yield line

    receipts = worker_orders.order_summary(through(), seat, include_transfers=True)
    orders = receipts["mine_fallbacks"]
    if any(not r["stopped"] for r in orders):
        raise ValueError(f"fallback gathering without an accepted stop in {log}")
    # The economy keeps one worker above each target before rebalancing.
    surplus = [r for r in orders if r["wood"] > r["wantwood"] + 1]
    stock = {"gold": "g", "iron": "i"}
    stressed = [r for r in surplus if r["w"] >= 300 and r["f"] < 150 and r[stock[r["kind"]]] < 200]
    return dict(plantings=plants, isolated=len(rings), blocked=len(blocked),
                enemy_only=sum(g["enemy"] == g["planted"] for g in blocked), fallback=len(orders),
                surplus=len(surplus), tail_build=sum(r["tail"] == "build" for r in surplus), stressed=len(stressed))


def rows(root, results, traced=None):
    for game in results:
        seed, policy = game["seed"], game["policy"]
        seat, end = int(game["seat"]), int(game["last_sample_ms"])
        if policy == "control":
            path = root / "bank" / seed / "control"
        elif seat == 1:
            path = root / "bank" / seed / "candidate"
        else:
            path = root / "reverse" / seed
        if traced:
            if policy == traced:
                yield dict(seed=seed, seat=seat, policy=policy, through_ms=end,
                           **decisions(path / "game.log", seat, end))
            continue
        report = assignment_report(path / "game.log", seat, classic_targets=True, through_ms=end)
        switches = report["switches"]
        reasons = report["after_gather"]
        yield dict(seed=seed, seat=seat, policy=policy, through_ms=end, known_fields=report["known_fields"],
                   inferred_fields=report["inferred_fields"], queue_orders=report["queue_orders"],
                   repeats=sum(n - 1 for n in report["repeated_orders"].values()), gathers=report["gathers"],
                   stops=reasons.get("stop", 0), militia=reasons.get("militia", 0), danger=reasons.get("danger_zone", 0),
                   switches=len(switches), workers=len({s["worker"] for s in switches}),
                   quick=sum(19500 <= s["elapsed_ms"] <= 21500 for s in switches))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="supply_field output with results.csv, bank/ and reverse/")
    parser.add_argument("--decisions", metavar="POLICY",
                        help="inspect a policy with supply.fields and crew.fallback instrumentation")
    args = parser.parse_args()
    with (args.root / "results.csv").open(newline="") as stream:
        records = list(rows(args.root, csv.DictReader(stream), args.decisions))
    if not records:
        parser.error("no games to compare")
    writer = csv.DictWriter(sys.stdout, fieldnames=records[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
