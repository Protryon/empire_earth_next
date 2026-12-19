"""Rank idle and stalled trips, fleet steering events and repeated A* calls."""
import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import csv
import itertools
import json
import math
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import path_bench as bench


def delta(a, b):
    return a[0] - b[0], a[1] - b[1]


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1]


def crosses(a, b, c, d):
    def side(p, q, r):
        x, y = delta(q, p)
        u, v = delta(r, p)
        return x * v - y * u
    return side(a, b, c) * side(a, b, d) < 0 and side(c, d, a) * side(c, d, b) < 0


def closest_gap(a, p, b, q):
    """Minimum simultaneous separation if both ships move linearly between samples."""
    offset = delta(a, b)
    velocity = delta(delta(p, a), delta(q, b))
    speed2 = dot(velocity, velocity)
    t = min(1., max(0., -dot(offset, velocity) / speed2)) if speed2 else 0.
    return math.hypot(offset[0] + t * velocity[0], offset[1] + t * velocity[1])


def connected(points):
    rest = list(points)
    stack = [rest.pop()]
    while stack:
        p = stack.pop()
        for q in rest.copy():
            if math.dist(p, q) <= 6:
                rest.remove(q)
                stack.append(q)
    return not rest


def candidates(stable, previous, points):
    """Pairs whose swept bounds can come within two tiles, in roster order."""
    if len(stable) < 24:
        yield from itertools.combinations(stable, 2)
        return
    bounds = []
    for index, uid in enumerate(stable):
        x, y = previous[uid][1]
        tx, ty = points[uid]
        bounds.append((min(x, tx), max(x, tx), min(y, ty), max(y, ty), index))
    active, pairs = [], []
    for left, right, low, high, index in sorted(bounds):
        active = [r for r in active if r[0] + 2 >= left]
        for _, bottom, top, other in active:
            if bottom <= high + 2 and low <= top + 2:
                pairs.append((min(index, other), max(index, other)))
        active.append((right, low, high, index))
    for i, j in sorted(pairs):
        yield stable[i], stable[j]


def fleets(frames):
    previous, history = {}, {}
    counts, events = defaultdict(Counter), []
    for ms, rows in frames:
        groups = defaultdict(dict)
        current = {}
        for uid, r in rows.items():
            if len(r) < 9 or r[5] not in ("sea", "space") or r[8] == "0":
                continue
            group = r[5], r[6], r[8]
            order = group, tuple(r[2:5])
            p = float(r[0]), float(r[1])
            groups[group][uid] = p
            old = previous.get(uid)
            v = delta(p, old[1]) if old and old[0] == order else None
            current[uid] = order, p, v
        active = {}
        for group, points in groups.items():
            if len(points) < 2:
                continue
            domain = group[0]
            stats = counts[domain]
            stats["group_samples"] += 1

            def flag(event, uid, peer=None):
                stats[event] += 1
                gap = None
                if peer is not None:
                    gap = round(closest_gap(previous[uid][1], points[uid], previous[peer][1], points[peer]), 3)
                events.append(dict(domain=domain, ms=ms, event=event, unit=uid, peer=peer,
                                   estimated_gap=gap))

            key = group, frozenset((i, current[i][0]) for i in points)
            if connected(points.values()):
                active[key] = None
            elif key in history:
                start = history[key]
                if start is None:
                    start = ms
                if start >= 0 and ms - start >= 5000:
                    flag("split", min(points))
                    goals = [tuple(map(float, rows[i][3:5])) for i in points]
                    if connected(goals):
                        stats["split_close_goals"] += 1
                    start = -1
                active[key] = start
            stable = [i for i in points if current[i][2] is not None]
            neighbors = defaultdict(list)
            for i, j in candidates(stable, previous, points):
                a, b = previous[i][1], previous[j][1]
                p, q = points[i], points[j]
                # Count each moving pair once per interval of close traffic.
                # Include approaches from outside the radius in the denominator.
                gap = closest_gap(a, p, b, q)
                if gap <= 2 and a != p and b != q:
                    stats["near_pairs"] += 1
                if crosses(a, p, b, q):
                    flag("cross", i, j)
                    if gap < .25:
                        stats["close_cross"] += 1
                if math.dist(p, q) <= 2:
                    neighbors[i].append(j)
                    neighbors[j].append(i)
                    if math.dist(a, b) > 2:
                        flag("converge", i, j)
            for i in stable:
                old, new = previous[i][2], current[i][2]
                if old is None or min(math.hypot(*old), math.hypot(*new)) < .2:
                    continue
                stats["moving_samples"] += 1
                if dot(old, new) < -.5 * math.hypot(*old) * math.hypot(*new):
                    flag("reverse", i)
                for j in neighbors[i]:
                    offset = delta(previous[j][1], previous[i][1])
                    gap = math.dist(points[i], points[j])
                    if (gap <= 2 and gap + .2 < math.hypot(*offset)
                            and dot(old, offset) <= 0 < dot(new, offset)):
                        flag("inward", i, j)
                        break
        previous, history = current, active
    return counts, events


def steering_rates(stats):
    n = stats["moving_samples"]
    rates = {key + "_per_1000": round(1000 * stats[key] / n, 2) if n else None
             for key in ("inward", "reverse")}
    pairs = stats["near_pairs"]
    rates["close_cross_per_1000_pairs"] = round(1000 * stats["close_cross"] / pairs, 2) if pairs else None
    return rates


def profile(path, late):
    previous, times = {}, []
    repeats = repeat_steps = repeat_nearest = steps = late_calls = late_steps = 0
    work_by_unit = Counter()
    late_routes = Counter()
    resumed_calls = resumed_steps = late_resumed_steps = 0
    with path.open() as f:
        for row in csv.reader(f):
            ms, uid, bounded, fresh, x, y, tx, ty, work, ns, nearest = map(int, row)
            steps += work
            times.append(ns)
            if not fresh:
                resumed_calls += 1
                resumed_steps += work
            if ms >= late:
                late_routes[uid, x, y, tx, ty] += work
                if not fresh:
                    late_resumed_steps += work
                late_calls += 1
                late_steps += work
                work_by_unit[uid] += work
            if fresh and uid:
                key = bounded, x, y, tx, ty
                if uid in previous and previous[uid][0] == key and ms - previous[uid][1] <= 2000:
                    repeats += 1
                    repeat_steps += work
                    repeat_nearest += nearest
                previous[uid] = key, ms
    times.sort()
    top_unit, top_steps = work_by_unit.most_common(1)[0] if work_by_unit else (None, 0)
    route, route_steps = late_routes.most_common(1)[0] if late_routes else ((), 0)
    return dict(calls=len(times), steps=steps, resumed_calls=resumed_calls, resumed_steps=resumed_steps,
                late_resumed_steps=late_resumed_steps, busiest_late_route=route, busiest_late_route_steps=route_steps,
                repeat_2s=repeats, repeat_steps=repeat_steps,
                repeat_nearest=repeat_nearest, late_calls=late_calls, late_steps=late_steps,
                busiest_late_unit=top_unit, busiest_late_steps=top_steps,
                total_ms=round(sum(times)/1e6, 2), p95_us=times[math.ceil(.95*len(times))-1]/1000 if times else None)


def hotspots(rows):
    groups = defaultdict(list)
    for r in rows:
        if r["status"] == "ended" and r["next_activity"] == "Idle":
            groups[(r["map"], r["seed"], r["domain"], r["unit"])].append(r)
    results = []
    for (name, seed, domain, uid), group in groups.items():
        worst = max(group, key=lambda r: r["remaining"])
        results.append(dict(map=name, seed=seed, domain=domain, unit=uid, kind=worst["kind"],
                            idle=len(group), impassable=sum(r["passable"] == 0 for r in group),
                            remaining=worst["remaining"], start_ms=worst["start_ms"]))
    return sorted(results, key=lambda r: (r["idle"], r["remaining"]), reverse=True)


def screen(folders, out):
    out.mkdir(parents=True, exist_ok=True)
    trips, suspects, events, searches, fleet = [], [], [], [], []
    for folder in folders:
        for run in json.loads((folder / "runs.json").read_text()):
            key = dict(map=run["map"], seed=run["seed"])
            trace = folder / (run["stem"] + ".csv")
            for r in bench.trips(trace):
                trips.append(r)
                if (r["next_activity"] == "Idle" and r["status"] == "ended") or r["longest_stop_s"] >= 5:
                    suspects.append(dict(**key, **r))
            counts, flags = fleets(bench.frames(trace))
            events.extend(dict(**key, **e) for e in flags)
            for domain, stats in counts.items():
                fleet.append(dict(**key, domain=domain, **steering_rates(stats), **{k: stats[k] for k in
                                  ("group_samples", "moving_samples", "inward", "converge", "cross", "close_cross", "near_pairs", "reverse", "split", "split_close_goals")}))
            search = trace.with_suffix(".search")
            if search.exists():
                searches.append(dict(**key, **profile(search, run["game_ms"] * .75)))
    suspects.sort(key=lambda r: (r["next_activity"] == "Idle", r["longest_stop_s"], r["remaining"]), reverse=True)
    bench.table(out / "hotspots.csv", hotspots(suspects))
    searches.sort(key=lambda r: r["late_steps"], reverse=True)
    fleet.sort(key=lambda r: r["inward"] + r["cross"] + r["split"] + r["reverse"], reverse=True)
    for name, rows in (("suspects", suspects), ("events", events), ("searches", searches), ("fleet", fleet)):
        bench.table(out / (name + ".csv"), rows)
    summary = [dict(domain=d, **bench.metrics([r for r in trips if r["domain"] == d])) for d in bench.DOMAINS]
    bench.table(out / "summary.csv", summary)
    for r in summary:
        print(r["domain"], r["arrived"], r["idle"], r["navigation_pct"], r["median_progress_tiles_s"])
        if r["domain"] in ("sea", "space"):
            pooled = Counter()
            for row in fleet:
                if row["domain"] == r["domain"]:
                    pooled.update({k: v for k, v in row.items() if isinstance(v, int) and k != "seed"})
            print(dict(pooled, **steering_rates(pooled)))


def sweep(exe, out, jobs):
    """Keep successful games and log failed seeds even when one worker sees a panic."""
    out = out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    games = [(name, seed) for seed in range(1, 21) for name in ("Small Islands", "Continental")]
    games += [("Planets Earth", seed) for seed in range(1, 11)]

    def worker(slot):
        completed, failures = [], []
        for i in range(slot, len(games), jobs):
            name, seed = games[i]
            space = name == "Planets Earth"
            opts = SimpleNamespace(data="open", exe=exe, engine="classic", ai_trace=False,
                                   seconds=1200 if space else 600, lobby=["183=#14" if space else "183=#10", "181=#4"])
            try:
                completed.extend(bench.run_slot(opts, out, slot, [(i, name, seed)]))
            except (subprocess.CalledProcessError, RuntimeError, ValueError, OSError) as err:
                failures.append(dict(map=name, seed=seed, log=f"run-{i}.log", error=str(err)))
        return completed, failures

    with ThreadPoolExecutor(jobs) as pool:
        results = list(pool.map(worker, range(jobs)))
    runs = [r for ok, _ in results for r in ok]
    failed = [r for _, errors in results for r in errors]
    (out / "runs.json").write_text(json.dumps(sorted(runs, key=lambda r: int(r["stem"][4:])), indent=2))
    bench.table(out / "failures.csv", failed)
    return len(failed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="*", help="existing path_bench output directories")
    parser.add_argument("--sweep", type=Path, metavar="EXE", help="run 50 matches with this EE-SIM executable")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if bool(args.sweep) == bool(args.folders) or args.jobs < 1:
        parser.error("provide either --sweep EXE or trace directories, and positive --jobs")
    failed = sweep(args.sweep, args.out, args.jobs) if args.sweep else 0
    screen(args.folders or [args.out], args.out)
    if failed:
        sys.exit(f"{failed} games failed, see failures.csv")
