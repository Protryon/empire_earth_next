"""Prepare independent raid and tower experiments without changing shipped scripts."""
import argparse
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
BASE = "55f365228e"
MODULES = ("army.lua", "ferry.lua", "militia.lua", "resource.lua", "lib/groups.lua")


def apply(folder, policy, *, reverse=False):
    command = ["git", "apply", "--directory=" + folder.as_posix()]
    if reverse:
        command.append("--reverse")
    subprocess.run([*command, HERE / (policy + ".patch")], check=True)


def prepare(root, fixes=None):
    root.mkdir(parents=True)
    # Only these modules differ from the incumbent. The rest of Classic,
    # the shared libraries and the simulator data are the checkout's.
    base = root / "incumbent/classic_lua"
    (base / "lib").mkdir(parents=True)
    for name in MODULES:
        src = name if name.startswith("lib/") else "classic_lua/" + name
        (base / name).write_bytes(subprocess.check_output(["git", "show", f"{BASE}:data/ai/{src}"]))
    mine = root / "gold/classic_lua"
    mine.mkdir(parents=True)
    shutil.copyfile(base / "resource.lua", mine / "resource.lua")
    apply(mine.parent, "gold")
    for policy in ("probe", "worksite", "avoid", "ranks", "escape"):
        folder = root / policy / "classic_lua"
        shutil.copytree(base, folder)
        apply(folder, "probe")
        if policy in ("worksite", "escape"):
            if policy == "worksite":
                shutil.copyfile("data/ai/classic_lua/build.lua", folder / "build.lua")
            apply(folder.parent, policy)
        elif policy != "probe":
            apply(folder, policy)
        apply(folder, "swaps")
        apply(folder, "task")
        if fixes and policy == "probe":
            apply(folder, "helm")
    if fixes:
        release = root / "release/classic_lua"
        (release / "lib").mkdir(parents=True)
        for name in MODULES:
            src = fixes / name if name.startswith("lib/") else fixes / "classic_lua" / name
            shutil.copyfile(src, release / name)
        observed = root / "fixes/classic_lua"
        shutil.copytree(release, observed)
        for patch in ("probe", "swaps", "protected", "helm"):
            apply(observed, patch)
        # Replay the measured fleet changes on the original land AI and
        # undo them in reverse order to isolate each step on the fixed AI.
        fleet = root / "fleet/classic_lua"
        shutil.copytree(root / "probe/classic_lua", fleet)
        for patch in ("fleet", "patrol", "dock"):
            apply(fleet, patch)
        previous = observed
        for name, patch in (("patrol", "dock"), ("initial", "patrol"), ("land", "fleet")):
            folder = root / name / "classic_lua"
            shutil.copytree(previous, folder)
            apply(folder, patch, reverse=True)
            previous = folder
        # The tower response study used the first fleet fix in every game.
        initial = root / "initial/classic_lua"
        hold = root / "hold/classic_lua"
        shutil.copytree(initial, hold)
        apply(hold, "hold")
        direct = root / "direct/classic_lua"
        shutil.copytree(initial, direct)
        apply(direct, "direct")
        advance = root / "advance/classic_lua"
        shutil.copytree(direct, advance)
        apply(advance, "advance")
        assault = root / "assault/classic_lua"
        shutil.copytree(advance, assault)
        apply(assault, "assault")
        apply(assault, "capacity")
        siege = root / "siege/classic_lua"
        shutil.copytree(assault, siege)
        apply(siege, "siege")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="fresh relative directory under build")
    parser.add_argument("--fixes", type=Path, help="also stage fixed policies from this AI tree, e.g. data/ai")
    args = parser.parse_args()
    prepare(args.output.resolve().relative_to(Path.cwd()), args.fixes)
