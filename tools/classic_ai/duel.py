"""Validate and measure seat-swapped Classic duels. Never pool repeated games as new seeds."""
import argparse
import json
from pathlib import Path
import re
import statistics
import sys

TOOLS = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(TOOLS), str(TOOLS / "harness")]
import ai_scorecard
import ai_trace
import classic_epochs
import classic_review

ENGINES = ("classic_lua", "classic_alt")


def check_seats(starts, requested):
    actual = tuple(starts[p]["engine"] for p in ("2", "3"))
    if set(actual) != set(ENGINES) or actual != tuple(requested.split(",")):
        raise ValueError(f"expected {requested}, got {actual}")
    for field in ("difficulty", "personality", "cheats", "cheating", "cost100", "sees_all", "fills_garrison"):
        if starts["2"][field] != starts["3"][field]:
            raise ValueError(f"unequal {field}")
    if starts["2"]["cheats"] != "none" or starts["2"]["cheating"] != "0":
        raise ValueError("expected no cheat sets")


def read_duels(folder, control=False):
    groups = {}
    for run in json.loads((folder / "results.json").read_text())["runs"]:
        if run["rc"] or run["lua_errors"]:
            raise ValueError(f'{run["id"]} failed or reported Lua errors')
        trace = folder / "runs" / (run["id"] + ".trace.txt")
        check_seats(ai_scorecard.start_fields(trace), run["engine"])
        lines = ai_trace.trace(trace)
        scripts = dict(re.findall(r" p([23]) next next.script name=([a-z_]+)\.main ", "\n".join(lines)))
        if tuple(scripts[p] for p in ("2", "3")) != tuple(run["engine"].split(",")):
            raise ValueError(f'wrong modules in {run["id"]}')
        key = (run["seed"], run["map"], run["size"])
        group = groups.setdefault(key, {})
        order = (run["engine"], run["repeat"])
        if order in group:
            raise ValueError(f"duplicate {key} {order}")
        group[order] = run, lines if control else None
    if not groups:
        raise ValueError("no duels")
    for key, group in groups.items():
        repeats = range(2 if control else 1)
        expected = {(engines, n) for engines in (",".join(ENGINES), ",".join(reversed(ENGINES))) for n in repeats}
        if group.keys() != expected:
            raise ValueError(f"missing swap or unexpected repeat for {key}")
        reference = None
        settings = None
        for run, lines in group.values():
            setup = dict(run["report"]["setup"])
            setup.pop("engine")
            # Lobby controls 276 and 277 are the computer engine selectors.
            setup["lobby"] = [v for v in setup["lobby"] if v["control"] not in (276, 277)]
            if settings is not None and setup != settings:
                raise ValueError(f"setup changed for {key}")
            settings = setup
            if control:
                normalized = [s.replace("classic_alt", "classic_lua") for s in ai_trace.compared(lines)]
                if reference is not None and normalized != reference:
                    raise ValueError(f"mirror mismatch for {key}")
                reference = normalized
        if control:
            print(f"{key} four identical traces, {len(reference)} lines")
    return [run for group in groups.values() for run, _ in group.values()]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bench", type=Path)
    parser.add_argument("--control", action="store_true", help="check identical scripts with --repeat 2")
    args = parser.parse_args()
    runs = read_duels(args.bench, args.control)
    if args.control:
        return
    results = {}
    for engine in ENGINES:
        rows = [classic_epochs.read_game(args.bench, run, engine) for run in runs]
        pairs = classic_review.seat_pairs(rows)
        print(engine)
        classic_epochs.summarize(rows)
        scores = [statistics.mean(r["score"] for r in seats.values()) for seats in pairs.values()]
        print(f"paired scores {', '.join(f'{s:.4f}' for s in scores)}")
        results[engine] = rows
    (args.bench / "duel.json").write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()
