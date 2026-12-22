"""Count Classic temple training receipts, deaths and spell orders on a common clock."""
import argparse
from collections import Counter
import csv
from functools import cache
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import priority
import worker_orders

CLASSES = ("priest", "prophet")


@cache
def support_ids():
    return {key: name for key, name in priority.units().items() if name in CLASSES}


def observe(lines, seat, end=None):
    """The training queue is prepaid. An accepted order need not yield a living unit."""
    by_id = support_ids()
    totals, runs, first = Counter(), Counter(), {}
    observed = {name: set() for name in CLASSES}
    for line in lines:
        if ("next.cmd train " not in line and "unit.death " not in line and "next.cmd cast " not in line
                and "classic_lua support." not in line):
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or (end is not None and int(m[1]) > end):
            continue
        ms, verb, body = int(m[1]), m[4], m[5].partition(" | ")[0]
        d = game_log.kv(body)
        if verb == "next.cmd" and body.startswith("train ") and d["a"] in by_id:
            name = by_id[d["a"]]
            if d["result"] != "ok":
                totals["refused"] += 1
                continue
            if d["n"] != "1" or d["b"] != "1":
                raise ValueError(f"unexpected temple receipt at {ms}")
            first.setdefault(name, ms)
            totals[name] += 1
            runs[name, ms, d["first"]] += 1
            key = name + "_batch"
            totals[key] = max(totals[key], runs[name, ms, d["first"]])
        elif verb == "unit.death" and d["unit"] in CLASSES:
            name = d["unit"]
            totals[name + "_lost"] += 1
            if d.get("goal") in ("move", "attack", "none"):
                totals[name + "_" + d["goal"]] += 1
            else:
                totals[name + "_other"] += 1
        elif verb == "next.cmd" and body.startswith("cast "):
            totals["cast_attempts"] += 1
            totals["cast_accepted"] += d["result"] == "ok"
        elif verb == "next.print" and body.startswith("classic_lua support.limit "):
            totals[d["kind"] + "_checks"] += 1
        elif verb == "next.print" and body.startswith("classic_lua support.counter "):
            totals[d["kind"] + "_counter"] += 1
        elif verb == "next.print" and body.startswith("classic_lua support.request "):
            totals[d["kind"] + "_requested"] += 1
        elif verb == "next.print" and body.startswith("classic_lua support.turn "):
            totals["converted_away"] += 1
        elif verb == "next.print" and body.startswith("classic_lua support.seen "):
            name = d["kind"]
            observed[name].add(d["id"])
            totals[name + "_seen"] += 1
            totals[name + "_engine"] += d["held"] == "engine"
            totals[name + "_idle"] += d["action"] == "idle"
            totals[name + "_casting"] += d["action"] == "cast"
            totals[name + "_busy"] += d["action"] not in ("idle", "move")
    out = {}
    for name in CLASSES:
        out[name + "_first_ms"] = first.get(name)
        out[name + "_distinct"] = len(observed[name])
        for suffix in ("", "_batch", "_lost", "_attack", "_move", "_none", "_other", "_checks", "_counter",
                       "_requested", "_seen", "_engine", "_idle", "_busy", "_casting"):
            out[name + suffix] = totals[name + suffix]
    return out | {k: totals[k] for k in ("refused", "cast_attempts", "cast_accepted", "converted_away")}


def read(folder, seat, end):
    return observe(game_log.path_lines(folder / "game.log"), seat, end)


def controls(inputs):
    seen = set()
    for root in inputs:
        for folder in sorted(f for f in root.iterdir() if f.is_dir() and f.name.isdecimal()):
            seed = int(folder.name)
            if seed in seen:
                raise ValueError(f"duplicate control seed {seed}")
            seen.add(seed)
            for seat in (1, 2):
                yield dict(seed=seed, seat=seat, **read(folder, seat, None))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    inputs = ap.add_mutually_exclusive_group(required=True)
    inputs.add_argument("--controls", nargs="+", type=Path, help="directories containing numbered control games")
    inputs.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    inputs.add_argument("--scores", nargs=3, action="append", type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    args = ap.parse_args()
    if args.controls:
        data = list(controls(args.controls))
    elif args.trial:
        data = list(crew_losses.rows(args.trial, True, reader=read))
    else:
        data = list(crew_losses.paired_rows(args.scores, reader=read))
    if not data:
        ap.error("no games")
    writer = csv.DictWriter(sys.stdout, data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
