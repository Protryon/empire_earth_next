"""Measure work time and deaths around the first skipped fallback trip to wood."""
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_stops as stops


def decisions(events):
    return [(ms, stops.game_log.kv(body)) for ms, body in events
            if body.startswith("next next.print classic_lua wood.hold ")]


def workers(samples, events, seat, start, stop):
    """Count worker observations, not distinct citizens. A load proves a delivery, not a birth."""
    sample = [s for s in samples if start <= int(s["ms"]) < stop]
    totals = {"observations": len(sample)}
    for field in ("workers", "idle", "gather_wood", "gather_food", "gather_gold", "gather_iron", "gather_stone"):
        totals[field] = sum(int(s[field]) for s in sample)
    paid = set()
    deaths = wood = idle = unpaid = unpaid_wood = 0
    for ms, body in events:
        if ms >= stop:
            break
        if body.startswith("- deposit "):
            receipt = stops.game_log.kv(body)
            if int(receipt["amount"]) > 0:
                paid.add(receipt["unit"])
        elif (ms >= start and body.startswith("next next.death unit=citizen ")
              and f" killer={3-seat}:" in body and not stops.game_log.off_map_citizen(body)):
            unit = stops.game_log.kv(body)
            cutting = unit["doing"] == "wood"
            missing = unit["id"] not in paid
            deaths += 1
            wood += cutting
            idle += unit["doing"] == "idle"
            unpaid += missing
            unpaid_wood += cutting and missing
    return dict(totals, deaths=deaths, dead_wood=wood, dead_idle=idle,
                no_delivery=unpaid, wood_no_delivery=unpaid_wood)


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / r["seed"] / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    trace = [list(stops.trace(lines, seat, end-1)) for lines in logs]
    old, trial = map(decisions, trace)
    if old:
        raise ValueError("the control already skipped a fallback trip")
    at, detail = trial[0] if trial else (None, {})
    ticks = [(d / "ticks").read_bytes().splitlines() for d in paths]
    stops.town.joined_fights.verify_ticks(*ticks, at)
    for row, path, lines, events in zip((a, b), paths, logs, trace, strict=True):
        record = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, at_ms=at, calls=len(decisions(events)))
        if at is not None:
            record.update({"first_" + key: value for key, value in detail.items()})
            with (path / "economy.csv").open() as stream:
                player = "local" if seat == 1 else "opponent"
                samples = [s for s in csv.DictReader(stream) if s["seat"] == player]
            for seconds in (120, 600, 1200):
                stop = at + seconds * 1000
                if stop <= end:
                    values = workers(samples, events, seat, at, stop)
                    costs = stops.town.window(lines, seat, at, stop, prices)
                    if values.pop("deaths") != costs["civilians"]:
                        raise ValueError("worker orders and combat deaths disagree")
                    values.update(costs)
                    record.update({f"{key}_{seconds}": value for key, value in values.items()})
        yield record


if __name__ == "__main__":
    stops.report(__doc__, measure)
