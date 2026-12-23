"""Link jobwatch repair dispatches to accepted orders and subsequent citizen deaths."""
import argparse
from collections import Counter, defaultdict
import csv
from dataclasses import dataclass
import json
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import worker_orders


@dataclass(frozen=True)
class Job:
    source: str
    unit: str
    built: int
    x: int
    y: int
    distance2: int


def observe(lines, seat, end):
    """Group attempts and linked losses by building, source and construction status."""
    accepted, closest = {}, {}
    counts = defaultdict(Counter)

    def selected():
        pending = {}
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event or int(event[1]) > end:
                continue
            yield line
            ms, player, verb, body = int(event[1]), int(event[2]), event[4], event[5]
            if player != seat:
                continue
            if verb == "next.print" and body.startswith("classic_lua repair.dispatch "):
                info = game_log.kv(body)
                x, y = map(int, info["site"].split(","))
                ox, oy = map(int, info["from"].split(","))
                job = Job(info["source"], info["class"], int(info["built"]), x, y, (x - ox)**2 + (y - oy)**2)
                site, who = int(info["to"]), int(info["worker"])
                counts[site, job.source, job.unit, job.built, x, y]["dispatches"] += 1
                pending[ms, who, site] = job
            elif verb == "next.cmd" and body.startswith("repair "):
                info = game_log.kv(body)
                site = int(info["a"])
                key = ms, int(info.get("first", -1)), site
                job = pending.pop(key, None)
                if job and info["result"] == "ok" and info["n"] == "1":
                    accepted[key] = job
                    group = counts[site, job.source, job.unit, job.built, job.x, job.y]
                    group["accepted"] += 1
                    group["long_orders"] += job.distance2 > 225
            elif verb == "next.print" and body.startswith("classic_lua repair.end "):
                info = game_log.kv(body)
                key = ms - int(info["age"]), int(info["worker"]), int(info["to"])
                closest[key] = int(info["best"])

    summary = worker_orders.order_summary(selected(), seat, per_death=True)
    for death in summary.get("casualties", ()):
        order = death["before_recall"] or death["before_contact"] or {}
        contact = death["contact_ms"]
        if order.get("action") != "repair" or contact is None or contact - order["ms"] > 180_000:
            continue
        key = order["ms"], death["worker"], order["a"]
        job = accepted.get(key)
        if not job:
            continue
        group = counts[order["a"], job.source, job.unit, job.built, job.x, job.y]
        group["deaths"] += 1
        group["recalled"] += bool(death["before_recall"])
        if job.distance2 > 225:
            group["long_deaths"] += 1
            if key in closest and "x" in death and "y" in death:
                group["observed"] += 1
                final = (death["x"] - job.x)**2 + (death["y"] - job.y)**2
                group["still_far"] += min(closest[key], final) > 25
    columns = "dispatches accepted long_orders deaths recalled long_deaths observed still_far".split()
    for (site, source, unit, built, x, y), totals in sorted(counts.items()):
        yield dict(site=site, source=source, unit=unit, built=built, x=x, y=y,
                   **{name: totals[name] for name in columns})


def rows(folders):
    for folder in folders:
        config = json.loads((folder / "config.json").read_text())
        seat = config["candidate_seat"]
        with (folder / "positions.csv").open(newline="") as stream:
            base, trial = csv.DictReader(stream)
        if (base["policy"], trial["policy"]) != ("control", "candidate") or any(
                base[k] != trial[k] for k in ("seed", "first_sample_ms", "last_sample_ms")):
            raise ValueError(f"mismatched samples in {folder}")
        end = int(trial["last_sample_ms"])
        for group in observe(game_log.path_lines(folder / "game.log"), seat, end):
            yield dict(seed=trial["seed"], seat=seat, policy=folder.parent.name, through_ms=end, **group)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+", help="completed local_trial.py folders with jobwatch")
    parser.add_argument("--all", action="store_true", help="include sites without linked casualties")
    args = parser.parse_args()
    records = list(rows(args.folders))
    if not args.all:
        def site(row):
            return row["seed"], row["seat"], row["policy"], row["site"]

        sites = {site(row) for row in records if row["deaths"]}
        records = [row for row in records if site(row) in sites]
    if not records:
        parser.error("no matching repair dispatches")
    writer = csv.DictWriter(sys.stdout, records[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
