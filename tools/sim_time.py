"""TEST ONLY (Windows): do two or more EE-SIM.exe builds differ in speed? (Linux: tools/sim_perf.py cost.)

  python -I tools/sim_time.py BASE_EXE EXE [EXE ...] [--data TREE] [--seeds 16,18] [--rounds 3] [--jobs 1]
      [--pair] [--game-seconds 1800] [-- EE-SIM options]

It plays the same seeded games with every exe and prints, against BASE_EXE, the processor time of the whole process, the
wall time of the game itself and the wall time of the run. The builds take turns within a round, and every other round
runs in the opposite order, so a slow drift of the machine's load hits them alike. The change is the median over the
pairs of the same seed and round; the spread beside it is the pairs' own. A change smaller than the spread is noise:
play more rounds. Processor time moves far less than wall time while other work runs, but it is not free of it (the
cores share caches and clock).

--pair plays each EXE at the same time as BASE_EXE, on the same seed, and compares only the two: whatever else the
machine does hits both alike, so it finds a change of 1-2% on a busy machine, where the turns above can be off by tens
of percent. Its result is the median and the mean of the pairs with the mean's standard error; play at least 4 rounds,
and take a change under twice that error for noise. (Both builds share the caches, so its seconds are higher than a
lone game's; read only the ratio.)

--jobs N plays N games of one build at once, as the AI benches do: that shows what a build costs when the games compete
for memory. The rest (difficulty, map, engines, no cheats) is Classic against Classic; options after -- replace it.

The games must be the same game: it fails when a report's samples differ from BASE_EXE's (tools/sim_oracle.py compares
the games themselves). Results: build/sim/time/<time>.json.
"""
import argparse
import concurrent.futures
import ctypes
import ctypes.wintypes as wt
import json
import pathlib
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import sim  # noqa: E402

GAME = ["--ai", "2", "--map-size", "Small", "--difficulty", "Hard", "--engine", "classic,classic", "--cheats", "none",
        "--personality", "balanced"]
MEASURES = ("cpu", "game", "run")


def processor_seconds(process):
    """user and kernel time of an ended process"""
    times = [wt.FILETIME() for _ in range(4)]
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    if not k32.GetProcessTimes(wt.HANDLE(int(process._handle)), *map(ctypes.byref, times)):
        raise ctypes.WinError(ctypes.get_last_error())
    return sum((t.dwHighDateTime << 32 | t.dwLowDateTime) / 1e7 for t in times[2:])


def play(exe, stage, seed, args, out):
    report = out / f"{stage.name}.json"
    cfg = stage / "config.yaml"
    cfg.unlink(missing_ok=True)
    start = time.perf_counter()
    process = subprocess.Popen(sim.command(exe, stage, ["--seed", str(seed), *args, "--report", str(report)], cfg),
                               stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, errors="replace")
    err = process.communicate()[1]
    run = time.perf_counter() - start
    if process.returncode:
        sys.exit(f"{exe} seed {seed}: exit code {process.returncode}\n{err[-2000:]}")
    r = json.loads(report.read_text(encoding="utf-8"))
    samples = [{k: v for k, v in sample.items() if k != "wall"} for sample in r["samples"]]
    return dict(cpu=processor_seconds(process), game=r["wall_phases"]["game"], run=run), (r["pt"], samples)


def play_pairs(exes, stages, seeds, rounds, args, out):
    """every exe but the first beside the first, both at once; the two stages change hands every round"""
    runs = []
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for k, exe in enumerate(exes[1:], 1):
            for round_ in range(rounds):
                for seed in seeds:
                    where = stages[::-1] if round_ % 2 else stages
                    base, new = pool.map(lambda e, s: play(e, s, seed, args, out), (exes[0], exe), where)
                    if base[1] != new[1]:
                        sys.exit(f"seed {seed}: {exe} played another game")
                    runs.append(dict(round=round_, seed=seed, exe=k, base=base[0], new=new[0]))
                    print(f"round {round_ + 1} seed {seed} {exe.name}: " + ", ".join(
                        f"{m} {base[0][m]:.1f} -> {new[0][m]:.1f} s" for m in MEASURES), flush=True)
    for k, exe in enumerate(exes[1:], 1):
        line = [f"{exe.name:<24}"]
        for m in MEASURES:
            change = [(r["new"][m] / r["base"][m] - 1) * 100 for r in runs if r["exe"] == k]
            error = statistics.stdev(change) / len(change) ** 0.5 if len(change) > 1 else float("nan")
            line.append(f"{m} median {statistics.median(change):+.1f}% mean {statistics.mean(change):+.1f}% "
                        f"+-{error:.1f}")
        print("  ".join(line))
    return runs


def save(exes, args, jobs, pair, runs):
    out = ROOT / "build" / "sim" / "time" / (time.strftime("%Y%m%d-%H%M%S") + ".json")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(dict(exes=list(map(str, exes)), args=args, jobs=jobs, pair=pair, runs=runs), indent=1))
    print(f"-> {out}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0], epilog=__doc__.split("\n", 2)[2],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("exes", nargs="+", type=pathlib.Path, metavar="EXE")
    ap.add_argument("--data", default="open", help="open (default: build/open_data/tree) or a tree directory")
    ap.add_argument("--seeds", default="16,18")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--jobs", type=int, default=1)
    ap.add_argument("--pair", action="store_true", help="play each EXE at the same time as BASE_EXE")
    ap.add_argument("--game-seconds", type=int, default=1800)
    argv = sys.argv[1:]
    cut = argv.index("--") if "--" in argv else len(argv)
    a = ap.parse_args(argv[:cut])
    if sys.platform != "win32":
        sys.exit("this reads Windows process times; on Linux: tools/sim_perf.py cost")
    if a.pair and (a.jobs != 1 or len(a.exes) < 2):
        ap.error("--pair needs BASE_EXE and another EXE, and no --jobs")
    exes = [e.resolve(strict=True) for e in a.exes]
    args = [*(argv[cut + 1:] or GAME), "--game-seconds", str(a.game_seconds)]
    seeds = [int(s) for s in a.seeds.split(",")]
    stages = [sim.prepare(a.data, f"time{k}") for k in range(2 if a.pair else a.jobs)]
    if a.pair:
        with tempfile.TemporaryDirectory() as tmp:
            save(exes, args, a.jobs, True, play_pairs(exes, stages, seeds, a.rounds, args, pathlib.Path(tmp)))
        return
    runs, games = [], {}
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for round_ in range(a.rounds):
            for seed in seeds:
                order = list(enumerate(exes))
                for k, exe in order[::-1] if round_ % 2 else order:
                    done = list(pool.map(lambda stage: play(exe, stage, seed, args, pathlib.Path(tmp)), stages))
                    for _, game in done:
                        if games.setdefault(seed, game) != game:
                            sys.exit(f"seed {seed}: {exe} played another game")
                    times = {m: statistics.mean(d[0][m] for d in done) for m in MEASURES}
                    runs.append(dict(round=round_, seed=seed, exe=k, **times))
                    print(f"round {round_ + 1} seed {seed} {exe.name}: " +
                          ", ".join(f"{m} {times[m]:.1f} s" for m in MEASURES), flush=True)
    by = {(r["round"], r["seed"], r["exe"]): r for r in runs}
    for k, exe in enumerate(exes):
        line = [f"{exe.name:<24}"]
        for m in MEASURES:
            pairs = [(by[r, s, k][m] / by[r, s, 0][m] - 1) * 100 for r in range(a.rounds) for s in seeds]
            mean = statistics.mean(x[m] for x in runs if x["exe"] == k)
            line.append(f"{m} {mean:6.1f} s" + (f" {statistics.median(pairs):+5.1f}% ({min(pairs):+.1f}..{max(pairs):+.1f})" if k else ""))
        print("  ".join(line))
    save(exes, args, a.jobs, False, runs)


if __name__ == "__main__":
    main()
