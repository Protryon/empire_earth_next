"""Identify the actual blockers behind Classic construction cancellations.

Read a local simulation made with inspect_stalls.diff. Verify that the
extra inspection leaves the original ticks and game log unchanged.
"""
import argparse
from collections import defaultdict
import csv
from itertools import zip_longest
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import worker_orders


BLOCK = re.compile(r"target=(\d+) tile=(\d+,\d+) other=(\d+) class=(\d+) at=\((-?\d+), (-?\d+)\) size=(\d+) category=(\d+)")


def canceled(lines):
    removed, stalled = {}, set()
    for line in lines:
        if " building.lost " not in line and " build.stalled " not in line:
            continue
        event = worker_orders.EVENT.match(line)
        if not event:
            continue
        ms, seat, _, verb, body = event.groups()
        data = game_log.kv(body)
        if verb == "building.lost":
            at = data["x"] + "," + data["y"]
            removed[data["id"]] = (ms, seat, data["unit"], at)
        elif verb == "next.print" and body.startswith("classic_lua build.stalled "):
            stalled.add((ms, seat, body.split()[2], data["at"]))
    return {k: v for k, v in removed.items() if v in stalled}


def causes(orders, observations, classes):
    seen = defaultdict(set)
    for line in observations:
        match = BLOCK.fullmatch(line.strip())
        if not match:
            raise ValueError(f"bad blocker observation {line!r}")
        target, tile, other, cls, x, y, _, _ = match.groups()
        seen[target].add((tile, other, classes[cls], x + "," + y))
    if orders.keys() != seen.keys():
        raise ValueError(f"unmatched foundations {sorted(orders.keys() ^ seen.keys())}")
    for target, (ms, seat, unit, at) in orders.items():
        for tile, other, kind, pos in sorted(seen[target]):
            yield dict(seat=seat, ms=ms, target=target, unit=unit, anchor=at, tile=tile, other=other, kind=kind, pos=pos)


def verify(folder, control):
    if (folder / "ticks").read_bytes() != (control / "ticks").read_bytes():
        raise ValueError(f"probe changed ticks in {folder}")
    saved = (s for s in game_log.path_lines(control / "game.log") if " next.save " not in s)
    for line, ref in zip_longest(game_log.path_lines(folder / "game.log"), saved):
        if line != ref:
            raise ValueError(f"probe changed events in {folder}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--original", type=Path, required=True, help="original games by seed with a checkpoint")
    parser.add_argument("runs", type=Path, nargs="+", help="diagnostic runs without the extra checkpoint")
    args = parser.parse_args()
    with Path("data/db/dbobjects.csv").open(encoding="latin1", newline="") as src:
        classes = {row[0]: row[1] for row in csv.reader(src) if row and row[0].isdigit()}
    writer = None
    for folder in args.runs:
        verify(folder, args.original / folder.name)
        orders = canceled(game_log.path_lines(folder / "game.log"))
        with folder.with_suffix(".blocked").open() as data:
            for cause in causes(orders, data, classes):
                row = dict(seed=int(folder.name), **cause)
                if not writer:
                    writer = csv.DictWriter(sys.stdout, row, lineterminator="\n")
                    writer.writeheader()
                writer.writerow(row)
