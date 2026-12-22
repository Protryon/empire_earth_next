"""Compare Classic purchases through the same spending reports and hiring through the same game sample."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import granary_pairs
import labor
import game_log
import hospital
import worker_orders

KINDS = ("citizens", "soldiers", "buildings", "techs", "epochs", "boats", "improve", "other")
RESOURCES = ("food", "wood", "stone", "gold", "iron")


def spending(lines, seat, end):
    """cp spend contains deltas. The last sample can trail the economic cutoff by one period."""
    clock, totals = [], Counter()

    def scan():
        for line in lines:
            if " cp spend " in line:
                event = worker_orders.EVENT.match(line)
                if event and int(event[2]) == seat and int(event[1]) <= end:
                    clock.append(int(event[1]))
                    fields = hospital.SPEND.findall(event[5].partition(" |")[0])
                    if tuple(k for k, _ in fields) != KINDS:
                        raise ValueError(f"invalid spending record at {clock[-1]}")
                    for kind, costs in fields:
                        amounts = game_log.five(costs)
                        totals[kind] += sum(amounts)
                        totals.update(dict(zip(RESOURCES, amounts, strict=True)))
            yield line

    hires = labor.measure(scan(), seat, 0, end, check_jobs=True)
    if not clock or clock[0] > 2_000 or end - clock[-1] > 32_000 or any(
            not 0 < b - a <= 32_000 for a, b in zip(clock, clock[1:])):
        raise ValueError("expected a complete spending trace from the start of the game")
    return clock, dict(until_ms=end, spending_ms=clock[-1], reports=len(clock),
                       orders=hires["orders"], low_food=hires["under_30"], cancels=hires["cancels"],
                       **{k: totals[k] for k in KINDS + RESOURCES}, total=sum(totals[k] for k in KINDS))


def compare(a, b, prices, label, modules, audit_army=None):
    rows = [r for r, _ in granary_pairs.compare(a, b, prices, label, modules, audit_army=audit_army)]
    clocks = []
    for folder, score in zip((a, b), rows, strict=True):
        seat = score["seat"]
        times, payments = spending(game_log.path_lines(folder / "game.log"), seat, int(score["last_sample_ms"]))
        clocks.append(times)
        yield dict(seed=score["seed"], seat=seat, policy=score["policy"], **payments)
    if clocks[0] != clocks[1]:
        raise ValueError(f"spending periods differ between {a} and {b}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", required=True, type=Path, action="append", nargs=2, metavar=("OLD", "NEW"))
    parser.add_argument("--label", required=True)
    parser.add_argument("--module", required=True, action="append")
    parser.add_argument("--audit-army", choices=("retire", "assembly", "both"))
    args = parser.parse_args()
    prices = granary_pairs.bank.exchange.prices()
    rows = [r for a, b in args.pair for r in compare(a, b, prices, args.label, args.module, args.audit_army)]
    if len({(r["seed"], r["seat"], r["policy"]) for r in rows}) != len(rows):
        parser.error("duplicate comparison")
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
