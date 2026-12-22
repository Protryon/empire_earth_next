"""Functional movement test through EE-SIM's normal PathTo command."""
import argparse
import json
import math
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
MODES = ("solo", "group", "formation")


def launch(args, out):
    src = (HERE / "pathfinding/classic_lua/main.lua").read_text()
    seconds = 120 * (args.distance // 32)
    overlays = []
    for mode in MODES:
        overlay = out / mode
        file = overlay / "classic_lua/main.lua"
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(src)
        (overlay / "path_fixture.lua").write_text(
            f'return {{mode = "{mode}", distance = {args.distance}, seconds = {seconds}}}\n'
        )
        overlays.append(str(overlay))
    (out / "fixture.json").write_text(json.dumps(dict(citizens=args.citizens, seconds=seconds, distance=args.distance)))
    subprocess.run([
        sys.executable, "-I", str(HERE / "sim_bench.py"), "--name", args.name,
        "--data", args.data, "--exe", str(Path(args.exe).resolve()),
        "--seeds", args.seeds, "--jobs", str(args.jobs), "--ai", "2", "--engine", "classic_lua",
        "--maps", args.map, "--sizes", args.size, "--difficulty", "Hard", "--cheats", "none",
        "--sim-arg=--lobby", f"--sim-arg=127={args.citizens}",
        "--sim-arg=--lobby", f"--sim-arg=128={args.citizens}",
        "--game-seconds", str(seconds + 10), "--env-vary", "EE_AI_SCRIPTS=" + ",".join(overlays),
    ], check=True)


def split(points):
    """True when links of at most six tiles leave disconnected components."""
    pending = list(points)
    frontier = pending[:1]
    pending = pending[1:]
    while frontier:
        here = frontier.pop()
        for point in pending.copy():
            if math.dist(here, point) <= 6:
                pending.remove(point)
                frontier.append(point)
    return bool(pending)


def measure(goal, frames):
    ids = list(frames[0])
    arrivals = {}
    last_move = dict.fromkeys(ids, 0)
    stalled = set()
    split_since = None
    longest = 0
    intact = None
    for t, positions in enumerate(frames):
        if set(positions) != set(ids) or any(min(p) < 0 for p in positions.values()):
            raise ValueError("missing unit")
        inside = set()
        for uid, point in positions.items():
            if math.dist(point, goal) <= 3:
                arrivals.setdefault(uid, t)
                inside.add(uid)
            if t == 0 or point != frames[t - 1][uid] or uid in inside:
                last_move[uid] = t
            if t - last_move[uid] >= 20:
                stalled.add(uid)
        if len(inside) == len(ids) and intact is None:
            intact = t
        if split(positions.values()):
            if split_since is None:
                split_since = t
            longest = max(longest, t - split_since)
        else:
            split_since = None
    return dict(goal=goal, start=frames[0], end=frames[-1], arrival_s=arrivals,
                missed=sorted(set(ids) - arrivals.keys()), outside_final=sorted(set(ids) - inside),
                far_final=sorted(uid for uid, p in frames[-1].items() if math.dist(p, goal) > 6),
                intact_s=intact, stalled=sorted(stalled), longest_split_s=longest,
                split_final=split_since is not None)


def read_seat(lines, mode, citizens, seconds=120):
    if lines == ["skip"]:
        return None
    if len(lines) != seconds + 2:
        raise ValueError(f"expected one order and {seconds + 1} samples, got {len(lines)} records")
    kind, actual, x, y, count, result, sent = lines[0].split()
    size = 1 if mode == "solo" else citizens
    if (kind, actual, int(count), result, int(sent)) != ("order", mode, size, "ok", size):
        raise ValueError(lines[0])
    frames = []
    for t, line in enumerate(lines[1:]):
        event, ms, *units = line.split()
        points = {}
        for unit in units:
            uid, px, py = map(int, unit.split(":"))
            points[uid] = (px, py)
        if event != "sample" or int(ms) != t * 1000 or len(points) != size or len(units) != size:
            raise ValueError(line)
        frames.append(points)
    return measure((int(x), int(y)), frames)


def analyze(out):
    config = json.loads((out / "fixture.json").read_text())
    trials = {}
    for run in json.loads((out / "results.json").read_text())["runs"]:
        if run["rc"] or run["lua_errors"] or run["report"]["outcome"] != "time-cap":
            raise ValueError(run["id"])
        mode = Path(run["env"]["EE_AI_SCRIPTS"]).name
        trace = (out / "runs" / (run["id"] + ".trace.txt")).read_text()
        records = re.findall(r" p([23]) next next\.print PF (.*?) \|", trace)
        for seat in ("2", "3"):
            key = f'{run["seed"]}/p{seat}'
            trial = trials.setdefault(key, {})
            if mode in trial:
                raise ValueError(f"duplicate {key} {mode}")
            trial[mode] = read_seat([line for p, line in records if p == seat], mode, config["citizens"], config["seconds"])
    skipped = []
    for key, trial in trials.items():
        if set(trial) != set(MODES):
            raise ValueError(f"incomplete {key}")
        if all(v is None for v in trial.values()):
            skipped.append(key)
            continue
        solo, group, formation = (trial[m] for m in MODES)
        if (None in trial.values() or not solo["goal"] == group["goal"] == formation["goal"]
                or group["start"] != formation["start"] or not solo["start"].items() <= group["start"].items()):
            raise ValueError(f"unmatched {key}")
    if len(skipped) == len(trials):
        raise ValueError("no matched destinations")
    print(f"Skipped {len(skipped)}/{len(trials)} seat/seed pairs without a connected destination")
    summary = {}
    for mode in MODES:
        rows = [v[mode] for v in trials.values() if v[mode]]
        summary[mode] = dict(
            orders=len(rows), units=sum(len(r["start"]) for r in rows),
            missed=sum(len(r["missed"]) for r in rows), outside_final=sum(len(r["outside_final"]) for r in rows),
            missed_with_solo_arrival=sum(len(v[mode]["missed"]) for v in trials.values()
                                         if v["solo"] and not v["solo"]["missed"]),
            far_final=sum(len(r["far_final"]) for r in rows),
            intact=sum(r["intact_s"] is not None for r in rows), stalled=sum(len(r["stalled"]) for r in rows),
            split=sum(r["longest_split_s"] >= 5 for r in rows), split_final=sum(r["split_final"] for r in rows))
        print(mode, summary[mode])
    (out / "movement.json").write_text(json.dumps(dict(summary=summary, trials=trials), indent=2) + "\n")
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name", required=True)
    parser.add_argument("--distance", type=int, default=32, choices=(32, 64, 96))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--exe", default="build/rust/release/ee-sim")
    parser.add_argument("--seeds", default="2-9")
    parser.add_argument("--citizens", type=int, choices=range(1, 21), default=5)
    parser.add_argument("--jobs", type=int, default=8)
    parser.add_argument("--map", default="Continental")
    parser.add_argument("--size", default="Small")
    parser.add_argument("--analyze", action="store_true")
    parser.add_argument("--strict", action="store_true", help="fail on any missed arrival, split, stall or incomplete group")
    args = parser.parse_args()
    if not re.fullmatch(r"[a-zA-Z0-9_-]+", args.name):
        parser.error("invalid bench name")
    out = ROOT / "build/sim/bench" / args.name
    if not args.analyze:
        out.mkdir(parents=True)
        launch(args, out)
    summary = analyze(out)
    if args.strict and any(r["missed"] or r["outside_final"] or r["stalled"] or r["split"]
                           or r["split_final"] or r["intact"] != r["orders"] for r in summary.values()):
        sys.exit("movement regression criteria failed")


if __name__ == "__main__":
    main()
