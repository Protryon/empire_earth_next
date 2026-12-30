"""Trace land attack requests, assembly, actual departures and changes of destination."""

import argparse
import csv
from dataclasses import asdict, dataclass, fields
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(1, str(Path(__file__).resolve().parents[2]))
import copper_army_march as march
import game_log


@dataclass
class Column:
    group: int
    target: int
    ordered_ms: int
    requested: int
    held: int
    slots: int
    state: str = "open"
    transfer_ms: int | None = None
    transferred: int = 0
    guard: int | None = None
    wait_gun_ms: int | None = None
    release_ms: int | None = None
    released_units: int | None = None
    dropped_slots: int | None = None
    cancel_ms: int | None = None
    cancel_units: int | None = None
    march_ms: int | None = None
    soldiers: int | None = None
    first_goal: str | None = None
    orders: int = 0
    rapid: int = 0
    returns: int = 0


def columns(lines, seat, stop=None):
    """Count a march once even if the roster occupies multiple log lines.

    Require the commission to be present in the log. A game loaded
    mid-attack can contain later events without the original request.
    """
    result = {}
    last, before = {}, {}
    for ms, body, data in march.decisions(lines, seat, prefixes=("army.", "strategy.cancel ", "strategy.complete ")):
        if stop is not None and ms > stop:
            continue
        if "id" not in data:
            continue
        group = int(data["id"])
        event = body.split(" ", 1)[0]
        if event == "army.attack":
            if data["mission"] != "2" or body.endswith((" air", " navy", " space", " spaceship", " sub")):
                continue
            if group in result:
                raise ValueError(f"duplicate order for group {group}")
            result[group] = Column(group, int(data["target"]), ms, int(data["size"]),
                                   int(data["held"]), int(data["slots"]))
            continue
        c = result.get(group)
        if not c:
            continue
        if event == "strategy.complete":
            if c.transfer_ms is None:
                c.transfer_ms = ms
            c.transferred += int(data["add"])
            guard = int(data["guard"])
            c.guard = guard if c.guard is None else min(c.guard, guard)
        elif event in ("army.wait_gun", "army.pair") and c.wait_gun_ms is None:
            c.wait_gun_ms = ms
        elif event == "army.release":
            c.release_ms = ms
            c.released_units, c.dropped_slots = int(data["filled"]), int(data["cancelled"])
        elif event == "strategy.cancel":
            c.state = data["why"]
            c.cancel_ms, c.cancel_units = ms, int(data["have"])
        elif event == "army.march" and data["at"] == "1":
            c.state, c.march_ms, c.soldiers = "sent", ms, int(data["n"])
        elif (event == "army.task" and data.get("mission") == "2"
              and (" territory " in body or " location " in body)):
            point = tuple(map(int, data["at"].split(",")))
            if c.first_goal is None:
                c.first_goal = data["at"]
            c.orders += 1
            if group in last:
                prev_ms, old = last[group]
                distance = (old[0] - point[0])**2 + (old[1] - point[1])**2
                if ms - prev_ms <= 15_000 and distance >= 12**2:
                    c.rapid += 1
                    c.returns += int(before.get(group) == point)
                before[group] = old
            last[group] = ms, point
    return [asdict(c) for c in result.values()]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--through-ms", type=int)
    args = parser.parse_args()
    try:
        rows = columns(game_log.path_lines(args.log), args.player, args.through_ms)
    except ValueError as err:
        parser.error(str(err))
    out = csv.DictWriter(sys.stdout, fieldnames=[f.name for f in fields(Column)])
    out.writeheader()
    out.writerows(rows)


if __name__ == "__main__":
    main()
