"""Follow Classic land attack plans in the ordinary 30-second group samples."""
import argparse
import json
from pathlib import Path
import re
import statistics

PLAN = re.compile(r"army.attack id=(\d+) kind=\d+ mission=2 target=\d+ size=\d+ held=(\d+) slots=(\d+).* carriers=\d+ \|")
GROUP = re.compile(r"group id=(\d+) task=(\w+) state=(\w+) units=(\d+) str=\d+ x=(-?\d+) y=(-?\d+) tx=(-?\d+) ty=(-?\d+)")
RELEASE = re.compile(r"army.release id=(\d+) filled=(\d+) cancelled=(\d+)")
MEMBERS = r" units=(\d+(?:,\d+)*)(?=\s|$)"
ROSTER = re.compile(r"group\.roster id=(\d+) home=(-?\d+),(-?\d+)" + MEMBERS)
ORDER = re.compile(r"classic_lua army\.task id=(\d+) ")
ORDER_ROSTER = re.compile(r"classic_lua army\.roster id=(\d+) lost=(\d+) at=(-?\d+),(-?\d+)" + MEMBERS)
PREFIX = r"(?:debugstring )?EE-AI (\d+) p(\d+) "
EVENT = re.compile(PREFIX + r"next next\.print (.*)")
HIT = re.compile(PREFIX + r"combat hit source=(\d+) victim=\d+ owner=\d+ x=(-?\d+) y=(-?\d+) hp=(\d+)")
GONE = re.compile(r"group gone id=(\d+) ")
LOST = re.compile(r" lost=(\d+)\b")


def within(x, y, tx, ty, radius):
    return min(x, y, tx, ty) >= 0 and (x - tx)**2 + (y - ty)**2 <= radius**2


def inspect(lines, end_ms, first_orders=None):
    """Optionally split the samples at the exact first order for each (player, group)."""
    plans = {}
    # Only the most recent attack sample can credit a hit. A roster can
    # span several lines. Replace it at the next group sample or disband.
    samples, owners, positions = {}, {}, {}

    def clear(key):
        old = samples.pop(key, None)
        if old:
            for unit in old["units"]:
                if owners.get((key[0], unit)) == key:
                    del owners[key[0], unit]

    def add_members(key, ids):
        for unit in map(int, ids.split(",")):
            owners[key[0], unit] = key
            samples[key]["units"].append(unit)

    def formation(key, at, msg, units, state):
        if first_orders is None or key not in first_orders or key not in plans:
            return
        plan = plans[key]
        order = first_orders[key]
        lost = LOST.search(msg)
        if order is None or at < order:
            # A group can empty and refill several times while slots are open.
            # The lost counter is cumulative, including those earlier waves.
            before = plan.setdefault("assembly", dict(peak=plan["held"]))
            before.update(ms=at, state=state, units=units, peak=max(before["peak"], units))
            if lost:
                before["lost"] = int(lost[1])
        elif state == "empty":
            plan.setdefault("empty_ms", at)

    for line in lines:
        hit = HIT.match(line)
        if hit:
            at, player, source, x, y, hp = map(int, hit.groups())
            key = owners.get((player, source))
            if key and 0 <= at - samples[key]["at"] <= 31000:
                credit = samples[key].get("on_order", plans[key])
                credit["damage"] += hp
                if within(x, y, *samples[key]["goal"], 8):
                    credit["objective_damage"] += hp
            continue
        event = EVENT.match(line)
        if not event:
            continue
        at, player, msg = int(event[1]), int(event[2]), event[3]
        start = PLAN.search(msg)
        if start:
            group, held, slots = map(int, start.groups())
            clear((player, group))
            positions[player, group] = []
            plans[player, group] = dict(player=player, group=group, created=at, held=held, slots=slots,
                                        mature=end_ms - at >= 660000, peak=held, attack_ms=None,
                                        fighting=False, near_goal=False, released=False,
                                        roster=False, outside_ms=None, departure_ms=None, damage=0, objective_damage=0)
            continue
        release = RELEASE.search(msg)
        if release:
            plan = plans.get((player, int(release[1])))
            if plan:
                plan.update(released=True, filled=int(release[2]), cancelled=int(release[3]))
            continue
        gone = GONE.match(msg)
        if gone:
            key = player, int(gone[1])
            clear(key)
            formation(key, at, msg, 0, "empty")
            continue
        # Keep damage immediately after the order separate from the historical
        # 30-second observations. A retarget can precede even the first sample.
        if first_orders is not None and (order := ORDER.match(msg)):
            key = player, int(order[1])
            if "on_order" in samples.get(key, {}):
                clear(key)
            continue
        if first_orders is not None and (order := ORDER_ROSTER.match(msg)):
            key = player, int(order[1])
            if key not in plans or first_orders.get(key) != at:
                continue
            if "on_order" not in plans[key]:
                clear(key)
                target = int(order[3]), int(order[4])
                credit = dict(lost=int(order[2]), target=target, members=[], damage=0, objective_damage=0)
                plans[key]["on_order"] = credit
                samples[key] = dict(at=at, goal=target, units=credit["members"], on_order=credit)
            if "on_order" in samples.get(key, {}):
                add_members(key, order[5])
            continue
        roster = ROSTER.match(msg)
        if roster:
            key = player, int(roster[1])
            sample = samples.get(key)
            if not sample or sample["at"] != at or "on_order" in sample:
                continue
            plan = plans[key]
            plan["roster"] = True
            add_members(key, roster[4])
            hx, hy = int(roster[2]), int(roster[3])
            x, y = sample["center"]
            if min(x, y, hx, hy) >= 0 and not within(x, y, hx, hy, 12):
                if plan["outside_ms"] is None:
                    plan["outside_ms"] = at - plan["created"]
                if plan["departure_ms"] is None and any(within(px, py, hx, hy, 12) for px, py in positions[key]):
                    plan["departure_ms"] = at - plan["created"]
            continue
        sample = GROUP.match(msg)
        if not sample:
            continue
        key = player, int(sample[1])
        clear(key)
        plan = plans.get(key)
        if plan is None:
            continue
        formation(key, at, msg, int(sample[4]), sample[3])
        x, y, tx, ty = map(int, sample.groups()[4:])
        if int(sample[4]) > 0 and min(x, y) >= 0:
            positions[key].append((x, y))
        plan["peak"] = max(plan["peak"], int(sample[4]))
        if sample[2] != "attack" or int(sample[4]) == 0:
            continue
        if plan["attack_ms"] is None:
            plan["attack_ms"] = at - plan["created"]
            plan["first_force"] = int(sample[4])
        plan["fighting"] |= sample[3] == "fighting"
        samples[key] = dict(at=at, center=(x, y), goal=(tx, ty), units=[])
        plan["near_goal"] |= within(x, y, tx, ty, 8)
    return list(plans.values())


def summarize(rows):
    eligible = [r for r in rows if r["mature"]]
    assigned = [r for r in eligible if r["attack_ms"] is not None]
    departures = [r["departure_ms"] for r in assigned if r["departure_ms"] is not None]
    return dict(plans=len(rows), releases=sum(r["released"] for r in rows),
                mature=len(eligible), assigned=len(assigned), fighting=sum(r["fighting"] for r in assigned),
                near_goal=sum(r["near_goal"] for r in assigned),
                rosters=sum(r["roster"] for r in assigned),
                outside=sum(r["outside_ms"] is not None for r in assigned),
                departures=len(departures), median_departure_s=statistics.median(departures)/1000 if departures else None,
                damaging=sum(r["objective_damage"] > 0 for r in assigned),
                damage=sum(r["damage"] for r in assigned),
                objective_damage=sum(r["objective_damage"] for r in assigned),
                median_wait_s=statistics.median(r["attack_ms"] for r in assigned)/1000 if assigned else None,
                median_force=statistics.median(r["first_force"] for r in assigned) if assigned else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="verified or experiment directory")
    folder = parser.parse_args().folder
    records = []
    for game in json.loads((folder / "results.json").read_text()):
        seat = game["candidate"]
        name = str(game["seed"]) + (f"-p{seat}" if seat else "")
        with (folder / name / "trace").open(errors="replace") as trace:
            for row in inspect(trace, game["end_ms"]):
                side = "control" if not seat else "candidate" if seat == row["player"] else "incumbent"
                records.append(dict(game=name, side=side, **row))
    (folder / "operations.json").write_text(json.dumps(records, indent=2) + "\n")
    for side in sorted({r["side"] for r in records}):
        print(side, summarize([r for r in records if r["side"] == side]))


if __name__ == "__main__":
    main()
