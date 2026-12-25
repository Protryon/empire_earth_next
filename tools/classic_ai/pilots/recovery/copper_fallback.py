"""Follow the exact guns on the first accepted fallback in each paired fight."""
import argparse
from collections import Counter
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_range as siege
from retreat_audit import fingerprint


def receipt(history, seat, ms, call, command):
    if not command or not command.startswith(f"EE-AI {ms} p{seat} next next.cmd move "):
        raise ValueError("no immediate move")
    fields = siege.cf.play.KV(command.partition(" |")[0])
    gun, foe = call["gun"], call["foe"]
    members = [gun]
    hit = None
    for line in history:
        if f" combat hit source={foe} victim={gun} owner={seat} " in line:
            hit = int(line.split()[1])
        elif f" p{seat} next next.print group.roster id={call['group']} " in line:
            d = siege.cf.play.KV(line.partition(" |")[0])
            members = d["units"].split(",")
        elif f" p{seat} cp unit.death " in line:
            dead = siege.cf.play.KV(line.partition(" |")[0])["id"]
            if dead in members:
                members.remove(dead)
    if hit is None or hit > ms:
        raise ValueError("missing hit from the named attacker")
    if call["guns"] == "1":
        members = [gun]
    if (gun not in members or len(set(members)) != len(members) or str(len(members)) != call["guns"]
            or fields["n"] != call["guns"] or fields["result"] != "ok" or fields["first"] != members[0]
            or fingerprint(list(map(int, members))) != fields["ids"]):
        raise ValueError("move differs from surviving guns")
    return hit, members


def first(left, right, seat, row):
    for i, (a, b) in enumerate(zip_longest(left, right)):
        if a == b:
            continue
        marker = f" p{seat} next next.print classic_lua fort.fallback "
        if not b or marker not in b:
            raise ValueError(f"fallback is not the first change at event {i}")
        ms = int(b.split()[1])
        if (int(row["order_ms"]) != ms or ms >= int(row["sample_ms"])
                or any(row.get(k) and int(row[k]) < ms for k in ("tick_ms", "opponent_ms"))):
            raise ValueError("different battle before fallback")
        d = siege.cf.play.KV(b.partition(" |")[0])
        hit, members = receipt(left[:i], seat, ms, d, right[i+1] if i+1 < len(right) else None)
        return dict(start_ms=ms, prefix=i, hit_ms=hit, **d), members
    if any(row.get(k) for k in ("order_ms", "tick_ms", "opponent_ms")):
        raise ValueError("missing fallback in changed game")
    return None, []


def target_class(verb, unit):
    if verb == "unit.death":
        return "unit"
    if verb == "next.death":
        return "citizen"
    if unit.startswith(("b_wall_", "b_gate_")):
        return "wall"
    if unit.startswith("b_guard_tower_"):
        return "tower"
    if unit.startswith(("b_granary", "b_settlement", "b_town_center", "b_capitol", "b_farm")):
        return "economy"
    return "building"


def outcomes(lines, seat, start, stop, members):
    victims = {}
    damage = {u: Counter() for u in members}
    stats = {u: dict(hits=0, damage=0, hits_60=0, damage_60=0, first=None, last=None, dead=None)
             for u in members}
    for ms, who, verb, _, d in siege.cf.escort.events(lines, stop):
        if who != seat:
            if ms >= start and verb in ("unit.death", "next.death", "building.lost"):
                victims[d["id"]] = target_class(verb, d["unit"])
            continue
        if verb == "unit.death" and d["id"] in stats:
            if ms < start:
                raise ValueError("missing gun before fallback")
            stats[d["id"]]["dead"] = ms
        if ms <= start or verb != "hit" or d["source"] not in stats:
            continue
        r = stats[d["source"]]
        damage[d["source"]][d["victim"]] += int(d["hp"])
        r["hits"] += 1
        r["damage"] += int(d["hp"])
        if ms < start + 60_000:
            r["hits_60"] += 1
            r["damage_60"] += int(d["hp"])
        r["first"] = r["first"] or ms
        r["last"] = ms
    # Surviving targets can be absent from the loss logs. Do not guess
    # what they were from the amount of damage, or claim the final hit.
    for member, counts in damage.items():
        totals = Counter()
        for victim, hp in counts.items():
            totals[victims.get(victim, "unknown")] += hp
        for key in ("wall", "tower", "unit", "citizen", "economy", "building", "unknown"):
            stats[member][key] = totals[key]
    return stats


def follow(rows, roots):
    for seat, a, b in siege.withdraw.games(rows):
        left, right = (list(siege.source(roots, r)) for r in (a, b))
        call, members = first(left, right, seat, b)
        if not call:
            continue
        end = int(b["sample_ms"])
        for r, lines in ((a, left), (b, right)):
            stats = outcomes(lines, seat, call["start_ms"], end, members)
            for u, result in stats.items():
                yield dict(seed=r["seed"], seat=seat, offset=r["offset"], policy=r["policy"],
                           **call, member=u, struck=int(u == call["gun"]), sample_ms=end, **result)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", nargs=2, type=Path)
    p.add_argument("scores", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    with args.scores.open(newline="") as f:
        out = list(follow(csv.DictReader(f), args.root))
    siege.cf.panel.write(args.output, out)
    print(len(out), "gun records")
