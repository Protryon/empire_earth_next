"""Measure artillery contact when a tower kills a departing soldier."""
from bisect import bisect_left, bisect_right
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march


def losses(lines, seat, team, start, end, opponents=None):
    """Follow one departing roster in [start, end), even after reassignment.

    Gun membership is fixed at departure. Its damage follows later upgrades.
    A gun counts as live through the millisecond of its recorded death. Shots
    include projectiles that arrived after the gun died. Log timestamps do
    not establish ordering within one millisecond.
    """
    if opponents is None:
        if seat not in (1, 2):
            raise ValueError("name the opponents outside a duel")
        opponents = {3 - seat}
    if end <= start or not team or seat <= 0 or not opponents or seat in opponents or min(opponents) < 1:
        raise ValueError("invalid roster, interval or players")
    # One pass for upgrades and a second pass for hits and deaths.
    if iter(lines) is lines:
        lines = list(lines)
    _, members = march.members_after_upgrades(lines, seat, None, start, team)
    guns = {uid for uid, unit in team.items() if unit in march.GUNS}
    hits, fallen, casualties = [], {}, []
    for ms, player, verb, _, data in march.escort.events(lines, end):
        if ms < start or player != seat:
            continue
        if verb == "hit" and int(data["owner"]) in opponents:
            if members.get(data["source"]) in guns:
                hits.append((ms, data["victim"], int(data["x"]), int(data["y"])))
        if verb not in ("unit.death", "next.death") or data["unit"] == "pathpoint":
            continue
        uid = members.get(data["id"])
        if uid is None:
            continue
        if uid in fallen:
            raise ValueError("duplicate departure member death")
        fallen[uid] = ms
        if any(data["killer"].startswith(f"{enemy}:b_guard_tower_") for enemy in opponents):
            casualties.append((ms, uid, data))

    hits.sort()
    times = [hit[0] for hit in hits]
    result = []
    for ms, uid, data in casualties:
        stop = bisect_right(times, ms)
        recent = hits[bisect_left(times, ms - 30000):stop]
        live = sum(gun not in fallen or fallen[gun] >= ms for gun in guns)
        if not guns:
            status = "no_guns"
        elif not live:
            status = "all_lost"
        elif not stop:
            status = "no_hit_yet"
        else:
            status = "firing" if recent else "quiet"
        tower = data.get("last")
        x, y = int(data["x"]), int(data["y"])
        result.append(dict(
            ms=ms, elapsed=ms - start, soldier=uid, casualty=data["id"], unit=data["unit"],
            gun=int(uid in guns), tower=tower, kind=data["killer"].split(":")[1],
            goal=data.get("goal"), x=x, y=y, guns=len(guns), live=live, status=status,
            first=times[0] - ms if times else None,
            last_age=ms - times[stop - 1] if stop else None,
            nearby=sum((tx - x)**2 + (ty - y)**2 <= 144 for _, _, tx, ty in recent),
            direct=sum(target == tower for _, target, _, _ in recent),
            earlier=sum(target == tower for _, target, _, _ in hits[:stop]),
            later=sum(target == tower for _, target, _, _ in hits[stop:])))
    return result


def latest_departures(records):
    """Count each death once, crediting its latest qualifying march.

    Use the actual ID at death. Two rosters may name different versions
    of the soldier if it was upgraded between departures.
    """
    latest = {}
    for row in records:
        key = tuple(row[field] for field in ("policy", "seed", "seat", "ms", "casualty"))
        if key not in latest or int(latest[key]["start"]) < int(row["start"]):
            latest[key] = row
        elif int(latest[key]["start"]) == int(row["start"]):
            raise ValueError("same death in simultaneous departures")
    return list(latest.values())
