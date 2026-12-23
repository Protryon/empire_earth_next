"""Rebuild the Classic recovery experiments as local_trial.py overlays."""
import argparse
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent


def prepare(root):
    root.mkdir(parents=True)
    for line in (HERE / "overlays.txt").read_text().splitlines():
        name, parent, *steps = line.split()
        target = root / name
        if parent == "-":
            (target / "classic_lua").mkdir(parents=True)
        else:
            shutil.copytree(root / parent, target)
        for step in steps:
            if step.startswith("+"):
                # Reuse a tested policy with and without a separate site change.
                patch = HERE / f"{step[1:] or name}.patch"
                subprocess.run(["git", "apply", "--no-index", "--whitespace=error", str(patch)],
                               cwd=target, check=True)
            else:
                module, rev = step.split("@")
                path = f"classic_lua/{module}.lua"
                # pair.py gives each side its own copy of lib/groups.lua when the overlay includes it.
                source = "lib/groups.lua" if module == "lib/groups" else path
                data = subprocess.check_output(["git", "show", f"{rev}:data/ai/{source}"], cwd=HERE)
                (target / path).parent.mkdir(parents=True, exist_ok=True)
                (target / path).write_bytes(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="new directory outside any checkout")
    prepare(parser.parse_args().out)
