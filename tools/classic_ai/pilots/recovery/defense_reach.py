"""Compare pressure on a town and losses beyond it when a defensive policy changes."""
from collections import Counter
from itertools import zip_longest
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import target_windows

stops = target_windows.stops
exchange = stops.town.exchange


def clock(lines, until):
    """A changed posture can consume a draw before the first different command."""
    previous = 0
    for line in lines:
        match = re.search(rb" ms=(\d+) ", line)
        if not match or int(match[1]) <= previous:
            raise ValueError("invalid tick clock")
        previous = int(match[1])
        yield previous, line
        if previous >= until:
            return
    raise ValueError("incomplete recording")


def boundary(left, right, until):
    for a, b in zip(clock(left, until), clock(right, until), strict=True):
        if a[0] != b[0]:
            raise ValueError("replay clocks differ")
        if a != b and a[0] < until:
            return a[0]
    return None


def first_order(left, right):
    for a, b in zip_longest(left, right):
        if a == b:
            continue
        at = min(t[0] for t in (a, b) if t)
        return at, tuple(order[1] if order and order[0] == at else "" for order in (a, b))
    return None, ("", "")


def positions(lines, seat, start, stop, prices):
    """Use the unit's recorded integer distance from town, including all groups and domains."""
    data = Counter()
    for ms, body in stops.trace(lines, seat, stop):
        if not start <= ms < stop or not body.startswith("cp unit.death "):
            continue
        fields = stops.game_log.kv(body)
        bill = Counter()
        exchange.charge(bill, fields["unit"], prices)
        price = bill["military"]
        if not price:
            continue
        distance = int(fields["d"])
        band = "unknown" if distance < 0 else "home" if distance <= 16 else "near" if distance <= 25 else "far"
        data[band] += 1
        data[band + "_cost"] += price
    return {k: data[k] for band in ("home", "near", "far", "unknown") for k in (band, band + "_cost")}


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    tick = boundary(*[(p / "ticks").read_bytes().splitlines() for p in paths], end)
    order, actions = first_order(*(target_windows.commands(log, seat, end) for log in logs))
    at = min((t for t in (tick, order) if t is not None), default=None)
    for row, lines, action in zip((a, b), logs, actions, strict=True):
        result = dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                      policy=row["policy"], end_ms=end, at_ms=at, tick_ms=tick, order_ms=order, first_change=action)
        if at is not None:
            result["sampled_epoch"] = target_windows.epoch(lines, seat, at)
            for seconds in (180, 300, 600, 1200):
                stop = at + 1000 * seconds
                if stop > end:
                    continue
                town = stops.town.window(lines, seat, at, stop, prices)
                losses = positions(lines, seat, at, stop, prices)
                if sum(v for k, v in losses.items() if k.endswith("_cost")) != town["lost"]:
                    raise ValueError("distance counts differ from military losses")
                result.update({f"{k}_{seconds}": value for k, value in (town | losses).items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
