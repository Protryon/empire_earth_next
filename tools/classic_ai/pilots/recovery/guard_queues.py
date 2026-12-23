"""Read the military queue and the land orders sampled by Classic observers."""
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import budget_alarms
import force_supply
import game_log
import granary_pairs
import metal_crews
import territory_rows


def slots(lines, seat, end):
    """A queue may be read by several managers in one step. Take the last value for each slot."""
    seen = defaultdict(dict)
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua forces.paid "):
            d = game_log.kv(body)
            key = (int(d["id"]), int(d["pos"]))
            if key[1] < 0 or int(d["tech"]) <= 0:
                raise ValueError("invalid paid training slot")
            seen[ms][key] = (d["class"], d["domain"])
    return seen


def verify(a, b, seat, module):
    for side in (1, 2):
        granary_pairs.check_modules(territory_rows.modules(a, side), territory_rows.modules(b, side),
                                    [module] if side == seat else [])


def replay(folder, module):
    config, seed, start, end = arrivals.source(folder)
    seat = config["candidate_seat"]
    verify(Path(config["source"]), folder, seat, module)
    base = territory_rows.control_folder(config)
    ticks = (folder / "ticks").read_bytes()
    if not ticks or not (base / "ticks").read_bytes().startswith(ticks):
        raise ValueError(f"observer changed the game in {folder}")
    return seed, seat, start, end


def measure(samples, queues=None):
    counts, names = Counter(), Counter()
    for s, units in samples:
        if s["epoch"] < 3:
            continue
        counts["samples"] += 1
        stages = budget_alarms.supply(s, units, urgent=True)
        counts.update(stages)
        if "outmatched" not in stages or s["queued"] == 0 or queues is None:
            continue
        present = queues.get(s["ms"], {})
        if len(present) != s["queued"]:
            counts["unmatched"] += 1
            continue
        if all(domain == "sea" for _, domain in present.values()):
            counts["sea_only"] += 1
            names.update(name for name, _ in present.values())
            free = budget_alarms.supply(dict(s, queued=0), units, urgent=True)
            counts["sea_urgent"] += "urgent" in free
            counts["sea_income"] += "income" in free
        else:
            counts["other_queue"] += 1
    fields = ("samples", "outmatched", "empty", "saving", "blocked", "income", "urgent")
    naval = ("sea_only", "other_queue", "unmatched", "sea_income", "sea_urgent")
    return dict(**{k: counts[k] for k in fields},
                **{k: counts[k] if queues is not None else None for k in naval},
                sea_slots=" ".join(f"{name}:{amount}" for name, amount in sorted(names.items())))


def row(tag, seed, seat, start, end, observer, paid=None):
    samples = force_supply.options(game_log.path_lines(observer / "game.log"), seat, end)
    queues = None
    if paid is not None:
        n, s, a, b = replay(paid, "units.lua")
        if (n, s) != (seed, seat) or start < a or end > b:
            raise ValueError("wrong map, seat or time span for queue log")
        queues = slots(game_log.path_lines(paid / "game.log"), seat, end)
    sample_range = ((s, choices) for s, choices in samples if s["ms"] >= start)
    return dict(policy=tag, seed=seed, seat=seat, start_ms=start, end_ms=end, **measure(sample_range, queues))
