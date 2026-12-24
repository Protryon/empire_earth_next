"""Compare citizen recruitment, losses and productive time to the same cutoff."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_spending as spending

panel = spending.panel
audit = panel.audit


def labor(samples):
    """Use the two ends of each interval just as local_duel does for all gatherers."""
    metrics = ("workers", "working", "boats", "idle", "gather_gold", "gather_iron")
    if any(not 0 < b["ms"]-a["ms"] < 31000 for a, b in zip(samples, samples[1:])):
        raise ValueError("missing or repeated sample")
    return {k+"_minutes": round(sum((a[k]+b[k])*(b["ms"]-a["ms"])
                                     for a, b in zip(samples, samples[1:]))/120000, 3)
            for k in metrics}


def measure(bank, row, names):
    log = panel.folder_for(bank, row)/"game.log"
    seat, stop = int(row["seat"]), int(row["sample_ms"])
    series = audit.bank.duel.read(log)[2][seat]
    samples = [sample for sample in series.values() if sample["ms"] <= stop]
    if (not samples or samples[-1]["ms"] != stop or samples[-1]["workers"] != int(row["workers"])
            or samples[-1]["lost_citizens"] < int(row["lost_land"])):
        raise ValueError(f"wrong sample for {log}")
    times = labor(samples)
    if times["working_minutes"] != samples[-1]["gatherer_minutes"]:
        raise ValueError("gatherer clock mismatch")
    # Do not assign an order after this seat's sample to the earlier interval.
    def lines():
        for line in audit.LOG.path_lines(log):
            if line.startswith(f"EE-GAME {stop} p{seat} sample "):
                break
            yield line
        else:
            raise ValueError("missing end of order stream")
    hires = spending.training(lines(), seat, 0, stop+1, names)
    current = samples[-1]
    # The difference includes conversions, cancellation, orders still training
    # and losses at the free opening spawn. Report this apart from paid orders.
    removed = int(row["lost_land"])
    workers = int(row["workers"])
    combat = int(row["land_combat_deaths"])
    other = removed-combat
    return dict(seed=row["seed"], seat=seat, offset=row["offset"], policy=row["policy"],
                sample_ms=stop, hired=hires["hired"], removed=removed, combat=combat, other=other,
                workers=workers, boats=current["boats"], unexplained=workers+removed-hires["hired"],
                deposits=row["deposited"], **times)


def collect(bank, path):
    names = spending.budget_orders.priority.units()
    with path.open() as f:
        for row in csv.DictReader(f):
            yield measure(bank, row, names)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("games", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    panel.write(args.output, list(collect(args.bank, args.games)))
