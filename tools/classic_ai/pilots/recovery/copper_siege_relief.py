"""Follow a threatened town and the same visible gun from the first changed purchase."""
import argparse
from collections import Counter
import csv
from dataclasses import dataclass
from functools import cache
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_counterfire as cf

exchange, log = cf.escort.exchange, cf.audit.LOG
EVENT = cf.escort.play.pressure.EVENT
unit_names = cache(cf.escort.play.pressure.priority.units)


@dataclass(frozen=True)
class Order:
    ms: int
    gun: int
    age: int
    units: int
    price: int


def first_purchase(lines, seat, prices):
    """Match the producer, tech and accepted quantity against the command log."""
    command = first = None
    paid = set()
    for line in lines:
        if " next.cmd " not in line and " siege.pair " not in line and " siege.quick " not in line:
            continue
        e = EVENT.match(line)
        if not e or int(e[2]) != seat:
            continue
        ms, text = int(e[1]), e[5].partition(" |")[0].removeprefix("classic_lua ")
        if first and ms > first.ms:
            break
        d = log.kv(text)
        if e[4] == "next.cmd":
            command = (ms, d) if text.startswith("train ") and d["result"] == "ok" else None
            continue
        if e[4] != "next.print" or not text.startswith(("siege.pair ", "siege.quick ")):
            continue
        producer, n = d.get("stable", d.get("place")), int(d.get("n", 1))
        if (command is None or command[0] != ms or command[1]["first"] != producer or n < 1 or
                producer in paid or producer is None or int(command[1]["n"]) < n or
                unit_names().get(command[1].get("a")) != d["type"]):
            raise ValueError("purchase without a matching order")
        paid.add(producer)
        command = None
        gun, age, price = int(d["target"]), int(d["age"]), prices[d["type"]]
        if not price or gun <= 0 or (first and (first.gun, first.age) != (gun, age)):
            raise ValueError("inconsistent purchase")
        first = Order(ms, gun, age, n + (first.units if first else 0), n*price + (first.price if first else 0))
    return first


def observe(lines, seat, order, stop, prices):
    """Half-open window. The target may leave sight or have projectiles in flight after death."""
    if stop <= order.ms or seat not in (1, 2):
        raise ValueError("invalid battle window")
    own, foe = Counter(), Counter()
    dead, shots, losses = set(), [], []
    gun_lost = age_paid = None
    hit_by, threatened = set(), set()
    for line in lines:
        if not any(k in line for k in (" combat hit ", ".death unit=", " building.lost ", " next.cmd research ")):
            continue
        e = EVENT.match(line)
        if not e or int(e[2]) not in (1, 2) or not order.ms <= int(e[1]) < stop:
            continue
        ms, player, code = int(e[1]), int(e[2]), e[4]
        side = own if player == seat else foe
        body = e[5].partition(" |")[0]
        d = log.kv(body)
        if code == "hit":
            a, b, hp = int(d["source"]), int(d["victim"]), int(d["hp"])
            if hp <= 0:
                raise ValueError("invalid damage")
            if a == order.gun and player == seat or b == order.gun and int(d["owner"]) == seat:
                raise ValueError("wrong owner for the target gun")
            if player == int(d["owner"]):
                continue
            if player != seat:
                own["damage"] += hp
                threatened.add(b)
                if a == order.gun:
                    own["gun"] += hp
                    shots.append(ms)
            elif b == order.gun:
                hit_by.add(a)
                own["returned"] += hp
        elif code == "next.cmd" and player == seat and d["result"] == "ok" and d["b"] == "1":
            if int(d["a"]) == order.age+1 and age_paid is None:
                age_paid = ms - order.ms
        elif code in ("unit.death", "next.death", "building.lost"):
            unit, uid = d["unit"], int(d["id"])
            # Disposable path markers can all use the invalid object ID.
            if unit == "pathpoint":
                continue
            if code == "next.death" and log.off_map_citizen(line):
                side["off_map"] += 1
                continue
            if uid in dead:
                raise ValueError(f"duplicate death {uid}")
            dead.add(uid)
            if uid == order.gun:
                if player == seat or not unit.startswith("gun_"):
                    raise ValueError("target is not an enemy gun")
                gun_lost = ms-order.ms
            if code == "building.lost":
                if d["built"] == "1":
                    side["built"] += 1
                    side["towers"] += unit.startswith("b_guard_tower_")
                    side["by_gun"] += int(d["last"]) == order.gun
                else:
                    side["foundations"] += 1
                continue
            exchange.charge(side, unit, prices)
            if unit in ("citizen", "boat"):
                side[unit] += 1
                if player == seat and unit == "citizen":
                    losses.append(uid)
    return dict(citizens=own["citizen"], boats=own["boat"], off_map=own["off_map"],
                hit_citizens_lost=len(set(losses) & threatened), enemy_citizens=foe["citizen"],
                buildings=own["built"], towers=own["towers"], by_gun=own["by_gun"], foundations=own["foundations"],
                gun_damage=own["gun"], last_impact_ms=max(shots)-order.ms if shots else None,
                hit_sources=len(hit_by), returned=own["returned"], gun_lost_ms=gun_lost,
                incoming=own["damage"], military=own["military"], enemy_military=foe["military"],
                exchange=foe["military"]-own["military"], age_paid_ms=age_paid)


def compare(roots, games, horizons):
    """Use only the first changed order of a verified pair, including inactive games in the denominator."""
    if not games or not horizons or min(horizons) < 1 or len(set(horizons)) != len(horizons):
        raise ValueError("need games and distinct positive horizons")
    prices, seen = exchange.prices(), set()
    for a, b in zip(games[::2], games[1::2], strict=True):
        keys = ("seed", "seat", "offset", "sample_ms")
        key = seed, seat, offset, end = tuple(int(a[k]) for k in keys)
        if (key[:3] in seen or any(a[k] != b[k] for k in keys) or a["policy"] == b["policy"] or
                seat not in (1,2) or min(int(a["end_ms"]), int(b["end_ms"])) < end):
            raise ValueError("mismatched pair")
        seen.add(key[:3])

        def read(row):
            folder = roots[seat-1]/f"rng{row['policy']}{offset:02}"/str(seed)
            return list(log.path_lines(folder/"game.log"))

        control, trial = read(a), read(b)
        order = first_purchase(trial, seat, prices)
        if first_purchase(control, seat, prices):
            raise ValueError("unexpected control purchase")
        if not order and not b["order_ms"]:
            continue
        if not order or b["order_ms"] != str(order.ms) or not b["changed"].startswith("train "):
            raise ValueError("first order was not the reported emergency purchase")
        for seconds in horizons:
            stop = min(order.ms+1000*seconds, end+1)
            for game, lines in ((a, control), (b, trial)):
                active = game is b
                yield dict(seed=seed, seat=seat, offset=offset, policy=game["policy"], start_ms=order.ms, gun=order.gun,
                           age=order.age, seconds=seconds, observed_ms=stop-order.ms, units=order.units if active else 0,
                           list_price=order.price if active else 0) | observe(lines, seat, order, stop, prices)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("roots", type=Path, nargs=2, help="the same seat banks used for copper_counterfire.py")
    p.add_argument("pairs", type=Path, help="verified pairs from copper_counterfire.py")
    p.add_argument("output", type=Path)
    p.add_argument("--seconds", type=int, nargs="+", default=[60, 180, 300])
    args = p.parse_args()
    with args.pairs.open(newline="") as stream:
        games = list(csv.DictReader(stream))
    rows = list(compare(args.roots, games, args.seconds))
    if rows:
        cf.panel.write(args.output, rows)
    print(len(rows)//(2*len(args.seconds)), "first purchases in", len(games)//2, "pairs")


if __name__ == "__main__":
    main()
