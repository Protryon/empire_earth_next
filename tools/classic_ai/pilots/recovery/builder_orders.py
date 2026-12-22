"""Audit single-worker construction receipts and their next order in the same millisecond."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import building_pressure
import game_log
import granary_pairs
import worker_orders


def orders(lines, seat, end=None):
    """Follow foundation IDs to a delivery, destruction, or the end of observation.

    A new order can supersede a construction goal. The receipt alone
    cannot prove how long it took the first worker to start building.
    """
    buildings, _ = building_pressure.production_ids()
    starts, workers, losses, deletions = {}, {}, {}, set()
    latest = None
    for line in lines:
        if not any(key in line for key in (" next.cmd ", " building.lost ", " deposit ",
                                           " settlement.order ", " settlement.builder ")):
            continue
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, name, body = int(event[1]), event[4], event[5].partition(" | ")[0]
        if end is not None and ms > end:
            continue
        d = game_log.kv(body)
        if name == "building.lost":
            losses[d["id"]] = ms, d
        elif name == "deposit" and d["store"] in starts and int(d["amount"]) > 0:
            start = starts[d["store"]]
            if start["first_payment_ms"] is None:
                start["first_payment_ms"] = ms - start["ms"]
            if ms - start["ms"] <= 120_000:
                start["paid_in_120s"] += int(d["amount"])
        elif name == "next.print" and body.startswith("classic_lua settlement.order "):
            if not latest or latest["ms"] != ms or latest["resource"]:
                raise ValueError(f"no matching Settlement build at {ms}")
            latest.update(resource=d["resource"], tile=d["x"] + "," + d["y"], patch=d["patch"])
        elif name == "next.print" and body.startswith("classic_lua settlement.builder "):
            if not latest or not latest["resource"] or latest["ms"] != ms or latest["worker"] != d["id"]:
                raise ValueError(f"wrong first worker at {ms}")
            latest["action"] = d["action"]
        elif name == "next.cmd" and d["result"] == "ok" and d["n"] == "1":
            verb = body.split()[0]
            worker = d["first"]
            if verb == "delete":
                deletions.add((ms, worker))
                continue
            if verb not in worker_orders.COMMANDS:
                continue
            start = workers.get(worker)
            if start and start["ms"] == ms:
                if verb == "repair" and start["building"] == d["a"]:
                    start["same_repair"] = 1
                elif not start["next"]:
                    start.update(next=verb, target=d["a"])
            if verb == "build" and int(d["b"]) > 0:
                # A repair of an existing foundation does not open a new site.
                if d["b"] in starts:
                    raise ValueError(f"duplicate building ID {d['b']} at {ms}")
                latest = dict(ms=ms, worker=worker, building=d["b"], unit=buildings[d["a"]],
                              resource="", tile="", patch="", action="", same_repair=0, next="", target="",
                              helper_ms=None, first_payment_ms=None, paid_in_120s=0)
                workers[worker] = starts[d["b"]] = latest
            if verb == "repair" and d["a"] in starts:
                job = starts[d["a"]]
                if job["worker"] != worker and job["helper_ms"] is None:
                    job["helper_ms"] = ms - job["ms"]
    for building, start in starts.items():
        ms, lost = losses.get(building, (None, {}))
        if ms is not None and ms < start["ms"]:
            raise ValueError(f"construction after loss of {building}")
        yield dict(**start, lost_ms=None if ms is None else ms - start["ms"], built=lost.get("built"),
                   hp=lost.get("hp"), enemy=int(lost.get("last_owner") == str(3 - seat)),
                   canceled=int((ms, building) in deletions))


def summarize(rows):
    counts = Counter()
    for row in rows:
        counts["starts"] += 1
        counts["direct"] += bool(row["resource"])
        counts["same_repair"] += row["same_repair"]
        if row["next"]:
            counts[row["next"]] += 1
            counts["other"] += row["next"] not in ("repair", "gather", "garrison", "stop")
        if row["next"] == "gather":
            counts["direct_gather"] += bool(row["resource"])
            counts["one_hp"] += row["built"] == "0" and row["hp"] == "1"
            counts["canceled"] += row["canceled"]
            counts["paid"] += row["first_payment_ms"] is not None
            counts["paid_in_120s"] += row["paid_in_120s"]
    return {k: counts[k] for k in ("starts", "direct", "same_repair", "repair", "garrison", "stop", "other",
                                    "gather", "direct_gather", "one_hp", "canceled", "paid", "paid_in_120s")}


def records(args):
    if args.trial:
        for label, name in args.trial:
            folder = Path(name)
            config, seed, _, end = arrivals.source(folder)
            yield seed, config["candidate_seat"], label, folder / "game.log", end
    elif args.scores:
        for pair in granary_pairs.score_pairs([tuple(map(Path, args.scores))]):
            for row, log in pair:
                yield row["seed"], int(row["seat"]), row["policy"], log, int(row["last_sample_ms"])
    else:
        for folder in args.games:
            for seat in (1, 2):
                yield int(folder.name), seat, folder.parent.name, folder / "game.log", None


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    opt = ap.add_mutually_exclusive_group(required=True)
    opt.add_argument("--games", type=Path, nargs="+", help="full games in folders named by seed")
    opt.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    opt.add_argument("--scores", nargs=3, metavar=("SCORES", "BASE", "TRIAL"))
    ap.add_argument("--details", action="store_true", help="list individual orders for direct storage and reassignments")
    args = ap.parse_args()
    writer = None
    for seed, seat, label, path, end in records(args):
        cases = orders(game_log.path_lines(path), seat, end)
        data = (row for row in cases if row["resource"] or row["next"]) if args.details else [summarize(cases)]
        for item in data:
            row = dict(seed=seed, seat=seat, policy=label, through_ms=end, **item)
            if not writer:
                writer = csv.DictWriter(sys.stdout, row, lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)
