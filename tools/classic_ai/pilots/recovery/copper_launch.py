"""Check whether moving the first boat frees the dock for paid fishing boats."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fishing as fish
import copper_openings as opening
import copper_scores as audit
import copper_scouts as scout


PROBE = re.compile(r"next next\.print classic_lua dock\.berth dock=(\d+) x=(\d+) y=(\d+) boat=(\d+) "
                   r"bx=(\d+) by=(\d+) queue=(\d+) target=(-?\d+) since=(\d+) ")
DELIVERY = re.compile(r"- deposit unit=(\d+) cls=(\d+) ")


def departure(lines, seat, *, active):
    record = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.print classic_lua dock.berth " not in line:
            continue
        ms = int(line.split()[1])
        m = PROBE.search(line)
        if not m or record:
            raise ValueError("expected at most one berth check")
        dock, x, y, boat, bx, by, queue, target, since = map(int, m.groups())
        d2 = fish.distance2((x, y), (bx, by))
        if d2 > 36 or target < 0 or since < 0 or ms-since < 90_000:
            raise ValueError("ineligible boat at departure")
        record = dict(berth_ms=ms, dock_id=dock, boat_id=boat, range2=d2, queue=queue, target=target, since=since)
    if record is None:
        return {}
    orders = []
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.cmd " not in line:
            continue
        _, time, _, cmd = line.split(" ", 3)
        order = scout.ORDER.match(cmd)
        if order and int(order[3]) == boat and int(time) >= ms:
            orders.append((int(time), order[1], int(order[2])))
    sent = bool(orders) and orders[0] == (ms, "explore", 1)
    if active != sent:
        raise ValueError("departure does not match the boat command")
    record["back_ms"] = next((t for t, k, _ in orders if k == "gather"), None)
    return record


def launches(samples, limit):
    """The first regular sample with N boats is an upper bound on its appearance."""
    return {f"fleet_{i}_ms": next((s["ms"] for s in sorted(samples.values(), key=lambda r: r["ms"])
                                  if s["ms"] <= limit and s["boats"] >= i), None) for i in (1, 2, 3)}


def receipts(lines, seat, start, end, first):
    """Include only transfers made during a common 20-minute window after the order."""
    result = dict(duration_ms=None, first_return_ms=None, other_return_ms=None, first_food=None,
                  other_food=None, paid_after=None, boats_delivering=None)
    if start is None or start >= end:
        return result
    stop = min(end, start+1_200_000)
    result.update(duration_ms=stop-start, first_food=0, other_food=0, paid_after=0)
    workers = set()
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, ms, player, body = line.split(" ", 3)
        ms = int(ms)
        if player != f"p{seat}" or not start <= ms < stop:
            continue
        order = audit.copper_orders.TRAIN.match(body)
        if order and fish.fishing_order(order[2]) and order[4] == "ok":
            if order[1] != order[3] or not int(order[1]):
                raise ValueError("invalid boat payment")
            result["paid_after"] += int(order[1])
        m = DELIVERY.match(body)
        if m and fish.fishing_deposit(m[2]):
            dep = audit.copper_orders.DEPOSIT.match(body)
            if not dep or dep[1] != "2":
                raise ValueError("invalid fishing delivery")
            workers.add(int(m[1]))
            which = "first" if int(m[1]) == first else "other"
            result[which+"_return_ms"] = result[which+"_return_ms"] or ms
            result[which+"_food"] += int(dep[2])
    result["boats_delivering"] = len(workers)
    return result


def condition(order):
    return {k: v for k, v in order.items() if k != "back_ms"}


def score_game(g, base, end, planned, *, verified=None, watch=None):
    clock = base.game[2][base.seat][end]["ms"]
    start = planned.get("berth_ms")
    lines = list(audit.LOG.path_lines(g.path/"game.log"))
    current = departure(lines, g.seat, active=g is not base)
    if g is base:
        if current:
            raise ValueError("control issued a departure")
        current = condition(planned) | {"back_ms": None}
    elif condition(current) != condition(planned):
        raise ValueError("departure conditions differed across pilots")
    if not start and g is not base:
        audit.check_replay(base, g.path)
    effect = audit.compare(g, base, earliest=start or clock)
    if start and g is not base and (effect["order_ms"] != start or start >= (g.roll_ms or 10**12)):
        raise ValueError("first change was not the Stone boat command")
    position = audit.position(g, end)
    if position["sample_ms"] != clock:
        raise ValueError("unequal observation clock")
    data = fish.fleet(lines, base.seat, clock)
    if start and start <= clock and (not data["second_paid_ms"] or data["second_paid_ms"] > start):
        raise ValueError("no confirmed payment for a second boat")
    activity = receipts(lines, g.seat, start, clock, current.get("boat_id"))
    ages = g.game[3][g.seat]
    marks = dict(got_copper_ms=ages.get(2), got_bronze_ms=ages.get(3), survey_events=verified,
                 witnessed=None if watch is None else int(bool(watch)))
    timeline = g.game[2][g.seat]
    for minute in (30, 45, 60):
        for key in ("boats", "stock_wood", "food", "wood"):
            marks[f"{key}_{minute}"] = timeline[2*minute][key] if 2*minute <= end else None
    return position | effect | data | current | launches(timeline, clock) | activity | marks


def comparison(root, controls, seed, single):
    variants = {"home": (controls, ()), "depart": (root, ("spears.lua", "econ.lua"))}
    if single:
        variants["berth"] = root, ("spears.lua",)
    groups, _ = opening.load_openings(seed, variants, [0])
    base = groups["home"][0]
    observer = audit.load(root, seed, "wharf", ("spears.lua",), 0, {}, keep_openings=True)
    verified = scout.verify_survey(observer, base, seconds=4500, observation="dock.berth")
    watch = departure(list(audit.LOG.path_lines(observer.path/"game.log")), base.seat, active=False)
    end = min(max(g[0].game[2][base.seat]) for g in groups.values())
    planned = departure(list(audit.LOG.path_lines(groups["depart"][0].path/"game.log")),
                        base.seat, active=True)
    start = planned.get("berth_ms")
    if (start is None or start < 4_500_000 or watch) and condition(watch) != condition(planned):
        raise ValueError("passive witness disagrees about launch condition")
    for name in groups:
        yield score_game(groups[name][0], base, end, planned, verified=verified, watch=watch)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("seeds", nargs="+", type=int)
    p.add_argument("--controls", type=Path)
    p.add_argument("--single", action="store_true", help="include experiment with no assignment grace period")
    group = p.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true")
    group.add_argument("--longer", type=Path)
    args = p.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        p.error("expected distinct seeds")
    baseline = args.controls or args.root
    data = [r for n in args.seeds for r in comparison(args.root, baseline, n, args.single)]
    opening.output(data, {"home": baseline, "depart": args.root, "berth": args.root},
                   plan=args.plan, longer=args.longer)
