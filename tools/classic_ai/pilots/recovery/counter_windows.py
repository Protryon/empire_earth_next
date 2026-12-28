"""Follow one counter order or charge from its first decision through equal game clocks."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_payments as payments

rep = payments.rep
stops = payments.stops
WING = {"cav07_carabineers_gun", "cav09_dragoon_gun"}
ACTIONS = ("gold", "support", "screen", "pick")


def selections(events, marker):
    prefix = payments.DECISION + "counter." + marker + " "
    for ms, raw in events:
        if raw.startswith(prefix):
            yield ms, stops.game_log.kv(raw)


def orders(training, start, end, name):
    """A paid class can also serve other missions. Don't label payments by intent."""
    counts = Counter()
    for ms, unit, qty, _, _ in training:
        if start <= ms < end:
            counts[unit] += qty
    return dict(same_class=counts[name], foot=sum(counts[k] for k in payments.LINE),
                close=sum(counts[k] for k in payments.ROYAL), mounted=sum(counts[k] for k in WING),
                hand=counts["inf08_hand_cannoneer"], guns=sum(counts[k] for k in rep.guns.march.GUNS))


def measure(root, a, b, prices, marker):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / r["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    observed = [list(selections(stops.trace(lines, seat, end-1), marker)) for lines in logs]
    if observed[0]:
        raise ValueError("the control already has the selected decision")
    at, detail = observed[1][0] if observed[1] else (None, {})
    ticks = [(d / "ticks").read_bytes().splitlines() for d in paths]
    stops.town.joined_fights.verify_ticks(*ticks, at)
    for row, lines, events in zip((a, b), logs, observed, strict=True):
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, decision=marker, at_ms=at, calls=len(events),
                      requested=sum(int(d.get("order", 0)) for _, d in events))
        if at is not None:
            result.update({"first_" + k: v for k, v in detail.items()})
            training = list(rep.training(lines, seat, end))
            result.update(orders(training, at, end, detail.get("name")))
            for seconds in (120, 600, 1200):
                stop = at + seconds * 1000
                if stop <= end:
                    values = orders(training, at, stop, detail.get("name"))
                    values.update(stops.town.window(lines, seat, at, stop, prices))
                    result.update({f"{key}_{seconds}": value for key, value in values.items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure, ACTIONS)
