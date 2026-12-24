"""Verify guard dispatches and opposite-seat receipts using passive Classic observers."""
import argparse
import json
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_pursuit as pursuit

audit = pursuit.audit
OBSERVE = ("temple.swap", "vigil.start", "temple.unit")


def distance(a, b):
    x, y = map(int, a.split(","))
    u, v = map(int, b.split(","))
    return round(hypot(x-u, y-v), 2)


def dispatches(lines, seat):
    pending = None
    for ms, kind, d in pursuit.events(lines, seat, ("aid.route", "army.aid")):
        if kind == "aid.route":
            if pending:
                raise ValueError("route without a corresponding order")
            pending = ms, d
            continue
        if not pending:
            continue  # Earlier age or allied town.
        when, r = pending
        if ms != when or any(d[x] != r[y] for x, y in (("id", "id"), ("town", "town"), ("units", "n"))):
            raise ValueError("different relief order")
        pending = None
        yield dict(ms=ms, **r, journey=distance(r["from"], r["to"]),
                   origin=distance(r["from"], r["home"]), destination=distance(r["to"], r["home"]),
                   shift=distance(r["post"], r["to"]))
    if pending:
        raise ValueError("unmatched dispatch")


def ownership(lines, seat):
    result = {}
    for ms, kind, r in pursuit.events(lines, seat, ("temple.swap", "temple.receive")):
        a, b = (int(r[k]) >> 24 for k in ("old", "new"))
        if not a or not b or a == b or seat not in (a, b):
            if kind == "temple.receive":
                raise ValueError("invalid recipient")
            continue
        key = r["old"], r["new"], r["class"], int(r["at"])
        if ms < key[3]:
            raise ValueError("future receipt")
        if kind == "temple.swap":
            if key in result:
                raise ValueError("duplicate change")
            result[key] = None
        else:
            if key not in result or result[key] or seat != b:
                raise ValueError("unexpected observation")
            result[key] = dict(ms=ms, **r)
    return result


def attach_party(rows, lines, seat, end):
    """Use the actual transfer time. A conversion can be reported after a party disbands."""
    active = {}
    for pushing, role, prefix in ((False, "raid", "party"), (True, "push", "push")):
        ids = {}
        for ms, name, d in pursuit.events(lines, seat, (prefix+".sent", prefix+".swap")):
            if ms >= end:
                continue
            group = d["id"]
            people = ids.setdefault(group, {})
            if name.endswith(".sent"):
                for member in d["members"].split(","):
                    people[member] = ms
            elif d["old"] in people:
                people[d["new"]] = ms
        for group in pursuit.forces.sorties.parties(lines, seat, end-1, pushing):
            key = str(group["group"])
            start = int(group["at_ms"])
            stop = start + int(group["duration_ms"])
            for member, since in ids[key].items():
                active.setdefault(member, []).append((role, group, max(start, since), stop))
    for r in rows:
        at, member = int(r["at"]), r["old"]
        if at >= end:
            continue
        offers = [(role, p) for role, p, first, last in active.get(member, ()) if first <= at <= last]
        if len(offers) > 1:
            raise ValueError("overlapping party claims at transfer")
        role, group = offers[0] if offers else ("other", {})
        yield r | dict(role=role, group=group.get("group"), launch=group.get("at_ms"),
                       sent=group.get("members"), outcome=group.get("why"))


def mirror(left, right, seat):
    if left.keys() != right.keys():
        raise ValueError("the two observers disagree about ownership changes")
    for k in left:
        if int(k[0]) >> 24 != seat:
            if right[k]:
                raise ValueError("wrong direction")
            continue
        r = right[k]
        if not r:
            raise ValueError("missing corresponding receiver")
        yield r | dict(distance_home=distance(r["home"], r["x"]+","+r["y"]))


def towers(lines, seat, records):
    """Attach the closest built Priest Tower. The receipt follows the actual conversion."""
    tower = {}
    for ms, _, d in pursuit.events(lines, seat, ("temple.tower",)):
        key = d["old"], d["new"], d["at"]
        if key in tower or ms < int(d["at"]):
            raise ValueError("invalid tower observation")
        tower[key] = ms, d
    for r in records:
        key = r["old"], r["new"], r["at"]
        if key not in tower:
            raise ValueError("missing tower observation")
        ms, d = tower.pop(key)
        if ms != r["ms"]:
            raise ValueError("different observation ticks")
        ds = int(d["d2"])
        if int(d["id"]) > 0:
            if ds != sum((int(r[k])-int(d[k]))**2 for k in ("x", "y")) or int(d["range"]) <= 0:
                raise ValueError("wrong tower geometry")
        elif ds != -1:
            raise ValueError("distance to absent tower")
        yield r | {"tower_"+k:v for k, v in d.items() if k not in ("old", "new", "at")} | dict(
            in_range=0 <= ds and ds*10000 <= int(d["range"])**2)
    if tower:
        raise ValueError("orphan tower")


def settings(game):
    d = json.loads((game.path/"config.json").read_text())
    d.pop("candidate")
    d.pop("candidate_seat", None)
    return d


def score(bank, seeds, mode):
    seen = {}
    for seed in seeds:
        def load(name, modules=("army.lua",)):
            return audit.load(bank, seed, name, modules, 0, seen.setdefault(name, {}), keep_openings=True)

        def lines(g):
            return audit.LOG.path_lines(g.path/"game.log")

        if mode == "route":
            ref, watch = load("postgoal"), load("aidroute")
            if ref.seat != watch.seat or settings(ref) != settings(watch):
                raise ValueError("mismatched route controls")
            audit.check_replay(watch, ref.path, observation="aid.route")
            records = list(dispatches(lines(watch), ref.seat))
        else:
            ref, send = load("home", ()), load("minister")
            watch = load("shrine" if mode == "shrine" else "receive")
            if (watch.seat != 3-ref.seat or ref.seat != send.seat or
                    not settings(send) == settings(ref) == settings(watch)):
                raise ValueError("mismatched temple controls")
            audit.check_replay(send, ref.path, observation=OBSERVE)
            labels = (*OBSERVE, "temple.receive")
            audit.check_replay(watch, ref.path, observation=labels+("temple.tower",) if mode == "shrine" else labels)
            records = list(mirror(ownership(lines(send), send.seat),
                                  ownership(lines(watch), watch.seat), send.seat))
            if mode == "shrine":
                records = list(towers(lines(watch), watch.seat, records))
            records = list(attach_party(records, list(lines(send)), send.seat, send.seconds*1000))
        yield "games", dict(seed=seed, seat=ref.seat, observer=watch.seat, records=len(records))
        for r in records:
            yield "records", dict(seed=seed, seat=ref.seat) | r


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("mode", choices=("route", "temple", "shrine"))
    parser.add_argument("seeds", nargs="+", type=int)
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("duplicate seed")
    data = dict(games=[], records=[])
    for table, row in score(args.bank, args.seeds, args.mode):
        data[table].append(row)
    args.out.mkdir(exist_ok=True, parents=True)
    for name, rows in data.items():
        pursuit.panel.write(args.out/(name+".csv"), rows, ["seed", "seat"])
        print(name, len(rows))
