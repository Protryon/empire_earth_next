"""Verify Stone dock demand against a passive replay and count actual fishing deliveries."""
import argparse
from collections import Counter
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_openings as opening
import copper_scores as audit
import copper_scouts as observer
import fisheries

SHORE = re.compile(r"scout\.shore town=(-?\d+),(-?\d+) want=(\d+) boats=(\S*) docks=(\S*) fish=(\S*) \|")
QUEUE = re.compile(r"dock\.queue id=(\d+) queue=(\d+) training=(true|false) requested=(true|false) ")
ACTIVE = re.compile(r"dock\.active have=(\d+) want=(\d+) ")


def fishing_order(tech):
    """Map the training receipt through the unit class, including upgraded boats."""
    boats, _, units = fisheries.ship_classes()
    return units.get(int(tech)) in boats


def fishing_deposit(row):
    return str(row) in audit.bank.fishing_classes()


def items(field):
    return [s.split(":") for s in field.split("/") if s]


def distance2(a, b):
    return (a[0]-b[0])**2 + (a[1]-b[1])**2


def site(match):
    """Find the first working patch near a dock but beyond the town's radius."""
    town = int(match[1]), int(match[2])
    active = {int(target) for _, order, target in items(match[4]) if order == "gather"}
    docks = {int(k): tuple(map(int, pos.split(","))) for k, pos in items(match[5])}
    if not docks or not active:
        return None
    for name, pos, left in items(match[6]):
        if int(name) not in active or int(left) <= 0:
            continue
        xy = tuple(map(int, pos.split(",")))
        to_town = distance2(town, xy)
        near, dock = min((distance2(p, xy), k) for k, p in docks.items())
        if near <= 900 < to_town:
            return dict(patch=int(name), dock=dock, town_d2=to_town, dock_d2=near)
    return None


def coast(lines, seat):
    """Queue length can include other units. Count only dock snapshots that confirm training."""
    row = dict(snapshots=0, no_demand=0, active_outside=0, first_outside_ms=None,
               patch=None, dock=None, town_d2=None, dock_d2=None,
               queued_samples=0, first_queued_ms=None, last_queued_ms=None, peak_queue=0)
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.print classic_lua " not in line:
            continue
        ms = int(line.split(" ", 2)[1])
        if "dock.queue " in line:
            q = QUEUE.search(line)
            if not q:
                raise ValueError("malformed dock queue")
            if int(q[2]) > 0 and q[3] == "true":
                row["queued_samples"] += 1
                row["first_queued_ms"] = row["first_queued_ms"] or ms
                row["last_queued_ms"] = ms
                row["peak_queue"] = max(row["peak_queue"], int(q[2]))
        if "scout.shore " in line:
            m = SHORE.search(line)
            if not m:
                raise ValueError(f"malformed shore report at {ms}")
            row["snapshots"] += 1
            if int(m[3]) == 0:
                row["no_demand"] += 1
                extra = site(m)
                if extra:
                    row["active_outside"] += 1
                    if row["first_outside_ms"] is None:
                        row.update(extra, first_outside_ms=ms)
    return row


def lost_boat(body):
    """Classic reports a naval worker under next.death. Off-map removals include upgrades."""
    return body.startswith("next next.death unit=boat ") and not audit.LOG.off_map_citizen(body)


def fleet(lines, seat, limit):
    """Count paid boat orders and deposits from all fishing boats while both seats are playing."""
    row = dict(asked_ms=None, have=None, want=None, requests=0, first_paid_ms=None,
               second_paid_ms=None, paid=0, lost_boats=0)
    drops = {minute: Counter() for minute in (30, 45, 60)}
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, time, player, body = line.split(" ", 3)
        if player != f"p{seat}":
            continue
        ms = int(time)
        if body.startswith("next next.print classic_lua dock.active "):
            m = ACTIVE.search(body)
            if not m or not 0 < int(m[1]) < int(m[2]) <= 9:
                raise ValueError("invalid active dock request")
            if not row["requests"]:
                row.update(asked_ms=ms, have=int(m[1]), want=int(m[2]))
            row["requests"] += 1
        if ms > limit:
            continue
        if body.startswith("next next.cmd train "):
            order = audit.copper_orders.TRAIN.match(body)
            if not order:
                raise ValueError("unrecognized train command")
            if fishing_order(order[2]) and order[4] == "ok":
                if not int(order[1]) or order[1] != order[3]:
                    raise ValueError("unconfirmed fishing boat order")
                row["paid"] += int(order[1])
                row["first_paid_ms"] = row["first_paid_ms"] or ms
                if row["paid"] >= 2:
                    row["second_paid_ms"] = row["second_paid_ms"] or ms
        if lost_boat(body):
            row["lost_boats"] += 1
        if body.startswith("- deposit "):
            kind = re.match(r"- deposit unit=(\d+) cls=(\d+) ", body)
            if not kind:
                raise ValueError("unrecognized deposit")
            if fishing_deposit(kind[2]):
                dep = audit.copper_orders.DEPOSIT.match(body)
                if not dep or dep[1] != "2":
                    raise ValueError("unrecognized fishing boat delivery")
                for minute, amounts in drops.items():
                    if ms <= minute * 60000:
                        amounts[int(kind[1])] += int(dep[2])
    for minute, amounts in drops.items():
        complete = limit >= minute * 60000
        row[f"fish_{minute}"] = sum(amounts.values()) if complete else None
        row[f"fish_workers_{minute}"] = len(amounts) if complete else None
    return row


def comparison(root, controls, n, draft):
    original, change, watch = ("draft", "dcatch", "dshore") if draft else ("home", "catch", "harbor")
    extra = ("explore.lua",) if draft else ()
    modules = ("spears.lua", *extra)
    arms = {original: (controls, extra), change: (root, modules)}
    games, _ = opening.load_openings(n, arms, [0])
    a, b = games[original][0], games[change][0]
    short = audit.load(root, n, watch, modules, 0, {}, keep_openings=True)
    tags = ("scout.shore",) if draft else ("scout.shore", "dock.queue")
    count = observer.verify_survey(short, a, seconds=4500, observation=tags)
    probe = coast(audit.LOG.path_lines(short.path/"game.log"), a.seat)
    end = min(max(g.game[2][g.seat]) for g in (a, b))
    clock = a.game[2][a.seat][end]["ms"]
    for g in (a, b):
        row = audit.position(g, end)
        if row["sample_ms"] != clock:
            raise ValueError("unequal dock samples")
        income = fleet(audit.LOG.path_lines(g.path/"game.log"), g.seat, clock)
        start = income["asked_ms"]
        if g is b:
            if start is None:
                audit.check_replay(a, b.path)
            elif start < 4_500_000 and probe["first_outside_ms"] != start:
                raise ValueError(f"first request differs from the verified observer on {n}")
        if start is not None and (g is a or start >= (g.roll_ms or row["end_ms"])):
            raise ValueError("unexpected dock demand after Stone or in the control")
        diff = audit.compare(g, a, earliest=start or clock)
        ages = g.game[3][g.seat]
        detail = dict(got_copper_ms=ages.get(2), got_bronze_ms=ages.get(3))
        for minute in (30, 45, 60):
            t = 2*minute
            for key in ("boats", "stock_wood", "stock_food", "food", "wood"):
                detail[f"{key}_{minute}"] = g.game[2][g.seat][t][key] if t <= end else None
        if g is a:
            detail.update(survey_events=count, **probe)
        yield row | diff | income | detail


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("seeds", nargs="+", type=int)
    p.add_argument("--controls", type=Path)
    p.add_argument("--draft", action="store_true")
    group = p.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true")
    group.add_argument("--longer", type=Path)
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        p.error("expected distinct seeds")
    baseline = args.controls or args.root
    data = [row for seed in args.seeds for row in comparison(args.root, baseline, seed, args.draft)]
    first, second = data[0]["policy"], data[1]["policy"]
    opening.output(data, {first: baseline, second: args.root}, reference=first, plan=args.plan, longer=args.longer)
