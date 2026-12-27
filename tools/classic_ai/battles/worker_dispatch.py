"""Regression for Classic worker counts during real EE-SIM movement and transfers."""
import argparse
from dataclasses import asdict, dataclass
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run
from score import checked_report, require


@dataclass(frozen=True)
class Trip:
    seed: int = 2017
    epoch: int = 3

    def settings(self):
        return {}

    def record(self):
        return asdict(self)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.set_defaults(policy=[], seconds=60, jobs=1)
    args = parser.parse_args()
    case = Trip()
    run.policy_games(args, [case], HERE / "worker_dispatch.lua", Path(__file__))
    folder = args.out / "00000"
    checked_report(folder, case, args.seconds)
    trace = (folder / "trace").read_text(errors="replace")
    require("next.error" not in trace, "Lua error in worker regression")
    marker = "p1 next next.print dispatch.workers travel=6 refresh=6 gold=4 stone=1 stopped=1"
    require(trace.count(marker) == 1, "missing worker receipt")
    print("Classic worker movement and transfer checks passed")


if __name__ == "__main__":
    main()
