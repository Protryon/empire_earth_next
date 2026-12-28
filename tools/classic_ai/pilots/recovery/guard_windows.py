"""Measure the first actual reserve transfer, both the attacking group and the town left behind."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import march_support as support
import transfer_stops as stops


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    first = next(support.reinforcements(logs[1], seat, "reserve"), None)
    at = first[0] if first and first[0] < end else None
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    stops.town.joined_fights.verify_ticks(*ticks, at if at is not None else end)
    if at is not None:
        _, teams, count = support.rosters(logs, seat, at, "reserve")
    for index, row in enumerate((a, b)):
        result = dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                      policy=row["policy"], end_ms=end, at_ms=at)
        if at is not None:
            entry, ids = teams[index]
            result.update(entry, added=count if index else 0)
            for seconds in (300, 600, 900):
                stop = at + seconds * 1000
                if stop > end:
                    continue
                lines = logs[index]
                party = support.march.fight(lines, seat, ids, at, stop, prices, follow=True, structures=True)
                town = stops.town.window(lines, seat, at, stop, prices)
                for prefix, data in (("group", party), ("town", town)):
                    result.update({f"{prefix}_{k}_{seconds}": value for k, value in data.items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
