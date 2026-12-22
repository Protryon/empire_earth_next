"""TEST ONLY: what a tick of the headless simulation costs: its world borrows (a gate) and its profile (Linux).

  python -I tools/sim_perf.py borrows [--exe EXE] [--seeds 2,3] [--update]
  python -I tools/sim_perf.py profile [--exe EXE | --build] [--sudo] [--from 600] [--seconds 15] [-- EE-SIM options]
  python -I tools/sim_perf.py selftest

`borrows` plays the oracle's game (tools/sim_oracle.py: 2 computer players, Hard, no cheats) for 900 game seconds a seed
and compares the world borrows its ticks made (the report's "world_borrows") with tools/sim_borrows_expect.txt. A borrow
is one entry to the World through its owner (ee_sim WorldAccess): each costs a lock, a RefCell and usually a unit
lookup, and together they are about half of a tick. Runs of a seed differ by some ten borrows in 100 million, on a busy
machine too, so unlike a time the count can gate a change. It fails when a seed makes over 0.5% more borrows than its line
says. When it makes fewer, --update writes the new, lower count: commit that with the change. A change that is meant
to alter the game (its ticks, units or AI decisions) alters the count too: --update, and say so in the commit.

`profile` samples a game with Linux perf (Windows: tools/sim_profile.py) from --from game seconds on, for --seconds of
wall time (the game's end cuts it short), and writes to build/sim/perf/<time>/: perf.data, self.txt (functions by their
own time) and inclusive.txt (with their callees). --build makes an ee-sim with frame pointers first, in build/perf (the
call stacks, so inclusive.txt, need them; a second build of everything). perf needs kernel.perf_event_paranoid at 2 or
less, or --sudo. The options after -- are EE-SIM's (default: the oracle's seed 2, 45 minutes).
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

EXPECT = ROOT / "tools" / "sim_borrows_expect.txt"
GAME = ["--difficulty", "Hard", "--cheats", "none"]
GAME_SECONDS = 900
SLACK = 5   # per mille: far above the run-to-run noise (about 1 in 10 million): small additions pass, a scan does not
HEADER = """\
# tools/sim_perf.py borrows: per seed the ticks and the world borrows of the oracle's game over 900 game seconds.
# Lower is better. A seed fails above its count + 0.5%; after an improvement, or a change meant to alter the game,
# rewrite with --update.
# seed ticks borrows
"""


def read_expect(text):
    rows = (line.split() for line in text.splitlines() if line.strip() and not line.startswith("#"))
    return {int(seed): (int(ticks), int(borrows)) for seed, ticks, borrows in rows}


def write_expect(rows):
    return HEADER + "".join(f"{seed} {ticks} {borrows}\n" for seed, (ticks, borrows) in sorted(rows.items()))


def judge(want, got):
    """(ticks, borrows) expected (None: no line) and measured -> (passes, the reason)"""
    if want is None:
        return False, "no line for this seed (--update)"
    change = f"{100 * (got[1] / want[1] - 1):+.2f}% borrows"
    if got[0] != want[0]:
        return False, f"{got[0]} ticks, not {want[0]}: another game was played ({change})"
    if got[1] * 1000 > want[1] * (1000 + SLACK):
        return False, f"{change}: the ticks enter the world more often"
    return True, change + (" (--update keeps the gain)" if got[1] * (1000 + SLACK) < want[1] * 1000 else "")


def play(exe, seed, out):
    """One game in its own stage -> (ticks, borrows)"""
    slot = f"borrows-{os.getpid()}-{seed}"
    report = out / f"report-{seed}.json"
    report.unlink(missing_ok=True)
    try:
        stage = sim.prepare("open", slot)
        args = ["--seed", seed, *GAME, "--game-seconds", GAME_SECONDS, "--report", report, "--trace", os.devnull]
        r = subprocess.run(sim.command(exe, stage, [str(a) for a in args]), capture_output=True, text=True)
        (out / f"log-{seed}.txt").write_text(r.stdout + r.stderr)
    finally:
        shutil.rmtree(sim.STAGES / slot, ignore_errors=True)
    if r.returncode or not report.exists():
        sys.exit(f"seed {seed}: ee-sim ended with {r.returncode}: {out / f'log-{seed}.txt'}")
    d = json.loads(report.read_text())
    if "world_borrows" not in d:
        sys.exit(f"{exe}: its report has no world_borrows (an older build)")
    return d["pt"], d["world_borrows"]


def borrows(a):
    seeds = [int(s) for s in a.seeds.split(",")]
    out = ROOT / "build" / "sim" / "borrows"
    out.mkdir(parents=True, exist_ok=True)
    want = read_expect(EXPECT.read_text()) if EXPECT.exists() else {}
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        got = dict(zip(seeds, pool.map(lambda s: play(a.exe, s, out), seeds)))
    failed = 0
    for seed, (ticks, count) in got.items():
        ok, why = judge(want.get(seed), (ticks, count))
        failed += not ok
        print(f"seed {seed}: {count} borrows in {ticks} ticks ({count / max(ticks, 1):.0f} a tick), {why}")
    if a.update:
        EXPECT.write_text(write_expect({**want, **got}))
        print(f"wrote {EXPECT.relative_to(ROOT)}")
        return 0
    print("sim borrows: " + ("FAIL" if failed else "PASS"))
    return 1 if failed else 0


def build():
    target = ROOT / "build" / "perf"
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    env["RUSTFLAGS"] = (env.get("RUSTFLAGS", "") + " -Cforce-frame-pointers=yes").strip()
    env["CFLAGS"] = (env.get("CFLAGS", "") + " -fno-omit-frame-pointer").strip()   # Lua
    subprocess.run(["cargo", "build", "--release", "--bin", "ee-sim"], cwd=ROOT, env=env, check=True)
    return target / "release" / "ee-sim"


def profile(a):
    if sys.platform != "linux":
        sys.exit("profile uses Linux perf; on Windows: tools/sim_profile.py")
    if not shutil.which("perf"):
        sys.exit("perf is missing (Debian: linux-perf; Ubuntu: linux-tools-generic)")
    paranoid = int(pathlib.Path("/proc/sys/kernel/perf_event_paranoid").read_text())
    if paranoid > 2 and not a.sudo and os.geteuid() != 0:
        sys.exit(f"kernel.perf_event_paranoid is {paranoid}: run with --sudo, or lower it to 2")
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


def selftest():
    rows = {3: (14, 900), 2: (10, 1000)}
    assert read_expect(write_expect(rows)) == rows
    assert write_expect(rows).splitlines()[-2:] == ["2 10 1000", "3 14 900"]
    assert judge((10, 1000), (10, 1000))[0] and judge((10, 1000), (10, 1005))[0]
    assert not judge((10, 1000), (10, 1006))[0]
    assert judge((10, 1000), (10, 500)) == (True, "-50.00% borrows (--update keeps the gain)")
    assert not judge((10, 1000), (11, 1000))[0] and not judge(None, (10, 1000))[0]
    print("sim_perf selftest: ok")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter,
                                 epilog=__doc__.split("\n", 2)[2])
    sub = ap.add_subparsers(dest="command", required=True)
    b = sub.add_parser("borrows")
    b.add_argument("--exe", type=pathlib.Path, default=sim.DEFAULT_EXE)
    b.add_argument("--seeds", default="2,3")
    b.add_argument("--jobs", type=int, default=2)
    b.add_argument("--update", action="store_true", help="write the measured counts to tools/sim_borrows_expect.txt")
    p = sub.add_parser("profile")
    p.add_argument("--exe", type=pathlib.Path, default=sim.DEFAULT_EXE)
    p.add_argument("--build", action="store_true", help="build and profile an ee-sim with frame pointers")
    p.add_argument("--sudo", action="store_true", help="run perf record through sudo")
    p.add_argument("--from", dest="start", type=int, default=600, help="the game second to start at")
    p.add_argument("--seconds", type=int, default=15, help="the wall seconds to sample")
    p.add_argument("--hz", type=int, default=997)
    p.add_argument("--top", type=int, default=25, help="the functions to print")
    p.add_argument("args", nargs=argparse.REMAINDER, help="EE-SIM's options (after --)")
    sub.add_parser("selftest")
    a = ap.parse_args()
    if a.command == "selftest":
        return selftest()
    if not (a.command == "profile" and a.build):
        a.exe = a.exe.resolve()
        if not a.exe.exists():
            sys.exit(f"{a.exe} is missing: {sim.BUILD_HINT}")
    return borrows(a) if a.command == "borrows" else profile(a)


if __name__ == "__main__":
    sys.exit(main())
