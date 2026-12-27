"""Follow active Classic gathering orders across workforce changes on a paired panel."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import town_traffic
import worker_orders
from local_duel import game_log

WINDOW_MS = 12_000  # the ten-second economy loop, with room for scheduling


def commands(lines, seat, end):
    parts = []
    for line in lines:
        ev = worker_orders.EVENT.match(line)
        if not ev or int(ev[2]) != seat:
            continue
        ms, verb, body = int(ev[1]), ev[4], ev[5].partition(" |")[0]
        if ms > end:
            break
        if verb == "next.error":
            raise ValueError(f"Lua error at {ms}")
        if verb in ("unit.death", "next.death", "deposit"):
            data = game_log.kv(body)
            if verb == "deposit":
                yield ms, "paid", [int(data["unit"])], int(data["amount"])
            else:
                yield ms, "died", [int(data["id"])], None
            continue
        if verb not in ("next.cmd", "next.members"):
            continue
        action = body.partition(" ")[0]
        if action not in worker_orders.COMMANDS:
            if parts:
                raise ValueError(f"interrupted selection at {ms}")
            continue
        data = game_log.kv(body)
        if verb == "next.members":
            parts.append((ms, action, data["ids"], tuple(map(int, data["units"].split(",")))))
            continue
        if parts:
            ids = worker_orders.selection(parts, ms, action, data)
            parts.clear()
        elif data["result"] != "ok":
            continue
        elif int(data["n"]) == 1:
            ids = [int(data["first"])]
        elif action in ("gather", "repair", "build", "garrison", "wall"):
            raise ValueError(f"missing {action} members at {ms}")
        else:
            # Combat groups without a citizen have no printed roster.
            continue
        yield ms, action, ids, int(data["a"])
    if parts:
        raise ValueError("missing final command")


def measure(lines, seat, start, end, expected_deposits=None):
    jobs, stops, streak, delivered, workers = {}, {}, Counter(), set(), set()
    counts = Counter()
    longest = (0, None, None, None)
    for ms, action, ids, target in commands(lines, seat, end):
        if action == "paid":
            counts["credit"] += target
            delivered.add(ids[0])
            streak.pop(ids[0], None)
            continue
        for worker in ids:
            if action == "stop":
                if ms >= start:
                    counts["stopped"] += 1
                if worker in stops and stops[worker] != ms:
                    jobs.pop(worker, None)
                    streak.pop(worker, None)
                stops[worker] = ms
                continue
            old = jobs.pop(worker, None)
            stopped = stops.pop(worker, None)
            paid = worker in delivered
            delivered.discard(worker)
            if action != "gather" or len(ids) != 1:
                streak.pop(worker, None)
                continue
            jobs[worker] = (target, ms)
            if ms < start:
                continue
            counts["gather"] += 1
            if ms != stopped:
                streak.pop(worker, None)
                continue
            counts["stop_gather"] += 1
            if not old or target != old[0]:
                streak.pop(worker, None)
                continue
            counts["same"] += 1
            workers.add(worker)
            if paid or not 0 < ms - old[1] <= WINDOW_MS:
                streak.pop(worker, None)
                continue
            counts["rapid_unpaid"] += 1
            streak[worker] += 1
            counts["fourth_or_later"] += streak[worker] >= 4
            if streak[worker] > longest[0]:
                longest = streak[worker], worker, target, ms
    if expected_deposits is not None and counts["credit"] != expected_deposits:
        raise ValueError(f"expected {expected_deposits} deposited, found {counts['credit']}")
    return dict(**{key: counts[key] for key in
                   ("stopped", "gather", "stop_gather", "same", "rapid_unpaid", "fourth_or_later")},
                workers_repeated=len(workers), longest=longest[0], worker=longest[1],
                target=longest[2], last_ms=longest[3])


def inspect(root, row):
    seed, seat, end = (int(row[key]) for key in ("seed", "seat", "sample_ms"))
    label = row["policy"]
    path = root / str(seed) / f"{seat}-{label}" / "game.log"
    header, _, samples, epochs = town_traffic.duel.read(path)
    if (int(header["seed"]) != seed or seat not in (1, 2)
            or samples[seat].get(end // 30000, {}).get("ms") != end):
        raise ValueError(f"unexpected seed, seat or sample for {path}")
    start = int(row["copper_ms"]) if row["copper_ms"] else end + 1
    if start > end or epochs[seat].get(2) != start or not int(row["deposited"]):
        raise ValueError(f"need a Copper sample and deposit tracing for {path}")
    return dict(seed=seed, seat=seat, policy=label, sample_ms=end, copper_ms=start,
                **measure(game_log.path_lines(path), seat, start, end, int(row["deposited"])))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.panel.open() as stream:
        rows = [inspect(args.root, row) for row in town_traffic.paired(list(csv.DictReader(stream)))]
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
