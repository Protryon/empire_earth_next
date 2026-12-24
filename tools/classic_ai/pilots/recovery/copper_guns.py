"""Check a passive replay, then follow actual siege units by ID to their targets and last hits."""
import argparse
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fort as fort

VIEWS = {"firstgun": "gunview", "fundgun": "fundview"}


def kind(unit):
    if unit.startswith(("b_wall_", "b_gate_")):
        return "wall"
    if unit.startswith(("b_guard_tower_", "b_priest_tower_", "b_anti_")):
        return "tower"
    if unit.startswith("b_"):
        return "other_building"
    return "troop"


def follow(lines, seat, end):
    records = {}
    counts = defaultdict(Counter)
    for ms, _, d in fort.pursuit.events(lines, seat, ("fort.gun",)):
        if ms >= end:
            continue
        unit = d["id"]
        if unit not in records:
            records[unit] = dict(unit=unit, weapon=d["type"], first_ms=ms, first_at=d["at"], range=int(d["range"]),
                                 first_party_ms=None, first_hit_ms=None, last_hit_ms=None,
                                 lost_ms=None, killer=None)
        record = records[unit]
        if ms <= record.get("last_ms", -1) or int(unit) <= 0 or not d["type"].startswith("gun_siege"):
            raise ValueError("invalid or duplicated siege sample")
        task = d["task"]
        record.update(last_ms=ms, last_at=d["at"], last_task=task, last_type=d["type"])
        c = counts[unit]
        c["samples"] += 1
        c["idle"] += d["action"] == "idle"
        c["moving"] += d["action"] == "move"
        if d["action"] == "attack":
            c["attacking"] += 1
            if d["kind"] != "-":
                c[kind(d["kind"])+"_aim"] += 1
        if task in ("raid", "push", "attack"):
            if record["first_party_ms"] is None:
                record.update(first_party_ms=ms, first_party=task, first_size=int(d["size"]))
            c[task] += 1
    for line in lines:
        if " combat hit " not in line and " cp building.lost " not in line and " cp unit.death " not in line:
            continue
        event = fort.play.pressure.EVENT.match(line)
        ms, player = int(event[1]), int(event[2])
        if ms >= end:
            continue
        d = fort.play.KV(event[5])
        if event[3] == "combat":
            if player == seat and d["source"] in records and int(d["owner"]) != seat:
                unit = d["source"]
                record = records[unit]
                if record["first_hit_ms"] is None:
                    record["first_hit_ms"] = ms
                record["last_hit_ms"] = ms
                counts[unit]["hits"] += 1
        elif player == seat and d["id"] in records:
            record = records[d["id"]]
            if record["last_ms"] > ms or record["lost_ms"] is not None:
                raise ValueError("siege unit alive after death")
            record.update(lost_ms=ms, killer=d["killer"])
        elif player != seat and d.get("last") in records:
            owner = int(d["last_owner"] if event[4] == "building.lost" else d["killer"].split(":")[0])
            if owner != seat:
                raise ValueError("owner changed")
            target = kind(d["unit"]) if event[4] == "building.lost" else "troop"
            counts[d["last"]][target+"_kills"] += 1
            if target != "troop" and not int(d["built"]):
                counts[d["last"]]["foundations"] += 1
    for unit, record in records.items():
        c = counts[unit]
        fields = ("samples idle moving attacking raid push attack wall_aim tower_aim other_building_aim "
                  "troop_aim hits wall_kills tower_kills other_building_kills troop_kills foundations")
        yield record | {k:c[k] for k in fields.split()}


def targets(lines, seat, end):
    """Record impacts during each continuous special order, with a separate count for nearby gate parts."""
    episodes, active = [], {}
    for d in fort.responses(lines, seat, fort.FIRE):
        t, gun = d["ms"], d["gun"]
        if t >= end:
            continue
        row = active.get(gun)
        if d["label"] == "fort.fire":
            row = d | dict(through=t, hits=0, damage=0, nearby_hits=0, nearby_damage=0,
                           destroyed=None, destroyed_by_gun=None)
            episodes.append(row)
            active[gun] = row
        elif row and d["target"] == row["target"] and t-row["through"] <= 3000:
            row["through"] = t
    for line in lines:
        if f" p{seat} combat hit " in line:
            e = fort.play.pressure.EVENT.match(line)
            ms, d = int(e[1]), fort.play.KV(e[5])
            if ms >= end or int(d["owner"]) == seat:
                continue
            for row in reversed(episodes):
                if row["gun"] != d["source"] or row["ms"] > ms:
                    continue
                if ms > row["through"]+10000:
                    break
                x, y = fort.xy(row["site"])
                if d["victim"] == row["target"]:
                    row["hits"] += 1
                    row["damage"] += int(d["hp"])
                elif (row["type"].startswith("b_gate_") and abs(int(d["x"])-x) <= 2
                      and abs(int(d["y"])-y) <= 2):
                    row["nearby_hits"] += 1
                    row["nearby_damage"] += int(d["hp"])
                break
        elif f" p{3-seat} cp building.lost " in line:
            e = fort.play.pressure.EVENT.match(line)
            ms, d = int(e[1]), fort.play.KV(e[5])
            if ms >= end or int(d["last_owner"]) != seat:
                continue
            for row in episodes:
                if d["id"] == row["target"] and row["ms"] <= ms <= row["through"]+10000:
                    row.update(destroyed=ms, destroyed_by_gun=int(d["last"] == row["gun"]))
    return episodes


def batteries(lines, seat, end):
    """Follow each focus call until retarget, destruction or the five-minute limit.

    Only count direct hits by known guns. Return fire counts hits by this
    same tower on the player, which can include other parties in the area.
    """
    guns = {d["id"] for t, _, d in fort.pursuit.events(lines, seat, ("fort.gun",)) if t < end}
    orders = list(fort.responses(lines, seat, fort.BATTERY))
    guns.update(d["gun"] for d in orders if d["ms"] < end and d["label"] == "fort.volley")
    pending = iter(orders)
    markers = tuple(f" p{seat} next next.print classic_lua {tag} " for tag in fort.BATTERY)
    episodes, active = [], {}
    for line in lines:
        # A killing blow can be logged immediately before the next order
        # at the same millisecond. Retarget only when we reach that line.
        if " next.print classic_lua fort." in line and any(s in line for s in markers):
            d = next(pending)
            t, group = d["ms"], d["group"]
            if t >= end:
                continue
            if d["label"] == "fort.passage":
                previous = active.get(group)
                if not previous or previous["target"] != d["target"] or kind(previous["type"]) != "wall":
                    raise ValueError("passage without prior wall focus")
                previous["passage_ms"] = t
                continue
            if group in active:
                active[group]["stop"] = min(t, active[group]["stop"])
            row = d | dict(stop=min(t+300000, end), hits=0, damage=0, return_hits=0,
                           return_guns=0, destroyed=None, destroyed_by_gun=None, built=None, passage_ms=None)
            active[group] = row
            episodes.append(row)
            continue
        if " combat hit " not in line and f" p{3-seat} cp building.lost " not in line:
            continue
        e = fort.play.pressure.EVENT.match(line)
        ms, d = int(e[1]), fort.play.KV(e[5])
        if ms >= end:
            continue
        death = e[4] == "building.lost"
        returning = not death and int(d["owner"]) == seat
        target = d["id"] if death else d["source"] if returning else d["victim"]
        for row in reversed(episodes):
            if not row["ms"] <= ms < row["stop"] or target != row["target"]:
                continue
            if death:
                if int(d["last_owner"]) == seat:
                    row.update(destroyed=ms, destroyed_by_gun=int(d["last"] in guns), built=d.get("built"))
            elif returning:
                row["return_hits"] += 1
                row["return_guns"] += int(d["victim"] in guns)
            elif d["source"] in guns:
                row["hits"] += 1
                row["damage"] += int(d["hp"])
            break
    return episodes


def focus(root, seeds, arm):
    reference = fort.FOLLOW[arm][0]
    arms = {a: (root, fort.ARMS[a]) for a in (reference, arm)}
    for seed in seeds:
        groups, _ = fort.frontier.confirm.opening.load_openings(seed, arms, (0,))
        a, b = groups[reference][0], groups[arm][0]
        if a.seconds != 9000 or b.seconds != a.seconds or a.seat != b.seat:
            raise ValueError("wrong weapons comparison")
        end = min(max(g.game[2][g.seat]) for g in (a, b))
        for g in (a, b):
            clock = fort.audit.position(g, end)["sample_ms"]
            lines = list(fort.audit.LOG.path_lines(g.path/"game.log"))
            key = dict(seed=seed, seat=g.seat, policy=g.arm, offset=0)
            for row in follow(lines, g.seat, clock):
                yield "guns", key | row
            inspect = batteries if fort.FOLLOW[arm][1] in (fort.BATTERY, fort.ESCORT) else targets
            for row in inspect(lines, g.seat, clock):
                yield "targets", key | row


def spacing(lines, seat):
    """One row per gun and group. Sampling only diagnoses where action is possible."""
    summary = {}
    keys = ("samples", "near", "away", "separated", "reach", "mobile", "clear", "within_12", "distant")
    for _, _, d in fort.pursuit.events(lines, seat, ("fort.line",)):
        near, close, kept = map(int, d["guards"].split("/"))
        walls, armed, towers = int(d["walls"]), int(d["armed"]), int(d["towers"])
        road, far = int(d["road"]), int(d["far"])
        if (not 0 <= near <= close <= kept < int(d["members"])
                or not 0 <= road <= walls or not 0 <= far <= towers):
            raise ValueError("impossible gun sighting")
        group = (d["id"], d["group"], d["task"])
        counts = summary.setdefault(group, Counter())
        counts["samples"] += 1
        if not walls+towers:
            continue
        counts["near"] += 1
        if not towers+road:
            counts["away"] += 1
        elif close < 3:
            counts["separated"] += 1
            counts["within_12"] += int(kept >= 3)
        elif far:
            counts["reach"] += 1
        elif armed:
            counts["mobile"] += 1
            counts["distant"] += int(int(d["nearest"]) > 36)
        else:
            counts["clear"] += 1
    for (unit, group, task), counts in summary.items():
        yield dict(unit=unit, group=group, task=task, **{k: counts[k] for k in keys})


def score(root, seeds, arm, offsets=(0,), *, approach=False):
    watch = "lineview" if approach else VIEWS[arm]
    arms = {a: (root, fort.ARMS[arm]) for a in (arm, watch)}
    for seed in seeds:
        groups, _ = fort.frontier.confirm.opening.load_openings(seed, arms, offsets)
        for offset in offsets:
            actual, replay = groups[arm][offset], groups[watch][offset]
            if actual.seconds != 9000 or actual.seat != replay.seat or replay.seconds != actual.seconds:
                raise ValueError("different observer game")
            fort.audit.check_replay(replay, actual.path, observation=("fort.gun", "fort.line") if approach else ("fort.gun",))
            lines = list(fort.audit.LOG.path_lines(replay.path/"game.log"))
            rows = spacing(lines, actual.seat) if approach else follow(lines, actual.seat, 9000000)
            for row in rows:
                yield dict(seed=seed, seat=actual.seat, policy=arm, offset=offset, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--arm", choices=(*VIEWS, *(name for name, (_, tag) in fort.FOLLOW.items()
                                                   if tag in (fort.FIRE, fort.BATTERY, fort.ESCORT))), required=True)
    parser.add_argument("--offsets", type=int, nargs="+", default=[0])
    parser.add_argument("--spacing", action="store_true", help="verify the lineview observer against fundgun")
    args = parser.parse_args()
    if args.spacing and args.arm != "fundgun":
        parser.error("spacing requires fundgun as control")
    if args.arm not in VIEWS:
        if args.offsets != [0]:
            parser.error("focus comparisons use only the original draw")
        args.out.mkdir(exist_ok=True, parents=True)
        tables = {"guns": [], "targets": []}
        for label, row in focus(args.root, args.seeds, args.arm):
            tables[label].append(row)
        for label, rows in tables.items():
            fort.panel.write(args.out/(label+".csv"), rows, ["seed", "seat", "policy", "offset"])
        print(len(tables["targets"]), "aimed shots")
        sys.exit(0)
    rows = list(score(args.root, args.seeds, args.arm, args.offsets, approach=args.spacing))
    fort.panel.write(args.out, rows, ["seed", "seat", "policy", "offset", "unit"])
    print(len(rows), "observed gun and group combinations" if args.spacing else "observed siege weapons")
