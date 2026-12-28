"""Follow accepted training through the gunpowder ages and count cavalry seen fighting together."""
from bisect import bisect_right
from collections import Counter, deque
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replacement_windows as rep

guns = rep.guns
stops = rep.stops
ROYAL = {"cav07_royal_cuirassier_sword", "cav09_imperial_cuirassier_sword"}
LINE = {"inf07_arquebus", "inf08_musketeer", "inf09_grenadier"}
POLES = {"inf06_pikeman", "inf08_halberdier"}
OLD = {"human_spear", "human_sword", "spear_thrower", "human_archer", "viking",
       "mounted_spear", "mounted_archer", "cavalry_archer"}
SAMPLE = re.compile(r"EE-GAME (\d+) p(\d+) sample epoch=(\d+)\b")
DECISION = "next next.print classic_lua "


def window(lines, seat, end):
    """The first sample at or above each epoch bounds measurement to within one sample."""
    first = None
    for line in lines:
        sample = SAMPLE.match(line)
        if sample and int(sample[2]) == seat and int(sample[1]) < end:
            age = int(sample[3])
            if age >= 9:
                return first, int(sample[1])
            if age >= 6 and first is None:
                first = int(sample[1])
    return first, end


def decisions(events):
    """Alert transitions take effect before purchases on the same strategy pass."""
    starts, clears, requests, held = [], [], [], set()
    for ms, raw in events:
        if not raw.startswith(DECISION):
            continue
        body = raw[len(DECISION):]
        if body.startswith("dispatch.defend "):
            starts.append(ms)
        elif body == "dispatch.clear":
            clears.append(ms)
        elif body.startswith(("army.counter name=", "counter.riders ")):
            requests.append((ms, stops.game_log.kv(body)))
        elif body.startswith("gun.hold "):
            held.add(ms)
    return starts, clears, requests, held


def receipts(training, info, first, stop):
    starts, clears, requests, held = info
    paid = Counter()
    guns_paid = guns_defending = 0
    for ms, name, qty, _, _ in training:
        if name in guns.march.GUNS:
            guns_paid += qty
            if bisect_right(starts, ms) > bisect_right(clears, ms):
                guns_defending += qty
        if first is not None and first <= ms < stop:
            paid[name] += qty
    return dict(guns_paid=guns_paid, guns_defending=guns_defending, alerts=len(starts),
                gun_holds_sampled=len(held), counter_requested=sum(int(d["order"]) for _, d in requests),
                first_request_ms=requests[0][0] if requests else None,
                max_seen=max((int(d["seen"]) for _, d in requests), default=0),
                max_goal=max((int(d["goal"]) for _, d in requests), default=0),
                soldiers=sum(q for n, q in paid.items() if rep.roster()[n]["mCategory"] == "5"),
                line=sum(paid[n] for n in LINE), poles=sum(paid[n] for n in POLES),
                old=sum(q for n, q in paid.items() if rep.roster()[n]["mFamily"] in OLD),
                cuirassiers=sum(paid[n] for n in ROYAL),
                siege=sum(paid[n] for n in guns.march.GUNS))


def together(hits):
    """Count distinct sources hitting within eight tiles of a hit during the previous 20s."""
    recent = deque()
    most = 0
    for ms, unit, x, y in hits:
        while recent and ms - recent[0][0] > 20000:
            recent.popleft()
        recent.append((ms, unit, x, y))
        most = max(most, len({uid for _, uid, a, b in recent if (x-a)**2 + (y-b)**2 <= 64}))
    return most


def parties(lines, seat, first, stop):
    """Join chunks of raid and push reports that only list IDs."""
    sizes, members = {}, {}
    for ms, body, d in guns.march.decisions(lines, seat, prefixes=("party.sent ", "push.sent ")):
        if first <= ms < stop:
            key = ms, body.split()[0], d["id"]
            chunk = d["members"].split(",")
            group = members.setdefault(key, set())
            if (sizes.setdefault(key, int(d["n"])) != int(d["n"]) or group.intersection(chunk)
                    or len(set(chunk)) != len(chunk) or not all(i.isdecimal() for i in chunk)):
                raise ValueError("invalid party roster")
            group.update(chunk)
    if any(len(group) != sizes[key] for key, group in members.items()):
        raise ValueError("incomplete party roster")
    return members.values()


def cavalry(teams, raids, deaths, hits, first, stop, seat):
    """Only type IDs from explicit rosters, death records or a confirmed last hit."""
    named, down, killers, victims = set(), set(), set(), set()
    largest = 0
    for (ms, _), group in teams.items():
        if first <= ms < stop:
            riders = {uid for uid, name in group.items() if name in ROYAL}
            named.update(riders)
            largest = max(largest, len(riders))
    for own, ms, d in deaths:
        if not first <= ms < stop:
            continue
        if own and d["unit"] in ROYAL:
            down.add(d["id"])
        killer = d.get("killer", "").split(":")
        if not own and len(killer) >= 2 and killer[0] == str(seat) and killer[1] in ROYAL:
            if rep.roster().get(d["unit"], {}).get("mCategory") == "5":
                victims.add(d["id"])
            if int(d.get("last", -1)) > 0:
                killers.add(d["last"])
    known = named | down | killers
    largest_party = max((len(group & known) for group in raids), default=0)
    strikes = [(ms, d["source"], int(d["x"]), int(d["y"])) for ms, d in hits
               if first <= ms < stop and d["source"] in known]
    return dict(largest_march=largest, largest_party=largest_party, observed_riders=len(known), riders_lost=len(down),
                soldier_kills=len(victims), riders_hitting=len({h[1] for h in strikes}),
                peak_hitting=together(strikes))


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    for row in (a, b):
        path = root / row["seed"] / f"{seat}-{row['policy']}" / "game.log"
        lines = list(stops.game_log.path_lines(path))
        first, stop = window(lines, seat, end)
        result = dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                      policy=row["policy"], end_ms=end, first_ms=first, stop_ms=stop)
        info = decisions((ms, body) for ms, body in stops.trace(lines, seat, end) if ms < end)
        paid = [t for t in rep.training(lines, seat, end) if t[0] < end]
        result.update(receipts(paid, info, first, stop))
        if first is not None:
            deaths = [(side == seat, ms, stops.game_log.kv(body)) for side in (1, 2)
                      for ms, body in stops.trace(lines, side, end) if body.startswith("cp unit.death ")]
            hits = [(ms, data) for ms, side, verb, _, data in guns.march.escort.events(lines, stop)
                    if verb == "hit" and side == seat and int(data["owner"]) == 3-seat]
            raids = parties(lines, seat, first, stop)
            result.update(cavalry(guns.batteries.teams(lines, seat), raids, deaths, hits, first, stop, seat))
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
