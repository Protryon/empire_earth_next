"""Compare fleet assignments and individual location orders in matched live games."""
import argparse
from collections import Counter
import csv
import json
import math
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import copper
import pair
import path_bench
import path_screen
from raids import metrics


MAPS = {"sea": ("Small Islands", 10), "space": ("Planets Earth", 14)}
FIELDS = ("naval_tasks", *metrics.HELM_FIELDS, "low_progress_naval_tasks",
          "naval_worker_kills", "naval_boat_kills")
STEERING = ("moving_samples", "inward", "reverse", "near_pairs", "close_cross", "split", "split_close_goals")
SEARCH = ("calls", "steps", "repeat_steps", "late_steps")


def play(args, arm):
    folder = args.root / arm
    scripts = folder / "scripts"
    pair.prepare(scripts, None, common=args.variants / arm / "classic_lua")
    for domain, (name, epoch) in MAPS.items():
        command = [sys.executable, "-I", path_bench.__file__, "--exe", args.exe,
                   "--out", folder / domain, "--maps", name, "--engine", copper.ENGINES,
                   "--seconds", str(args.seconds), "--jobs", str(args.jobs), "--ai-trace",
                   "--seeds", *map(str, args.seeds), "--lobby", f"183=#{epoch}", "--lobby", "181=#4"]
        subprocess.run(command, env=copper.game_env(scripts.resolve()), check=True)


def sample(folder, run, domain, seconds):
    base = folder / run["stem"]
    game = json.loads(base.with_suffix(".json").read_text())
    setup = game["setup"]
    lobby = {c["control"]: c for c in setup["lobby"]}
    name, epoch = MAPS[domain]
    if (run["map"] != name or setup["seed"] != run["seed"] or game["exit_code"]
            or lobby[179]["line"] != name or lobby[183]["index"] != epoch or lobby[181]["index"] != 4
            or setup["game_seconds"] != seconds or game["game_ms"] != run["game_ms"]
            or game["game_ms"] < seconds * 1000):
        raise ValueError(f"unexpected or incomplete game at {base}")
    trace = base.with_suffix(".trace")
    copper.duel.check_seats(copper.duel.ai_scorecard.start_fields(trace), copper.ENGINES)
    counts = Counter()
    for seat in copper.SEATS:
        with trace.open(errors="replace") as stream:
            row = metrics.inspect(stream, seat, game["game_ms"])
        counts.update({k: row[k] for k in FIELDS})
    trips = [dict(r, seed=run["seed"]) for r in path_bench.trips(base.with_suffix(".csv"))
             if r["domain"] == domain]
    steering, _ = path_screen.fleets(path_bench.frames(base.with_suffix(".csv")))
    counts.update(steering[domain])
    # The search log covers the whole match, including the other domains.
    # Keep old captures usable without reporting partial sums as totals.
    search = base.with_suffix(".search")
    if search.is_file():
        profile = path_screen.profile(search, game["game_ms"] * .75)
        counts.update({k: profile[k] for k in SEARCH})
    else:
        counts["missing_search_logs"] += 1
    return counts, trips


def idle_retries(trips):
    """Count consecutive idle endings from one spot, even if the goal changes."""
    active = {}
    runs = retries = longest_ms = 0
    for r in trips:
        key = r["seed"], r["player"], r["unit"]
        previous = active.pop(key, None)
        if r["status"] != "ended" or r["next_activity"] != "Idle" or r["travel"] >= 0.25:
            continue
        pos = r["x"], r["y"]
        if previous is None or math.dist(previous[0], pos) >= 0.25:
            active[key] = pos, r["start_ms"], 1
            continue
        origin, start, count = previous
        active[key] = origin, start, count + 1
        runs += count == 1
        retries += 1
        # Includes gaps without an observed order. This measures the
        # span of retries, not how long the ship was continuously idle.
        longest_ms = max(longest_ms, r["start_ms"] + round(1000 * r["seconds"]) - start)
    return dict(motionless_retry_runs=runs, motionless_retries=retries, longest_retry_span_s=longest_ms / 1000)


def summarize(arm, domain, seed, counts, trips):
    tasks, reached = counts["naval_tasks"], counts["naval_reached"]
    if tasks != reached + sum(counts["naval_" + k] for k in ("replaced", "gone", "pending")):
        raise ValueError(f"unaccounted fleet task for {arm} {domain} {seed}")
    idle_orders = [r for r in trips if r["status"] == "ended" and r["next_activity"] == "Idle"]
    idle = Counter((r["seed"], r["unit"]) for r in idle_orders)
    # A blocked ship can receive dozens of short-lived orders. Report
    # that explicitly even if no single order lasts five seconds.
    motionless = [r for r in idle_orders if r["travel"] < 0.25]
    return dict(arm=arm, domain=domain, seed=seed, **{k: counts[k] for k in FIELDS},
                task_arrival_pct=round(100 * reached / tasks, 2) if tasks else None,
                mean_task_seconds=round(counts["naval_arrival_ms"] / (1000 * reached), 2) if reached else None,
                units=len({(r["seed"], r["unit"]) for r in trips}), idle_units=len(idle),
                most_idle_endings_per_unit=max(idle.values(), default=0),
                motionless_idle=len(motionless),
                motionless_idle_units=len({(r["seed"], r["unit"]) for r in motionless}),
                **idle_retries(trips), **path_bench.metrics(trips),
                **{k: counts[k] for k in STEERING}, **path_screen.steering_rates(counts),
                **{"match_" + k: None if counts["missing_search_logs"] else counts[k] for k in SEARCH})


def rows(args):
    for domain in MAPS:
        for arm in args.arms:
            folder = args.root / arm / domain
            runs = json.loads((folder / "runs.json").read_text())
            if sorted(r["seed"] for r in runs) != sorted(args.seeds):
                raise ValueError(f"unexpected seeds in {folder}")
            total, all_trips = Counter(), []
            for run in runs:
                counts, trips = sample(folder, run, domain, args.seconds)
                total.update(counts)
                all_trips.extend(trips)
                yield summarize(arm, domain, run["seed"], counts, trips)
            if total["naval_tasks"] and not (total["naval_moves"] or total["naval_reached"]):
                raise ValueError(f"missing fleet observer in {folder}")
            yield summarize(arm, domain, "ALL", total, all_trips)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--exe", type=Path)
    parser.add_argument("--variants", type=Path, help="output from raids/prepare.py --fixes")
    parser.add_argument("--arms", nargs="+", default=["probe", "fixes"])
    parser.add_argument("--seeds", type=int, nargs="+", default=[2, 5, 7])
    parser.add_argument("--seconds", type=int, default=1200)
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--analyze", action="store_true", help="read existing path_bench traces")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("use distinct seeds")
    if not args.analyze:
        if not args.variants or not args.exe:
            parser.error("live runs need --exe and --variants")
        for arm in args.arms:
            play(args, arm)
    results = list(rows(args))
    output = args.output or args.root / "fleets.csv"
    with output.open("w", newline="") as stream:
        writer = csv.DictWriter(stream, results[0].keys(), lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)
    print(output)


if __name__ == "__main__":
    main()
