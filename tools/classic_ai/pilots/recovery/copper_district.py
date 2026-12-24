"""Follow a farm defense, the buildings nearby and the first guard assigned to the site."""
import argparse
from collections import Counter
import csv
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_guarding as guard

audit, panel = guard.audit, guard.panel


def first_call(lines, seat):
    first = next(guard.pursuit.events(lines, seat, ("aid.farms",)), None)
    if not first:
        return None
    ms, _, data = first
    return dict(start=ms, group=int(data["id"]), n=int(data["units"]), x=int(data["x"]),
                y=int(data["y"]), enemies=int(data["enemies"]))


def track(lines, seat, call, end):
    """Group snapshots can miss brief arrivals. Keep loss counts and the last reported state."""
    start, x, y = call["start"], call["x"], call["y"]
    before = arrived = gone = last = outside = None
    previous, most = None, 0
    label = f" p{seat} next next.print group "
    for line in lines:
        if label not in line:
            continue
        raw, _, body = line.partition(label)
        if not body.startswith(("gone id=", "id=")):
            continue
        ms = int(raw.split()[1])
        data = audit.LOG.kv(body.partition(" | ")[0])
        if int(data["id"]) != call["group"] or ms >= end:
            continue
        at = round(hypot(int(data.get("x", -1))-x, int(data.get("y", -1))-y), 2)
        lost = int(data["lost"])
        if ms < start:
            before = (ms, at, lost)
            continue
        if body.startswith("gone "):
            gone = ms
        else:
            if at <= 12 and arrived is None:
                arrived = ms
            if at > 12 and arrived is not None and outside is None:
                outside = ms
            most = max(most, at if arrived is not None else 0)
        if previous is not None and lost < previous:
            raise ValueError("nonmonotonic losses")
        last, previous = ms, lost
    return dict(before_ms=before[0] if before else None, before_distance=before[1] if before else None,
                seen_near_ms=arrived, left_ms=outside, farthest=most if arrived is not None else None,
                gone_ms=gone, last_ms=last,
                group_losses=previous-before[2] if before and previous is not None else None)


def around(lines, seat, call, stop):
    counts = Counter()
    deaths = []
    x, y = call["x"], call["y"]
    for line in lines:
        if not line.startswith("EE-AI ") or not (".death unit=" in line or " building.lost " in line):
            continue
        _, ms, player, body = line.split(" ", 3)
        if player not in ("p1", "p2") or not call["start"] <= int(ms) < stop:
            continue
        prefix = "" if player == f"p{seat}" else "enemy_"
        other = 3-seat if not prefix else seat
        fields = audit.LOG.kv(body.partition(" | ")[0])
        if not all(k in fields for k in ("unit", "x", "y")):
            continue
        tx, ty = int(fields["x"]), int(fields["y"])
        if min(tx, ty) < 0 or (tx-x)**2+(ty-y)**2 > 144:
            continue
        name = fields["unit"]
        if body.startswith("cp building.lost "):
            if fields["built"] != "1":
                continue
            counts[prefix+"buildings"] += 1
            if name in ("b_granary", "b_farm", "b_robotic_farm"):
                counts[prefix+"food"] += 1
            deaths.append(dict(ms=int(ms), player=player, name=name, id=fields["id"], tx=tx, ty=ty))
        elif (name == "citizen" and f" killer={other}:" in body and not audit.LOG.off_map_citizen(body)):
            counts[prefix+"citizens"] += 1
    return {p+k:counts[p+k] for p in ("", "enemy_") for k in ("buildings", "food", "citizens")}, deaths


def report(root, rows, minutes):
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        k = ("seed", "seat", "offset", "sample_ms", "extra")
        if any(a.get(f) != b.get(f) for f in k) or a["policy"] == b["policy"]:
            raise ValueError("expected matched controls and candidates")
        if not b.get("order_ms"):
            continue
        seat = int(a["seat"])
        lines = [list(audit.LOG.path_lines(panel.folder_for(root, r)/"game.log")) for r in (a, b)]
        call = first_call(lines[1], seat)
        if (not call or first_call(lines[0], seat) or call["start"] > int(b["order_ms"])
                or call["start"] >= int(b["sample_ms"])):
            raise ValueError("expected a new order to a granary")
        end = min(int(r["end_ms"]) for r in (a, b))
        for duration in minutes:
            stop = min(end, call["start"]+duration*60000)
            for r, raw in zip((a, b), lines):
                key = {field:r.get(field, "") for field in ("seed", "seat", "policy", "offset", "extra")}
                key.update(minutes=duration, stop=stop, **call)
                summary, deaths = around(raw, seat, call, stop)
                for event in deaths:
                    yield "buildings", key | event
                yield "district", key | summary | track(raw, seat, call, stop)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    data = dict(buildings=[], district=[])
    with (args.folder/"games.csv").open() as f:
        for k, row in report(args.bank, list(csv.DictReader(f)), (2, 10, 20)):
            data[k].append(row)
    for k, rows in data.items():
        panel.write(args.folder/(k+".csv"), rows, ["seed", "seat", "policy", "offset", "extra"])
        print(k, len(rows))
