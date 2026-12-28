"""Compare sending the same threatened crew to a new tree or home."""
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as cover
import replacement_windows as orders
import transfer_stops as stops

CITIZENS = ("unit=citizen ", "unit=female_citizen ")


def reroutes(lines, seat, end):
    """A gather order counts once with the worker, destination and clock in the trace."""
    receipt = None
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.cmd":
            receipt = None
            if body.startswith("gather "):
                r = cover.kv(body)
                if r["result"] == "ok" and r["n"] == "1":
                    worker = int(r["first"])
                    if cover.retreat_audit.fingerprint([worker]) == r["ids"]:
                        receipt = ms, worker, int(r["a"])
        elif verb == "next.print" and body.startswith("classic_lua cutters.inland "):
            r = cover.kv(body)
            if receipt != (ms, int(r["worker"]), int(r["tree"])):
                raise ValueError("inland trip without matching gather order")
            yield receipt
            receipt = None


def crews(lines, seat, end):
    home, trees = {}, defaultdict(dict)
    for ms, _, ids in cover.moves(lines, seat, end):
        home[ms] = ids
    for ms, worker, tree in reroutes(lines, seat, end):
        if worker in trees[ms]:
            raise ValueError("two jobs for one cutter")
        trees[ms][worker] = tree
    last = -12000
    for ms in sorted(home.keys() | trees.keys()):
        returning, working = home.get(ms, set()), trees[ms]
        if returning.intersection(working) or len(returning) + len(working) > 4 or ms - last < 12000:
            raise ValueError("overlapping withdrawal or oversized crew")
        yield ms, returning, working
        last = ms


def deliveries(lines, seat, start, stop, ids):
    # The first deposit may contain wood already carried at the alarm.
    trips = Counter()
    second = None
    for ms, verb, body in cover.events(lines, seat, stop):
        if ms >= start and verb == "deposit":
            r = cover.kv(body)
            worker = int(r["unit"])
            if worker in ids and r["res"] == "3" and int(r["amount"]) > 0:
                trips[worker] += 1
                if trips[worker] == 2 and second is None:
                    second = ms - start
    return dict(delivered=len(trips), repeated=sum(n > 1 for n in trips.values()), second_ms=second)


def casualties(lines, seat, start, stop):
    """Use the same land combat filter as the pressure report for town losses."""
    counts = Counter()
    for ms, verb, body in cover.events(lines, seat, stop):
        if not start <= ms < stop or verb != "next.death" or not body.startswith(CITIZENS):
            continue
        if stops.game_log.off_map_citizen(" " + body + " "):
            continue
        data = cover.kv(body)
        if not data["killer"].startswith(f"{3-seat}:"):
            continue
        distance = int(data["d"])
        job = data["doing"]
        counts["home" if 0 <= distance <= 16 else "away" if distance > 16 else "unknown"] += 1
        counts[job if job in ("wood", "farm", "gold", "iron") else "other"] += 1
    return {"town_lost_" + k: counts[k] for k in ("home", "away", "unknown", "wood", "farm", "gold", "iron", "other")}


def ship_kill(record, seat):
    killer = record.get("killer", "").split(":")
    return (len(killer) > 1 and killer[0] == str(3 - seat)
            and orders.roster().get(killer[1], {}).get("mCategory") == "4")


def follow_crews(lines, seat, moves, end, seconds=180):
    """Count each worker once from their first alarm in that game.

    The set of exposed people can change after the first intervention.
    Do not use this for the paired comparison of the same original crew.
    """
    window = seconds * 1000
    first = {}
    result = Counter()
    for ms, home, trees in moves:
        for uid in home.union(trees):
            if uid in first:
                if ms - first[uid][0] < window:
                    result["moved_again"] += 1
                continue
            if ms + window <= end:
                first[uid] = ms, trees.get(uid)
    result["people"] = len(first)
    result["direct"] = sum(tree is not None for _, tree in first.values())
    lost, changed, deliveries = set(), set(), Counter()
    active, stopped = set(), set()
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.cmd" and body.startswith(("gather ", "stop ")):
            r = cover.kv(body)
            if r["result"] != "ok" or r["n"] != "1":
                continue
            uid = int(r["first"])
            if uid in first:
                start, tree = first[uid]
                if tree is None or not start <= ms < min(start + 30000, start + window):
                    continue
                if body.startswith("stop "):
                    if uid in active and r["ids"] == cover.retreat_audit.fingerprint([uid]):
                        stopped.add(uid)
                elif ms == start and int(r["a"]) == tree:
                    # Ignore any stop or job earlier in the same update.
                    active.add(uid)
                elif uid in active and int(r["a"]) != tree:
                    changed.add(uid)
        elif verb == "deposit" or (verb == "next.death" and body.startswith(CITIZENS)):
            r = cover.kv(body)
            uid = int(r["unit"] if verb == "deposit" else r["id"])
            if uid not in first or not first[uid][0] <= ms < first[uid][0] + window:
                continue
            if uid in lost:
                raise ValueError("event after worker removal")
            if verb == "next.death":
                lost.add(uid)
                if stops.game_log.off_map_citizen(" " + body + " "):
                    result["off_map"] += 1
                else:
                    result["dead"] += 1
                    if ship_kill(r, seat):
                        result["naval"] += 1
            elif int(r["amount"]) > 0:
                deliveries[uid] += 1
                bucket = {"3": "wood", "5": "gold", "6": "iron"}.get(r["res"], "other")
                result[bucket] += int(r["amount"])
    result.update(changed_30=len(changed), delivered=len(deliveries), repeated=sum(v >= 2 for v in deliveries.values()))
    result.update(stopped_30=len(stopped), interrupted_30=len(stopped | changed))
    fields = ("people", "direct", "changed_30", "stopped_30", "interrupted_30", "moved_again", "dead", "off_map", "naval",
              "delivered", "repeated", "wood", "gold", "iron", "other")
    return {f"observed_{key}_{seconds}": result[key] for key in fields}


def home_stops(lines, seat, end):
    """Match accepted single-worker stops to the most recent order home."""
    recalled = {}
    for ms, verb, body in cover.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua cutters.evade "):
            for uid in cover.kv(body)["ids"].split(","):
                recalled[int(uid)] = ms
        elif verb == "next.cmd" and body.startswith("stop "):
            r = cover.kv(body)
            if r["result"] != "ok" or r["n"] != "1":
                continue
            uid = int(r["first"])
            if uid in recalled and ms - recalled[uid] < 30000 and r["ids"] == cover.retreat_audit.fingerprint([uid]):
                yield ms, uid, recalled[uid]


def first_effect(logs, seat, end, orders):
    """A stop can be prevented before any crew finds a different tree.

    Keep the time of the shared withdrawal for the worker comparison.
    Verify identical simulation ticks through the start of the actual
    intervention, which may occur up to 30 seconds later.
    """
    direct = next((ms for ms, _, trees in orders[1] if trees), None)
    protected = set(home_stops(logs[1], seat, end))
    for stop in home_stops(logs[0], seat, end):
        ms, uid, alarm = stop
        if direct is not None and direct <= ms:
            break
        if stop not in protected:
            if not all(any(t == alarm and uid in home for t, home, _ in arm) for arm in orders):
                raise ValueError("stop without a matching order home")
            return alarm, ms
    return direct, direct


def compare(root, a, b, prices):
    seed, seat, end = a["seed"], int(a["seat"]), int(a["sample_ms"])
    folders = [root / seed / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [list(stops.game_log.path_lines(folder / "game.log")) for folder in folders]
    orders = [list(crews(lines, seat, end)) for lines in logs]
    first, effect = first_effect(logs, seat, end, orders)
    cover.joined_fights.verify_ticks(*[(p / "ticks").read_bytes().splitlines() for p in folders], effect)
    if first is not None:
        old, new = [next((r for r in row if r[0] == first), None) for row in orders]
        if not old or old[2] or old[1] != new[1].union(new[2]):
            raise ValueError("the two policies moved different people")
        ids = old[1]
    for row, lines, moves in zip((a, b), logs, orders, strict=True):
        out = dict(seed=seed, seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                   end_ms=end, at_ms=first, effect_ms=effect, alarms=len(moves), home=sum(len(h) for _, h, _ in moves),
                   inland=sum(len(t) for _, _, t in moves))
        out["home_stops_30"] = sum(1 for _ in home_stops(lines, seat, end))
        people = Counter(uid for _, home, trees in moves for uid in home.union(trees))
        out.update(distinct=len(people), moved_again=sum(n > 1 for n in people.values()))
        if first is not None:
            out.update(crew=",".join(map(str, sorted(ids))), redirected=len(new[2]), crew_size=len(ids))
            for seconds in (60, 180, 300, 600):
                stop = first + seconds * 1000
                if stop <= end:
                    data = cover.outcomes(lines, seat, first, stop, ids) | deliveries(lines, seat, first, stop, ids)
                    if seconds == 600:
                        data.update(casualties(lines, seat, first, stop))
                    out.update({f"{key}_{seconds}": v for key, v in data.items()})
        out.update(follow_crews(lines, seat, moves, end))
        yield out


if __name__ == "__main__":
    stops.report(__doc__, compare)
