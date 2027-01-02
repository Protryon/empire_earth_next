"""Check one held frigate across a paid upgrade at different points in the AI update cycle."""
import argparse
from dataclasses import dataclass
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import landings


@dataclass(frozen=True)
class Trial:
    delay: int
    seed = 3534
    roster = "stone"
    seconds = 208
    epoch = 1
    guard_upgrades = True
    gun_levels = range_trial = False

    @property
    def method(self):
        return f"refit-{self.delay}"

    def settings(self):
        return {"delay": self.delay}


def verify(out, data, exe):
    scripts = {"engagement.lua": (HERE / "upgrade_roster.lua").read_bytes()}
    # The simulation tick and the two callback intervals need not align.
    trials = [Trial(5000 + i * 1050) for i in range(13)]
    pending = 0
    for trial, trace in landings.island_games(out.resolve(), data, exe, trials, scripts):
        seen = [line.partition("next.print refit.")[2].split()[0]
                for line in trace.splitlines() if "next.print refit." in line]
        if "next.error" in trace or seen not in (["done"], ["pending", "done"]):
            raise ValueError(f"{trial.method} failed to keep one living ship across the upgrade, got {seen}")
        pending += "pending" in seen
    if not pending:
        raise ValueError("no callback sampled a pending replacement")
    print(f"{len(trials)} upgrades passed, {pending} observed before the new ID was published")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("out", "data", "exe"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    verify(args.out, args.data, args.exe)
