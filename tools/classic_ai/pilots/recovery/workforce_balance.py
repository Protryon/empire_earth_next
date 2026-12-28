"""Pair the town's demand for labor with paid hires and losses at a common census."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import labor
import game_log

FIELDS = ("patches", "fields", "wood", "hunt", "boats", "land_target")


def staffing(lines, seat, start, end):
    """Count worker-minutes from the actual land targets. Boats share the ceiling."""
    total = Counter()
    job = None
    for line in lines:
        if "classic_lua labor.jobs " not in line and "classic_lua t=" not in line:
            continue
        msg = labor.worker_orders.EVENT.match(line)
        if not msg or int(msg[2]) != seat or msg[4] != "next.print":
            continue
        ms = int(msg[1])
        if not start <= ms <= end:
            continue
        body = msg[5].partition(" |")[0]
        if body.startswith("classic_lua labor.jobs "):
            if job is not None:
                raise ValueError(f"two job reports without a census at {ms}")
            job = ms, game_log.kv(body)
        elif body.startswith("classic_lua t="):
            if job is None or job[0] != ms:
                raise ValueError(f"no job report at {ms}")
            _, budget = job
            job = None
            state = game_log.kv(body)
            citizens, _ = labor.worker_counts(state, budget)
            pop, cap = map(int, state["pop"].split("/"))
            food = int(state["stock"].split("/")[0])
            need = int(budget["land_target"]) - citizens
            total.update({k: int(budget[k]) for k in FIELDS})
            total["samples"] += 1
            total["workers_sample"] += citizens
            total["short"] += need > 0
            total["short_low"] += need > 0 and food < 50
            total["large"] += need >= 20
            total["rooms20"] += need >= 20 and cap - pop >= 20 and food >= 1000
            total["missing"] += max(0, need)
    if job is not None:
        raise ValueError("unfinished job report")
    return {k: total[k] for k in (*FIELDS, "samples", "workers_sample", "short", "short_low",
                                  "large", "rooms20", "missing")}


def measure(lines, row, at):
    seat, end = int(row["seat"]), int(row["sample_ms"])
    if seat not in (1, 2) or not 0 <= at <= end:
        raise ValueError("expected a duel and an observed opening time")
    whole = labor.measure(lines, seat, 0, end, check_jobs=True)
    after = labor.measure(lines, seat, at, end)
    jobs = staffing(lines, seat, at, end)
    if after["targets"] != jobs["samples"]:
        raise ValueError("incomplete staffing reports")
    return dict(seed=int(row["seed"]), seat=seat, policy=row["policy"], sample_ms=end, first_ms=at,
                workers=int(row["workers"]), lost_land=int(row["lost_land"]),
                combat=int(row["land_combat_deaths"]), off_map=int(row["land_off_map"]),
                net=whole["orders"] - whole["cancels"], since=after["orders"] - after["cancels"],
                **jobs)


def windows(census, events):
    """Require the exact same seed, seat and two policies in each input."""
    def key(row):
        return row["seed"], row["seat"], row["policy"]
    times = {}
    for ev in events:
        when = ev.get("first_ms") or ev.get("at_ms")
        if key(ev) in times:
            raise ValueError("duplicate event window")
        times[key(ev)] = (int(when), int(ev["end_ms"])) if when else None
    by_pair = {}
    for row in census:
        if key(row) not in times:
            raise ValueError("missing event window or duplicate census")
        window = times.pop(key(row))
        pair = key(row)[:2]
        others = by_pair.setdefault(pair, [])
        if others and others[0] != window:
            raise ValueError("inconsistent observation windows")
        others.append(window)
        if window is None:
            continue
        if window[1] != int(row["sample_ms"]):
            raise ValueError("window does not end at the common census")
        yield row, window[0]
    if times or not by_pair or any(len(rows) != 2 for rows in by_pair.values()):
        raise ValueError("unpaired census or unused windows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("census", type=Path)
    parser.add_argument("events", type=Path, help="crew or first command windows")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.census.open() as a, args.events.open() as b:
        pairs = list(windows(csv.DictReader(a), csv.DictReader(b)))
    if not pairs:
        parser.error("no pair with a shared start time")
    rows = []
    for row, at in pairs:
        path = args.runs / row["seed"] / f"{row['seat']}-{row['policy']}" / "game.log"
        rows.append(measure(list(game_log.path_lines(path)), row, at))
    with args.output.open("x", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
