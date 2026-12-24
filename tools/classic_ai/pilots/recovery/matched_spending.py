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


def spending(lines, seat, end, *, pre_jobs=False, breakdown=False):
    """cp spend contains deltas. The last sample can trail the economic cutoff by one period."""
    clock, totals = [], Counter()

    def scan():
        for line in lines:
            if pre_jobs and "classic_lua labor.jobs " in line:
                event = worker_orders.EVENT.match(line)
                if event and int(event[2]) == seat and int(event[1]) <= end:
                    raise ValueError("job reports found in a pre-jobs script")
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
                        if breakdown:
                            totals.update({kind+"_"+r: a for r, a in zip(RESOURCES, amounts, strict=True)})
            yield line

    hires = labor.measure(scan(), seat, 0, end, check_jobs=not pre_jobs)
    if pre_jobs and not hires["targets"]:
        raise ValueError("missing pre-jobs workforce trace")
    if not clock or clock[0] > 2_000 or end - clock[-1] > 32_000 or any(
            not 0 < b - a <= 32_000 for a, b in zip(clock, clock[1:])):
        raise ValueError("expected a complete spending trace from the start of the game")
    summary = dict(until_ms=end, spending_ms=clock[-1], reports=len(clock),
                   orders=hires["orders"], low_food=hires["under_30"], cancels=hires["cancels"],
                   **{k: totals[k] for k in KINDS + RESOURCES}, total=sum(totals[k] for k in KINDS))
    if breakdown:
        for k in KINDS:
            for r in RESOURCES:
                summary[k+"_"+r] = totals[k+"_"+r]
    return clock, summary


def compare(a, b, prices, label, modules, audit_army=None, *, pre_jobs=None, audit_cutters=False, audit_forage=False,
            audit_garrisons=False, audit_handoff=False):
    rows = [r for r, _ in granary_pairs.compare(a, b, prices, label, modules,
                                               audit_army=audit_army, audit_cutters=audit_cutters,
                                               audit_forage=audit_forage, audit_garrisons=audit_garrisons,
                                               audit_handoff=audit_handoff)]
    clocks = []
    for folder, score, side in zip((a, b), rows, ("control", "trial"), strict=True):
        seat = score["seat"]
        times, payments = spending(game_log.path_lines(folder / "game.log"), seat, int(score["last_sample_ms"]),
                                   pre_jobs=side == pre_jobs)
        clocks.append(times)
        yield dict(seed=score["seed"], seat=seat, policy=score["policy"], **payments)
    if clocks[0] != clocks[1]:
        raise ValueError(f"spending periods differ between {a} and {b}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", required=True, type=Path, action="append", nargs=2, metavar=("OLD", "NEW"))
    parser.add_argument("--label", required=True)
    parser.add_argument("--module", required=True, action="append")
    audit = parser.add_mutually_exclusive_group()
    audit.add_argument("--audit-army", choices=("retire", "assembly", "both", "militia", "weapons"))
    audit.add_argument("--audit-cutters", action="store_true", help="use the same audit as granary_pairs.py")
    audit.add_argument("--audit-handoff", action="store_true", help="use the same audit as granary_pairs.py")
    audit.add_argument("--audit-forage", action="store_true", help="use the same audit as granary_pairs.py")
    audit.add_argument("--audit-garrisons", action="store_true", help="use the same audit as granary_pairs.py")
    parser.add_argument("--pre-jobs", choices=("control", "trial"),
                        help="compare one historical population-based AI with one jobs-based AI")
    args = parser.parse_args()
    prices = granary_pairs.bank.exchange.prices()
    rows = [r for a, b in args.pair for r in compare(a, b, prices, args.label, args.module, args.audit_army,
                                                     pre_jobs=args.pre_jobs, audit_cutters=args.audit_cutters,
                                                     audit_forage=args.audit_forage, audit_garrisons=args.audit_garrisons,
                                                     audit_handoff=args.audit_handoff)]
    if len({(r["seed"], r["seat"], r["policy"]) for r in rows}) != len(rows):
        parser.error("duplicate comparison")
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
