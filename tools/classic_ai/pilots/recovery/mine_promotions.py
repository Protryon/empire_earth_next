"""Measure each town's returns after its first change of promotion site."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_dispatch as dispatch
import copper_standing as standing
import dark_mines

log = dark_mines.spending.game_log
worker = dark_mines.spending.worker_orders
MINUTE = 60_000


def choices(lines, seat):
    for line in lines:
        if " trial.mine " not in line:
            continue
        ev = worker.EVENT.match(line)
        if ev and ev[4] == "next.print" and int(ev[2]) == seat and ev[5].startswith("classic_lua trial.mine "):
            d = log.kv(ev[5])
            yield int(ev[1]), int(d["store"]), int(d["workers"])


def receipts(lines, seat, now):
    """A settlement can be routed twice in one update. Count a site once."""
    ids = set()
    for line in lines:
        if " next.cmd garrison " not in line:
            continue
        ev = worker.EVENT.match(line)
        if not ev or int(ev[1]) != now or int(ev[2]) != seat:
            continue
        d = log.kv(ev[5])
        if d["result"] == "ok" and int(d["n"]) > 0:
            ids.add(int(d["a"]))
    return ids


def destinations(base, trial, seat):
    if next(choices(base, seat), None):
        raise ValueError("control contains an experimental choice")
    first = next(choices(trial, seat), None)
    if not first:
        return None
    now, dest, assigned = first
    sites = [receipts(lines, seat, now) for lines in (base, trial)]
    original, changed = sites[0] - sites[1], sites[1] - sites[0]
    if changed != {dest} or len(original) != 1 or assigned < 1:
        raise ValueError("no unique change in accepted destinations at first choice")
    return now, original.pop(), dest, assigned


def deliveries(lines, seat, start, stop, site):
    """Count real stock credits separately from carried loads, including partial bonuses."""
    counts = Counter()
    for line in lines:
        if " - deposit " not in line:
            continue
        ev = worker.EVENT.match(line)
        if not ev or int(ev[2]) != seat or not start <= int(ev[1]) < stop:
            continue
        d = log.kv(ev[5].partition(" | ")[0])
        metal = worker.MINERALS.get(d["res"])
        if metal not in dark_mines.METALS:
            continue
        transfer = int(d["amount"])
        premium = transfer - int(d["carried"])
        scopes = ("all", metal, "site") if int(d["store"]) == site else ("all", metal)
        for scope in scopes:
            counts[scope+"_loads"] += 1
            counts[scope+"_bonus_loads"] += float(d["bonus"]) > 0
            counts[scope+"_credited"] += transfer
            counts[scope+"_premium"] += premium
    return {k+"_"+v: counts[k+"_"+v] for k in ("site", "all", *dark_mines.METALS)
            for v in ("loads", "bonus_loads", "credited", "premium")}


def collect(prefix, games, trial):
    for (seed, seat, offset), (control, pilot) in standing.pairs(games, "home", trial):
        if offset:
            raise ValueError("expected unperturbed pair")
        roots = [Path(f"{prefix}{seat}")/("rng"+policy+"00")/str(seed) for policy in ("home", trial)]
        logs = [list(log.path_lines(path/"game.log")) for path in roots]
        shift = destinations(*logs, seat)
        if shift is None:
            if any((roots[0]/p).read_bytes() != (roots[1]/p).read_bytes() for p in ("economy.csv", "ticks")):
                raise ValueError("unexplained game change")
            continue
        now, old, new, assigned = shift
        if int(pilot["order_ms"] or 0) != now:
            raise ValueError("first changed order was not on the promotion tick")
        end = min(int(r["end_ms"]) for r in (control, pilot))
        if now < 10*MINUTE or end <= now:
            raise ValueError("change outside scoring interval")
        for label, a, b in (("before", now-10*MINUTE, now), ("5m", now, now+5*MINUTE),
                            ("15m", now, now+15*MINUTE), ("30m", now, now+30*MINUTE)):
            stop = min(b, end)
            rows = []
            for lines, score, site in zip(logs, (control, pilot), (old, new), strict=True):
                amounts = dispatch.windows(lines, seat, a, stop)
                mine = deliveries(lines, seat, a, stop, site)
                if mine["all_credited"] != amounts["metal"]:
                    raise ValueError("metal deliveries do not reconcile")
                rows.append(dict(seed=seed, seat=seat, policy=score["policy"], site=site, trial_miners=assigned,
                                 choice_ms=now, period=label, full=int(stop == b), **mine, **amounts))
            if label == "before" and any(rows[0][k] != rows[1][k] for k in rows[0]
                                         if k not in ("policy", "site") and not k.startswith("site_")):
                raise ValueError("different economy before the first change")
            yield from rows


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("prefix", type=Path)
    cli.add_argument("games", type=Path)
    cli.add_argument("trial")
    args = cli.parse_args()
    with args.games.open() as f:
        rows = list(collect(args.prefix, csv.DictReader(f), args.trial))
    if not rows:
        cli.error("no changed orders")
    writer = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
