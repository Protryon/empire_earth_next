"""Check the visibility of a citizen repairing a tower in a real fog-of-war game."""
import argparse
from dataclasses import dataclass
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import landings


@dataclass(frozen=True)
class Trial:
    seed: int
    roster = "bronze"
    method = "repair"
    seconds = 230
    epoch = 3
    guard_upgrades = True
    gun_levels = range_trial = False

    def settings(self):
        return {}


def check(trace):
    steps = [line.partition("next.print sight.")[2].split()[0] for line in trace.splitlines()
             if "next.print sight." in line]
    if steps != ["ordered", "approach", "repair", "gone", "alive"] or "next.error" in trace:
        raise ValueError(f"expected a private approach, visible repair and loss of sight, got {steps}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("out", "data", "exe"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    script = {"engagement.lua": (HERE / "repair_sight.lua").read_bytes()}
    for trial, log in landings.island_games(args.out.resolve(), args.data, args.exe, [Trial(3534)], script):
        check(log)
        print(trial.seed, "passed")
