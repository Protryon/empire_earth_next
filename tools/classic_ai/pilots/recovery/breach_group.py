"""Follow the attack roster of a saved Classic assault, including gun and escort losses."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_parties as raids


GUNS = frozenset(("gun_siege04_catapult", "gun_siege06_trebuchet", "gun_siege07_basilisk_cannon",
                  "gun_siege09_serpentine_cannon", "gun_siege10_howitzer_cannon", "gun_siege13_paladin_cannon"))


def fields(body):
    return dict(s.split("=", 1) for s in body.partition(" | ")[0].split() if "=" in s)


def follow(lines, seat, group, prices):
    """Only credit members while they belong to the observed attack roster."""
    start = end = sampled = planned = None
    last, count, guns, previous = None, 0, set(), -1
    members, casualties, victims = set(), set(), set()
    amounts = Counter()
    plan = dict(requested=None, guns_requested=None, held=None, guns_held=None)
    for line in lines:
        event = raids.worker_orders.EVENT.match(line)
        if not event:
            continue
        ms, who = int(event[1]), int(event[2])
        tag, body = event[4], event[5]
        if ms < previous or tag == "next.error" or "budget exceeded" in body:
            raise ValueError("out of order event or broken AI")
        previous = ms
        if who == seat and tag == "next.print":
            if body.startswith("classic_lua fort."):
                verb = body.split()[1]
                d = fields(body)
                if d.get("group") != str(group):
                    continue
                if verb == "fort.ranks":
                    if planned is not None:
                        raise ValueError("two plans for one group")
                    planned = ms
                    plan = dict(requested=int(d["slots"]), guns_requested=int(d["guns"]),
                                held=int(d["held"]), guns_held=int(d["have"]))
                    classes = [s.split("/") for s in d["kinds"].split(",") if s]
                    if (any(int(n) <= 0 for _, n in classes)
                            or len({k for k, _ in classes}) != len(classes)
                            or sum(int(n) for _, n in classes) != plan["requested"]
                            or sum(int(n) for k, n in classes if k in GUNS) != plan["guns_requested"]
                            or not 0 <= plan["guns_held"] <= plan["held"]):
                        raise ValueError("incomplete choice list")
                elif verb == "fort.gun" and d["task"] == "attack":
                    if d["type"] not in GUNS or d["id"] in casualties:
                        raise ValueError("invalid gun sample")
                    sampled = sampled or ms
                    guns.add(d["id"])
                elif verb == "fort.rescue":
                    amounts["threats"] += 1
                continue
            if not body.startswith(("group id=", "group.roster ", "group gone ")):
                continue
            d = fields(body)
            if d.get("id") != str(group):
                continue
            if body.startswith("group.roster "):
                if ms != last:
                    raise ValueError("orphan roster")
                part = d["units"].split(",")
                if (any(int(v) <= 0 for v in part) or len(part) > 28 or members.intersection(part)
                        or len(part) != len(set(part)) or casualties.intersection(part)):
                    raise ValueError("duplicate member or lost unit returned")
                members.update(part)
                if len(members) == count and start == ms:
                    amounts["initial"] = count
                continue
            if last is not None and len(members) != count:
                raise ValueError("incomplete roster")
            if body.startswith("group gone ") or (start is not None and d.get("task") != "attack"):
                end = ms
                break
            if d.get("task") == "attack":
                last = ms
                start = start or ms
                count = int(d["units"])
                members = set()
            continue
        if tag not in ("unit.death", "building.lost") or start is None or event[3] != "cp":
            continue
        d = fields(body)
        if who == seat:
            if tag == "unit.death" and d["id"] in members:
                if d["id"] in casualties:
                    raise ValueError("repeated loss")
                casualties.add(d["id"])
                unit = d["unit"]
                amounts["own"] += prices[unit]
                amounts["guns_lost"] += int(unit in GUNS)
                amounts["tower_kills"] += int(":b_guard_tower_" in d["killer"])
        elif who == 3-seat and d.get("last") in members and d["unit"] != "pathpoint":
            if d["id"] in victims:
                raise ValueError("repeated kill")
            victims.add(d["id"])
            unit = d["unit"]
            if tag == "building.lost":
                if int(d["last_owner"]) != seat:
                    raise ValueError("wrong attacker")
                amounts["buildings"] += 1
                for label, name in (("towers", "b_guard_tower_"), ("walls", "b_wall_"), ("gates", "b_gate_"),
                                    ("centers", "b_town_center")):
                    if unit.startswith(name):
                        amounts[label] += 1
            elif not d["killer"].startswith(f"{seat}:"):
                raise ValueError("wrong attacker")
            elif unit in ("citizen", "female_citizen", "boat"):
                amounts["workers"] += 1
            else:
                amounts["units"] += 1
                amounts["enemy"] += prices[unit]
    if start is None or not amounts["initial"] or len(members) != count:
        raise ValueError("no complete attack roster")
    keys = "initial guns_lost tower_kills own enemy units workers buildings towers walls gates centers threats"
    return dict(group=group, plan_ms=planned, **plan, first_gun_attack_ms=sampled,
                first_roster_ms=start, end_ms=end, seen_guns=len(guns), lost=len(casualties),
                **{k: amounts[k] for k in keys.split()}, exchange=amounts["enemy"]-amounts["own"])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("group", type=int)
    p.add_argument("paths", type=Path, nargs="+")
    args = p.parse_args()
    keys, rows = set(), []
    for path in args.paths:
        b = json.loads((path / "branch.json").read_text())
        keys.add(tuple(b[k] for k in ("seed", "seat", "save", "at_ms", "end_ms")))
        if len(keys) != 1:
            raise ValueError("compare one position and time window")
        with (path / "game.log").open() as f:
            row = follow(f, b["seat"], args.group, raids.prices())
        rows.append(dict(run=path.name, seed=b["seed"], seat=b["seat"], save=b["save"],
                         resume_ms=b["at_ms"], through_ms=b["end_ms"], **row))
    with args.out.open("w", newline="") as f:
        w = csv.DictWriter(f, rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
