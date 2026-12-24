"""Compare wall time only after a plain and a profile-guided Classic game agree."""
import argparse
from itertools import zip_longest
import json
from math import isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel


def inputs(path):
    config = json.loads((path/"config.json").read_text())
    build = config.pop("exe")
    if config["seeds"] != [int(path.name)]:
        raise ValueError(f"seed mismatch at {path}")
    report = json.loads((path/"report.json").read_text())
    if int(report["setup"]["seed"]) != int(path.name):
        raise ValueError(f"wrong reported seed at {path}")
    game = report.pop("wall_seconds_game")
    elapsed = report.pop("wall_seconds")
    if not (isfinite(elapsed) and 0 < game <= elapsed):
        raise ValueError(f"invalid runtime at {path}")
    report.pop("wall_phases")
    for sample in report["samples"]:
        sample.pop("wall")
    return config, build, report, game, elapsed


def comparison(plain, guided):
    ca, a, ra, wall_a, total_a = inputs(plain)
    cb, b, rb, wall_b, total_b = inputs(guided)
    if ca != cb or a == b or ra != rb or plain.parent.name != guided.parent.name:
        raise ValueError(f"mismatched builds, settings or game reports at {guided}")
    data = (plain/"ticks").read_bytes()
    if not data or data != (guided/"ticks").read_bytes():
        raise ValueError(f"simulation ticks diverged at {guided}")
    ticks = panel.audit.extension_rows.checked_ticks(plain, ra, ca["seconds"])
    count = 0
    for x, y in zip_longest(panel.audit.extension_rows.events(plain), panel.audit.extension_rows.events(guided)):
        if x != y:
            raise ValueError(f"event {count+1} differs at {guided}")
        count += 1
    if not count:
        raise ValueError("missing gameplay events")
    record = dict(seed=int(plain.name), policy=plain.parent.name, seat=ca.get("candidate_seat", 1),
                  ms=ra["game_ms"], pt=ra["pt"], ticks=ticks, events=count,
                  plain_exe=a, guided_exe=b,
                  plain=wall_a, plain_total=total_a, guided=wall_b, guided_total=total_b,
                  throughput_pct=round(100*(wall_a/wall_b-1), 3))
    return (a, b), record


def paired(plain, guided):
    def trials(root):
        return {p.parent.relative_to(root) for p in root.glob("rng*/*/config.json")}
    runs = trials(plain)
    if not runs or runs != trials(guided):
        raise ValueError("incomplete paired trials")
    builds = set()
    for case in sorted(runs):
        pair, record = comparison(plain/case, guided/case)
        builds.add(pair)
        if len(builds) != 1:
            raise ValueError("mixed executables in timing comparison")
        yield record


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plain", type=Path)
    parser.add_argument("guided", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    panel.write(args.output, list(paired(args.plain, args.guided)))
