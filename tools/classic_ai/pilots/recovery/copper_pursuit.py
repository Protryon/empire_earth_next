"""Compare orders in the home pool and at the handoff to a raid."""
import argparse
from collections import Counter, defaultdict
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_forces as forces

panel, audit = forces.panel, forces.audit
opening = forces.frontier.confirm.opening
READ = ("raid.read", "raid.check", "raid.close")
WATCH = ("pool.trace",)
ARMS = {"home": ("readline", "poolwatch", "nearhand"),
        "jobpay": ("jobread", "jobwatch", "jobedge")}


def events(lines, seat, names):
    marker = f" p{seat} next next.print classic_lua "
    for line in lines:
        if marker not in line:
            continue
        prefix, _, tail = line.partition(marker)
        kind, _, body = tail.partition(" ")
        if kind in names:
            fields = audit.LOG.kv(body.partition(" | ")[0])
            yield int(prefix.split()[1]), kind, fields


def distance(x, y, home):
    hx, hy = map(int, home.split(","))
    if min(x, y, hx, hy) < 0:
        return None
    return round(hypot(x-hx, y-hy), 3)


def concentrations(lines, seat):
    for ms, _, r in events(lines, seat, WATCH):
        group = distance(int(r["x"]), int(r["y"]), r["home"])
        x, y = map(int, r["at"].split(","))
        target = distance(x, y, r["home"])
        cap = int(r["cap"])
        if not 3 <= int(r["count"]) <= int(r["n"]):
            raise ValueError("impossible pool concentration")
        yield dict(ms=ms, **r, distance=group, to_distance=target,
                   outside=int(cap > 0 and target is not None and target > cap),
                   unguarded=int(r["worker"] == "0" and target is not None))


def handoff(lines, seat, end):
    """Join the observed units to the actual roster, retaining any missing slots."""
    launches, markers, near, roster = defaultdict(list), {}, defaultdict(list), defaultdict(list)
    swaps = set()
    for ms, label, fields in events(lines, seat, (*READ, "party.sent", "party.swap")):
        if ms > end:
            continue
        if label == "raid.read":
            launches[ms].append(fields)
        elif label == "raid.close":
            near[ms].append(fields)
        elif label == "party.swap":
            swaps.add((fields["id"], fields["old"], fields["new"]))
        elif label == "raid.check":
            if ms in markers:
                raise ValueError("ambiguous launch")
            markers[ms] = fields
        else:
            roster[ms].extend(fields["members"].split(","))
    if markers.keys() != launches.keys() or not near.keys() <= markers.keys():
        raise ValueError("orphan observation")
    for party in forces.sorties.parties(lines, seat, end, False):
        at = party["at_ms"]
        if at not in markers:
            continue
        check, troops, visible = markers.pop(at), launches[at], near[at]
        ids = [m["id"] for m in troops]
        # A mass upgrade may resolve the new soldier before the party
        # reports the swap. The roster still uses the original member.
        actual = [m["actual"] for m in troops]
        changes = [(party["group"], a, b) for a, b in zip(ids, actual) if a != b]
        slots = [int(m["slot"]) for m in troops]
        if (len(troops) != int(check["n"]) or len(visible) != int(check["foes"])
                or len(set(actual)) != len(actual)
                or slots != sorted(set(slots)) or not 1 <= min(slots) <= max(slots) <= party["sent"]
                or len(set(ids)) != len(ids) or sorted(ids) != sorted(roster[at])):
            raise ValueError(f"wrong raid roster at {at}")
        x = sum(int(m["x"]) for m in troops)//len(troops)
        y = sum(int(m["y"]) for m in troops)//len(troops)
        if (x, y) != (int(check["x"]), int(check["y"])):
            raise ValueError("wrong group center")
        contact = Counter(m["to"] for m in troops if m["order"] == "attack" and int(m["to"]) > 0)
        target, active = contact.most_common(1)[0] if contact else ("", 0)
        enemy = next((v["class"] for v in visible if v["id"] == target), "")
        yield party | check | dict(distance=distance(x, y, check["home"]),
                                   missing=party["sent"]-len(troops),
                                   resolved=len(changes), unconfirmed=sum(c not in swaps for c in changes),
                                   target=target, target_class=enemy, active=active,
                                   attacking=sum(contact.values()),
                                   towers=sum("tower" in v["class"] for v in visible),
                                   workers=sum(v["cat"] == "citizen" for v in visible))
    if markers:
        raise ValueError("no matching party")


def read(bank, control, seed, offsets, pursuit):
    view, watch, edge = ARMS[control]
    base = ("units.lua",) if control == "jobpay" else ()
    arms = {control: (bank, base), view: (bank, base+("army.lua",))}
    if pursuit:
        arms.update({name: (bank, base+("lib/groups.lua",)) for name in (watch, edge)})
    groups, _ = opening.load_openings(seed, arms, offsets)
    for offset in offsets:
        a = groups[control][offset]
        if a.seconds != 9000:
            raise ValueError("expected a 150-minute game")
        key = dict(seed=seed, seat=a.seat, offset=offset, base=control)
        for role in ([view, watch] if pursuit else [view]):
            obs = groups[role][offset]
            audit.check_replay(obs, a.path, observation=READ if role == view else WATCH)
            raw = list(audit.LOG.path_lines(obs.path/"game.log"))
            rows = handoff(raw, a.seat, a.seconds*1000) if role == view else concentrations(raw, a.seat)
            for row in rows:
                yield "launch" if role == view else "trace", key | row
        if pursuit:
            b = groups[edge][offset]
            delta = audit.compare(b, a, earliest=0)
            if delta["order_ms"] is None:
                audit.check_replay(b, a.path)
            end = min(max(r.game[2][a.seat]) for r in (a, b))
            for r in (a, b):
                yield "games", audit.position(r, end) | delta


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("base", choices=ARMS)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--pursuit", action="store_true")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0, 5])
    args = parser.parse_args()
    if args.offsets[0] != 0 or sorted(set(args.offsets)) != args.offsets:
        parser.error("start with zero and use increasing draw counts")
    records = defaultdict(list)
    for seed in args.seeds:
        for kind, data in read(args.bank, args.base, seed, args.offsets, args.pursuit):
            records[kind].append(data)
    args.out.mkdir(exist_ok=True, parents=True)
    for kind, rows in records.items():
        panel.write(args.out/(kind+".csv"), rows)
        print(kind, len(rows))
