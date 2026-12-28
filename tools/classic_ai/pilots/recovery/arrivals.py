"""Check which training centers were exposed and follow newly observed land citizens."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import statistics
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import territory_rows
import worker_orders


def measure(lines, seat, end):
    """Treat purchases and first sightings as separate populations across a save."""
    counts = Counter()
    arrivals, deliveries, deaths = {}, {}, {}
    canceled, front = Counter(), set()
    receipt = None
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) > end:
            continue
        ms, verb = int(event[1]), event[4]
        body = event[5].partition(" | ")[0]
        if verb == "next.cmd" and body.startswith(("train ", "cancel ", "research ")):
            d = game_log.kv(body)
            key = ms, d["first"]
            if body.startswith("research "):
                # research.lua puts an epoch before citizens already paid
                # for and then restores those orders at the same center.
                if 1 <= int(d["a"]) <= 14 and canceled[key]:
                    front.add(key)
            elif d["result"] == "ok" and d["a"] in ("1074", "1451"):
                if body.startswith("cancel "):
                    canceled[key] += int(d["n"])
                    continue
                if key in front and canceled[key] > 0:
                    batch = int(d["n"])
                    if batch > canceled[key]:
                        raise ValueError(f"unexpected restored batch at {ms}")
                    canceled[key] -= batch
                    counts["restored"] += batch
                    continue
                if receipt is not None or d["n"] != "1":
                    raise ValueError(f"unconfirmed citizen order at {ms}")
                receipt = key
        elif verb == "next.print" and body.startswith("classic_lua labor.center "):
            d = game_log.kv(body)
            if receipt != (ms, d["building"]):
                raise ValueError(f"missing order for center at {ms}")
            receipt = None
            counts["orders"] += 1
            counts["exposed_orders"] += int(d["risk"])
            counts["alternative"] += int(d["risk"]) > 0 and int(d["safe"]) > 0
        elif verb == "next.print" and body.startswith("classic_lua labor.arrival "):
            d = game_log.kv(body)
            if d["worker"] in arrivals:
                raise ValueError(f"duplicate citizen at {ms}")
            arrivals[d["worker"]] = ms, int(d["risk"])
            counts["recent"] += int(d["recent"])
        elif verb == "deposit":
            d = game_log.kv(body)
            if d["unit"] in arrivals and int(d["amount"]) > 0:
                deliveries.setdefault(d["unit"], ms)
        elif verb == "next.death" and body.startswith(("unit=citizen ", "unit=female_citizen ")):
            d = game_log.kv(body)
            if d.get("id") in arrivals:
                deaths[d["id"]] = ms, not game_log.off_map_citizen(body + " ")

    if receipt is not None or not arrivals:
        raise ValueError("incomplete center or citizen trace")
    delays = []
    for worker, (start, risk) in arrivals.items():
        counts["arrivals"] += 1
        counts["exposed"] += risk
        if worker in deliveries:
            delay = deliveries[worker] - start
            delays.append(delay)
            counts["delivered"] += 1
        if worker in deaths:
            when, on_map = deaths[worker]
            if worker in deliveries and deliveries[worker] > when:
                raise ValueError(f"delivery after death for {worker}")
            counts["lost"] += 1
            counts["off_map"] += not on_map
            counts["lost_before_delivery"] += on_map and worker not in deliveries
            counts["exposed_lost_before_delivery"] += risk and on_map and worker not in deliveries
        if start + 60_000 <= end:
            counts["minute_observed"] += 1
            counts["minute_delivered"] += worker in deliveries and deliveries[worker] <= start + 60_000
            counts["minute_lost"] += worker in deaths and deaths[worker][1] and deaths[worker][0] <= start + 60_000

    keys = ("orders", "restored", "exposed_orders", "alternative", "arrivals", "exposed", "recent", "delivered",
            "lost", "off_map", "lost_before_delivery", "exposed_lost_before_delivery",
            "minute_observed", "minute_delivered", "minute_lost")
    return {k: counts[k] for k in keys} | {"median_first_ms": statistics.median(delays) if delays else None}


def source(folder):
    config = json.loads((folder / "config.json").read_text())
    with (folder / "positions.csv").open(newline="") as stream:
        a, b = csv.DictReader(stream)
    if (a["policy"], b["policy"]) != ("control", "candidate") or any(
            a[k] != b[k] for k in ("seed", "first_sample_ms", "last_sample_ms")):
        raise ValueError(f"unmatched positions in {folder}")
    start, end = int(a["first_sample_ms"]), int(a["last_sample_ms"])
    if not config["checkpoint"]["at_ms"] <= start <= end:
        raise ValueError(f"invalid sample window in {folder}")
    return config, int(a["seed"]), start, end


def matched(watch, change, *, observer, label):
    """Use the same verified save and stop both policies at the earlier sample."""
    config, seed, start, end = source(watch)
    control = territory_rows.control_folder(config)
    if (watch / "ticks").read_bytes() != (control / "ticks").read_bytes():
        raise ValueError(f"observing arrivals changed the game in {watch}")
    seat = config["candidate_seat"]
    cases = [(observer, watch)]
    if change:
        other, n, first, until = source(change)
        if (n, first) != (seed, start) or any(
                other[k] != config[k] for k in ("source", "checkpoint", "candidate_seat")):
            raise ValueError(f"mismatched exit comparison for {seed}")
        if not label or label == observer:
            raise ValueError("supply a distinct label for the training rule")
        cases.append((label, change))
        end = min(end, until)
    for policy, folder in cases:
        yield dict(seed=seed, seat=seat, policy=policy, start_ms=config["checkpoint"]["at_ms"], end_ms=end), folder


def rows(watch, change=None, *, label="exitpost"):
    for case, folder in matched(watch, change, observer="exitwatch", label=label):
        yield case | measure(game_log.path_lines(folder / "game.log"), case["seat"], case["end_ms"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--watch", action="append", type=Path, default=[])
    parser.add_argument("--pair", action="append", nargs=2, type=Path, metavar=("WATCH", "CHANGE"), default=[])
    parser.add_argument("--label", default="exitpost", help="training rule used for all changed seats")
    args = parser.parse_args()
    data = [r for case in [[p] for p in args.watch] + args.pair for r in rows(*case, label=args.label)]
    if not data or len({(r["seed"], r["seat"], r["policy"]) for r in data}) != len(data):
        parser.error("supply one observation or pair per game")
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
