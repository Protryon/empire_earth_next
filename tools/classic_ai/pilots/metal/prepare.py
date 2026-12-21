"""Reconstruct the individual mine-raid pilots for local_trial.py."""
import argparse
from pathlib import Path
import re
import shutil
import subprocess


HERE = Path(__file__).resolve().parent
BASE = "6e9db75f5b"


def prepare(root):
    root.mkdir(parents=True)
    for line in (HERE / "overlays.txt").read_text().splitlines():
        tag, parent, patch = line.split()
        dst = root / tag
        if parent == "base":
            dst.mkdir()
        else:
            shutil.copytree(root / parent, dst)
        delta = HERE / (patch + ".patch")
        for name in re.findall(r"^--- a/classic_lua/(.+)$", delta.read_text(), re.M):
            target = dst / "classic_lua" / name
            if not target.exists():
                target.parent.mkdir(parents=True, exist_ok=True)
                module = name if name.startswith("lib/") else "classic_lua/" + name
                data = subprocess.check_output(["git", "show", f"{BASE}:data/ai/{module}"], cwd=HERE)
                target.write_bytes(data)
        subprocess.run(["git", "apply", "--no-index", "--whitespace=error", str(delta)], cwd=dst, check=True)

    # The original siege tests had an indented blank line. Keep the
    # patches whitespace-clean but reproduce the recorded script hashes.
    for path in root.glob("*/classic_lua/army.lua"):
        text = path.read_text()
        restored = re.sub(r"(    if siege (?:== 0|< 2) then\n)\n(        if not \()", r"\1        \n\2", text)
        if restored != text:
            path.write_text(restored)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="fresh directory outside a checkout")
    prepare(parser.parse_args().out)
