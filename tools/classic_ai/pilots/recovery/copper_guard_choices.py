"""Examine the ordinary choices available before a severe citizen loss in either Copper guard policy."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as casualties
import copper_depletion as production
import copper_panel as panel

UNITS = {"home": ("frontline", ()), "garrison": ("watchguard", ("units.lua",))}
OPTIONS = production.money.force_supply
VIEW = re.compile(r"EE-AI (\d+) p(\d+) next next.view epoch=(\d+) .*? army=(\d+)/(\d+) threat=(\d+) ")


def strength(lines, seat, before):
    for line in reversed(lines):
        m = VIEW.match(line)
        if m and int(m[2]) == seat and int(m[1]) < before:
            return dict(zip(("ms", "era", "soldiers", "strength", "threat"),
                            (int(m[i]) for i in (1, 3, 4, 5, 6)), strict=True))
    raise ValueError("missing military report before the peak")


def stock(names):
    return "/".join(map(str, names))


def observe(row, units):
    requests = [c for c in units if c["requests"]]
    under = row["threat"] > row["strength"]
    # A budget quote alone can be stale if this same step already spent part of the stock.
    cash = [c for c in units if c["production"] and c["free"] and c["cash"]
            and all(u <= v for u, v in zip(c["cost"], row["actual"], strict=True))]
    actual = [c for c in cash if c["budget"]]
    waiting = any(c["requests"] for c in actual)
    held = [c for c in cash if c["requests"] and not c["budget"]]
    reserve = [c for c in held if row["share"] == 1000 and any(
        pay and have-pay < goal for pay, have, goal in zip(c["cost"], row["actual"], row["goal"], strict=True))]
    short = under and row["size"] < 4
    alternate = bool(requests and not waiting and actual)
    return dict(ms=row["ms"], epoch=row["epoch"], size=row["size"], strength=row["strength"],
                threat=row["threat"], danger=int(under), land=row["land"], waiting=row["waiting"],
                other=row["other"], later=row["later"], actual=stock(row["actual"]), income=stock(row["rate"]),
                heads=row["heads"], share=row["share"], requests=sum(c["requests"] for c in units),
                types=",".join(c["name"]+":"+str(c["requests"]) for c in requests),
                available=",".join(c["name"] for c in actual), allowed=int(waiting),
                held=",".join(c["name"] for c in held), reserved=stock(row["goal"]),
                budget_hold=int(short and bool(held) and not waiting),
                full_reserve=int(short and bool(reserve) and not waiting),
                budget_phalanx=int(short and not waiting and any(c["name"] == "inf04_phalanx" for c in reserve)),
                blocked=int(alternate), opportunity=int(alternate and short),
                parallel=int(alternate and short and row["land"] == 1),
                phalanx=int(any(c["name"] == "inf04_phalanx" for c in actual)))


def mines(lines, seat, start, stop):
    events = production.orders.supply.records(lines, seat, start, stop-1)
    for ms, event, d in events:
        if event == "supply.mines" and d["kind"] == "gold" and int(d["omitted"]) == 0:
            sites = list(production.orders.supply.mines([(ms, event, d)]))
            yield dict(ms=ms, workers=int(d["assigned"]), known=len(sites),
                       safe=sum(x["status"] not in production.DANGER for x in sites),
                       staffed=sum(x["workers"] > 0 for x in sites))


def describe(root, tests, record, seen):
    seed, seat, draw = (int(record[k]) for k in ("seed", "seat", "offset"))
    arm = record["policy"]
    probe, modules = UNITS[arm]
    base = panel.audit.load(root, seed, arm, modules, draw, seen)
    game = panel.audit.load(tests, seed, probe, ("army.lua", "units.lua"), draw, seen)
    panel.audit.check_replay(base, game.path, observation=(*production.money.SUPPLY, "forces.jobs"))
    if seat != game.seat:
        raise ValueError("wrong seat")
    info = dict(seed=seed, seat=seat, offset=draw, policy=arm)
    lines = list(panel.audit.LOG.path_lines(game.path/"game.log"))
    end = int(record["end_ms"])
    cutoff = int(record["start_ms"])+600_000
    peak = casualties.count([v for v in casualties.deaths(lines, seat, end) if v[0] >= cutoff])
    for name in ("peak_ms", "peak_dead", "peak_killer", "peak_kills"):
        if str(peak[name]) != record["later_"+name]:
            raise ValueError("different loss window")
    stop = peak["peak_ms"]
    start = stop-600_000
    actor = strength(lines, seat, stop)
    opponent = strength(lines, 3-seat, stop)
    samples = production.fronts(OPTIONS.options(lines, seat, stop-1), production.jobs(lines, seat, stop-1))
    choices = [observe(row, available) for row, available in samples if row["ms"] >= start]
    ore = list(mines(lines, seat, start, stop))
    if not choices or not ore:
        raise ValueError("missing purchase checks or gold surveys")
    total = info | peak | actor | {"enemy_"+k: v for k, v in opponent.items()}
    total.update(checks=len(choices), reports=len(ore), no_gold=sum(not x["workers"] for x in ore),
                 no_safe=sum(not x["safe"] for x in ore), last_workers=ore[-1]["workers"],
                 last_gold_ms=ore[-1]["ms"], last_stock=choices[-1]["actual"])
    for name in ("danger", "blocked", "opportunity", "parallel", "phalanx", "budget_hold", "full_reserve",
                 "budget_phalanx"):
        total[name] = sum(x[name] for x in choices)
    total["one_phalanx"] = sum(x["parallel"] and x["phalanx"] for x in choices)
    return total, [info | x for x in choices], [info | x for x in ore]


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("probe", type=Path)
    p.add_argument("out", type=Path)
    args = p.parse_args()
    seen, summary, units, gold = {}, [], [], []
    for record in panel.stats.read([args.out/"losses.csv"]):
        total, batch, sites = describe(args.root, args.probe, record, seen)
        summary.append(total)
        units.extend(batch)
        gold.extend(sites)
    panel.write(args.out/"danger.csv", summary)
    panel.write(args.out/"choices.csv", units)
    panel.write(args.out/"gold.csv", gold)
