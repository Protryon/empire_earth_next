"""Track tower casualties and defensive cavalry in a matched two-seat game panel."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parents[1]))
import copper_army_march as march
import counter_orders

cf = march.cf
clock = cf.audit.LOG


def engagement(lines, seat, start, stop, prices):
    """Keep both economies visible. Death credit need not identify a particular counterattack."""
    if seat not in (1, 2) or start >= stop:
        raise ValueError("expected a duel and a positive observation window")
    actions = counter_orders.counters(lines, seat)
    chosen = {k:[r for r in records if start <= r["ms"] < stop] for k,records in actions.items()}
    waits = [r["ms"] for r in chosen["wait"]]
    own, foe, dead = Counter(), Counter(), set()
    for ms, side, verb, body, data in march.escort.events(lines, stop):
        if ms < start or side not in (seat, 3-seat) or verb not in ("unit.death", "next.death", "building.lost"):
            continue
        losses = own if side == seat else foe
        name = data["unit"]
        if name == "pathpoint":
            continue
        if data["id"] in dead:
            raise ValueError("duplicate loss")
        dead.add(data["id"])
        if verb == "building.lost":
            if data["built"] == "1":
                losses["sites"] += 1
                losses["towers"] += name.startswith("b_guard_tower_")
                losses["while_waiting"] += any(0 < ms-t <= 3000 for t in waits)
            continue
        cost = Counter()
        march.escort.exchange.charge(cost, name, prices)
        losses.update(cost)
        killer = data.get("killer","").split(":")
        tower = len(killer) == 3 and killer[1].startswith("b_guard_tower_")
        losses["to_tower"] += tower*cost["military"]
        losses["citizens"] += name == "citizen"
        losses["boats"] += name == "boat"
        losses["guns"] += name in march.GUNS
        losses["riders"] += name.startswith("cav")
        losses["riders_to_tower"] += tower and name.startswith("cav")
        losses["during_wait"] += bool(cost["military"]) and any(0 < ms-t <= 3000 for t in waits)
    keys = ("sites towers citizens boats military worker guns riders to_tower riders_to_tower "
            "while_waiting during_wait").split()
    totals = {prefix+k:c[k] for prefix,c in (("",own), ("enemy_",foe)) for k in keys}
    charge = counter_orders.first_charge(lines, seat, chosen, stop)
    return (counter_orders.timings(chosen) | totals |
            dict(exchange=foe["military"]-own["military"]) |
            {"wave_"+key: value for key, value in (charge or {}).items()})


def matched(banks, games):
    prices = march.escort.exchange.prices()
    seen = set()
    if not games:
        raise ValueError("empty panel")
    for a,b in zip(games[::2], games[1::2], strict=True):
        coords = ("seed", "seat", "offset")
        key = tuple(int(a[k]) for k in coords)
        if (key in seen or key[1] not in (1, 2) or a["order_ms"] or a["policy"] == b["policy"]
                or any(a[k] != b[k] for k in (*coords, "sample_ms"))):
            raise ValueError("mismatched counterattack games")
        seen.add(key)
        end = int(a["sample_ms"])+1
        windows = [(0,0,end)]
        if b["order_ms"] and int(b["order_ms"]) < end:
            start = int(b["order_ms"])
            windows += [(n,start,min(start+n*1000,end)) for n in (60,300,900)]
        for row in (a,b):
            path = cf.panel.folder_for(banks[0], row, banks[1])
            lines = [line for line in clock.path_lines(path/"game.log")
                     if any(t in line for t in (".death unit=", " building.lost ", " next.cmd ",
                                                " classic_lua siege.", " combat hit "))]
            for seconds,start,stop in windows:
                data = engagement(lines, key[1], start, stop, prices)
                if not seconds and (data["military"] != int(row["military_cost"]) or
                                    data["exchange"] != int(row["military_exchange"])):
                    raise ValueError("unmatched casualty totals on the full clock")
                yield (dict(zip(coords, key, strict=True)) |
                       dict(policy=row["policy"], seconds=seconds, start_ms=start, stop_ms=stop) | data)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("banks", type=Path, nargs=2)
    p.add_argument("games", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    with args.games.open() as f:
        rows = list(matched(args.banks, list(csv.DictReader(f))))
    cf.panel.write(args.output, rows)
    print(len(rows), "counterattack and loss records")
