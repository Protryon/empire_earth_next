"""Link tower casualties to the last accepted gold order for the same worker."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from raids.metrics import DEATH, EVENT, HIT


GATHER = re.compile(r"next next\.cmd gather n=1 .* first=(\d+) result=ok ")
ORDER = re.compile(r"probe\.gold unit=(\d+) from=(\d+),(\d+) mine=(\d+) to=(\d+),(\d+) known=([\d,/]*)")


def risk(start, goal, tower):
    """Match resource.lua's destination and straight-segment checks."""
    x, y, r = tower
    if (goal[0] - x) ** 2 + (goal[1] - y) ** 2 <= r * r:
        return True
    dx, dy = goal[0] - start[0], goal[1] - start[1]
    x, y = x - start[0], y - start[1]
    length2 = dx * dx + dy * dy
    return 0 < x * dx + y * dy < length2 and (x * dy - y * dx) ** 2 <= r * r * length2


def inspect(lines, seat):
    orders, hit = {}, None
    mines = defaultdict(Counter)
    for line in lines:
        previous, hit = hit, None
        event = EVENT.match(line)
        if not event:
            continue
        at, player, msg = int(event[1]), int(event[2]), event[3]
        if player != seat:
            if h := HIT.match(msg):
                hit = (at, int(h[3]), int(h[4]), int(h[5]), player), int(h[2])
            continue
        if gather := GATHER.match(msg):
            orders.pop(int(gather[1]), None)
        if order := ORDER.search(msg):
            worker, x, y, mine, tx, ty = map(int, order.groups()[:6])
            towers = [tuple(map(int, t.split(","))) for t in order[7].split("/") if t]
            key = f"{mine} at {tx},{ty}"
            orders[worker] = key, (x, y), (tx, ty), towers
            mines[key]["orders"] += 1
        if " doing=gold " not in msg or f"killer={5 - seat}:b_guard_tower_" not in msg:
            continue
        death = DEATH.match(msg)
        if not death or death[1] != "citizen":
            continue
        x, y, killer = map(int, death.groups()[1:])
        if not previous or previous[0] != (at, seat, x, y, killer) or previous[1] not in orders:
            mines["unlinked"]["deaths"] += 1
            continue
        key, start, goal, towers = orders.pop(previous[1])
        row = mines[key]
        row["deaths"] += 1
        if towers and not any(risk(start, goal, t) for t in towers):
            row["clear_with_memory"] += 1
            row["died_inside_remembered_radius"] += any(
                (x - a) ** 2 + (y - b) ** 2 <= r * r for a, b, r in towers)
    return mines


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path, help="trace from probe.py --gold")
    parser.add_argument("seat", type=int, choices=(2, 3))
    args = parser.parse_args()
    with args.trace.open(errors="replace") as lines:
        print(json.dumps(inspect(lines, args.seat), indent=2, sort_keys=True))
