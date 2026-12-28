"""Track actual gun use from the first difference in an order or simulation tick."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import artillery_windows as guns
import defense_reach as reach


def compare(folders, logs, seat, end):
    ticks = [(folder / "ticks").read_bytes().splitlines() for folder in folders]
    tick = reach.boundary(*ticks, end)
    orders = (reach.target_windows.commands(log, seat, end) for log in logs)
    when, actions = reach.first_order(*orders)
    at = min((v for v in (tick, when) if v is not None), default=None)
    return at, actions


def measures(lines, seat, start, end, prices):
    paid = guns.receipts(lines, seat, end, guns.catalog())
    extra = next((ms for ms, *_ in paid[1] if start <= ms < end), None)
    yield "first_extra", extra
    fight = guns.engagement(lines, seat, end)
    for tag in (300, 600, 1200, "end"):
        stop = end if tag == "end" else start + tag * 1000
        if stop > end:
            continue
        window = guns.activity(fight, paid, start, stop)
        window.update(guns.stops.town.window(lines, seat, start, stop, prices))
        for key, value in window.items():
            yield f"{key}_{tag}", value


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    folders = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(guns.stops.game_log.path_lines(p / "game.log")) for p in folders]
    at, actions = compare(folders, logs, seat, end)
    for row, lines, order in zip((a, b), logs, actions, strict=True):
        out = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                   policy=row["policy"], end_ms=end, at_ms=at, first_change=order)
        if at is not None:
            out.update(measures(lines, seat, at, end, prices))
        yield out


if __name__ == "__main__":
    guns.stops.report(__doc__, measure)
