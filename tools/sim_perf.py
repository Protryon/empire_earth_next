"""TEST ONLY: what the headless simulation costs, with Linux perf (Windows: tools/sim_profile.py).

  python -I tools/sim_perf.py cost BASE_EXE [EXE ...] [--seeds 2,3] [--game-seconds 900] [--sudo]
  python -I tools/sim_perf.py profile [--exe EXE | --build] [--sudo] [--from 600] [--seconds 15] [-- EE-SIM options]

`cost` plays the oracle's game (tools/sim_oracle.py: 2 computer players, Hard, no cheats) with each exe and prints the
user-mode instructions a tick takes, and the change from BASE_EXE. Unlike a time, the count hardly moves with the
machine's load, so builds can be compared while other work runs. It does not see cache misses or lock waits: confirm a
claimed speedup with a timed run on an idle machine. The exes must play the same game: it fails when the ticks differ
(compare the games themselves with tools/sim_oracle.py). An exe's name must start with ee-sim.

`profile` samples a game from --from game seconds on, for --seconds of wall time (the game's end cuts it short), and
writes to build/sim/perf/<time>/: perf.data, self.txt (functions by their own time) and inclusive.txt (with their
callees). --build makes an ee-sim with frame pointers first, in build/perf (the call stacks, so inclusive.txt, need
them; a second build of everything). The options after -- are EE-SIM's (default: the oracle's seed 2, 45 minutes).

perf needs kernel.perf_event_paranoid at 2 or less, or --sudo (only perf runs as root, not the game).
"""
import argparse
import concurrent.futures
import json
import os
import pathlib
import shutil
import subprocess
import sys
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import sim  # noqa: E402

GAME = ["--difficulty", "Hard", "--cheats", "none"]


def check_perf(sudo):
    if sys.platform != "linux":
        sys.exit("this uses Linux perf; on Windows: tools/sim_profile.py")
    if not shutil.which("perf"):
        sys.exit("perf is missing (Debian: linux-perf; Ubuntu: linux-tools-generic)")
    paranoid = int(pathlib.Path("/proc/sys/kernel/perf_event_paranoid").read_text())
    if paranoid > 2 and not sudo and os.geteuid() != 0:
        sys.exit(f"kernel.perf_event_paranoid is {paranoid}: run with --sudo, or lower it to 2")


def instructions(text):
    """perf stat -x, output -> the instructions:u count"""
    for line in text.splitlines():
        fields = line.split(",")
        if len(fields) > 2 and fields[2].startswith("instructions"):
            return int(fields[0])   # "<not supported>" raises: no hardware counter (a virtual machine)
    raise ValueError(f"no instructions count in {text!r}")


def count(exe, seed, seconds, sudo, out):
    """One game in its own stage -> (ticks, instructions)"""
    slot = f"cost-{os.getpid()}-{threading.get_ident()}"
    report, stat = out / f"{slot}.json", out / f"{slot}.stat"
    try:
        stage = sim.prepare("open", slot)
        args = ["--seed", seed, *GAME, "--game-seconds", seconds, "--report", report, "--trace", os.devnull]
        game = sim.command(exe, stage, [str(a) for a in args])
        if sudo:   # back to this user for the game itself
            game = ["setpriv", f"--reuid={os.getuid()}", f"--regid={os.getgid()}", "--init-groups", *game]
        r = subprocess.run([*(["sudo", "--preserve-env"] if sudo else []), "perf", "stat", "-x,", "-e", "instructions:u",
                            "-o", str(stat), "--", *game], capture_output=True, text=True, errors="replace")
        if r.returncode or not report.exists():
            sys.exit(f"{exe}, seed {seed}: exit {r.returncode}\n{r.stderr[-2000:]}")
        return json.loads(report.read_text())["pt"], instructions(stat.read_text())
    finally:
        shutil.rmtree(sim.STAGES / slot, ignore_errors=True)
        report.unlink(missing_ok=True)
        stat.unlink(missing_ok=True)


def cost(a):
    check_perf(a.sudo)
    exes = [e.resolve() for e in a.exes]
    for e in exes:
        if not e.exists():
            sys.exit(f"{e} is missing: {sim.BUILD_HINT}")
    seeds = [int(s) for s in a.seeds.split(",")]
    out = ROOT / "build" / "sim" / "cost"
    out.mkdir(parents=True, exist_ok=True)
    jobs = [(e, s) for e in exes for s in seeds]
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        got = dict(zip(jobs, pool.map(lambda j: count(*j, a.game_seconds, a.sudo, out), jobs)))
    other_game = False
    for seed in seeds:
        base_ticks, base = got[exes[0], seed]
        for e in exes:
            ticks, n = got[e, seed]
            note = "" if ticks == base_ticks else f"  ANOTHER GAME: {base_ticks} ticks in the base"
            other_game |= ticks != base_ticks
            print(f"seed {seed}: {n / ticks / 1e6:8.3f} M instructions/tick {100 * (n / base - 1):+7.2f}%  {e}{note}")
    return 1 if other_game else 0


def build():
    target = ROOT / "build" / "perf"
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    env["RUSTFLAGS"] = (env.get("RUSTFLAGS", "") + " -Cforce-frame-pointers=yes").strip()
    env["CFLAGS"] = (env.get("CFLAGS", "") + " -fno-omit-frame-pointer").strip()   # Lua
    subprocess.run(["cargo", "build", "--release", "--bin", "ee-sim"], cwd=ROOT, env=env, check=True)
    return target / "release" / "ee-sim"


def profile(a):
    check_perf(a.sudo)
    exe = build() if a.build else a.exe
    args = a.args[1:] if a.args[:1] == ["--"] else a.args
    args = args or ["--seed", "2", *GAME, "--game-seconds", "2700"]
    out = ROOT / "build" / "sim" / "perf" / time.strftime("%Y%m%d-%H%M%S")
    out.mkdir(parents=True)
    slot = f"perf-{os.getpid()}"
    data = out / "perf.data"
    sudo = ["sudo"] if a.sudo else []
    try:
        stage = sim.prepare("open", slot)
        extra = ["--report", str(out / "report.json"), "--trace", os.devnull]
        game = subprocess.Popen(sim.command(exe, stage, [*args, *extra]), stdout=subprocess.DEVNULL,
                                stderr=subprocess.PIPE, text=True, errors="replace")
        try:
            for line in game.stderr:   # "[sim  12.3] game s 600 PT 9604: ..."
                words = line.split()
                if "game" in words and words[words.index("game") + 1:][:1] == ["s"] and "PT" in words:
                    if int(words[words.index("game") + 2]) >= a.start:
                        break
            else:
                sys.exit(f"the game ended before game second {a.start}")
            threading.Thread(target=lambda: [None for _ in game.stderr], daemon=True).start()   # keep the pipe empty
            subprocess.run([*sudo, "perf", "record", "-q", "-o", str(data), "-F", str(a.hz), "--call-graph", "fp",
                            "-p", str(game.pid), "--", "sleep", str(a.seconds)], check=True)
        finally:
            game.kill()
            game.wait()
    finally:
        shutil.rmtree(sim.STAGES / slot, ignore_errors=True)
    if a.sudo:
        subprocess.run(["sudo", "chown", f"{os.getuid()}:{os.getgid()}", str(data)], check=True)
    # --no-inline: naming the inlined frames runs addr2line for every sample, for minutes
    for name, how in (("self", "--no-children"), ("inclusive", "--children")):
        text = subprocess.run(["perf", "report", "-i", str(data), how, "--no-inline", "-g", "none", "--stdio",
                               "--percent-limit", "0.2"], capture_output=True, text=True, check=True).stdout
        (out / f"{name}.txt").write_text(text)
        if name == "self":
            rows = [line for line in text.splitlines() if line.strip() and not line.startswith("#")]
            print("\n".join(line[:160] for line in rows[:a.top]))
    print(f"wrote {out.relative_to(ROOT)}")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0], epilog=__doc__.split("\n", 2)[2],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    c = sub.add_parser("cost")
    c.add_argument("exes", nargs="+", type=pathlib.Path, help="the base ee-sim, then the ones to compare with it")
    c.add_argument("--seeds", default="2,3")
    c.add_argument("--game-seconds", type=int, default=900)
    c.add_argument("--jobs", type=int, default=2)
    c.add_argument("--sudo", action="store_true", help="run perf through sudo (the game runs as this user)")
    p = sub.add_parser("profile")
    p.add_argument("--exe", type=pathlib.Path, default=sim.DEFAULT_EXE)
    p.add_argument("--build", action="store_true", help="build and profile an ee-sim with frame pointers")
    p.add_argument("--sudo", action="store_true", help="run perf record through sudo")
    p.add_argument("--from", dest="start", type=int, default=600, help="the game second to start at")
    p.add_argument("--seconds", type=int, default=15, help="the wall seconds to sample")
    p.add_argument("--hz", type=int, default=997)
    p.add_argument("--top", type=int, default=25, help="the functions to print")
    p.add_argument("args", nargs=argparse.REMAINDER, help="EE-SIM's options (after --)")
    a = ap.parse_args()
    if a.command == "cost":
        return cost(a)
    if not a.build and not a.exe.exists():
        sys.exit(f"{a.exe} is missing: {sim.BUILD_HINT}")
    a.exe = a.exe.resolve()
    return profile(a)


if __name__ == "__main__":
    sys.exit(main())
