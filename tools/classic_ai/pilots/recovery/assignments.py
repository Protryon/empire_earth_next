"""Compare farm orders through the common cutoff of the supply duels."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from field_orders import assignment_report


def rows(root, results):
    for game in results:
        seed, policy = game["seed"], game["policy"]
        seat, end = int(game["seat"]), int(game["last_sample_ms"])
        if policy == "control":
            path = root / "bank" / seed / "control"
        elif seat == 1:
            path = root / "bank" / seed / "candidate"
        else:
            path = root / "reverse" / seed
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
    args = parser.parse_args()
    with (args.root / "results.csv").open(newline="") as stream:
        records = list(rows(args.root, csv.DictReader(stream)))
    if not records:
        parser.error("no games to compare")
    writer = csv.DictWriter(sys.stdout, fieldnames=records[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
