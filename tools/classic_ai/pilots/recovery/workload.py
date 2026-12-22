"""Measure builder demand and wood use from candidate seats of complete Classic duels."""
import argparse
from collections import defaultdict
import csv
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
import game_log

BUILDERS = re.compile(r"EE-AI (\d+) p(\d+) cp builders unbuilt=(\d+) built=(\d+) ")
BANDS = ((0, 20), (20, 50), (50, 80), (80, 120), (120, 150))


def samples(folder):
    config = json.loads((folder / "config.json").read_text())
    seed, = config["seeds"]
    seat = config.get("candidate_seat", 1)
    name = {1: "local", 2: "opponent"}[seat]
    with (folder / "economy.csv").open(newline="") as stream:
        rows = [{k: int(row[k]) for k in ("ms", "wood", "stock_wood", "gather_wood")}
                for row in csv.DictReader(stream) if row["seat"] == name]
    builders = []
    for line in game_log.path_lines(folder / "game.log"):
        match = BUILDERS.match(line)
        if match and int(match[2]) == seat:
            builders.append((int(match[1]), int(match[3]) + int(match[4])))
    if not builders or len(rows) < 2:
        raise ValueError(f"missing builder or economy samples in {folder}")
    return (seed, seat), (rows, builders)


def summarize(games, start, end):
    """Pool seat time. A finished game contributes only the intervals it actually played."""
    duration = wood = used = worker_ms_twice = seats = 0
    crew, cutting = [], []
    for rows, builders in games:
        before = duration
        for a, b in zip(rows, rows[1:]):
            dt = b["ms"] - a["ms"]
            if dt <= 0:
                raise ValueError("out-of-order economy samples")
            if start <= a["ms"] < end:
                duration += dt
                worker_ms_twice += dt * (a["gather_wood"] + b["gather_wood"])
                wood += b["wood"] - a["wood"]
                used += b["wood"] - a["wood"] + a["stock_wood"] - b["stock_wood"]
                cutting.append(a["gather_wood"])
        if duration != before:
            seats += 1
            crew.extend(n for ms, n in builders if start <= ms < end)
    if not duration:
        return None
    if not crew:
        raise ValueError("missing builder samples in window")
    result = dict(start_min=start // 60000, end_min=end // 60000, seats=seats, observed_ms=duration,
                  wood=wood, net_use=used, cutter_minutes=round(worker_ms_twice / 120000, 3),
                  wood_per_min=round(wood * 60000 / duration, 2), used_per_min=round(used * 60000 / duration, 2),
                  wood_per_cutter_min=round(wood * 120000 / worker_ms_twice, 3) if worker_ms_twice else None)
    for key, values in (("builders", crew), ("cutters", cutting)):
        values.sort()
        result[key + "_samples"] = len(values)
        for p in (50, 90, 99):
            result[f"{key}_p{p}"] = values[round((len(values) - 1) * p / 100)]
        result[key + "_max"] = values[-1]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, action="append", nargs=2, metavar=("GROUP", "FOLDER"))
    groups = defaultdict(dict)
    for group, path in parser.parse_args().game:
        identity, data = samples(Path(path))
        if identity in groups[group]:
            raise ValueError(f"duplicate game {identity} in {group}")
        groups[group][identity] = data
    writer = None
    for name, games in groups.items():
        for start, end in BANDS:
            row = summarize(games.values(), start * 60000, end * 60000)
            if row:
                if not writer:
                    writer = csv.DictWriter(sys.stdout, fieldnames=["group", *row], lineterminator="\n")
                    writer.writeheader()
                writer.writerow(dict(group=name, **row))
