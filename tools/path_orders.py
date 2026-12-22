"""Replay isolated local-player moves through the EE-SIM input queue."""
import argparse
import csv
import json
import math
import os
from pathlib import Path
import subprocess
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import path_bench as bench
import sim

LAND = "Continental"
SEA = "Small Islands"
SPACE = "Planets Earth"
KINDS = {LAND: (20, "inf01_clubman"), SEA: (119, "s11_bismarck_battleship"),
         SPACE: (757, "sp15_space_corvette")}


def run(exe, folder, name, terrain, count=0, start=(0, 0), target=(0, 0), obstacles=(), seed=2, seconds=360):
    folder = folder.resolve()
    scripts = folder / name / "classic_lua"
    scripts.mkdir(parents=True, exist_ok=True)
    kind, unit = KINDS[terrain]
    spawns = list(obstacles)
    if count:
        grid = folder / ("grid-" + str(kind) + ".units")
        if not grid.exists():
            run(exe, folder, grid.stem, terrain, seed=seed)
        with grid.open() as f:
            tiles = [tuple(map(int, row)) for row in csv.reader(f)]
            # Test spawning bypasses normal placement. A one-tile hole
            # surrounded by trees has no legal first step (seed 2, 54,37).
            free = {(x, y) for x, y, t, n in tiles if not n and t in (0, 6)}
            empty = [(x, y) for x, y, t, n in tiles
                     if not n and t == {LAND: 0, SEA: 1, SPACE: 12}[terrain]
                     and (terrain != LAND or any(pt in free for pt in
                          ((x-1, y), (x+1, y), (x, y-1), (x, y+1))))
                     and (terrain == LAND or (x % 2 == 0 and y % 2 == 0))
                     and all(math.dist((x, y), (ox, oy)) >= 3 for _, ox, oy in obstacles)]
        empty.sort(key=lambda pos: math.dist(pos, start))
        spawns.extend((unit, x, y) for x, y in empty[:count])
    entries = ",".join(f'{{"{typ}",{x},{y}}}' for typ, x, y in spawns)
    (scripts / "main.lua").write_text("""
local objects = {""" + entries + """}
local M = {}
function M.init(view, mem)
    ai.reflex{militia=false, danger=false}
    mem.i = 1
end
function M.step(view, mem)
    if view.player ~= 2 then return {} end
    for i=1,24 do
        local o = objects[mem.i]
        if not o then break end
        ai.test_spawn(o[1], o[2], o[3], 1)
        mem.i = mem.i + 1
    end
    return {}
end
return M
""")
    stage = sim.prepare("open", "orders-" + name)
    cfg = stage / "config.yaml"
    cfg.unlink(missing_ok=True)
    report = folder / (name + ".json")
    report.unlink(missing_ok=True)
    trace = folder / (name + ".csv")
    opts = ["--seed", str(seed), "--ai", "2", "--map-type", terrain, "--game-seconds",
            str(seconds if count else 3), "--engine", "classic_lua", "--report", str(report),
            "--quiet", "--lobby", "183=#14", "--lobby", "181=#4", "--ai-trace",
            "--trace", str(trace.with_suffix(".trace"))]
    env = dict(os.environ, EE_AI_SCRIPTS=str(scripts.parent), EE_AI_TEST_SPAWN="1",
               EE_PATH_TRACE=str(trace), EE_PATH_ORDER=f"{kind},{count},{target[0]},{target[1]},0")
    with trace.with_suffix(".log").open("w") as log:
        subprocess.run(sim.command(exe.resolve(), stage, opts, cfg), env=env, stdout=log,
                       stderr=subprocess.STDOUT, check=True, timeout=240)
    data = json.loads(report.read_text())
    actual_map = next(c["line"] for c in data["setup"]["lobby"] if c["control"] == 179)
    if data["exit_code"] or actual_map != terrain or data["setup"]["seed"] != seed:
        raise RuntimeError(report)
    if count and data["game_ms"] < seconds * 1000:
        raise RuntimeError(f"{name} ended before the observation window")
    if count:
        return measure(trace, count, target)


def cases(stress=False):
    # Read the same map with both computer seats present. Spawning directly
    # onto a tree or water produces artificial early order cancellations.
    regular = [
        ("solo", LAND, 1, (62, 43), (36, 48), ()),
        ("bridge", LAND, 50, (60, 43), (36, 48), ()),
        ("gate", LAND, 100, (59, 44), (36, 48),
         [("b_wall_palisades", 51, y) for y in range(41, 48) if y not in (44, 45)]
         + [("b_gate_palisades", 51, 44)]),
        ("forest", LAND, 100, (61, 44), (57, 75), ()),
        ("base", LAND, 200, (61, 44), (79, 64),
         [("b_barracks", x, y) for x in (67, 73, 79) for y in (51, 57)]),
        ("maximum", LAND, 252, (61, 44), (79, 64), ()),
        ("sea", SEA, 20, (24, 69), (86, 71), ()),
        ("space", SPACE, 20, (10, 56), (103, 56), ()),
    ]
    if stress:
        return [(label + str(n), terrain, n, start, end, obstacles)
                for n in (100, 252)
                for label, terrain, _, start, end, obstacles in regular[-2:]]
    return regular


def measure(trace, count, target):
    import path_screen
    positions, goals, arrivals, last = {}, {}, {}, {}
    kind = next((KINDS[c[1]][0] for c in cases() + cases(True) if c[0] == trace.stem), None)
    grid = trace.with_name(f"grid-{kind}.units")
    tiles = None
    if grid.exists():
        with grid.open() as f:
            tiles = {(int(x), int(y)) for x, y, *_ in csv.reader(f)}
    clicked = tuple(v + .5 for v in target)
    sent = None
    with trace.with_suffix(".units").open() as f:
        for row in csv.reader(f):
            if row[0] == "order":
                sent = int(row[1])
            elif sent is None:
                positions[int(row[1])] = tuple(map(float, row[2:4]))
            else:
                last[int(row[1])] = tuple(map(float, row[2:4]))
    if sent is None or len(positions) != count:
        raise ValueError(f"{trace.stem}: order missing or wrong roster ({len(positions)}/{count})")
    tracking = set()
    for ms, frame in bench.frames(trace):
        if ms <= sent:
            continue
        for uid, r in frame.items():
            if uid not in positions:
                continue
            if len(r) >= 9 and uid not in goals:
                goals[uid] = tuple(map(float, r[3:5]))
                tracking.add(uid)
            if uid in tracking:
                if len(r) >= 9 and tuple(map(float, r[3:5])) != goals[uid]:
                    tracking.remove(uid)
                    continue
                if r[2] != "removed" and math.dist(goals[uid], tuple(map(float, r[:2]))) <= bench.ARRIVAL:
                    arrivals.setdefault(uid, (ms - sent)/1000)
                if r[2] in ("ended", "removed"):
                    tracking.remove(uid)
    assigned_tiles = {i: (math.floor(x), math.floor(y)) for i, (x, y) in goals.items()}
    outside = None if tiles is None else sum(p not in tiles for p in assigned_tiles.values())
    speeds = sorted(math.dist(positions[i], goals[i])/t for i, t in arrivals.items())
    stats, events = path_screen.fleets(bench.frames(trace))
    fleet = {k: sum(c[k] for c in stats.values()) for k in
             ("moving_samples", "inward", "converge", "cross", "close_cross", "near_pairs", "reverse", "split", "split_close_goals")}
    bench.table(trace.with_suffix(".events.csv"), events)
    bench.table(trace.with_suffix(".results.csv"), [
        dict(unit=i, start=p, goal=goals.get(i), final=last.get(i), arrival_s=arrivals.get(i),
             final_click_distance=round(math.dist(clicked, last[i]), 3) if i in last else None)
        for i, p in positions.items()])
    # The regular stress cap is game time. Arrival durations start at
    # dispatch, which can be several seconds into the simulation.
    by_420 = sum(t <= (420000 - sent) / 1000 for t in arrivals.values()) if ms >= 420000 else None
    return dict(case=trace.stem, count=count, assigned=len(goals), arrived=len(arrivals),
                order_ms=sent, last_sample_ms=ms, arrived_by_420s=by_420,
                completion_s=max(arrivals.values()) if len(arrivals) == count else None,
                off_map=outside, duplicate_tiles=len(goals)-len(set(assigned_tiles.values())),
                completion_pct=round(100*len(arrivals)/count, 1),
                median_progress_tiles_s=round(statistics.median(speeds), 3) if speeds else None,
                **fleet, **path_screen.steering_rates(fleet),
                **path_screen.profile(trace.with_suffix(".search"), .75*ms))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=sim.DEFAULT_EXE)
    parser.add_argument("--out", type=Path, default=sim.ROOT / "build/path-orders")
    parser.add_argument("--analyze", action="store_true")
    parser.add_argument("--seconds", type=int, help="override the observation window for live runs")
    parser.add_argument("--stress", action="store_true", help="run 100 and 252 ship moves over 420 seconds")
    parser.add_argument("--case", choices=[c[0] for c in cases() + cases(True)], action="append")
    args = parser.parse_args()
    rows = []
    if args.seconds is not None and (args.seconds <= 0 or args.analyze):
        parser.error("--seconds needs a positive window and a live run")
    stress = cases(True)
    for case in (cases() + stress if args.case else cases(args.stress)):
        name, terrain, count, start, target, obstacles = case
        if args.case and name not in args.case:
            continue
        if args.analyze:
            result = measure(args.out / (name + ".csv"), count, target)
        else:
            result = run(args.exe, args.out, *case, seconds=args.seconds or (420 if case in stress else 360))
        print(result, flush=True)
        rows.append(result)
    bench.table(args.out / "orders.csv", rows)
    failures = sum(r["count"] - r["arrived"] for r in rows)
    if failures:
        sys.exit(f"{failures} units missed their assigned slots, see *.results.csv")
