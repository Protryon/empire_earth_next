"""Compare two ee-sim builds on a verified Classic save, swapping Linux CPUs after each pass."""
import argparse
import csv
import json
import os
from pathlib import Path
import sys
import time
from types import SimpleNamespace


def timed(duel, source, save, config, record, data, exe, out, cpu):
    import resource

    os.sched_setaffinity(0, {cpu})
    out.mkdir()
    seed, = config["seeds"]
    args = SimpleNamespace(seed=seed, seconds=config["seconds"], exe=exe, data=data,
                           resources=config.get("resources", "low"))
    start = time.monotonic()
    report = duel.simulate(args, out, source / "scripts", load=save)
    elapsed = time.monotonic() - start
    child = resource.getrusage(resource.RUSAGE_CHILDREN)
    duel.copper.check_load(source, out, record["at_ms"], seats=(1, 2), engines=duel.ENGINES)
    ticks = duel.copper.compare(source, out)
    expected = duel.copper.read_result(source)
    if ticks != record["ticks"] or any(report[k] != expected[k] for k in ("game_ms", "outcome", "winners")):
        raise ValueError(f"replay changed length or outcome in {out}")
    return dict(seed=seed, build=duel.copper.digest(exe), affinity=cpu, start_ms=record["at_ms"],
                end_ms=report["game_ms"], ticks=ticks, wall_game=report["wall_seconds_game"],
                wall=report["wall_seconds"], launch_roundtrip=round(elapsed, 3),
                cpu=round(child.ru_utime + child.ru_stime, 3), peak_kib=child.ru_maxrss)


def compare(args):
    # Use the same Python runner and data overlays as the original duel.
    sys.path.insert(0, str(args.runner.resolve() / "tools/classic_ai"))
    import local_trial
    config, _, save, record = local_trial.checkpoint(args.source, args.at_ms, args.source_exe or args.before,
                                                     args.data, incumbent=args.incumbent)
    args.out.mkdir(parents=True)
    rows = []
    for repeat in range(1, args.rounds + 1):
        jobs = []
        for i, (name, exe) in enumerate((("before", args.before), ("after", args.after))):
            cpu = args.cpus[(i + repeat - 1) % 2]
            out = args.out / f"{repeat}-{name}"
            pid = os.fork()
            if pid:
                jobs.append((pid, out))
                continue
            row = timed(local_trial.duel, args.source, save, config, record, args.data, exe, out, cpu)
            (out / "timing.json").write_text(json.dumps(dict(repeat=repeat, version=name, **row)) + "\n")
            sys.exit(0)
        # Join both children even when the first replay failed.
        status = [os.waitpid(pid, 0)[1] for pid, _ in jobs]
        if any(status):
            raise RuntimeError(f"failed timing pass {repeat} in {args.out} ({status})")
        rows.extend(json.loads((out / "timing.json").read_text()) for _, out in jobs)
    with (args.out / "timing.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    for col in ("wall_game", "wall", "cpu"):
        a, b = (sum(r[col] for r in rows if r["version"] == side) for side in ("before", "after"))
        print(rows[0]["seed"], col, f"{a:.2f} -> {b:.2f} seconds, {a / b - 1:+.2%} throughput")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--source", type=Path, required=True, help="verified local_duel directory with no candidate")
    p.add_argument("--at-ms", type=int, required=True, help="requested save time")
    p.add_argument("--source-exe", type=Path, help="original ee-sim used for the save (defaults to --before)")
    p.add_argument("--before", type=Path, required=True, help="first ee-sim to test")
    p.add_argument("--after", type=Path, required=True, help="second ee-sim to test")
    p.add_argument("--rounds", type=int, default=2, help="even number of paired passes per save")
    p.add_argument("--incumbent", type=Path, help="original Classic scripts used for the save")
    p.add_argument("--runner", type=Path, default=Path(__file__).resolve().parents[2])
    p.add_argument("--data", default="build/data-root")
    p.add_argument("--cpus", type=int, nargs=2, required=True)
    args = p.parse_args()
    if args.rounds <= 0 or args.rounds % 2:
        p.error("--rounds must be a positive even number")
    if not hasattr(os, "sched_setaffinity") or len(set(args.cpus)) != 2 or not set(args.cpus) <= os.sched_getaffinity(0):
        p.error("provide two distinct CPUs available for Linux affinity")
    compare(args)
