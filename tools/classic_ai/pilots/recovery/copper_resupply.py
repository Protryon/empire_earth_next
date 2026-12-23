"""Check a passive army probe against the actual game and count affordable reserve exceptions."""
import argparse
from collections import Counter
from fractions import Fraction
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import force_supply

OFFSETS = (0, 1, 5, 10)
PERIOD = 15 * 60_000
SUPPLY = ("forces.supply", "forces.options")


def time_left(goal, stock, rates):
    """Return the longest refill time in income periods. Do not extrapolate a missing income."""
    wait = Fraction(0)
    for need, have, gain in zip(goal, stock, rates, strict=True):
        if need > have:
            if not gain:
                return None
            wait = max(wait, Fraction(need - have, gain))
    return wait


def spare(row, cost):
    """Buying one soldier must leave the projected payment time unchanged."""
    if row["share"] != 1000:
        return False
    goal, stock, rates = row["goal"], row["stock"], row["rate"]
    after = tuple(have - price for have, price in zip(stock, cost, strict=True))
    if min(after) < 0 or not any(a < g and c for a, g, c in zip(after, goal, cost, strict=True)):
        return False
    wait = time_left(goal, stock, rates)
    return bool(wait) and time_left(goal, after, rates) == wait


def decisions(records, start, stop):
    """Observations can repeat the same order. Count at most one opening per sample."""
    last = -1
    for row, choices in records:
        ms = row["ms"]
        if ms <= last or row["queued"] < 0 or row["size"] < 0 or row["epoch"] < 2:
            raise ValueError("unexpected observer record")
        last = ms
        if not start <= ms < stop:
            continue
        requests = [u for u in choices if u["requests"]]
        ready = [u for u in requests if u["free"] and u["production"] and u["cash"]]
        denied = [u for u in ready if not u["budget"]]
        idle = row["queued"] == 0
        extra = [u for u in denied if spare(row, u["cost"])]
        permit = any(u["budget"] for u in ready)
        include = idle and not permit and bool(extra)
        yield dict(ms=ms, epoch=row["epoch"], soldiers=row["size"], checks=1,
                   overrun=int(row["threat"] > row["strength"]), idle=int(idle),
                   requests=int(idle and bool(requests)), stocked=int(idle and bool(ready)),
                   authorized=int(idle and permit), blocked=int(idle and bool(denied) and not permit),
                   reserve=int(idle and bool(denied) and not permit and row["share"] == 1000),
                   spare=int(include), options="/".join(u["name"] for u in extra) if include else "")


def summarize(records, start, stop):
    if start < 0 or stop <= start or (stop-start) % PERIOD:
        raise ValueError("expected complete fifteen-minute intervals")
    decisions_seen = list(decisions(records, start, stop))
    counts = ("checks", "overrun", "idle", "requests", "stocked", "authorized", "blocked", "reserve", "spare")
    for left in range(start, stop, PERIOD):
        part = [r for r in decisions_seen if left <= r["ms"] < left + PERIOD]
        if not part:
            raise ValueError("missing supply observations")
        first = next((r for r in part if r["spare"]), {})
        names = Counter(k for r in part if r["options"] for k in r["options"].split("/"))
        yield dict(begin=left//60_000, end=(left+PERIOD)//60_000,
                   **{field: sum(r[field] for r in part) for field in counts},
                   first_ms=first.get("ms"), first_size=first.get("soldiers"),
                   choices="/".join(f"{k}={v}" for k, v in sorted(names.items())))


def audit(root, probe, seed):
    for arm, observer, mods in [("home", "allarmy", ()), ("late", "fastarmy", ("spears.lua", "econ.lua"))]:
        seen = {}
        for offset in OFFSETS:
            game = panel.audit.load(root, seed, arm, mods, offset, seen)
            watch = panel.audit.load(probe, seed, observer, (*mods, "army.lua"), offset, seen)
            if watch.seconds != 9000:
                raise ValueError("wrong horizon")
            panel.audit.check_replay(game, watch.path, observation=SUPPLY)
            source = panel.audit.LOG.path_lines(watch.path / "game.log")
            records = list(force_supply.options(source, game.seat, 120 * 60_000))
            start = max(75, 15*((game.roll_ms+PERIOD-1)//PERIOD))
            for summary in summarize(records, start*60_000, 120*60_000):
                yield dict(seed=seed, seat=game.seat, policy=arm, offset=offset, **summary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("seed", type=int)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    panel.write(args.output, list(audit(args.root, args.probe, args.seed)))
