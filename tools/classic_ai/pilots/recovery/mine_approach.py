"""Link mining deaths to recent solo orders and deliveries in a Classic game log."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import local_duel
import worker_orders

RESOURCE = {"stone": 4, "gold": 5, "iron": 6}


def losses(lines, seat, opponents, end=None):
    """Use the job at the recorded hit. Keep deposits up to death even after a change of job."""
    orders, deliveries, dispatches = defaultdict(list), defaultdict(list), defaultdict(list)
    previous = defaultdict(list)
    for line in lines:
        match = worker_orders.EVENT.match(line)
        if not match or int(match[2]) != seat:
            continue
        ms, source, event, body = int(match[1]), *match.group(3, 4, 5)
        if end is not None and ms > end:
            continue
        if (source, event) == ("next", "next.cmd") and body.startswith("gather "):
            order = local_duel.game_log.kv(body)
            if order["result"] == "ok" and int(order["n"]) == 1:
                worker, site = int(order["first"]), int(order["a"])
                orders[worker].append((ms, site))
                dispatches[site].append((ms, worker))
        elif (source, event) == ("-", "deposit"):
            drop = local_duel.game_log.kv(body)
            deliveries[int(drop["unit"])].append((ms, int(drop["res"]), int(drop["amount"])))
        elif (source, event) == ("next", "next.death"):
            victim = local_duel.game_log.kv(body)
            if victim["unit"] not in ("citizen", "female_citizen"):
                continue
            worker = int(victim["id"])
            jobs, paid = orders.pop(worker, ()), deliveries.pop(worker, ())
            kind = victim.get("doing")
            if (kind not in RESOURCE or int(victim["x"]) < 0
                    or victim["killer"].split(":")[0] not in opponents):
                continue
            hit = ms - max(0, int(victim["hit"]))
            job = next(((t, target) for t, target in reversed(jobs) if t < hit), None)
            row = dict(seat=seat, worker=worker, death_ms=ms, kind=kind, distance=int(victim["d"]),
                       start_ms=None, site=None, crew=None, previous=None, returned=None,
                       all_returns=None, short_unpaid=0)
            if job:
                start, site = job
                # Neighbours are orders known by the death, within 30 s either side.
                crew = {u for t, u in dispatches[site] if abs(t - start) <= 30_000}
                prior = sum(t < start for t in previous[kind, site])
                previous[kind, site].append(ms)
                returned = sum(n for t, res, n in paid if t >= start and res == RESOURCE[kind])
                row.update(start_ms=start, site=site, previous=prior, crew=len(crew),
                           returned=returned, all_returns=sum(n for t, _, n in paid if t >= start),
                           short_unpaid=int(ms - start <= 180_000 and returned == 0))
            yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("seat", type=int)
    parser.add_argument("opponents", nargs="+", help="opposing player numbers, e.g. 2 3")
    parser.add_argument("--end-ms", type=int)
    args = parser.parse_args()
    counts = Counter()
    writer = None
    with args.log.open(encoding="latin1") as lines:
        for row in losses(lines, args.seat, set(args.opponents), args.end_ms):
            if writer is None:
                writer = csv.DictWriter(sys.stdout, fieldnames=list(row))
                writer.writeheader()
            writer.writerow(row)
            counts.update(miners=1, short_unpaid=row["short_unpaid"])
    print(f"Lost {counts['miners']} miners, {counts['short_unpaid']} recently sent without a delivery", file=sys.stderr)


if __name__ == "__main__":
    main()
