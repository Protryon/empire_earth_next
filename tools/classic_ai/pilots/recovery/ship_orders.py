"""Count Classic naval slots, demand samples and accepted ship training orders."""
import argparse
from collections import Counter, defaultdict
import csv
from functools import cache
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import granary_pairs
import priority
import worker_orders


@cache
def warships():
    # Category 4 is the armed surface fleet. Transports and fishing
    # boats are separate categories even if they have a weapon.
    tree = priority.exchange.TREE
    with tree.with_name("dbobjects.csv").open() as f:
        return {r["id"] for r in csv.DictReader(line for line in f if not line.startswith("#"))
                if r["mCategory"] == "4" and int(r["mAttack"]) > 0}


@cache
def catalog():
    return priority.units()


def measure(lines, seat, end):
    counts = Counter()
    orders, delays = {}, []
    demand = {}
    ships = defaultdict(Counter)
    trained = []
    for line in lines:
        if not any(key in line for key in ("classic_lua army.", "classic_lua demand", "next.cmd train ")):
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat:
            continue
        ms, verb, body = int(m[1]), m[4], m[5].partition(" | ")[0]
        if end is not None and ms > end:
            continue
        d = game_log.kv(body)
        if verb == "next.cmd" and body.startswith("train ") and d["result"] == "ok":
            cls = catalog()[d["a"]]
            if cls in warships():
                trained.append((ms, cls, int(d["n"])))
            continue
        if verb != "next.print":
            continue
        if body.startswith("classic_lua army.") and "slots" in d and "navy" in body.split():
            count = int(d["slots"])
            orders[d["id"]] = ms
            counts["groups"] += 1
            counts["slots"] += count
            if body.startswith("classic_lua army.counter "):
                counts["counter_slots"] += count
            if body.startswith("classic_lua army.attack "):
                counts["attack_slots"] += count
            counts["max_group"] = max(counts["max_group"], count)
        if body.startswith("classic_lua army.task ") and d["id"] in orders and "navy" in body.split():
            delays.append(ms - orders.pop(d["id"]))
            counts["on_task"] += int(d["units"])
        if body.startswith("classic_lua demand "):
            demand[ms] = game_log.five(d["t3"])
        if body.startswith("classic_lua demand.queue ") and d["kind"] == "units" and d["class"] in warships():
            count = int(d["n"])
            _, wood, _, _, iron = game_log.five(d["cost"])
            ships[ms].update(requests=count, wood=count * wood, iron=count * iron)

    row = {k: counts[k] for k in ("groups", "slots", "counter_slots", "attack_slots", "max_group")}
    row.update(first_tasks=len(delays), on_task=counts["on_task"], within_three=sum(d <= 180000 for d in delays),
               wait_ms=sum(delays))
    row.update(training=sum(n for _, _, n in trained), samples=len(demand),
               t3_wood=max((d[1] for d in demand.values()), default=None),
               t3_iron=max((d[4] for d in demand.values()), default=None))
    # Snapshots are a queue length. Never add them across samples.
    peak = max(ships, key=lambda ms: ships[ms]["requests"], default=None)
    if not ships.keys() <= demand.keys():
        raise ValueError("ship request snapshot without a matching demand sample")
    high = ships.get(peak, {})
    row.update(peak_ms=peak, requests=high.get("requests"), wood=high.get("wood"), iron=high.get("iron"),
               wood_at_peak=demand[peak][1] if peak is not None else None, iron_at_peak=demand[peak][4] if peak is not None else None,
               later_training=sum(n for ms, _, n in trained if ms > peak) if peak is not None else None)
    return row


def purchases(folder, seat, end):
    """One check per live, armed ship class request considered for payment."""
    reasons = "wood iron both other epoch university reserve room labor dock try".split()
    counts = Counter()
    first = eligible = None
    for line in game_log.path_lines(folder / "game.log"):
        if "classic_lua hull." not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or m[4] != "next.print":
            continue
        ms, body = int(m[1]), m[5].partition(" | ")[0]
        if end is not None and ms > end:
            continue
        d = game_log.kv(body)
        if d["class"] not in warships():
            continue
        if body.startswith("classic_lua hull.reject "):
            counts["rejected"] += 1
            continue
        if body.startswith("classic_lua hull.check "):
            if d["why"] not in reasons:
                raise ValueError(body)
            if first is None:
                first = ms
            if eligible is None and d["why"] == "try":
                eligible = ms
            counts["checks"] += 1
            counts[d["why"]] += 1
            counts["no_producer"] += int(d["ready"] == "0")
            counts["locked"] += int(d["legal"] == "0")
    row = dict(first_ms=first, eligible_ms=eligible, checks=counts["checks"])
    row.update({k: counts[k] for k in reasons + ["no_producer", "locked", "rejected"]})
    return row


def read(folder, seat, end):
    return measure(game_log.path_lines(folder / "game.log"), seat, end)


def records(args):
    if args.trial:
        yield from crew_losses.rows(args.trial, True, reader=purchases if args.checks else read)
    elif args.scores:
        for pair in granary_pairs.score_pairs(args.scores):
            for row, log in pair:
                seat = int(row["seat"])
                end = int(row["last_sample_ms"])
                yield dict(seed=row["seed"], seat=seat, policy=row["policy"], through_ms=end,
                           **measure(game_log.path_lines(log), seat, end))
    else:
        for seat, log in args.log:
            yield dict(log=Path(log).name, seat=seat, **measure(game_log.path_lines(Path(log)), int(seat), None))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    what = ap.add_mutually_exclusive_group(required=True)
    what.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    what.add_argument("--scores", nargs=3, action="append", type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    what.add_argument("--log", nargs=2, action="append", metavar=("SEAT", "LOG"))
    ap.add_argument("--checks", action="store_true", help="read dockwatch attempts from --trial logs")
    args = ap.parse_args()
    if args.checks and not args.trial:
        ap.error("--checks needs --trial")
    rows = list(records(args))
    if not rows:
        ap.error("no games")
    output = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    output.writeheader()
    output.writerows(rows)
