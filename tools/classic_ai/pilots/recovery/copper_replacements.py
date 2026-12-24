"""Measure troops in the field while *both* branches are saving for the same age."""
import argparse
from collections import defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_after as after
import copper_forces as forces
import copper_pressure_results as results

WINDOW = 10
MINUTE = 60000
KEYS = ("seed", "seat", "offset")


def key(row):
    return tuple(int(row[k]) for k in KEYS)


def field(times, stamps, strength):
    """Estimate time below half of the same starting army, without bridging a gap."""
    seen = forces.observed(times, stamps)
    intervals = [(a, b) for a, b in zip(stamps, stamps[1:]) if 0 < b-a < 31000]
    covered = sum(b-a for a, b in intervals)
    low = sum((b-a)*sum(times[t]["field"]*2 < strength for t in (a, b)) for a, b in intervals)
    return dict(samples=len(stamps), covered_ms=covered, low_ms=low/2,
                field=seen["field"], field_minutes=seen["field_minutes"])


def boundary(first, windows, end):
    start = int(first["ms"])
    if (len(windows) != 2 or any(int(r["start_ms"]) != start or r["target"] != first["to"]
                                 for r in windows)):
        raise ValueError("not saving for the same age at the first replacement")
    times = [int(r["paid_ms"]) for r in windows if r["paid_ms"]]
    stop = min(start + WINDOW * MINUTE, end, *times)
    if stop <= start:
        raise ValueError("first order outside the matched window")
    return stop


def gaps(rows):
    """Count all late saving episodes, including the ones without a five-minute gap."""
    late = [r for r in rows if int(r["epoch"]) >= 4]
    long = [r for r in late if int(r["gap_ms"]) >= 5*MINUTE]
    halved = [r for r in long if int(r["gap_start_army"] or 0) >= 16 and r["gap_end_army"]
              and 2*int(r["gap_end_army"]) <= int(r["gap_start_army"])]
    return dict(requests=len(late), gaps=len(long), halved=len(halved),
                gap_ms=sum(int(r["gap_ms"]) for r in late))


def score(bank, parts, trial):
    pairs = results.pairs_from(list(results.read(parts, "games")), "home", trial)
    orders, saving = defaultdict(list), defaultdict(list)
    for r in results.read(parts, "events"):
        if r["policy"] != trial or key(r) not in pairs or r["label"] != "guard.rearm":
            raise ValueError("unknown replacement")
        orders[key(r)].append(r)
    for r in results.read(parts, "saving"):
        saving[key(r), r["policy"]].append(r)
    index = results.index(results.read(parts, "forces"))
    names = forces.pressure.priority.units()
    prices = after.battles.exchange.prices()
    ships = after.battles.classes(after.battles.exchange.TREE.with_name("dbobjects.csv"))
    for k, pair in sorted(pairs.items()):
        rows = [pair.base, pair.trial]
        paid = sorted(orders[k], key=lambda r:int(r["ms"]))
        if bool(paid) != bool(pair.trial.get("order_ms")):
            raise ValueError("inconsistent intervention")
        meta = [{c:r[c] for c in (*KEYS, "policy")} | dict(orders=len(paid) if i else 0)
                | gaps(saving[k, r["policy"]]) for i, r in enumerate(rows)]
        if not paid:
            yield from meta
            continue
        first = paid[0]
        strength, start, seat = int(first["start"]), int(first["ms"]), k[1]
        windows = [index[(*k, r["policy"], WINDOW)] for r in rows]
        stop = boundary(first, windows, min(int(r["end_ms"]) for r in rows))
        if start != int(pair.trial["order_ms"]) or strength < 16 or int(first["ready"])*2 >= strength:
            raise ValueError("invalid starting army")
        sources = [list(forces.audit.LOG.path_lines(forces.panel.folder_for(bank, r)/"game.log")) for r in rows]
        armies = [forces.views(lines, seat) for lines in sources]
        times = sorted(t for t in armies[0].keys() & armies[1].keys() if start <= t < stop)
        for i, r in enumerate(rows):
            data, = after.measure(bank, r, start, stop, [WINDOW], prices, ships, names)
            if data["ages_paid"]:
                raise ValueError("post-payment orders in window")
            out = meta[i] | dict(start_ms=start, stop_ms=stop, target=first["to"], initial=strength,
                                 wait_ms=windows[i]["wait_ms"], paid_ms=windows[i]["paid_ms"],
                                 before_payment=sum(int(d["ms"]) < stop for d in paid) if i else 0)
            out.update(field(armies[i], times, strength))
            out.update({c:data[c] for c in ("dead", "enemy_dead", "exchange", "lost_buildings",
                                              "enemy_lost_buildings", "trained_other", "trained_citizens")})
            out.update(forces.departures(sources[i], seat, start, stop))
            yield out


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("bank", type=Path)
    cli.add_argument("out", type=Path)
    cli.add_argument("trial")
    cli.add_argument("parts", type=Path, nargs="+")
    args = cli.parse_args()
    table = list(score(args.bank, args.parts, args.trial))
    forces.panel.write(args.out, table)
    print(len(table)//2, "pairs")
