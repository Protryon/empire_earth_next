"""Verify that raid support logs match actual reinforcement times without changing play."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import mines
import run
from score import checked_report, fields, require


def cases():
    return [mines.Case(1987, seat, 1, n, raider, delay, guards, 0, "old")
            for seat in (1, 2) for n, raider in (mines.RAIDERS[0], mines.RAIDERS[2])
            for delay, guards in ((0, 0), (3000, n+2), (10000, n+2), (21000, n+2))]


def run_pair(root, before, after, data):
    for name, exe in (("before", before), ("after", after)):
        args = SimpleNamespace(exe=exe.resolve(), out=root / name, jobs=1, seconds=210, data=data,
                               policy=[("old", Path("data/ai/classic_lua/militia.lua"))])
        run.policy_games(args, cases(), HERE / "miners.lua", HERE / "mines.py")


def timed(lines):
    for raw in lines:
        line = raw.removeprefix("debugstring ").rstrip()
        if line.startswith("EE-AI ") and not line.startswith("EE-AI engine "):
            require(line.split()[1].isdecimal(), "untimed event")
            yield line


def legacy(line):
    """Only substitute the three legacy placeholders, on the events that used them."""
    event = line.split()[4]
    if event == "next.death":
        return re.sub(r" guard=\S+", " guard=-1:-:0", line)
    if event == "next.raid":
        return re.sub(r" (guard0|guard_ms)=-?\d+(?= |$)", r" \1=-1", line)
    return line


def compare(before, after):
    counts = Counter()
    for left, right in zip(timed(before), timed(after), strict=True):
        require(left == legacy(right), f"play diverged at {left[:120]} / {right[:120]}")
        counts["events"] += 1
        counts["hashes"] += " p0 sim hash " in right
    require(counts["hashes"] > 0, "missing simulation hashes")
    return counts


def coverage(count, distance):
    # The trace rounds down, so e.g. (10, 1) is outside but prints as 10.
    require(count >= 0 and distance >= -1 and
            (0 <= distance <= 10 if count else distance == -1 or distance >= 10), "coverage disagrees")


def check_support(lines, case):
    soldiers, raids, deaths, close = {}, [], [], []
    end = 0
    for line in timed(lines):
        _, stamp, player, group, code, *words = line.split()
        if player != f"p{case.seat}":
            continue
        stamp, data = int(stamp), fields(line)
        end = max(end, stamp)
        if code == "next.raid":
            raids.append(data)
        elif code == "next.death":
            deaths.append((stamp, data))
        elif code == "next.print" and words and words[0] == "mine.soldier":
            soldiers[int(data["id"])] = (stamp, data["type"])
        elif code == "next.print" and words and words[0] == "mine.sample" and int(data["near"]):
            close.append(stamp)
    require(len(soldiers) == case.help and len(raids) == 1, "incomplete relief or raid")
    raid, = raids
    start, delay = int(raid["start"]), int(raid["guard_ms"])
    own, distance = int(raid["own0"]), int(raid["guard0"])
    coverage(own, distance)
    # A survivor can be hit again after the first incident closes. The game
    # only prints a raid after 30 quiet seconds. Still check every death.
    require(int(raid["id"]) == 1 and own in (0, case.help), "wrong initial raid")
    later = [(t, d) for t, d in deaths if d["inc"] != raid["id"]]
    require(int(raid["lost"]) == len(deaths)-len(later), "wrong first raid losses")
    require(all(int(d["inc"]) == 2 and end-t <= 30_000 and
                start+int(raid["ms"])+30_000 < t-int(d["inc_ms"]) for t, d in later),
            "unexpected unreported raid")
    if soldiers:
        due = mines.SPAWN + case.delay
        require(close and due <= start+delay <= max(start, min(close)) and
                0 <= delay <= int(raid["ms"])+30_000, "arrival outside observed interval")
        require((delay == 0) == bool(own), "inconsistent immediate support")
        first = min(t for t, _ in soldiers.values())
        # All arrive within 10 tiles of the hit site and then move towards the miners.
        require(abs(start+delay-max(start, first)) <= 1100, "late or premature reinforcement")
    else:
        require((distance, delay) == (-1, -1) and not close, "invented support")
    tagged = 0
    for stamp, data in deaths:
        distance, name, soldier = data["guard"].split(":")
        count = int(data["own"])
        coverage(count, int(distance))
        require(0 <= count <= case.help, "impossible soldier count")
        if int(distance) == -1:
            require(data["guard"] == "-1:-:0" and
                    (not soldiers or stamp < min(t for t, _ in soldiers.values())), "missing defender")
        else:
            require(int(soldier) in soldiers and soldiers[int(soldier)][1] == name and
                    stamp >= mines.SPAWN + case.delay, "identity or arrival mismatch")
            tagged += 1
    return Counter(games=1, deaths=len(deaths), later_deaths=len(later), identified=tagged, present=int(delay == 0),
                   arrived=int(delay > 0), absent=int(delay == -1))


def payload(path):
    report = json.loads((path / "report.json").read_text())
    for key in ("wall_seconds", "wall_seconds_game", "wall_phases"):
        report.pop(key, None)
    for row in report["samples"]:
        row.pop("wall", None)
    return report


def verify(before, after):
    a, b = (json.loads((d / "setup.json").read_text()) for d in (before, after))
    require(a.pop("exe") != b.pop("exe") and a == b and a["seconds"] == 210, "wrong controls")
    totals = Counter()
    for i, case in enumerate(cases()):
        left, right = (d / f"{i:05}" for d in (before, after))
        try:
            require(checked_report(left, case, 210) == checked_report(right, case, 210)
                    and payload(left) == payload(right), "sim reports differ")
            with (left / "trace").open() as old, (right / "trace").open() as new:
                totals.update(compare(old, new))
            with (right / "trace").open() as lines:
                totals.update(check_support(lines, case))
        except ValueError as error:
            raise ValueError(f"case {i} {error}") from error
    require(min(totals[x] for x in ("identified", "absent", "arrived", "present")) > 0, "incomplete coverage")
    return totals


def match(before, after):
    """Compare ordinary duels including the samples that are outside the AI trace."""
    require((before/"ticks").read_bytes() == (after/"ticks").read_bytes(), "tick streams differ")
    with (before/"trace").open() as old, (after/"trace").open() as new:
        totals = compare(old, new)
    with (before/"game.log").open() as old, (after/"game.log").open() as new:
        for left, right in zip(old, new, strict=True):
            totals["records"] += 1
            if right.startswith("EE-AI "):
                require(left == legacy(right), "different game log event")
            else:
                require(left == right, "different game log sample")
    return totals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--exe", nargs=2, type=Path, metavar=("BEFORE", "AFTER"))
    mode.add_argument("--match", action="store_true", help="compare existing local_duel outputs instead")
    parser.add_argument("--data", default="build/data-root")
    args = parser.parse_args()
    if args.exe:
        run_pair(args.out, *args.exe, args.data)
    score = match if args.match else verify
    print(json.dumps(score(args.out / "before", args.out / "after"), sort_keys=True))


if __name__ == "__main__":
    main()
