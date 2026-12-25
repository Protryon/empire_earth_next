"""Follow the first wood order changed by a ship after verifying the duel or the checkpoint pair."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import metal_crews as crews

log = crews.game_log
RESOURCES = ("food", "wood", "stone", "gold", "iron")


def first(events):
    for ms, verb, body in events:
        if verb == "next.print" and body.startswith("classic_lua cutters.coast "):
            d = log.kv(body)
            tree, destination, ship = (int(d[k]) for k in ("tree", "dest", "ship"))
            if tree <= 0 or destination < 0 or destination == tree or ship <= 0 or int(d["until_ms"]) <= ms:
                raise ValueError("invalid coast warning")
            return dict(start_ms=ms, tree=tree, worker=int(d["worker"]), dest=destination, ship=ship)
    raise ValueError("no coastal intervention")


def check_orders(reference, trial, case):
    """A diagnostic alone does not prove that Classic changed a job."""
    start, worker, tree = (case[k] for k in ("start_ms", "worker", "tree"))
    before, after = [], []
    for events, accepted in ((reference, before), (trial, after)):
        for t, verb, body in events:
            if t > start:
                break
            if verb == "next.cmd":
                fields = log.kv(body)
                if fields["result"] == "ok":
                    accepted.append((t, body))
    if not any(t == start and verb == "next.print" and body.startswith("classic_lua cutters.offer ")
               and [int(log.kv(body)[k]) for k in ("worker", "tree", "dest")] == [worker, tree, 0]
               for t, verb, body in reference):
        raise ValueError("the original worker did not run out of nearby trees")
    prefix = 0
    for a, b in zip(before, after):
        if a != b:
            break
        prefix += 1
    for cmds, target in ((before, tree), (after, case["dest"])):
        if not target:
            if any(t == start and body.startswith("gather ") and log.kv(body)["a"] == str(tree)
                   and log.kv(body)["first"] == str(worker) for t, body in cmds[prefix:]):
                raise ValueError("supposedly paused worker sent back to the coast")
            continue
        if prefix == len(cmds):
            raise ValueError("missing accepted order")
        t, body = cmds[prefix]
        fields = log.kv(body)
        if (t != start or not body.startswith("gather ") or fields["n"] != "1"
                or int(fields["first"]) != worker or int(fields["a"]) != target):
            raise ValueError("the first changed command was not the expected wood order")


def costs(events, seat, case, stop):
    start, worker, tree = (case[k] for k in ("start_ms", "worker", "tree"))
    deposits = Counter()
    naval = cutting = removed = orders = receipts = 0
    workers, cut, dead = set(), set(), set()
    for t, verb, body in events:
        if not start <= t <= stop:
            continue
        if verb == "next.cmd" and body.startswith("gather "):
            data = log.kv(body)
            if data["result"] == "ok" and int(data["a"]) == tree:
                if data["n"] != "1":
                    raise ValueError("cannot attribute a group order to one worker")
                orders += 1
                workers.add(int(data["first"]))
        elif verb == "deposit":
            data = log.kv(body)
            res, amount = int(data["res"]), int(data["amount"])
            if not 2 <= res <= 6 or amount <= 0:
                raise ValueError("invalid delivery")
            deposits[RESOURCES[res-2]] += amount
            if int(data["unit"]) == worker:
                receipts += amount
        elif verb == "next.death" and body.startswith("unit=citizen "):
            data = log.kv(body)
            if log.off_map_citizen(body):
                removed += 1
                continue
            if not data["killer"].startswith(f"{3-seat}:"):
                continue
            citizen = int(data["id"])
            if citizen in dead:
                raise ValueError("duplicate citizen death")
            dead.add(citizen)
            ship = data["killer"].endswith(":n")
            naval += ship
            if data.get("doing") == "wood":
                cutting += 1
                if ship:
                    cut.add(citizen)
    return dict(stop_ms=stop, orders_to_tree=orders, distinct_workers=len(workers),
                worker_died=int(worker in dead), worker_delivered=receipts, deaths=len(dead),
                naval=naval, cutting_at_hit=cutting, naval_cutting_at_hit=len(cut), off_map=removed,
                delivered=sum(deposits.values()), **{name: deposits[name] for name in RESOURCES})


def compare(paths, seat, end):
    logs = [list(crews.events(log.path_lines(p), seat, end)) for p in paths]
    case = first(logs[1])
    check_orders(*logs, case)
    for name, stop in (("minute", case["start_ms"]+60_000), ("five", case["start_ms"]+300_000), ("end", end)):
        if stop <= end:
            for role, events in zip(("control", "trial"), logs, strict=True):
                yield dict(seat=seat, policy=role, window=name, **case, **costs(events, seat, case, stop))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path, help="verified control game.log")
    parser.add_argument("trial", type=Path, help="candidate game.log")
    parser.add_argument("--seat", type=int, choices=(1, 2), required=True)
    parser.add_argument("--end-ms", type=int, required=True, help="shared observation cutoff")
    args = parser.parse_args()
    rows = list(compare((args.reference, args.trial), args.seat, args.end_ms))
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0])
    writer.writeheader()
    writer.writerows(rows)
