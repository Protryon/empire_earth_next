"""Follow the same people when a coastal watch identifies a different crew."""
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import inland_cutters as inland
import shore_contacts as contacts
import shore_refills as refills

cover = inland.cover


def orders(lines, seat, end):
    """A continued order is a decision, but is never another gather receipt."""
    alarms = defaultdict(dict)
    for ms, home, trees in inland.crews(lines, seat, end):
        alarms[ms].update({uid: ("home", None) for uid in home})
        alarms[ms].update({uid: ("inland", tree) for uid, tree in trees.items()})
    for ms, verb, body in cover.events(lines, seat, end):
        if verb != "next.print" or not body.startswith("classic_lua cutters.keep "):
            continue
        r = cover.kv(body)
        uid, tree = int(r["worker"]), int(r["tree"])
        if uid in alarms[ms]:
            raise ValueError("multiple decisions for a cutter")
        alarms[ms][uid] = ("keep", tree)
    last = -12000
    for ms in sorted(alarms):
        if not 1 <= len(alarms[ms]) <= 4 or ms - last < 12000:
            raise ValueError("crew size or alarm spacing")
        last = ms
    return dict(alarms)


def decision(arms, stops):
    """Take the union on the first changed alarm, including skipped citizens.

    Rebalancing can also override a shared alarm before a different crew
    is selected. In that case verify the common prefix up to that stop.
    """
    old, new = arms
    alarm = next((t for t in sorted(old.keys() | new.keys()) if old.get(t) != new.get(t)), None)
    for ms, uid, start in sorted(stops[0] ^ stops[1]):
        if alarm is not None and alarm <= ms:
            break
        if any(arm.get(start, {}).get(uid) != ("home", None) for arm in arms):
            raise ValueError("no shared order home")
        return start, ms
    return alarm, alarm


def naval_losses(lines, seat, end, arm, alarm):
    """Distinguish nearby crew outcomes from subsequent attacks on the rest of town."""
    recent = {}
    totals = Counter()
    for ms, verb, body in cover.events(lines, seat, end):
        if ms >= end:
            break
        if verb == "next.print" and body.startswith(("classic_lua cutters.evade ", "classic_lua cutters.inland ",
                                                      "classic_lua cutters.keep ")):
            for uid, (decision, _) in arm[ms].items():
                recent[uid] = ms, decision
        if verb != "next.death":
            continue
        row = cover.kv(body)
        killer = row.get("killer", "").split(":")
        if (row["unit"] not in contacts.CITS or len(killer) < 2 or killer[0] != str(3 - seat)
                or contacts.orders.roster().get(killer[1], {}).get("mCategory") != "4"
                or inland.stops.game_log.off_map_citizen(" " + body + " ")):
            continue
        job = row["doing"]
        totals[job if job in ("wood", "farm", "iron", "gold", "stone") else "other"] += 1
        if alarm is not None:
            totals["before" if ms < alarm else "during" if ms < alarm + 600000 else "after"] += 1
        last = recent.get(int(row["id"]))
        if last and ms - last[0] < 180000:
            totals[last[1]] += 1
    fields = ("wood", "farm", "iron", "gold", "stone", "other", "before", "during", "after", "home", "inland", "keep")
    return {"ship_" + key: totals[key] for key in fields}


def measure(root, a, b, prices):
    seed, seat, end = a["seed"], int(a["seat"]), int(a["sample_ms"])
    folders = [root / seed / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(inland.stops.game_log.path_lines(folder / "game.log")) for folder in folders]
    arms = [orders(lines, seat, end) for lines in logs]
    stops = [set(inland.home_stops(lines, seat, end)) for lines in logs]
    alarm, effect = decision(arms, stops)
    cover.joined_fights.verify_ticks(*[(folder / "ticks").read_bytes().splitlines() for folder in folders], effect)
    crew = set().union(*(arm.get(alarm, {}) for arm in arms))

    for row, lines, arm, cancelled in zip((a, b), logs, arms, stops, strict=True):
        out = dict(seed=seed, seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                   end_ms=end, alarm_ms=alarm, effect_ms=effect, people=len(crew), ids=",".join(map(str, sorted(crew))),
                   alarms=len(arm), home_stops_30=len(cancelled))
        counts = Counter(mode for batch in arm.values() for mode, _ in batch.values())
        first = Counter(mode for mode, _ in arm.get(alarm, {}).values())
        for mode in ("home", "inland", "keep"):
            out[mode] = counts[mode]
            out["first_" + mode] = first[mode]
        out["first_unselected"] = len(crew) - sum(first.values())
        out.update(naval_losses(lines, seat, end, arm, alarm))
        if alarm is not None:
            for seconds in (180, 600):
                limit = alarm + seconds * 1000
                if limit <= end:
                    data = cover.outcomes(lines, seat, alarm, limit - 1, crew)
                    data.update(inland.deliveries(lines, seat, alarm, limit - 1, crew))
                    data.update(refills.time_on_map(lines, seat, alarm, limit, crew))
                    out.update({f"{k}_{seconds}": v for k, v in data.items()})
        yield out


if __name__ == "__main__":
    inland.stops.report(__doc__, measure)
