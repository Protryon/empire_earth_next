"""The Rust workspace gates and cargo helpers.

  python -I tools/rust_build.py sim-deps               check ee_sim production dependencies
  python -I tools/rust_build.py gate                   language catalogs, sim-deps, sim-locks, silent tests, iced views, cargo test, clippy -D warnings, rustfmt --check

Outputs stay under this checkout's build/rust, so worktrees do not share them.
"""
import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RUST = ROOT
# Per checkout, always: cargo gives path crates the same hash in every worktree, so in a shared target directory a
# checkout can run or link what another checkout built (PORT_LEARNINGS "A shared CARGO_TARGET_DIR")
TARGET_DIR = ROOT / "build" / "rust"


def cargo():
    found = shutil.which("cargo")
    if found:
        return found
    home = pathlib.Path(os.environ.get("CARGO_HOME", pathlib.Path.home() / ".cargo"))
    candidate = home / "bin" / ("cargo.exe" if sys.platform == "win32" else "cargo")
    if candidate.exists():
        return str(candidate)
    sys.exit("cargo not found: install rustup (Windows: winget install Rustlang.Rustup; macOS: brew install rustup)")


def cargo_env():
    """The environment cargo runs in."""
    return dict(os.environ, CARGO_TARGET_DIR=str(TARGET_DIR))


def run_cargo(args):
    return subprocess.run([cargo(), *args], cwd=RUST, env=cargo_env()).returncode


def fmt_packages():
    """rustfmt's -p list: the workspace's crates."""
    return [arg for crate in sorted(p.name for p in (RUST / "crates").iterdir() if p.is_dir()) for arg in ("-p", crate)]


# Workspace layer policy. Keep networking and model decoding out of the
# production simulation even when tests and the renderer enable them.
# ee_lua owns the vendored VM. Its entire dependency graph is checked too.
SIM_LAYERS = {"ee_sim", "ee_base", "ee_data", "ee_models", "ee_lua"}
SIM_EXCLUDED = {"tokio", "reqwest", "serde_json", "gltf"}
# Informational only. ee_base still bundles these platform services.
BASE_PLATFORM = {"arboard", "gethostname", "if-addrs", "netdev", "open", "raw-window-handle", "rfd", "winit"}


def sim_dependency_paths(tree):
    """Cargo prints resolved package names (including renamed dependencies) in depth-first order."""
    path = []
    for line in tree.splitlines():
        depth, separator, package = line.partition("|")
        if not separator or not depth.isdecimal() or not package.strip() or int(depth) > len(path):
            raise ValueError(f"unexpected cargo tree row {line!r}")
        name = package.split()[0]
        if int(depth) == 0 and (path or name != "ee_sim"):
            raise ValueError(f"unexpected cargo tree root {line!r}")
        path[int(depth):] = [name]
        yield tuple(path)
    if not path:
        raise ValueError("empty cargo tree for ee_sim")


def sim_dependencies():
    """Check the standalone production graph without compiling or enabling other members' features."""
    def output(*args):
        return subprocess.check_output([cargo(), *args], cwd=RUST, env=cargo_env(), encoding="utf-8")

    try:
        metadata = json.loads(output("metadata", "--format-version", "1", "--locked", "--no-deps"))
        members = set(metadata["workspace_members"])
        workspace = {p["name"] for p in metadata["packages"] if p["id"] in members}
        if "ee_sim" not in workspace:
            raise ValueError("ee_sim is missing from the workspace")
        # Package selection matters. The full workspace's metadata resolution can
        # unify features requested only by ee_game or other downstream consumers.
        tree = output("tree", "--locked", "--color", "never", "-p", "ee_sim", "--target", "all",
                      "--edges", "normal,build", "--prefix", "depth", "--format", "|{p}")
        forbidden = (workspace - SIM_LAYERS) | SIM_EXCLUDED
        violations = {}
        reached = set()
        platform = set()
        for path in sim_dependency_paths(tree):
            name = path[-1]
            if name in workspace:
                reached.add(name)
            if name in forbidden and (name not in violations or len(path) < len(violations[name])):
                violations[name] = path
            if len(path) > 1 and path[-2] == "ee_base" and name in BASE_PLATFORM:
                platform.add(name)
    except (subprocess.CalledProcessError, ValueError, KeyError, OSError) as error:
        print(f"sim dependencies: unable to inspect Cargo graph: {error}", file=sys.stderr)
        return 1
    print("ee_sim workspace closure:", ", ".join(sorted(reached)))
    if platform:
        print("ee_base platform dependencies (informational):", ", ".join(sorted(platform)))
    for name in sorted(violations):
        print("sim dependencies: forbidden dependency:", " -> ".join(violations[name]), file=sys.stderr)
    if violations:
        return 1
    print("sim dependencies: PASS")
    return 0


def gate():
    print("== native profile builds", flush=True)
    subprocess.run([sys.executable, "-I", ROOT / "tools" / "pgo_tests.py"], check=True)
    print("== language catalogs", flush=True)
    subprocess.run([sys.executable, "-I", ROOT / "tools" / "lang_strings.py", "--check"], check=True)
    print("== sim-deps", flush=True)
    if sim_dependencies():
        sys.exit("rust gate: sim-deps failed")
    print("== sim-locks", flush=True)
    if subprocess.run([sys.executable, "-I", ROOT / "tools" / "port" / "sim_locks.py"]).returncode:
        sys.exit("rust gate: sim-locks failed")
    print("== sim-globals", flush=True)
    if subprocess.run([sys.executable, "-I", ROOT / "tools" / "port" / "test_sim_globals.py"]).returncode:
        sys.exit("rust gate: sim-globals failed")
    print("== silent tests", flush=True)
    if subprocess.run([sys.executable, "-I", ROOT / "tools" / "port" / "silent_tests.py"]).returncode:
        sys.exit("rust gate: silent tests failed")
    print("== iced views", flush=True)
    if subprocess.run([sys.executable, "-I", ROOT / "tools" / "iced_view_coverage.py", "--check"]).returncode:
        sys.exit("rust gate: iced views failed")
    # Without the feature Cargo leaves out, without a word, the tests of ee_sim that watch draws.
    draws = ["--features", "ee_sim/test-rng"]
    steps = [("test", ["test", "--workspace", *draws, "--no-fail-fast"]),
             ("standalone replay", ["run", "--locked", "-p", "ee_sim", "--example", "standalone_physics"]),
             ("clippy", ["clippy", "--workspace", *draws, "--no-deps", "--all-targets", "--", "-D", "warnings"]),
             ("rustfmt", ["fmt", "--check", *fmt_packages()])]
    for name, args in steps:
        print(f"== {name}", flush=True)
        code = run_cargo(args)
        if code:
            sys.exit(f"rust gate: {name} failed ({code})")
    print("rust gate: PASS")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("command", choices=["gate", "sim-deps"])
    a = ap.parse_args()
    return sim_dependencies() if a.command == "sim-deps" else gate()


if __name__ == "__main__":
    sys.exit(main())
