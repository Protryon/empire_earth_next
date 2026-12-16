"""List compiler-resolved uses of dyn GameWorld.inspect/update in a committed ee_sim library.

Run python -I tools/port/sim_owner_calls.py [REV] from the repository root.
Builds an isolated copy with temporary deprecation markers on those two methods.
Counts source locations for the current target, including uses as function items.
Excludes tests, WorldStore, WorldAccess and any indirect calls through wrappers.
"""
import argparse
import collections
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile


def instrument(path):
    source = path.read_text(encoding="utf-8")
    prefix, start, rest = source.partition("impl dyn GameWorld + '_ {")
    body, end, suffix = rest.partition("\n}")
    for method in ("inspect", "update"):
        signature = f"pub fn {method}<"
        if not end or body.count(signature) != 1:
            raise ValueError(f"expected one dyn GameWorld::{method} in {path}")
        # Preserve line numbers, including inside game_hooks.rs.
        body = body.replace(signature, f'#[deprecated(note="ee-owner-{method}")] {signature}')
    path.write_text(prefix + start + body + end + suffix, encoding="utf-8")


def collect(messages):
    sites = set()
    for line in messages:
        item = json.loads(line)
        if item["reason"] != "compiler-message":
            continue
        msg = item["message"]
        if msg["level"] == "error":
            print(msg["rendered"], file=sys.stderr)
        if not msg["code"] or msg["code"]["code"] != "deprecated":
            continue
        for method in ("inspect", "update"):
            if f"ee-owner-{method}" in msg["message"]:
                for span in msg["spans"]:
                    if span["is_primary"]:
                        sites.add((span["file_name"], span["line_start"], span["column_start"], method))
    return sorted(sites)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", nargs="?", default="HEAD")
    args = parser.parse_args()
    rev = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options",
                                   args.revision + "^{commit}"], text=True).strip()
    common = subprocess.check_output(["git", "rev-parse", "--git-common-dir"], text=True).strip()
    toolchain = Path(os.environ.get("EE_TOOLCHAIN") or "toolchain")
    if not toolchain.is_dir():
        toolchain = Path(common).resolve().parent / "toolchain"
    Path("build").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir="build", prefix="owner-calls-") as folder:
        root = Path(folder).resolve()
        archive = root / "sources.zip"
        subprocess.run(["git", "archive", "--format=zip", "-o", archive, rev, "crates", "Cargo.toml",
                        "Cargo.lock", ".cargo", "rust-toolchain.toml", "src", "data"], check=True)
        with zipfile.ZipFile(archive) as files:
            files.extractall(root)
        instrument(root / "crates/ee_sim/src/world/game_hooks.rs")
        env = dict(os.environ, EE_TOOLCHAIN=str(toolchain.resolve()), CARGO_TARGET_DIR=str(root / "target"))
        check = subprocess.run(["cargo", "check", "--locked", "--lib", "-p", "ee_sim", "--message-format=json"],
                               cwd=root, env=env, stdout=subprocess.PIPE, text=True)
        sites = collect(check.stdout.splitlines())
        check.check_returncode()
    counts = collections.Counter(row[-1] for row in sites)
    for path, line, col, method in sites:
        print(f"{path}:{line}:{col}: {method}")
    print(f"{rev[:10]} inspect={counts['inspect']} update={counts['update']} total={len(sites)}", file=sys.stderr)


if __name__ == "__main__":
    main()
