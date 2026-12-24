"""Compare guard orders with matching opponents and clocks on both sides of each pair."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_pursuit as pursuit

forces = pursuit.forces
frontier = forces.frontier
audit, panel = forces.audit, forces.panel
ARMY = ("army.lua",)
GROUP = ("lib/groups.lua",)
BASE = {"home": (), "jobpay": ("units.lua",), "postgoal": ARMY}
TOWN = dict.fromkeys(("nearfoe", "nearguard", "nearboth"), ("postgoal", ARMY, None))
RULE = TOWN | {"fieldpost": ("postgoal", ARMY, "aid.farms"),
               "brace": ("postgoal", ARMY, "aid.engaged"),
               "fieldlimit": ("postgoal", ARMY+GROUP, "aid.farms"),
               "fieldforce": ("postgoal", ARMY, "aid.farms"),
               "poolcover": ("home", GROUP, "pool.cover"),
               "jobcover": ("jobpay", BASE["jobpay"]+GROUP, "pool.cover")}


def notes(lines, seat, label, copper, rule=None):
    sent = {}
    for ms, what, data in pursuit.events(lines, seat, ("aid.farms", "pool.cover", "aid.range", "aid.engaged")):
        if what == "aid.range":
            if (rule != "fieldlimit" or label != "aid.farms"
                    or sent.get(data["id"]) != (data["x"], data["y"]) or int(data["target"]) <= 0):
                raise ValueError("range check outside assigned post")
            x, y = map(int, data["at"].split(","))
            if (x-int(data["x"]))**2 + (y-int(data["y"]))**2 <= 144:
                raise ValueError("rejected a target inside the post")
            yield dict(ms=ms, label=what, **data)
            continue
        if what != label or copper is None or ms < copper or int(data["id"]) <= 0:
            raise ValueError("unexpected guard intervention")
        if what == "aid.engaged":
            cap = int(data["cap"])
            origin, destination = (pursuit.distance(*map(int, data[k].split(",")), data["home"])
                                   for k in ("here", "there"))
            if (int(data["n"]) < 1 or cap <= 0 or int(data["town"]) <= 0 or
                    origin is None or destination is None or not origin <= cap < destination):
                raise ValueError("expected home guard and outpost")
        elif what == "aid.farms":
            if min(int(data[key]) for key in ("x", "y")) < 0 or int(data["units"]) < 1 or int(data["enemies"]) < 3:
                raise ValueError("no challenged granary")
            if rule == "fieldforce" and (int(data["units"]) < 3 or 2*int(data["units"]) < int(data["enemies"])):
                raise ValueError("insufficient force")
            sent[data["id"]] = data["x"], data["y"]
        else:
            if int(data["target"]) <= 0 or int(data["n"]) < 1:
                raise ValueError("missing pursuit target or guards")
        yield dict(ms=ms, label=what, **data)


def changes(lines, seat, stop):
    """Keep selections for aid and assignments on arrival distinct."""
    labels = ("army.aid", "army.task", "aid.empty", "aid.farms", "pool.cover")
    counts = Counter()
    for t, kind, info in pursuit.events(lines, seat, labels):
        if t >= stop:
            continue
        if kind == "army.aid":
            counts["offered"] += 1
            counts["sent"] += int(info["units"])
        elif kind == "army.task" and info.get("mission") == "3":
            counts["counter"] += 1
        elif kind == "aid.empty":
            counts["empty"] += 1
        elif kind == "aid.farms":
            counts["farm"] += 1
        elif kind == "pool.cover":
            counts["covered"] += 1
    return {k:counts[k] for k in ("offered", "sent", "counter", "empty", "farm", "covered")}


def score(bank, name, seeds, offsets):
    base, modules, label = RULE[name]
    arms = {base: (bank, BASE[base]), name: (bank, modules)}
    prices = frontier.confirm.battles.exchange.prices()
    table = frontier.confirm.battles.exchange.TREE.with_name("dbobjects.csv")
    ships = frontier.confirm.battles.classes(table)
    for seed in seeds:
        groups, _ = pursuit.opening.load_openings(seed, arms, offsets)
        for i in offsets:
            a, b = groups[base][i], groups[name][i]
            if a.seconds != 9000 or b.seconds != 9000 or a.roll_ms != b.roll_ms or a.draws != b.draws:
                raise ValueError("inconsistent openings")
            rows = list(audit.score([a, b], versus=base))
            if not rows[1].get("order_ms"):
                audit.check_replay(b, a.path, observation=(label, "aid.range") if name == "fieldlimit" else label)
            for g, row in zip((a, b), rows, strict=True):
                lines = list(audit.LOG.path_lines(g.path/"game.log"))
                calls = list(notes(lines, g.seat, label if g is b else None, a.roll_ms, name))
                if g is b and label and row.get("order_ms"):
                    if not calls or any(row.get(k) is not None and row[k] < calls[0]["ms"]
                                        for k in ("order_ms", "tick_ms", "opponent_ms")):
                        raise ValueError("change before the intervention")
                key = {k:row[k] for k in ("seed", "seat", "policy", "offset")}
                for event in calls:
                    yield "events", key | event
                row.update(changes(lines, g.seat, row["sample_ms"]))
                row["first_ms"] = calls[0]["ms"] if calls else None
                row.update(frontier.confirm.military(lines, row, prices, ships))
                row.update(frontier.confirm.structures.breakdown(lines, row, completed=True, both=True))
                yield "games", row


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("trial", choices=RULE)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0])
    args = parser.parse_args()
    if (len(set(args.seeds)) != len(args.seeds) or args.offsets[0] != 0 or
            args.offsets != sorted(set(args.offsets)) or args.offsets[-1] > 10):
        parser.error("use distinct seeds and ascending Copper offsets starting at zero")
    data = dict(games=[], events=[])
    for table, row in score(args.bank, args.trial, args.seeds, args.offsets):
        data[table].append(row)
    args.out.mkdir(exist_ok=True, parents=True)
    for name, rows in data.items():
        panel.write(args.out/(name+".csv"), rows, ["seed", "seat", "policy", "offset", "ms"])
    with (args.out/"plan").open("w") as f:
        for item in pursuit.opening.unfinished(data["games"], False, RULE[args.trial][0]):
            print(*item, file=f)
    games = data["games"]
    print(len(games)//2, "pairs,", sum(bool(r.get("order_ms")) for r in games), "changed")
