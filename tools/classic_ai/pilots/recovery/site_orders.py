"""Measure conflicting accepted Classic construction and garrison orders within one update."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import town_traffic
import game_log
import worker_orders

TASKS = ("build", "repair", "garrison", "wall")


def destination(action, data):
    # Build returns a foundation in b. Repair and garrison target a
    # building in a. A wall order uses packed coordinates instead.
    if action == "wall":
        return None
    return int(data["b" if action == "build" else "a"])


def conflicts(lines, seat, end):
    counts = Counter()
    first, parts, sites = {}, [], set()
    time = None
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, body = int(event[1]), event[4], event[5].partition(" |")[0]
        if ms > end:
            break
        if verb == "next.error":
            raise ValueError(f"Lua error at {ms}")
        if verb == "next.print":
            if body.startswith("classic_lua crew.keep "):
                counts["declined"] += 1
            elif body.startswith("classic_lua build.exit "):
                # The production message is rate limited. This is a lower
                # bound on the number of different excluded sites.
                fields = game_log.kv(body)
                sites.add((fields["cls"], fields["tile"]))
            continue
        if verb not in ("next.cmd", "next.members"):
            continue
        action = body.partition(" ")[0]
        if action not in TASKS:
            if parts:
                raise ValueError(f"interrupted {parts[0][1]} order at {ms}")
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
        else:
            raise ValueError(f"missing {action} members at {ms}")
        if ms != time:
            time, first = ms, {}
        counts[action] += len(ids)
        dest = destination(action, data)
        for unit in ids:
            if unit not in first:
                first[unit] = action, dest
                continue
            kind, prior = first[unit]
            if dest and dest == prior and (kind == action or (kind, action) == ("build", "repair")):
                counts["same_job"] += 1
            else:
                counts["conflicts"] += 1
                counts["from_" + kind] += 1
                counts["to_" + action] += 1
                counts.setdefault("first_ms", ms)
    if parts:
        raise ValueError("missing final order receipt")
    return dict(**{key: counts[key] for key in TASKS}, same_job=counts["same_job"],
                conflicts=counts["conflicts"], first_ms=counts.get("first_ms"),
                **{prefix + task: counts[prefix + task] for prefix in ("from_", "to_") for task in TASKS},
                declined=counts["declined"], logged_exits=len(sites))


def inspect(root, row):
    seed, seat, end = (int(row[key]) for key in ("seed", "seat", "sample_ms"))
    label = row["policy"]
    path = root / str(seed) / f"{seat}-{label}" / "game.log"
    header, _, samples, _ = town_traffic.duel.read(path)
    if (int(header["seed"]) != seed or seat not in (1, 2)
            or samples[seat].get(end // 30000, {}).get("ms") != end):
        raise ValueError(f"unexpected seed, seat or sample for {path}")
    return dict(seed=seed, seat=seat, policy=label, sample_ms=end,
                **conflicts(game_log.path_lines(path), seat, end))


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
