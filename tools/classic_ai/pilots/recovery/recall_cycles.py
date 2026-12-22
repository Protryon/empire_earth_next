"""Count Classic citizens recalled to a recently hit destination between work orders."""
import argparse
from collections import Counter, defaultdict, deque
import csv
from itertools import pairwise
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import worker_orders


def location(x, y, zones):
    """Compare the move goal with logged attacks in the preceding 30 seconds."""
    near = False
    for a, b, radius in zones:
        d = (x - a)**2 + (y - b)**2
        if d <= radius**2:
            return "inside"
        near |= d <= 100
    return "near" if near else "outside"


def measure(lines, seat, end=None):
    zones = deque()
    members, deliveries, coverage = set(), defaultdict(list), {}
    counts = Counter()

    def scan():
        move = None
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event:
                continue
            ms = int(event[1])
            if end is not None and ms > end:
                continue
            if int(event[2]) == seat:
                verb, body = event.group(4, 5)
                if verb == "next.print" and body.startswith("classic_lua militia.zone "):
                    d = game_log.kv(body)
                    x, y = map(int, d["at"].split(","))
                    zones.append((ms, x, y, int(d["flee"])))
                elif verb == "next.members" and body.startswith("move "):
                    members.update(map(int, game_log.kv(body)["units"].split(",")))
                elif verb == "next.cmd":
                    move = None
                    if body.startswith("move "):
                        d = game_log.kv(body)
                        if d["result"] == "ok":
                            members.add(int(d["first"]))
                            move = (ms, int(d["a"]), int(d["b"]), int(d["n"]))
                elif verb == "next.print" and body.startswith("classic_lua flee "):
                    if not move or ms != move[0] or move[-1] != int(game_log.kv(body)["n"]) or ms in coverage:
                        raise ValueError(f"missing or ambiguous recall at {ms}")
                    while zones and ms - zones[0][0] > 30_000:
                        zones.popleft()
                    _, x, y, n = move
                    area = location(x, y, (z[1:] for z in zones))
                    coverage[ms] = area
                    counts.update(orders=1, selections=n)
                    counts[area] += n
                    move = None
                elif verb == "deposit":
                    d = game_log.kv(body)
                    if int(d["amount"]) > 0:
                        deliveries[int(d["unit"])].append(ms)
            yield line

    data = worker_orders.order_summary(scan(), seat, history_for=members, include_interruptions=True)
    identified = data["interruptions"].get("danger_zone", {}).get("identified", 0)
    if counts["selections"] != identified:
        raise ValueError("unconfirmed danger-zone selections")
    for worker, history in data["histories"].items():
        orders = history["orders"]
        for i, (job, move) in enumerate(pairwise(orders)):
            if job["action"] != "gather" or move.get("withdrawal") != "danger_zone":
                continue
            start, stop = job["ms"], move["ms"]
            if any(start <= t <= stop for t in deliveries[worker]):
                continue
            inside = coverage[stop] == "inside"
            counts.update(no_delivery=1, inside_no_delivery=inside,
                          hit=any(start <= t <= stop for t in history["hits"]))
            if stop - start <= 3000:
                counts.update(quick=1, inside_quick=inside)
            if i and orders[i - 1].get("withdrawal") == "danger_zone":
                counts.update(repeated=1, inside_repeated=inside)
    keys = ("orders", "selections", "inside", "near", "outside", "no_delivery", "inside_no_delivery",
            "quick", "inside_quick", "repeated", "inside_repeated", "hit")
    return {key: counts[key] for key in keys}


def rows(folders, trials):
    for folder in folders:
        if trials:
            config, seed, _, end = arrivals.source(folder)
            seats = [config["candidate_seat"]]
        else:
            seed, seats, end = int(folder.name), (1, 2), None
        for seat in seats:
            yield dict(seed=seed, seat=seat, policy=folder.parent.name,
                       **measure(game_log.path_lines(folder / "game.log"), seat, end))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trials", action="store_true", help="only the changed seat, through the replay cutoff")
    parser.add_argument("folders", type=Path, nargs="+")
    args = parser.parse_args()
    data = list(rows(args.folders, args.trials))
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
