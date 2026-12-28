"""Measure the Dark Age payment and the army on paired Classic starts."""

from functools import cache
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dark_funding
import defense_reach as reach

stops = reach.stops
SUPPORT = {"arch03_simple_bowman", "cav04_bronze_spear_cavalry"}


@cache
def units():
    return dark_funding.standing.pressure.priority.units()


def balances(lines, seat, end):
    """Hold decisions do not necessarily change the next command."""
    first = None
    holds = 0
    for ms, text in stops.trace(lines, seat, end):
        if not text.startswith("next next.print classic_lua refill.bank "):
            continue
        d = stops.game_log.kv(text)
        if (d["name"] not in SUPPORT or d["age"] != "3" or int(d["army"]) < 12
                or int(d["field"]) < max(20, int(d["army"])) or int(d["income"]) <= 0):
            raise ValueError(f"unexpected reserve decision at {ms}")
        first = first or ms
        holds += 1
    return dict(first_hold_ms=first, holds=holds)


def measure(root, a, b, _prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    tick = reach.boundary(*[(p / "ticks").read_bytes().splitlines() for p in paths], end)
    order, _ = reach.first_order(*(reach.target_windows.commands(lines, seat, end) for lines in logs))
    holds = [balances(lines, seat, end) for lines in logs]
    when = holds[1]["first_hold_ms"]
    if holds[0]["holds"] or any(t is not None and (when is None or t < when) for t in (tick, order)):
        raise ValueError("earlier change or hold in control")
    for row, lines, decisions in zip((a, b), logs, holds, strict=True):
        payment = dark_funding.record(lines, seat, end, units())
        if decisions["holds"] and (not payment["ordered_ms"] or decisions["first_hold_ms"] < payment["ordered_ms"]):
            raise ValueError("held up support before saving for Dark")
        yield dict(seed=row["seed"], policy=row["policy"], control=a["policy"], trial=b["policy"],
                   order_ms=order, tick_ms=tick, **decisions, **payment)


if __name__ == "__main__":
    stops.report(__doc__, measure)
