#!/usr/bin/env python3
"""Cross-platform cargo wrapper that builds ee-aoc and ee-sim and stages them to build/game/."""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

BINS = (
    ("ee-aoc", "EE-AOC"),
    ("ee-sim", "EE-SIM"),
)


def find_cargo() -> str:
    exe = "cargo.exe" if sys.platform == "win32" else "cargo"
    found = shutil.which(exe)
    if found:
        return found
    home_cargo = Path.home() / ".cargo" / "bin" / exe
    if home_cargo.is_file():
        return str(home_cargo)
    return exe


def stage_binary(src_dir: Path, dst_dir: Path, cargo_name: str, win_name: str, is_windows: bool) -> Path:
    if is_windows:
        src_exe = src_dir / f"{cargo_name}.exe"
        dst_exe = dst_dir / f"{win_name}.exe"
    else:
        src_exe = src_dir / cargo_name
        dst_exe = dst_dir / cargo_name

    if not src_exe.is_file():
        raise SystemExit(f"build_game: expected binary not found: {src_exe}")

    dst_dir.mkdir(parents=True, exist_ok=True)
    # a fresh file: copying into an old one writes through any hard link it has (a stale ee-aoc/ee-sim pair
    # sharing one inode made the staged ee-aoc the headless simulator)
    dst_exe.unlink(missing_ok=True)
    shutil.copy2(src_exe, dst_exe)

    if is_windows:
        pdb_stem = cargo_name.replace("-", "_")
        for candidate in (src_dir / f"{pdb_stem}.pdb", src_dir / f"{cargo_name}.pdb"):
            if candidate.is_file():
                shutil.copy2(candidate, dst_dir / f"{win_name}.pdb")
                break

    return dst_exe


def build_with_profile(args: argparse.Namespace) -> int | None:
    """Build with the last recording, a new one (--pgo) or the named one. None: there is none, build without."""
    sys.path.insert(0, str(ROOT / "tools"))
    import pgo

    def build(env: dict[str, str], target_dir: Path, bins: list[str], features: tuple[str, ...] = ()) -> Path:
        cmd = [find_cargo(), "build", "-p", "ee_game", "--release", "--target", target]
        cmd.extend(["--target-dir", str(target_dir)])
        for name in bins:
            cmd.extend(["--bin", name])
        for name in features:
            cmd.extend(["--features", name])
        if args.jobs:
            cmd.extend(["-j", str(args.jobs)])
        print("build_game:", " ".join(cmd), flush=True)
        code = subprocess.run(cmd, cwd=ROOT, env=env).returncode
        if code:
            raise SystemExit(code)
        return target_dir / target / "release"

    asked = args.pgo or args.pgo_profile
    try:
        profile = args.pgo_profile.resolve() if args.pgo_profile else None if args.pgo else pgo.last()
    except pgo.Unavailable as why:
        print(f"build_game: skipping profile lookup: {why}", flush=True)
        return None
    if not asked and profile is None:
        print("build_game: no profile recorded (--pgo records one)", flush=True)
        return None
    if profile is not None and not profile.is_file():
        raise SystemExit(f"build_game: no profile {profile}")
    if not asked and not pgo.fits(profile):
        print(f"build_game: built without the profile {pgo.describe(profile)}: the simulation's code has changed since "
              "(--pgo records again)", flush=True)
        return None
    try:
        target, _ = pgo.rust_info()
        clang, profdata = pgo.tools()
    except pgo.Unavailable as why:
        if asked:
            raise SystemExit(f"build_game: {why}")
        print(f"build_game: built without the recorded profile: {why}", flush=True)
        return None
    if profile is None:
        profile = pgo.record(build, clang, profdata, args.data)
    print(f"build_game: profile {pgo.describe(profile)} (--no-pgo: without)", flush=True)
    selected = [(c, w) for c, w in BINS if not args.bins or c in args.bins]
    test = args.test_profile
    src_dir = build(pgo.using(clang, profile), pgo.OUT / ("use-test" if test else "use"), [c for c, _ in selected],
                    ("ee_game/test_profile",) if test else ())
    for cargo_name, win_name in selected:
        dst = stage_binary(src_dir, args.out or ROOT / "build" / ("game-test" if test else "game"),
                           cargo_name, win_name, sys.platform == "win32")
        print(f"build_game: staged {dst.relative_to(ROOT) if dst.is_relative_to(ROOT) else dst}", flush=True)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--release", action="store_true", default=True, help="Build release profile (default)")
    mode.add_argument("--debug", action="store_true", help="Build debug profile")
    parser.add_argument(
        "--test-profile",
        action="store_true",
        help="Enable ee_game/test_profile feature into build/cargo-test and stage to build/game-test/",
    )
    parser.add_argument("--target", help="Optional Rust target triple (passed to cargo --target)")
    parser.add_argument("-j", "--jobs", type=int, help="Parallel build jobs (passed to cargo -j)")
    parser.add_argument(
        "--bin",
        dest="bins",
        action="append",
        choices=[name for name, _ in BINS],
        help="Build only the named binary (repeatable; default: both ee-aoc and ee-sim)",
    )
    parser.add_argument("--out", type=Path, help="Override output staging directory")
    profile = parser.add_mutually_exclusive_group()
    profile.add_argument(
        "--pgo",
        action="store_true",
        help="Run eight training games on this machine, then build with their profile. Ordinary native release "
        "builds reuse the latest recording if the simulation code still matches.",
    )
    profile.add_argument("--no-pgo", action="store_true", help="Build without a profile")
    profile.add_argument("--pgo-profile", type=Path, metavar="FILE", help="Build with this profile")
    parser.add_argument("--data", default="open", help="--pgo: the data tree of the training games (as tools/sim.py)")
    args = parser.parse_args(argv)
    if (args.pgo or args.pgo_profile) and (args.debug or args.target):
        parser.error("a profile is for the release build of this machine only")
    if sys.platform in ("win32", "linux", "darwin") and not (args.no_pgo or args.debug or args.target):
        code = build_with_profile(args)
        if code is not None:
            return code
    elif args.pgo or args.pgo_profile:
        parser.error("profiles require Windows, Linux or macOS")

    release = not args.debug
    profile_dir = "release" if release else "debug"
    selected = [(c, w) for c, w in BINS if not args.bins or c in args.bins]

    cmd = [find_cargo(), "build", "-p", "ee_game"]
    for cargo_name, _ in selected:
        cmd.extend(["--bin", cargo_name])
    if release:
        cmd.append("--release")
    if args.test_profile:
        cmd.extend(["--features", "ee_game/test_profile", "--target-dir", str(ROOT / "build" / "cargo-test")])
    if args.target:
        cmd.extend(["--target", args.target])
    if args.jobs:
        cmd.extend(["-j", str(args.jobs)])

    env = os.environ.copy()
    env.pop("CARGO_TARGET_DIR", None)

    print("build_game:", " ".join(cmd), flush=True)
    res = subprocess.run(cmd, cwd=ROOT, env=env)
    if res.returncode != 0:
        return res.returncode

    target_root = ROOT / "build" / ("cargo-test" if args.test_profile else "rust")
    src_dir = target_root / args.target / profile_dir if args.target else target_root / profile_dir
    dst_dir = args.out if args.out else ROOT / "build" / ("game-test" if args.test_profile else "game")
    is_windows = ("windows" in args.target) if args.target else (sys.platform == "win32")

    for cargo_name, win_name in selected:
        dst = stage_binary(src_dir, dst_dir, cargo_name, win_name, is_windows)
        print(f"build_game: staged {dst.relative_to(ROOT) if dst.is_relative_to(ROOT) else dst}", flush=True)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
