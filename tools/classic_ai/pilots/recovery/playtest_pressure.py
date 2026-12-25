"""Follow Classic's training, major losses and competing orders in a playtest or a trial.

The input is the ordinary game log. No deposits, full-map visibility, fixed
seat count or privileged access to opponents are needed. A training receipt
is an order. A casualty is charged to the group reporting it, even if its
task changed after departure. Do not sum overlapping group windows.
"""
import argparse
from bisect import bisect_left
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import training_receipt
import priority

game_log = priority.game_log
EVENT = priority.worker_orders.EVENT
CITIZENS = {"citizen", "female_citizen"}
CREW_ORDERS = {"gather", "repair", "move", "garrison", "stop", "attack", "build"}


def training_gaps(lines, seat, names):
    """One row per saving period, ending at a receipt, another request or the last event."""
    attempts, troops, hires, boats, views, refusals = [], [], [], [], [], []
    pending = None
    last = 0
    for line in lines:
        event = EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, msg = int(event[1]), event[4], event[5]
        # A defeated player can still log destroyed buildings at teardown.
        # Stop the final attempt at its last active decision or observation.
        if event[3] == "next":
            last = max(ms, last)
        if verb == "next.print" and msg.startswith("classic_lua epoch.advance "):
            if pending:
                pending.update(until_ms=ms, reason="retry")
            pending = dict(seat=seat, epoch=int(game_log.kv(msg)["to"]), start_ms=ms, price=None)
            attempts.append(pending)
        elif pending and verb == "next.print" and msg.startswith("classic_lua demand "):
            price = game_log.kv(msg)["t2"]
            if any(game_log.five(price)) and pending["price"] is None:
                pending.update(price=price)
        elif verb == "next.cmd" and msg.startswith("train "):
            d = game_log.kv(msg)
            name = names[d["a"]]
            if d["result"] != "ok":
                if name not in CITIZENS and "fishing_boat" not in name:
                    refusals.append(ms)
                continue
            into = hires if name in CITIZENS else (boats if "fishing_boat" in name else troops)
            into.extend([ms]*training_receipt.accepted(d["n"], d["b"]))
        elif pending and verb == "next.cmd" and msg.startswith("research "):
            d = game_log.kv(msg)
            if int(d["a"]) == pending["epoch"] and d["result"] == "ok":
                pending.update(until_ms=ms, reason="paid")
                pending = None
        elif verb == "next.view":
            d = game_log.kv(msg)
            views.append((ms, int(d["army"].split("/")[0]), int(d["cit"]), int(d["threat"])))
    if pending:
        pending.update(until_ms=max(last, pending["start_ms"])+1, reason="end")
    for a in attempts:
        start, stop = a["start_ms"], a["until_ms"]
        # Include the portions of order-free periods inside the saving window.
        # Also report the neighbouring orders themselves, which can be outside it.
        i, j = bisect_left(troops, start), bisect_left(troops, stop)
        gaps = [(max(start, troops[k-1] if k else start), min(stop, troops[k] if k < len(troops) else stop), k)
                for k in range(i, j+1)]
        left, right, k = max(gaps, key=lambda g: g[1]-g[0])
        samples = [(ms, army, cit, threat) for ms, army, cit, threat in views if left <= ms < right]
        yield a | dict(duration_ms=stop-start, other_trained=j-i, citizens=sum(start <= x < stop for x in hires),
                       boats=sum(start <= x < stop for x in boats), gap_start=left, gap_end=right,
                       gap_ms=right-left, previous_order=troops[k-1] if k else None,
                       following_order=troops[k] if k < len(troops) else None,
                       gap_hires=sum(left <= x < right for x in hires),
                       gap_refusals=sum(left <= x < right for x in refusals),
                       gap_samples=len(samples), gap_start_army=samples[0][1] if samples else None,
                       gap_min_army=min((v[1] for v in samples), default=None),
                       gap_end_army=samples[-1][1] if samples else None,
                       gap_citizens=samples[-1][2] if samples else None,
                       gap_threat=sum(v[3] > 0 for v in samples))


def construction_orders(lines, seat):
    """Same-step accepted orders to one builder. Multi-unit orders only expose the first ID."""
    current, losses, dead = {}, {}, {}
    overrides = []
    time = None
    for line in lines:
        event = EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, msg = int(event[1]), event[4], event[5]
        if verb in ("building.lost", "next.death"):
            d = game_log.kv(msg)
            if verb == "building.lost":
                losses[d["id"]] = dict(loss_ms=ms, building=d["unit"], built=int(d["built"]),
                                       x=int(d["x"]), y=int(d["y"]), hp=int(d["hp"]))
            elif d.get("unit") in CITIZENS and "id" in d:
                dead[d["id"]] = ms
        if verb != "next.cmd" or msg.split(" ", 1)[0] not in CREW_ORDERS:
            continue
        if time != ms:
            current.clear()
            time = ms
        d = game_log.kv(msg)
        if d["result"] != "ok" or int(d["n"]) != 1:
            continue
        worker = d["first"]
        job = msg.split(" ", 1)[0]
        target = d["b"] if job == "build" else d["a"]
        if worker in current:
            previous, site = current.pop(worker)
            if job not in ("build", "repair") or site != target:
                overrides.append(dict(seat=seat, ms=ms, worker=worker, previous=previous, site=site,
                                      next=job, other=target))
        if job in ("build", "repair"):
            current[worker] = (job, target)
    for row in overrides:
        end = dead.get(row["worker"])
        row["worker_ms"] = end-row["ms"] if end is not None and end >= row["ms"] else None
        yield row | {k: losses.get(row["site"], {}).get(k) for k in ("loss_ms", "building", "built", "x", "y", "hp")}


def aid(lines, seat):
    """Track the group from each aid order to its next aid order, disappearance or end of log."""
    orders, active, status, buildings = [], {}, {}, {}
    for line in lines:
        event = EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, msg = int(event[1]), event[4], event[5]
        if verb == "building.lost":
            d = game_log.kv(msg)
            buildings[int(d["id"])] = (ms, d["unit"], d["x"]+","+d["y"], int(d["built"]), int(d["hp"]))
        if verb != "next.print":
            continue
        if msg.startswith("group id=") or msg.startswith("group gone "):
            d = game_log.kv(msg)
            group, lost = int(d["id"]), int(d["lost"])
            gone = msg.startswith("group gone ")
            status[group] = (ms, lost, int(d.get("units", 0)))
            if group in active:
                row = active[group]
                if lost < row["prior_lost"]:
                    raise ValueError("nonmonotonic group losses")
                row.update(last_ms=ms, later_lost=lost-row["prior_lost"], remaining=status[group][2])
                if gone:
                    active.pop(group)["end"] = "gone"
            continue
        if not (msg.startswith("classic_lua army.aid ") or
                (msg.startswith("classic_lua army.task ") and " mission=3 aid " in msg)):
            continue
        d = game_log.kv(msg)
        group = int(d["id"])
        if group in active:
            active.pop(group)["end"] = "retasked"
        before = status.get(group)
        row = dict(seat=seat, ms=ms, group=group, units=int(d["units"]), town=int(d["town"]) if "town" in d else None,
                   at=d.get("at"), before_ms=before[0] if before else None, prior_lost=before[1] if before else 0,
                   last_ms=None, later_lost=None, remaining=None, end="log")
        active[group] = row
        orders.append(row)
    for row in orders:
        # An aid task at a coordinate can point to a cluster. A loss
        # at that tile is evidence to inspect, never proof of identity.
        sites = [(bid, *b) for bid, b in buildings.items()
                 if b[0] >= row["ms"] and (bid == row["town"] if row["town"] else b[2] == row["at"])]
        hit = sites[0] if len(sites) == 1 else (None,)*6
        yield row | dict(zip(("site", "site_loss_ms", "type", "xy", "built_at_loss", "hp"), hit, strict=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--show", choices=("orders", "aid", "saving"), default="saving")
    args = parser.parse_args()
    lines = game_log.path_lines(args.log)
    if args.show == "saving":
        rows = training_gaps(lines, args.player, priority.units())
    elif args.show == "orders":
        rows = construction_orders(lines, args.player)
    else:
        rows = aid(lines, args.player)
    writer = None
    for r in rows:
        if writer is None:
            writer = csv.DictWriter(sys.stdout, fieldnames=list(r), lineterminator="\n")
            writer.writeheader()
        writer.writerow(r)
