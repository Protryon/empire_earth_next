"""Summarize path_bench.py --ai-trace runs per seed and AI player.

Trace losses and receipts are interval totals. Gathering is an estimate
between activity samples. Damage counts all hits against other AI seats.
Decision flips concern a player and can involve different citizens.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import path_bench

EVENT = re.compile(r"debugstring EE-AI (\d+) p(\d+) (.*)")
DECISION = re.compile(r"next.print classic_lua militia (fight|run) citizens=(\d+)")
HIT = re.compile(r"combat hit source=\d+ victim=\d+ owner=(\d+) x=-?\d+ y=-?\d+ hp=(\d+)")
CITIZENS = {32, 480}


def measure(lines, trips, report):
    seats = {p["index"]: dict(citizens=p["citizens"], deaths=0, gather_seconds=0, income=0,
                              damage=0, fights=0, retreats=0, reversals_5s=0,
                              citizen_attacks=0, citizen_repeats=0, idle_stalls=0)
             for p in report["players"] if not p["human"]}
    previous, gather = {}, {}
    for line in lines:
        event = EVENT.match(line)
        if not event:
            continue
        ms, player, message = int(event[1]), int(event[2]), event[3]
        if player not in seats:
            continue
        row = seats[player]
        decision = DECISION.search(message)
        hit = HIT.match(message)
        if decision and int(decision[2]):
            action = decision[1]
            row["fights" if action == "fight" else "retreats"] += 1
            if player in previous:
                last, old = previous[player]
                row["reversals_5s"] += int(ms - last <= 5000 and old != action)
            previous[player] = ms, action
        elif hit and int(hit[1]) in seats and int(hit[1]) != player:
            row["damage"] += int(hit[2])
        elif message.startswith("cp losses citizens="):
            row["deaths"] += int(message.split()[2].split("=")[1])
        elif message.startswith("cp income got="):
            row["income"] += sum(map(int, message.split()[2].split("=")[1].split("/")))
        elif message.startswith("cp gatheract gather="):
            count = int(message.split()[2].split("=")[1])
            if player in gather:
                last, n = gather[player]
                row["gather_seconds"] += (ms - last) * (n + count) / 2000
            gather[player] = ms, count
    for player, row in seats.items():
        if player not in gather:
            raise ValueError(f"Missing AI statistics for player {player}")
        row["gather_seconds"] = round(row["gather_seconds"], 1)
    for trip in trips:
        if trip["player"] not in seats or trip["domain"] != "land" or trip["status"] != "ended":
            continue
        row = seats[trip["player"]]
        if trip["kind"] in CITIZENS and trip["next_activity"] == "Attack":
            row["citizen_attacks"] += 1
            row["citizen_repeats"] += int(trip["repeat_attack"])
        if trip["next_activity"] == "Idle" and trip["longest_stop_s"] >= 5:
            row["idle_stalls"] += 1
    return seats


def summarize(folder):
    results = []
    for run in json.loads((folder / "runs.json").read_text()):
        stem = folder / run["stem"]
        report = json.loads(stem.with_suffix(".json").read_text())
        if report["exit_code"] or "SIM next.error" in stem.with_suffix(".log").read_text(errors="replace"):
            raise ValueError(f"Failed simulation or Lua error in {stem}")
        with stem.with_suffix(".trace").open(errors="replace") as lines:
            seats = measure(lines, path_bench.trips(stem.with_suffix(".csv")), report)
        for player, stats in seats.items():
            results.append(dict(map=run["map"], seed=run["seed"], player=player, **stats))
    path_bench.table(folder / "militia.csv", results)
    totals = Counter()
    for row in results:
        totals.update({k: v for k, v in row.items() if k not in ("map", "seed", "player")})
    print(folder, dict(totals))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", nargs="+", type=Path)
    for folder in parser.parse_args().folders:
        summarize(folder)
