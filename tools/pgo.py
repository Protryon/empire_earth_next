"""Native profile-guided builds for tools/build_game.py --pgo.

Three steps: an instrumented ee-sim, which counts what runs; the training games below, played by it; and the build that
uses the counts. Rust and the C parts (Lua, mimalloc) share LLVM's profile format. Use Clang on Linux and
macOS and clang-cl on Windows, all matching the LLVM major in rustc. Each host runs its own training games.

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
import functools
import hashlib
import json
import os
import pathlib
import re
import shlex
import shutil
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "build" / "pgo"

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


class Unavailable(Exception):
    """this machine can't build with a profile"""


@functools.cache
def rust_info():
    """Use rustc's host, including the architecture selected on a Mac running under Rosetta."""
    version = subprocess.check_output(["rustc", "-vV"], cwd=ROOT, text=True)
    host = re.search(r"^host: (\S+)", version, re.M)
    llvm = re.search(r"^LLVM version: (\d+)", version, re.M)
    if not host or not llvm:
        raise Unavailable("cannot determine the host and LLVM version from rustc -vV")
    return host[1], llvm[1]


def _candidates(major):
    if sys.platform == "win32":
        for exe in (shutil.which("clang-cl"), r"C:\Program Files\LLVM\bin\clang-cl.exe"):
            if exe:
                yield pathlib.Path(exe), pathlib.Path(exe).with_name("llvm-profdata.exe")
        return
    for suffix in (f"-{major}", ""):
        exe = shutil.which("clang" + suffix)
        if exe:
            yield pathlib.Path(exe), pathlib.Path(exe).with_name("llvm-profdata" + suffix)
    if sys.platform == "darwin":
        # Homebrew's LLVM is keg-only. Apple's Clang version numbers are independent of upstream LLVM.
        prefix = pathlib.Path(os.environ.get("HOMEBREW_PREFIX", "/opt/homebrew" if rust_info()[0].startswith("aarch64") else "/usr/local"))
        for formula in (f"llvm@{major}", "llvm"):
            folder = prefix / "opt" / formula / "bin"
            yield folder / "clang", folder / "llvm-profdata"


def tools():
    """A matching compiler and merger, checked before a potentially expensive training build."""
    host, major = rust_info()
    if sys.platform == "win32" and host != "x86_64-pc-windows-msvc":
        raise Unavailable("Windows profiles require x86_64-pc-windows-msvc")
    for clang, profdata in _candidates(major):
        if not clang.is_file() or not profdata.is_file():
            continue
        compiler = subprocess.check_output([clang, "--version"], text=True)
        merger = subprocess.check_output([profdata, "--version"], text=True)
        if ("Apple clang" not in compiler and f"clang version {major}." in compiler
                and f"LLVM version {major}." in merger):
            print(f"build_game: {host}, LLVM {major}, {clang}, {profdata}", flush=True)
            return clang, profdata
    compiler = "clang-cl" if sys.platform == "win32" else "clang"
    raise Unavailable(f"a profile needs LLVM {major} with {compiler} and llvm-profdata (see .github/release/RELEASING.md)")


def store():
    """the folder of the last recording: the main checkout's, so that every worktree builds with it"""
    sys.path.insert(0, str(ROOT / "tools"))
    import sim  # noqa: E402
    folder = sim.main_checkout() / "build" / "pgo"
    # Preserve the existing Windows recordings. Never pick up another host's profile.
    return folder if sys.platform == "win32" else folder / rust_info()[0]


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
    """Profile only code for the explicit Cargo target. Keep spaces in checkout paths intact."""
    env = os.environ.copy()
    env.pop("CARGO_TARGET_DIR", None)
    env.pop("RUSTFLAGS", None)
    flags = [f"-C{rust_flag}", *more]
    if sys.platform == "win32":
        # The explicit flags replace .cargo/config.toml's static CRT setting.
        flags.append("-Ctarget-feature=+crt-static")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    target = rust_info()[0].replace("-", "_")
    env[f"CC_{target}"] = str(clang)
    env["CC_SHELL_ESCAPED_FLAGS"] = "1"
    env[f"CFLAGS_{target}"] = shlex.join(["-DLUA_USE_JUMPTABLE=1", c_flag])
    return env


def recording(clang, raw):
    # rustc brings the runtime that writes the counts: without clang's own copy of it. pgo_gen: ee-sim ends by the
    # C library's exit, on which they are written (ee_game_platform::stdio::quit).
    linker = ["-Clink-arg=/NODEFAULTLIB:clang_rt.profile.lib",
              "-Clink-arg=/NODEFAULTLIB:clang_rt.profile-x86_64.lib"] if sys.platform == "win32" else []
    return environment(clang, f"profile-generate={raw.as_posix()}", f"-fprofile-generate={raw.as_posix()}",
                       "--cfg=pgo_gen", *linker)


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


def record(build, clang, profdata, data="open"):
    """-> the profile of the current code. build(env, target_dir, bins) runs cargo and returns the folder of its exes."""
    raw = OUT / "raw"
    shutil.rmtree(raw, ignore_errors=True)
    raw.mkdir(parents=True)
    exe = build(recording(clang, raw), OUT / "record", ["ee-sim"]) / ("ee-sim.exe" if sys.platform == "win32" else "ee-sim")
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
