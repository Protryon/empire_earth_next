"""Profile-guided builds (Windows), for tools/build_game.py --pgo: about a fifth less processor time a headless game.

Three steps: an instrumented ee-sim, which counts what runs; the training games below, played by it; and the build that
uses the counts. Rust's code and the C parts (Lua, mimalloc) are both covered. The C parts are compiled by LLVM's
clang-cl for that: MSVC's cl can't read the profile, and leaves out the jump table of Lua's main loop.

A profile fits the code it was recorded from. A release build uses the last recording (the main checkout's build/pgo,
for all its worktrees) while the simulation's code is still the one it was recorded from (SIMULATION), and builds without
one otherwise. --pgo makes a new one, --no-pgo always builds without. To compare the speed of two versions of the code,
build both with --no-pgo or record for both.

An old profile is not worth its trouble. A function that changed since has no counts. After a day of large changes (a
third of ee_sim's functions) rustc 1.99 did not finish ee_sim in 50 minutes: its inliner never came to an end. Split
into 16 code generation units it did, and the simulator was no faster than without a profile (+2.2% +-1.4 processor
time). Those units must be asked for by a compiler flag: cargo's own setting changes the crate's symbol names, by which
the profile knows its functions, and then it finds none of them.

The training games draw nothing. A function that never ran in them is therefore left out of the profile, and is built
as without one: with its zero counts the compiler took all drawing code for unimportant, and a drawn frame cost 7.5% more
processor time.

The games play out the same as in a plain build: the profile only moves and inlines code.
"""
import concurrent.futures
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "build" / "pgo"
TARGET = "x86_64-pc-windows-msvc"

_CLASSIC = ["--difficulty", "Hard", "--engine", "classic", "--cheats", "none", "--personality", "balanced"]


def _game(seed, seconds, players, size, kind, *options):
    return ["--seed", str(seed), "--game-seconds", str(seconds), "--ai", str(players), "--map-size", size,
            "--map-type", kind, *options, *_CLASSIC]


# Other seeds than the benches use (sim_time.py: 16 and up), so that a gain measured there is not one of having seen
# the game. The lobby boxes: 183 the first epoch, 181 the starting resources.
TRAINING = [
    _game(104, 2700, 4, "Medium", "Continental"),
    _game(105, 900, 4, "Medium", "Continental", "--lobby", "183=#10", "--lobby", "181=#4"),   # Atomic Age
    _game(106, 2700, 4, "Medium", "Small Islands"),
    _game(103, 2700, 2, "Small", "Continental"),
    _game(108, 1800, 4, "Large", "Plains"),
    _game(101, 1800, 2, "Small", "Continental"),
    _game(102, 1800, 2, "Small", "Continental"),
    _game(107, 600, 4, "Large", "Continental", "--lobby", "183=#13", "--lobby", "181=#4"),    # Nano Age
]


def _version(command, pattern):
    text = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=True).stdout
    found = re.search(pattern, text)
    return int(found.group(1)) if found else None


class Unavailable(Exception):
    """this machine can't build with a profile"""


def tools():
    """clang-cl and llvm-profdata, of the LLVM major version that rustc has: an older one can't read its profiles"""
    if sys.platform != "win32":
        raise Unavailable("profiles are for Windows so far")
    rust = _version(["rustc", "-vV"], r"LLVM version: (\d+)")
    for folder in (shutil.which("clang-cl"), r"C:\Program Files\LLVM\bin\clang-cl.exe"):
        clang = pathlib.Path(folder) if folder else None
        if clang is None or not clang.is_file():
            continue
        profdata = clang.with_name("llvm-profdata.exe")
        have = _version([str(clang), "--version"], r"version (\d+)")
        if profdata.is_file() and have == rust:
            return clang, profdata
        print(f"build_game: {clang.parent}: LLVM {have}, rustc has {rust}", file=sys.stderr)
    raise Unavailable(f"a profile needs LLVM {rust} with clang-cl and llvm-profdata")


def store():
    """the folder of the last recording: the main checkout's, so that every worktree builds with it"""
    sys.path.insert(0, str(ROOT / "tools"))
    import sim  # noqa: E402
    return sim.main_checkout() / "build" / "pgo"


def last():
    """-> the last recording, or None"""
    return max(store().glob("ee-*.profdata"), key=lambda p: p.stat().st_mtime, default=None)


def describe(profile):
    about = profile.with_suffix(".json")
    made = json.loads(about.read_text()) if about.is_file() else {}
    days = (time.time() - profile.stat().st_mtime) / 86400
    return f"{profile.name}, recorded {days:.0f} days ago" + (f" at {made['commit']}" if "commit" in made else "")


# the crates that a headless game spends its time in
SIMULATION = ["crates/" + name for name in ("ee_base", "ee_data", "ee_lua", "ee_models", "ee_sim")]


def fits(profile):
    """whether the profile was recorded from this checkout's simulation code"""
    about = profile.with_suffix(".json")
    commit = json.loads(about.read_text()).get("commit") if about.is_file() else None
    return bool(commit) and subprocess.run(["git", "-C", str(ROOT), "diff", "--quiet", commit, "--", *SIMULATION,
                                            "rust-toolchain.toml"], stderr=subprocess.DEVNULL).returncode == 0


def environment(clang, rust_flag, c_flag, *more):
    """what cargo needs to build everything with the two flags; RUSTFLAGS replaces .cargo/config.toml's flags"""
    env = os.environ.copy()
    env.pop("CARGO_TARGET_DIR", None)
    env["RUSTFLAGS"] = " ".join(["-C target-feature=+crt-static", f"-C {rust_flag}", *more])
    env["CC_x86_64_pc_windows_msvc"] = str(clang)
    env["CFLAGS_x86_64_pc_windows_msvc"] = f"-DLUA_USE_JUMPTABLE=1 {c_flag}"
    return env


def recording(clang, raw):
    # rustc brings the runtime that writes the counts: without clang's own copy of it. pgo_gen: ee-sim ends by the
    # C library's exit, on which they are written (ee_game_platform::stdio::quit).
    return environment(clang, f"profile-generate={raw.as_posix()}", f"-fprofile-generate={raw.as_posix()}",
                       "-C link-arg=/NODEFAULTLIB:clang_rt.profile.lib",
                       "-C link-arg=/NODEFAULTLIB:clang_rt.profile-x86_64.lib", "--cfg pgo_gen")


def using(clang, profile):
    return environment(clang, f"profile-use={profile.as_posix()}", f"-fprofile-use={profile.as_posix()}")


def train(exe, raw, data="open", jobs=3):
    """play the training games; every one leaves its counts in raw"""
    sys.path.insert(0, str(ROOT / "tools"))
    import sim  # noqa: E402
    tree = sim.data_tree(data)
    stages = [sim.prepare(tree, f"pgo{k}") for k in range(jobs)]

    def play(numbered):
        k, game = numbered
        stage = stages.pop()
        config = stage / "config.yaml"
        config.unlink(missing_ok=True)
        start = time.perf_counter()
        counts = raw / f"{k}.profraw"
        env = dict(os.environ, LLVM_PROFILE_FILE=str(counts))
        run = subprocess.run(sim.command(exe, stage, [*game, "--report", str(raw / f"{k}.json")], config), env=env,
                             stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, errors="replace")
        stages.append(stage)
        size = counts.stat().st_size if counts.is_file() else 0   # (made at the start, filled at the end)
        if run.returncode or not size:
            sys.exit(f"build_game: training game {' '.join(game)}: exit code {run.returncode}, {size} bytes of counts\n"
                     f"{run.stderr[-2000:]}")
        print(f"build_game: training game {k + 1} of {len(TRAINING)}: {time.perf_counter() - start:.0f} s", flush=True)

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        list(pool.map(play, enumerate(TRAINING)))


def only_used(profdata, profile):
    """the profile without the functions that never ran (nine in ten: windows, interface, drawing, network)"""
    text = profile.with_suffix(".txt")
    subprocess.run([str(profdata), "merge", "-text", "-o", str(text), str(profile)], check=True)
    # A record a function, an empty line after each: name, hash, number of counters, the counters, values seen at
    # calls. The file starts with its kind (":ir").
    head, records, kept, total = [], [], 0, 0
    lines = (line for line in text.read_text(encoding="utf-8", errors="surrogateescape").split("\n")
             if not line.startswith("# "))
    record = []
    for line in lines:
        if line.startswith(":") and not record:
            head.append(line)
        elif line:
            record.append(line)
        elif record:
            total += 1
            if any(int(count) for count in record[3:3 + int(record[2])]):
                kept += 1
                records.append("\n".join(record) + "\n")
            record = []
    if not kept:
        sys.exit("build_game: no function ran in the training games")
    text.write_text("\n".join([*head, *records]) + "\n", encoding="utf-8", errors="surrogateescape", newline="\n")
    subprocess.run([str(profdata), "merge", "-o", str(profile), str(text)], check=True)
    text.unlink()
    print(f"build_game: {kept} of {total} functions ran in the training games", flush=True)


def record(build, data="open"):
    """-> the profile of the current code. build(env, target_dir, bins) runs cargo and returns the folder of its exes."""
    clang, profdata = tools()
    raw = OUT / "raw"
    shutil.rmtree(raw, ignore_errors=True)
    raw.mkdir(parents=True)
    exe = build(recording(clang, raw), OUT / "record", ["ee-sim"]) / "ee-sim.exe"
    for stray in raw.glob("*.profraw"):   # (of a build script, if any was instrumented)
        stray.unlink()
    train(exe, raw, data)
    merged = OUT / "merged.profdata"
    subprocess.run([str(profdata), "merge", "-o", str(merged), *map(str, sorted(raw.glob("*.profraw")))], check=True)
    shutil.rmtree(raw, ignore_errors=True)
    only_used(profdata, merged)
    # Named by its content: cargo sees the flags change, but would not see another file under the same name.
    folder = store()
    folder.mkdir(parents=True, exist_ok=True)
    profile = folder / f"ee-{hashlib.sha256(merged.read_bytes()).hexdigest()[:12]}.profdata"
    commit = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--short=10", "HEAD"], capture_output=True, text=True)
    profile.with_suffix(".json").write_text(json.dumps(dict(commit=commit.stdout.strip())))
    shutil.move(merged, profile)
    os.utime(profile)
    # Keep the one before: another worktree may be building with it.
    for old in sorted(folder.glob("ee-*.profdata"), key=lambda p: p.stat().st_mtime)[:-2]:
        old.unlink(missing_ok=True)
        old.with_suffix(".json").unlink(missing_ok=True)
    print(f"build_game: recorded {profile}, {profile.stat().st_size >> 20} MB", flush=True)
    return profile
