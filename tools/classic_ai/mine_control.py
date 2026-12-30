"""Measure changes of crew at known metal deposits in Classic duels."""

import argparse
import csv
import sys
from collections import defaultdict
from itertools import groupby
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import supply

# The game reports jobs about every 30 seconds. Require positive
# observations from both players. A missing patch has unknown staffing.
GAP = 45_000
STABLE = 90_000
RECENT = 20 * 60_000
FIELDS = ("kind", "patch", "x", "y", "previous", "current", "previous_ms",
          "start_ms", "confirmed_ms", "workers", "remaining")


def control(series, players):
    """Require observations spanning the change on both players' clocks."""
    latest = {}
    holding = {}
    replacing = {}
    incumbent = last = None
    for ms, reports in groupby(sorted(series), key=lambda r: r[0]):
        now = {p: n for _, p, n in reports}
        for p, n in now.items():
            if p in latest and ms - latest[p][0] > GAP:
                holding.pop(p, None)
                replacing.clear()
            latest[p] = ms, n
            if n < 3:
                holding.pop(p, None)
            else:
                holding.setdefault(p, ms)
        live = {p: n for p, (at, n) in latest.items() if ms - at <= GAP}
        working = [p for p, n in live.items() if n >= 3]
        if len(working) != 1:
            replacing.clear()
            continue
        player = working[0]
        other = players[1] if player == players[0] else players[0]
        replacing.pop(other, None)
        peer = live.get(other)
        if peer is None or peer > 1:
            replacing.clear()
        else:
            replacing.setdefault(player, ms)
        staffed_ms = latest[player][0]
        if staffed_ms - holding[player] < STABLE:
            continue
        if incumbent is None or incumbent == player:
            incumbent, last = player, staffed_ms
        elif player in replacing and min(staffed_ms, latest[other][0]) - replacing[player] >= STABLE:
            # Either player's report can close the window. Never extend
            # one player's last observation to the end of the other's.
            start = replacing[player]
            if last < start <= last + RECENT:
                yield dict(previous=incumbent, current=player, previous_ms=last,
                           start_ms=start, confirmed_ms=ms, workers=live[player], remaining=peer)
            incumbent, last = player, staffed_ms


def switches(lines, players=(1, 2), stop=None):
    """Read one duel once. Keep only supply reports needed by this comparison."""
    if len(players) != 2 or players[0] == players[1]:
        raise ValueError("provide two different seats")
    logs = [line for line in lines if "supply.mines " in line]
    sites = defaultdict(list)
    for p in players:
        count = 0
        for v in supply.mines(supply.records(logs, p, stop=stop)):
            if v["kind"] in ("gold", "iron"):
                key = v["kind"], v["patch"], v["x"], v["y"]
                sites[key].append((v["ms"], p, v["workers"]))
                count += 1
        if not count:
            raise ValueError(f"no metal site reports for player {p}")
    rows = []
    for (kind, patch, x, y), series in sorted(sites.items()):
        for change in control(series, players):
            rows.append(dict(kind=kind, patch=patch, x=x, y=y, **change))
    return sorted(rows, key=lambda v: v["confirmed_ms"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--players", type=int, nargs=2, default=(1, 2))
    parser.add_argument("--through-ms", type=int)
    args = parser.parse_args()
    try:
        rows = switches(supply.game_log.path_lines(args.log), args.players, args.through_ms)
    except ValueError as err:
        parser.error(str(err))
    out = csv.DictWriter(sys.stdout, fieldnames=FIELDS)
    out.writeheader()
    out.writerows(rows)


if __name__ == "__main__":
    main()
