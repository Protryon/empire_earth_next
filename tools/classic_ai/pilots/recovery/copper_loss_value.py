"""How much can the food component of a well-fed citizen loss change a paired result?"""
import argparse
from collections import defaultdict
import csv
from functools import cache
from pathlib import Path
from statistics import mean, median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_food_losses as food
import copper_panel as panel

KEY = ("seed", "seat", "offset", "sample_ms")
SIDES = ("own", "enemy")
SUPPLY = ("rich", "rich_cash", "later_rich", "rich_2", "rich_4", "rich_4plots", "rich_16plots")


@cache
def list_prices():
    return panel.audit.bank.exchange.prices()


def assess(lines, row, player, cutoff, prefix):
    """Use actual prices for the food test. Reconcile the old replacement charge at list price."""
    cost = food.purchases.citizen_price(lines, player, cutoff)
    lost = [v[0] for v in food.victims.deaths(lines, player, cutoff)]
    samples, paid = food.ledger(lines, player, cutoff)
    if samples[-1]["ms"] != cutoff or samples[-1]["workers"] != int(row[prefix+"workers"]):
        raise ValueError("wrong cutoff or worker count")
    if prefix+"land_combat_deaths" in row and len(lost) != int(row[prefix+"land_combat_deaths"]):
        raise ValueError("inconsistent death count")
    land = int(row[prefix+"lost_land"])
    cost_all = int(row[prefix+"worker_cost"])
    if land < len(lost) or cost_all < land*list_prices()["citizen"]:
        raise ValueError("insufficient replacement charges")
    if prefix+"lost_boats" in row:
        boats = int(row[prefix+"lost_boats"])
        if cost_all != land*list_prices()["citizen"] + boats*list_prices()["boat"]:
            raise ValueError("inconsistent charge for all workers")
    stats, _ = food.measure(samples, cost, lost, paid, {k:row[k] for k in (*KEY, "policy")})
    return stats, None, samples, lost


def observe(source, path, original, *, annotate=None):
    groups = defaultdict(dict)
    with path.open() as f:
        for r in csv.DictReader(f):
            if original:
                if int(r["first_sample_ms"]) >= 1000:
                    raise ValueError("requires a full game")
                r.update(offset="0", sample_ms=r["last_sample_ms"])
                tag = original if r["policy"] == "control" else r["policy"]
            else:
                tag = f"rng{r['policy']}{int(r['offset']):02d}"
            key = tuple(int(r[k]) for k in KEY)
            if r["policy"] in groups[key]:
                raise ValueError(f"duplicate {key}")
            seed, seat, offset, end = key
            if seat not in (1, 2):
                raise ValueError("expected a two-player comparison")
            log = source/tag/str(seed)/"game.log"
            groups[key][r["policy"]] = r, log
    policies = {p for arms in groups.values() for p in arms}
    if len(policies) < 2:
        raise ValueError("expected a comparison")
    for key, games in sorted(groups.items()):
        if set(games) != policies:
            raise ValueError(f"unmatched cutoff or incomplete comparison at {key}")
        data = {}
        for arm, (r, log) in games.items():
            seed, seat, offset, end = key
            lines = list(food.LOG.path_lines(log))
            try:
                data[arm] = dict(row=r, own=assess(lines, r, seat, end, ""),
                                 enemy=assess(lines, r, 3-seat, end, "enemy_"))
                if annotate is not None:
                    data[arm]["events"] = annotate(lines, r, seat, end)
            except ValueError as error:
                raise ValueError(f"{log}: {error}") from error
        yield key, data


def contrast(label, key, games, base, other):
    a, b = games[base], games[other]
    row = dict(study=label, **dict(zip(KEY, key, strict=True)), base=base, policy=other)
    for k in food.SCORE:
        row[k] = int(b["row"][k])-int(a["row"][k])
    row["list_price"] = list_prices()["citizen"]
    for side in SIDES:
        first, second = a[side], b[side]
        joint = food.paired(first, second)
        row[side+"_price"] = first[0]["price"]
        row[side+"_both"] = joint["trial_both"]-joint["base_both"]
        for k in ("deaths", *SUPPLY):
            row[side+"_"+k] = second[0][k]-first[0][k]
    return row


def corrected(r):
    """Apply equal valuation to both players, retaining every other replacement charge."""
    original = r["deposit_net_advantage"]
    price = r["list_price"]
    result = {"normal": original}
    for k in (*SUPPLY, "both"):
        result[k] = original + price*(r["own_"+k]-r["enemy_"+k])
    result["half"] = original + (result["rich"]-original)/2
    return result


def summarize(pairs):
    maps = defaultdict(lambda: defaultdict(list))
    seen = set()
    offsets = defaultdict(set)
    for r in pairs:
        key = tuple(r[k] for k in KEY[:3])
        if key in seen:
            raise ValueError(f"duplicate paired match {key}")
        seen.add(key)
        offsets[key[:2]].add(key[2])
        for k, value in corrected(r).items():
            maps[k][r["seed"]].append(value)
    if (len({frozenset(v) for v in offsets.values()}) != 1
            or len({len(v) for v in maps["normal"].values()}) != 1):
        raise ValueError("unbalanced seats or extra draws")
    for method, seeds in maps.items():
        values = [mean(v) for v in seeds.values()]
        gain = mean(values)
        without = [(sum(values)-x)/(len(values)-1) for x in values] if len(values)>1 else []
        flips = sum(mean(v) * mean(maps["normal"][s]) < 0 for s, v in seeds.items())
        yield dict(method=method, maps=len(seeds), pairs=len(pairs),
                   own_extra=sum(r["own_rich"] for r in pairs), enemy_extra=sum(r["enemy_rich"] for r in pairs),
                   mean=round(gain, 4), median_map=round(median(values), 4),
                   above=sum(v > 0 for v in values), below=sum(v < 0 for v in values), map_flips=flips,
                   low=round(min(without), 4) if without else None, high=round(max(without), 4) if without else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--study", action="append", nargs=5, required=True,
                        metavar=("NAME", "ROOT", "GAMES", "BASE", "ORIGINAL"))
    args = parser.parse_args()
    labels = set()
    pairs, report = [], []
    for label, root, games, base, original in args.study:
        if label in labels:
            raise ValueError(f"duplicate study {label}")
        labels.add(label)
        by_arm = defaultdict(list)
        for key, group in observe(Path(root), Path(games), None if original == "-" else original):
            if base not in group:
                raise ValueError(f"missing reference {base} in {label}")
            for arm in sorted(group):
                if arm != base:
                    by_arm[arm].append(contrast(label, key, group, base, arm))
        for arm, trials in by_arm.items():
            pairs.extend(trials)
            report.extend(dict(study=label, base=base, policy=arm) | r for r in summarize(trials))
        print(label, len(pairs), flush=True)
    args.out.mkdir(parents=True, exist_ok=True)
    panel.write(args.out/"pairs.csv", pairs)
    panel.write(args.out/"prices.csv", report)


if __name__ == "__main__":
    main()
