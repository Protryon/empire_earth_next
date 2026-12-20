"""Measure food deliveries and tile changes for six workers on a single bush.

Each game runs from the same opening. Only the Town Center tile changes.
The opponent takes no actions. The figures exclude setup and the initial walk.
"""
import argparse
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
from statistics import mean, median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import local_duel as duel

ANCHORS = {"iron": "80,75", "margin": "77,76", "corner": "77,77", "north": "79,77", "west": "77,79"}
START = 300_000
SECONDS = 2400


def measure(path, anchor):
    _, _, samples, _ = duel.read(path)
    rows = samples[1]
    if max(rows) != SECONDS // 30 or any(
            r["workers"] != 6 or r["gather_food"] != 6 or r["lost_citizens"] or r["buildings"] != 2
            for r in rows.values() if r["ms"] >= START):
        raise ValueError(f"interrupted or incomplete harvest in {path}")
    start, end = rows[START // 30000], rows[SECONDS // 30]
    deliveries = defaultdict(list)
    observations = moves = food = 0
    store = None
    for line in duel.game_log.path_lines(path):
        head = re.match(r"EE-AI (\d+) p1 (.*)", line)
        if not head:
            continue
        ms, msg = int(head[1]), head[2]
        if "forage start " in msg:
            fields = duel.game_log.kv(msg)
            if store or fields["at"] != anchor or not 180000 <= ms < 182000:
                raise ValueError(f"incorrect setup in {path}")
            store = fields["store"]
        if not start["ms"] < ms <= end["ms"]:
            continue
        if "forage moved=" in msg:
            fields = duel.game_log.kv(msg)
            if fields["workers"] != "6" or not 0 <= int(fields["moved"]) <= 6:
                raise ValueError(f"workforce changed in {path}")
            moves += int(fields["moved"])
            observations += 6
        if msg.startswith("- deposit "):
            fields = duel.game_log.kv(msg)
            if (fields["res"], fields["store"], fields["amount"]) != ("2", store, "15"):
                raise ValueError(f"unexpected deposit in {path}")
            times = deliveries[fields["unit"]]
            if times and times[-1] >= ms:
                raise ValueError(f"unordered or repeated deposit in {path}")
            times.append(ms)
            food += int(fields["amount"])
    if store is None or observations < 6 * 2000 or len(deliveries) != 6 or min(map(len, deliveries.values())) < 2:
        raise ValueError(f"missing movement or per-worker delivery trace in {path}")
    if food != end["food"] - start["food"]:
        raise ValueError(f"deposit trace disagrees with credited food in {path}")
    cycles = [(b - a) / 1000 for ts in deliveries.values() for a, b in zip(ts, ts[1:])]
    return dict(anchor=anchor, changed_tiles=moves, observations=observations, credited_food=food,
                complete_cycles=len(cycles), mean_seconds=mean(cycles), median_seconds=median(cycles),
                food_per_minute=6 * 15 * 60 / mean(cycles))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("choose a positive job count")
    os.environ["EE_AI_EXP"] = "deposits"
    idle = args.out / "idle"
    idle.mkdir(parents=True)
    (idle / "main.lua").write_text("return {init=function() end, step=function() return {} end, "
                                   "micro=function() return {} end}\n")
    fixture = (HERE / "pilots/forage.lua").read_text()

    def run(name):
        anchor = ANCHORS[name]
        src = args.out / "source" / name
        src.mkdir(parents=True)
        (src / "main.lua").write_text(fixture.replace("ANCHOR", anchor))
        out = args.out / name
        trial = argparse.Namespace(out=out, seed=256558855, seconds=SECONDS, candidate=src, civ=duel.DEFAULT_CIV,
                                   exe=args.exe, data=args.data, opponent_civ="Byzantine Rome", reference=None,
                                   local_player_limits=False)
        duel.play(trial, common=idle)
        return measure(out / "game.log", anchor)

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        report = dict(zip(ANCHORS, pool.map(run, ANCHORS), strict=True))
    text = json.dumps(report, indent=2)
    (args.out / "forage.json").write_text(text + "\n")
    print(text)


if __name__ == "__main__":
    main()
