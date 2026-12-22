"""Compare native Granary previews to first plantings in fresh Copper games."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import local_duel as duel

# Seat, x, y and whether Classic may relocate. The opening terrain
# differs from the played game after an hour of clearing and construction.
CASES = {"near": (1, 90, 57, False), "tight": (1, 68, 77, False),
         "shore": (2, 17, 54, False), "outer": (2, 43, 64, False),
         "choose_shore": (2, 17, 54, True), "choose_outer": (2, 43, 64, True)}
IDLE = "return {init=function() end, step=function() return {} end, micro=function() return {} end}\n"


def measure(path, seat, anchor, choose):
    predicted = None
    for line in duel.game_log.path_lines(path):
        if not line.startswith("EE-AI "):
            continue
        if "next.error" in line or "budget exceeded" in line:
            raise ValueError(f"script failure in {path}")
        if match := re.search(rf" p{seat} .* fields.probe x=(\d+) y=(\d+) plots=(\d+)", line):
            predicted = tuple(map(int, match.groups()))
    fields = []
    duel.read(path, fields=fields)
    plantings = [e for e in fields if e["player"] == seat and e["event"] == "granary"]
    if not plantings or not any(e.get("granaries") == 1 and e["player"] == seat for e in fields):
        raise ValueError(f"no completed Granary in {path}")
    first = plantings[0]
    position = first["x"], first["y"]
    if predicted != (*position, first["planted"]) or (not choose and position != anchor):
        raise ValueError(f"first planting {first} disagrees with preview {predicted} at {anchor}")
    return dict(position=position, plots=first["planted"], later=sum(e["planted"] for e in plantings[1:]))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--jobs", type=int, default=1, choices=range(1, len(CASES) + 1))
    p.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    p.add_argument("--data", default="build/data-root")
    args = p.parse_args()
    args.out = args.out.resolve()
    idle = args.out / "idle"
    idle.mkdir(parents=True)
    (idle / "main.lua").write_text(IDLE)
    probe = (HERE / "fields_probe.lua").read_text()

    def run(case):
        seat, x, y, choose = CASES[case]
        out = args.out / case
        source, scripts = out / "builder", out / "scripts"
        source.mkdir(parents=True)
        script = probe.replace("ANCHOR", f"{x}, {y}, {str(choose).lower()}")
        (source / "main.lua").write_text(script)
        duel.pair.prepare(scripts, source, candidate_engine=duel.ENGINES[seat - 1], common=idle, restrict_alt=True)
        trial = argparse.Namespace(seed=1627443, seconds=325, resources="high", civ=duel.DEFAULT_CIV,
                                   opponent_civ="Byzantine Rome", exe=args.exe, data=args.data)
        duel.simulate(trial, out, scripts, start_epoch=2)
        return measure(out / "game.log", seat, (x, y), choose)

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        results = dict(zip(CASES, pool.map(run, CASES), strict=True))
    report = json.dumps(results, indent=2)
    (args.out / "fields.json").write_text(report + "\n")
    print(report)
    for case in ("shore", "outer"):
        if results["choose_" + case]["plots"] < max(7, results[case]["plots"]):
            raise ValueError(f"missed a good site near {case}")


if __name__ == "__main__":
    main()
