"""Link a Copper reserve decision to the commands and balances that follow it."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import building_pressure
import game_log
import granary_pairs
import priority
import territory_rows
import worker_orders


def first(lines, seat, end):
    for line in lines:
        e = worker_orders.EVENT.match(line)
        if e and int(e[2]) == seat and e[4] == "next.print" and int(e[1]) <= end:
            if e[5].startswith(("classic_lua reserve.temple ", "classic_lua reserve.batch ")):
                return int(e[1]), game_log.kv(e[5])


def batch(lines, seat, decision, end, names):
    """Compare a common interval. Read stock from events, not unmodified list prices."""
    start, offer = decision
    stop = min(start + 30_000, end)
    accepted, immediate = Counter(), Counter()
    last = None
    for line in lines:
        e = worker_orders.EVENT.match(line)
        if not e or int(e[2]) != seat:
            continue
        ms = int(e[1])
        if ms > stop:
            break
        if ms < start:
            continue
        body = e[5]
        # At one timestamp there can be several other purchases before
        # the decision. Start with the same pre-order balance on both runs.
        if last is None:
            if ms != start or e[4] == "next.cmd":
                continue
            if not body.startswith(("classic_lua reserve.temple ", "classic_lua reserve.batch ")):
                continue
            if game_log.kv(body) != offer:
                continue
        d = game_log.kv(body)
        if all(k in d for k in ("f", "g", "i")):
            last = ms, d
        if e[4] == "next.cmd" and body.startswith("train ") and d["result"] == "ok":
            name, count = names[d["a"]], int(d["n"])
            accepted[name] += count
            if ms == start:
                immediate[name] += count
    if last is None:
        raise ValueError(f"no matching reserve observation at {start}")
    measured, stock = last

    def orders(values):
        return "/".join(f"{k}:{v}" for k, v in sorted(values.items()))

    return dict(decision_ms=start, requested=offer["class"], want=offer["want"],
                free=offer["free"], limit=offer["pay"], gold_crew=offer["gold"], iron_crew=offer["iron"],
                food=offer["f"], gold=offer["g"], iron=offer["i"], immediate=orders(immediate),
                through_ms=stop, orders=orders(accepted), units=sum(accepted.values()),
                temple=sum(accepted[k] for k in ("prophet", "priest", "emissary")),
                last_stock_ms=measured, last_food=stock["f"], last_gold=stock["g"], last_iron=stock["i"])


def verify(before, after, decision, names):
    """Identify the order the new rule held back, including partial batches."""
    when, offer = decision
    for old, new in zip_longest(before, after):
        if old == new:
            continue
        if old and old[0] == when and old[1].startswith("train ") and (not new or new[0] >= when):
            d = game_log.kv(old[1])
            if d["result"] == "ok" and names[d["a"]] == offer["class"]:
                return
        break
    raise ValueError(f"first changed command does not match the purchase at {when}")


def comparison(watch, change, names):
    cases = list(arrivals.matched(watch, change, observer=watch.parent.name, label=change.parent.name))
    case, _ = cases[0]
    seat, end = case["seat"], case["end_ms"]
    for player in (seat, 3 - seat):
        granary_pairs.check_modules(*(territory_rows.modules(f, player) for _, f in cases),
                                    ["units.lua"] if player == seat else [])

    def lines(folder):
        return game_log.path_lines(folder / "game.log")

    tick, _ = granary_pairs.first_change(watch, change)
    a, b = (first(lines(f), seat, end) for _, f in cases)
    if a is None or b is None:
        raise ValueError(f"missing decision on {case['seed']}")
    # One per town and one per idle building can set different limits.
    if a[0] != b[0] or {**a[1], "pay": b[1]["pay"]} != b[1]:
        raise ValueError(f"different first opportunity on {case['seed']}")
    granary_pairs.check_change(a[0], tick, case["seed"])
    verify(*(building_pressure.commands(lines(f), seat) for _, f in cases), b, names)
    for (info, folder), marker in zip(cases, (a, b), strict=True):
        yield info | dict(trial=change.parent.name, changed_ms=tick) | batch(lines(folder), seat, marker, end, names)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", action="append", nargs=2, type=Path, required=True, metavar=("WATCH", "CHANGE"))
    args = parser.parse_args()
    names = priority.units()
    rows = [row for a, b in args.pair for row in comparison(a, b, names)]
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
