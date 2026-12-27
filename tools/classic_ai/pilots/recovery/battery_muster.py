"""Connect the first requested mixed battery to the issued roster and the town's actual training."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replacement_windows as replacements

guns = replacements.guns
stops = guns.stops


def first_pair(lines, seat, end):
    """A plan can be abandoned before it receives a group number."""
    start = None
    for at, body, data in guns.march.decisions(lines, seat, prefixes=("fort.pair ", "army.attack ")):
        if at >= end or (start is not None and at != start):
            break
        if body.startswith("fort.pair "):
            if start is not None:
                return start, plan, None
            start, plan = at, data
        elif start is not None and data.get("mission") == "2":
            return start, plan, int(data["id"])
    return (start, plan, None) if start is not None else None


def muster(first, teams, training, end):
    """Measure factory throughput during assembly. Only the typed roster proves participation."""
    if not first:
        return {}
    start, plan, group = first
    departure = [(ms, roster) for (ms, n), roster in teams.items() if start <= ms < end and n == group]
    if len(departure) > 1:
        raise ValueError("duplicate departure for a planned group")
    stop, roster = departure[0] if departure else (end, {})
    key = {plan["quick"]: "Q", plan["long"]: "B"}
    queue = [(key[name] * paid, str(factory)) for ms, name, paid, factory, _ in training
             if name in key and start <= ms < stop]
    result = dict(request_ms=start, group=group, quick=plan["quick"], held=plan["held"],
                  held_bombards=plan["held_long"], want_quick=plan["fast"], want_bombards=plan["far"],
                  observed_ms=stop-start, orders="".join(o for o, _ in queue),
                  factories=len({f for _, f in queue}))
    if departure:
        members = list(roster.values())
        result.update(march_ms=stop, members=len(members), quick_sent=members.count(plan["quick"]),
                      bombards_sent=members.count(plan["long"]), guns_sent=sum(n in guns.march.GUNS for n in members))
    return result


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    for row in (a, b):
        path = root / row["seed"] / f"{seat}-{row['policy']}" / "game.log"
        lines = list(stops.game_log.path_lines(path))
        training = list(replacements.training(lines, seat, end))
        paid = guns.receipts(lines, seat, end, guns.catalog())
        teams = guns.batteries.teams(lines, seat)
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                      policy=row["policy"], end_ms=end)
        result.update(guns.activity(guns.engagement(lines, seat, end), paid, 0, end))
        first = first_pair(lines, seat, end)
        result.update(muster(first, teams, training, end))
        if first:
            start = first[0]
            until = start + 180000
            if until <= end:
                result.update({f"{k}_180": v for k, v in replacements.summarize(training, start, until).items()})
                result["iron_180"] = stops.town.window(lines, seat, start, until, prices)["iron"]
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
