"""Compare income and list-price unit losses on both sides of matched Copper replays."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hospital
import hospital_trial

TREE = Path(__file__).resolve().parents[2] / "data/db/dbtechtree.csv"
DEATH = re.compile(r"(?:cp unit|next next)\.death unit=(\S+)")


def prices(tree=TREE, *, components=range(2, 7)):
    """Return list prices in the selected resource columns (2 is food)."""
    components = tuple(components)
    costs = {}
    with tree.open() as stream:
        for row in csv.DictReader(line for line in stream if not line.startswith("#")):
            name = row["mUnitClass"]
            if row["mMakesUnit"] != "1" or name in ("", "-1", "0"):
                continue
            price = sum(int(row[f"mCost{i}"]) for i in components)
            if costs.setdefault(name, price) != price:
                costs[name] = None
    # Citizen death events collapse variants into two labels.
    for label, names in (("citizen", ["citizen", "female_citizen"]),
                         ("boat", [k for k in costs if "fishing_boat" in k])):
        values = {costs[k] for k in names}
        if len(values) != 1 or None in values:
            raise ValueError(f"ambiguous worker price for {label}")
        costs[label] = values.pop()
    return costs


def charge(side, name, costs):
    """Charge one traced loss at the tech tree's listed replacement price."""
    if name == "pathpoint":
        return
    if not costs.get(name):
        raise ValueError(f"missing or ambiguous replacement cost for {name}")
    # Accept both full class names from orders and the condensed
    # labels used by the worker death trace.
    if name in ("citizen", "female_citizen", "boat") or "fishing_boat" in name:
        kind = "worker"
    elif name in ("priest", "prophet", "emissary"):
        kind = "support"
    else:
        kind = "military"
    side[kind] += costs[name]


def inspect(lines, end, costs):
    sides = {2: Counter(), 3: Counter()}
    for line in lines:
        event = hospital.EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        side = sides[int(event[2])]
        msg = event[3]
        if income := hospital.INCOME.match(msg):
            side["income"] += sum(map(int, income[1].split("/")))
            side["samples"] += 1
        elif death := DEATH.match(msg):
            charge(side, death[1], costs)
    for side in sides.values():
        if not side["samples"]:
            raise ValueError("missing income samples")
        side["loss"] = side["worker"] + side["military"] + side["support"]
        side["net"] = side["income"] - side["loss"]
    return sides


def balance(own, enemy):
    return dict(military_exchange=enemy["military"] - own["military"],
                net_advantage=own["net"] - enemy["net"])


def strategic_exchange(deposited, enemy_deposited, military_cost, enemy_military_cost):
    """Price the losses against both economies over exactly the same interval.

    Weight each side's losses by the opponent's share of total production.
    Multiplying by two recovers raw exchange at equal income. Equivalently,
    scale the difference in burdens by the harmonic mean of the incomes.
    A silent economy has no defensible loss rate. Keep the absolute costs.
    """
    if min(deposited, enemy_deposited, military_cost, enemy_military_cost) < 0:
        raise ValueError("negative production or replacement cost")
    own = 100 * military_cost / deposited if deposited else None
    other = 100 * enemy_military_cost / enemy_deposited if enemy_deposited else None
    raw = enemy_military_cost - military_cost
    lead = deposited - enemy_deposited
    relative = gap = None
    if deposited and enemy_deposited:
        relative = 2 * (deposited * enemy_military_cost - enemy_deposited * military_cost) / (
            deposited + enemy_deposited)
        gap = other - own
    return dict(relative_military_exchange=relative, military_exchange=raw,
                military_loss_pct=own, enemy_military_loss_pct=other, military_loss_gap_pp=gap,
                deposit_lead=lead, after_military_lead=lead + raw)


def matched(folders):
    control, *trials = map(hospital_trial.load, folders)
    positions = {(seed, p) for seed, seat in control for p in (2, 3) if seat is None}
    if not positions or any(set(t) != positions for t in trials):
        raise ValueError("each trial must cover both seats of every verified seed")
    for seed, seat in sorted(positions):
        games = [control[seed, None], *(t[seed, seat] for t in trials)]
        yield seed, seat, games, hospital_trial.horizon(games)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verified", type=Path)
    parser.add_argument("trials", nargs="+", type=Path)
    parser.add_argument("--tree", type=Path, default=TREE)
    args = parser.parse_args()
    costs = prices(args.tree)
    folders = [args.verified, *args.trials]
    totals = [(Counter(), Counter()) for _ in folders]
    by_seed = [Counter() for _ in folders]
    for seed, seat, _, end in matched(folders):
        for i, folder in enumerate(folders):
            name = f"{seed}-p{seat}" if i else str(seed)
            with (folder / name / "trace").open(errors="replace") as lines:
                sides = inspect(lines, end, costs)
            own, enemy = sides[seat], sides[5 - seat]
            totals[i][0].update(own)
            totals[i][1].update(enemy)
            score = balance(own, enemy)
            by_seed[i][seed] += score["net_advantage"]
            print(f"{seed}-p{seat}", folder, json.dumps(dict(own=own, enemy=enemy, **score)))
    for folder, (own, enemy), seeds in zip(folders, totals, by_seed):
        changes = [value - by_seed[0][seed] for seed, value in seeds.items()]
        summary = dict(own=own, enemy=enemy, **balance(own, enemy),
                       change_vs_control=sum(changes),
                       better=sum(x > 0 for x in changes), worse=sum(x < 0 for x in changes),
                       tied=changes.count(0))
        print("total", folder, json.dumps(summary))


if __name__ == "__main__":
    main()
