"""Match the first different attack order to both towns' subsequent combat and income."""
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_payments as payments

stops = payments.stops
COMMAND = "next next.cmd "


def commands(lines, seat, end):
    for ms, body in stops.trace(lines, seat, end):
        if ms < end and body.startswith(COMMAND):
            yield ms, body[len(COMMAND):]


def decision(left, right):
    """Unit lists, target, order and outcome all matter, including a missing command."""
    for a, b in zip_longest(left, right):
        if a == b:
            continue
        at = min(order[0] for order in (a, b) if order)
        orders = tuple(order[1] if order and order[0] == at else "" for order in (a, b))
        if not any(order.startswith("attack ") for order in orders):
            raise ValueError("first command change does not involve an attack")
        return at, orders
    return None, ("", "")


def epoch(lines, seat, at):
    current = None
    for line in lines:
        m = payments.SAMPLE.match(line)
        if m and int(m[2]) == seat and int(m[1]) <= at:
            current = int(m[3])
    return current


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    at, orders = decision(*(commands(log, seat, end) for log in logs))
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    stops.town.joined_fights.verify_ticks(*ticks, at if at is not None else end)
    for row, lines, order in zip((a, b), logs, orders):
        result = dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                      policy=row["policy"], end_ms=end, at_ms=at, first_change=order)
        if at is not None:
            result["sampled_epoch"] = epoch(lines, seat, at)
            for seconds in (60, 180, 600, 1200):
                stop = at + 1000 * seconds
                if stop <= end:
                    window = stops.town.window(lines, seat, at, stop, prices)
                    result.update({f"{name}_{seconds}": value for name, value in window.items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
