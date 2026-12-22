"""Estimate exposure along militia moves recorded with the withdrawal probe."""
import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retreat_audit
import worker_orders
import game_log


def raiders(lines, player):
    """Check every fragment against the militia's count for that decision."""
    pattern = re.compile(rf"^EE-AI (\d+) p{player} \S+ next\.print classic_lua (militia run|militia\.foes) ")
    batches = {}
    expected = 0
    for line in lines:
        if not (event := pattern.match(line)):
            continue
        ms, fields = int(event[1]), game_log.kv(line)
        if event[2] == "militia run":
            if expected or ms in batches:
                raise ValueError(f"incomplete or duplicate decision at {ms}")
            if int(fields["citizens"]):
                expected = int(fields["raiders"])
                batches[ms] = {}
            continue
        group = batches.get(ms)
        if (not expected or group is None or int(fields["start"]) != len(group) + 1
                or int(fields["count"]) != expected):
            raise ValueError(f"unexpected raider positions at {ms}")
        for entry in fields["units"].split(","):
            unit, x, y, reach = map(int, entry.split(":"))
            if unit in group or len(group) >= expected or min(x, y, reach) < 0:
                raise ValueError(f"invalid raider at {ms}")
            # Range is in hundredths of a tile. Allow a tile for the two
            # footprints, with a minimum two-tile radius for melee.
            group[unit] = x, y, max(2, 1 + reach / 100)
        if len(group) == expected:
            expected = 0
    if expected:
        raise ValueError("missing final raider positions")
    return batches


def exposure(start, goal, enemies):
    """Classify the direct segment, without assuming the path the worker took."""
    sx, sy = start
    dx, dy = goal[0] - sx, goal[1] - sy
    length2 = dx * dx + dy * dy
    crosses = destination = False
    for x, y, radius in enemies:
        u, v = x - sx, y - sy
        if u * u + v * v <= radius * radius:
            return "start"
        if (u - dx) ** 2 + (v - dy) ** 2 <= radius * radius:
            destination = True
        if 0 < u * dx + v * dy < length2 and (u * dy - v * dx) ** 2 <= radius * radius * length2:
            crosses = True
    return "destination" if destination else "crossing" if crosses else "clear"


def group_response(log, player, minimum):
    """Estimate whom two withdrawal rules would select and check fire on those raiders."""
    if minimum < 1:
        raise ValueError("minimum group size must be positive")
    groups = raiders(game_log.path_lines(log), player)
    if not groups:
        raise ValueError("no militia withdrawals recorded with the probe")
    victims, hits, screens = {}, defaultdict(list), set()
    end = 0
    for line in game_log.path_lines(log):
        event = worker_orders.EVENT.match(line)
        if not event:
            continue
        ms = int(event[1])
        end = max(end, ms)
        if int(event[2]) != player:
            continue
        manager, verb, body = event.group(3, 4, 5)
        if (manager, verb) == ("combat", "hit"):
            f = game_log.kv(body)
            if int(f["owner"]) != player:
                hits[int(f["victim"])].append(ms)
        elif verb == "next.print" and body.startswith("classic_lua militia.screen "):
            screens.add(ms)
        elif verb == "next.print" and body.startswith("classic_lua militia.path "):
            f = game_log.kv(body)
            victim = int(f["victim"]), int(f["vx"]), int(f["vy"])
            if victims.setdefault(ms, victim) != victim:
                raise ValueError(f"inconsistent victim positions at {ms}")
    if victims.keys() != groups.keys():
        raise ValueError("unmatched withdrawal positions")

    counts = Counter(orders=0, selections=0, gathering=0, moving=0, within_four=0, exposed=0,
                     outside_both=0, gathering_outside_both=0, repeat=0, observed=0,
                     hit_in_4s=0, hit_in_12s=0, screen=0, screen_and_hit=0)
    previous = {}
    for ms, _, roster in retreat_audit.orders(game_log.path_lines(log), player):
        victim, vx, vy = victims[ms]
        enemies = groups[ms]
        if len(roster) < minimum:
            previous.update(dict.fromkeys(roster, ms))
            continue
        counts["orders"] += 1
        for worker, (x, y, action) in roster.items():
            close = (x - vx)**2 + (y - vy)**2 <= 16
            # The targeted policy allows one more tile than the route probe.
            exposed = worker == victim or any((x - a)**2 + (y - b)**2 <= (r + 1)**2
                                               for a, b, r in enemies.values())
            clear = not (close or exposed)
            counts.update(selections=1, gathering=action == "gather", moving=action == "move",
                          within_four=close, exposed=exposed, outside_both=clear,
                          gathering_outside_both=clear and action == "gather",
                          repeat=worker in previous and ms - previous[worker] <= 12_000)
            previous[worker] = ms
        if end < ms + 12_000:
            continue
        # Include towers and units already fighting. A hit establishes
        # contact with the original raiders, not which defender arrived.
        def hit_in(window):
            return any(bisect_right(hits[u], ms + window) > bisect_right(hits[u], ms) for u in enemies)

        hit = hit_in(12_000)
        counts.update(observed=1, hit_in_4s=hit_in(4_000), hit_in_12s=hit,
                      screen=ms in screens, screen_and_hit=ms in screens and hit)
    return dict(counts)


def classify(moves, groups, deaths):
    """Separate assignments, last orders before contact and final moves."""
    index, previous, crossings = {}, {}, []
    counts = {k: Counter() for k in ("assignments", "before_contact", "moving_at_death", "before_hit_still_moving")}
    repeats = {k: Counter() for k in counts}

    def count(key, risk, change):
        counts[key][risk] += 1
        if change is not None:
            repeats[key][change] += 1

    for ms, goal, roster in moves:
        if ms in index or not groups.get(ms):
            raise ValueError(f"missing raiders or repeated move at {ms}")
        seen = {}
        for unit, (x, y, action) in roster.items():
            risk = exposure((x, y), goal, groups[ms].values())
            change = retreat_audit.repeat_kind(previous.get(unit), ms, goal, x, y, action)
            previous[unit] = ms, goal
            seen[unit] = risk, change
            count("assignments", risk, change)
        index[ms] = goal, seen
    if index.keys() != groups.keys():
        raise ValueError("unmatched decisions")
    for death in deaths:
        for moment in ("before_contact", "before_death"):
            order = death[moment]
            if not order or order.get("withdrawal") != "militia":
                continue
            ms = order["ms"]
            goal, seen = index.get(ms, (None, {}))
            if (goal != (order["a"], order["b"]) or order["n"] != len(seen)
                    or death["worker"] not in seen):
                raise ValueError(f"worker order disagrees with position probe at {ms}")
            risk, change = seen[death["worker"]]
            if moment == "before_contact":
                count(moment, risk, change)
                if risk == "crossing":
                    crossings.append(death)
            elif death["now"] == "move":
                count("moving_at_death", risk, change)
                if death["contact_ms"] is not None and ms < death["contact_ms"]:
                    count("before_hit_still_moving", risk, change)
    return dict(orders=len(index), **counts, repeats=repeats, crossings_before_contact=crossings)


def report(log, player, receipts=None):
    if receipts is not None:
        ticks = log.with_name("ticks").read_bytes()
        if not ticks or ticks != receipts.with_name("ticks").read_bytes():
            raise ValueError("the probe and worker log must have identical ticks")
    summary = worker_orders.order_summary(game_log.path_lines(receipts or log), player, per_death=True)
    deaths = summary.get("casualties", [])
    if len(deaths) != summary["combat_deaths"]:
        raise ValueError("need victim IDs and group receipts for each casualty")
    groups = raiders(game_log.path_lines(log), player)
    if not groups:
        raise ValueError("no militia withdrawals recorded with the probe")
    moves = retreat_audit.orders(game_log.path_lines(log), player)
    return classify(moves, groups, deaths)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path, help="game.log with the withdrawal.patch trace")
    parser.add_argument("--player", type=int, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--receipts", type=Path, help="for older probes, a matching game.log with group and victim IDs")
    mode.add_argument("--group-response", type=int, metavar="MINIMUM",
                      help="check exposure and return fire for retreats of at least this many workers")
    args = parser.parse_args()
    if args.group_response is not None:
        result = group_response(args.log, args.player, args.group_response)
    else:
        result = report(args.log, args.player, args.receipts)
    print(json.dumps(result, indent=2))
