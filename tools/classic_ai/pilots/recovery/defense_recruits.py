"""Track newly observed soldiers through the first five minutes of an emergency purchase."""
import argparse
from collections import Counter, defaultdict
import csv
from hashlib import sha256
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_rolls as m

OBSERVERS = {"lightTower": ("sightNew", "sightNew"), "oreStand": ("sightStand", "sightStand"),
             "oreStep": ("sightStep", "sightStep"), "oreIdle": ("idleBorn", "sightIdle")}
WINDOW = 300_000


def exact(original, observed, seat, *, places=False, workers=False):
    """Keep every byte of the history except the tested seat's declared reports."""
    reports = ("seen", "paid", "places") if places else ("seen", "paid")
    if workers:
        reports += ("worker",)
    markers = tuple(f" p{seat} next next.print classic_lua recruits.{k} ".encode() for k in reports)
    if (original/"ticks").read_bytes() != (observed/"ticks").read_bytes():
        raise ValueError("observer changed ticks")
    with (observed/"game.log").open("rb") as probe, (original/"game.log").open("rb") as ref:
        kept = (line for line in probe if not any(tag in line for tag in markers))
        if any(x != y for x, y in zip_longest(kept, ref)):
            raise ValueError("observer changed history")


def roster(lines, seat, start, names, window=WINDOW):
    """Record actual hits even when the target was attacked before its first AI update."""
    positions, struck, hit, lost = {}, {}, {}, {}
    hits, damage, attackers, targets = Counter(), Counter(), defaultdict(set), defaultdict(list)
    paid, hired, receipts = Counter(), Counter(), Counter()
    for line in lines:
        event = m.economy.orders.EVENT.match(line)
        if not event:
            continue
        t, owner = int(event[1])-start, int(event[2])
        if not 0 <= t < window:
            continue
        group, verb, body = event.group(3, 4, 5)
        if group == "combat" and verb == "hit":
            fields = m.economy.log.kv(body)
            victim = int(fields["owner"])
            if owner == seat and victim > 0 and victim != seat:
                hit.setdefault(int(fields["source"]), t)
            elif victim == seat and owner > 0 and owner != seat:
                unit = int(fields["victim"])
                struck.setdefault(unit, t)
                hits[unit] += 1
                damage[unit] += int(fields["hp"])
                attackers[unit].add(int(fields["source"]))
        if owner > 0 and owner != seat and verb == "next.cmd" and body.startswith("attack "):
            attack = m.economy.log.kv(body)
            if attack["result"] == "ok":
                targets[int(attack["a"])].append(int(attack["n"]))
        if owner != seat:
            continue
        if verb == "unit.death":
            d = m.economy.log.kv(body)
            lost[int(d["id"])] = (t, int(d["x"]), int(d["y"]))
        elif verb == "next.cmd" and body.startswith("train "):
            order = m.economy.log.kv(body)
            if order["result"] == "ok":
                name = names[order["a"]]
                n = int(order["n"])
                hired[name] += n
                receipts[t, name, int(order["first"])] += n
        elif verb == "next.print" and body.startswith("classic_lua recruits."):
            d = m.economy.log.kv(body)
            if body.startswith("classic_lua recruits.paid "):
                key = (t, d["class"], int(d["producer"]))
                if receipts[key] < 1:
                    raise ValueError("missing purchase receipt")
                receipts[key] -= 1
                paid[d["class"]] += 1
            elif body.startswith("classic_lua recruits.seen ") and int(d["initial"]) == 0:
                unit = int(d["unit"])
                if unit in positions:
                    raise ValueError("duplicate recruit")
                positions[unit] = (t, d["class"], int(d["x"]), int(d["y"]))
    rows = []
    for i, (t, name, x, y) in positions.items():
        death, dx, dy = lost.get(i, (None, None, None))
        if death is not None and death < t:
            raise ValueError("death precedes first observation")
        rows.append(dict(unit=i, name=name, observed_ms=t, x=x, y=y, first_dealt_ms=hit.get(i),
                         first_received_ms=struck.get(i), death_ms=death, death_x=dx, death_y=dy,
                         hits=hits[i], damage=damage[i], attackers=len(attackers[i]),
                         targeted=len(targets[i]), largest_order=max(targets[i], default=0)))
    ids = positions.keys()
    close = [i for i in ids & lost.keys() if positions[i][2:] == lost[i][1:]]
    summary = dict(train=sum(hired.values()), citizens=hired["citizen"]+hired["female_citizen"],
                   normal_soldier_orders=sum(paid.values()), observed=len(ids),
                   engaged=len(ids & (hit.keys() | struck.keys())), dealt=len(ids & hit.keys()),
                   dead=len(ids & lost.keys()), dead_without_hit=len((ids & lost.keys()) - hit.keys()),
                   died_same_tile=len(close), first_dealt_ms=min((hit[i] for i in ids & hit.keys()), default=None),
                   hits=sum(hits[i] for i in ids), damage=sum(damage[i] for i in ids),
                   attackers=len({a for i in ids for a in attackers[i]}),
                   same_tile_hits=sum(hits[i] for i in close), same_tile_damage=sum(damage[i] for i in close),
                   same_tile_attackers=len({a for i in close for a in attackers[i]}))
    return summary, rows


def panels(games, root, scripts):
    seen, verified, totals, detail = {}, {}, [], []
    names = m.budget_orders.priority.units()
    for a, b in zip(games[::2], games[1::2], strict=True):
        if any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms")) or a["policy"] != m.TOWER:
            raise ValueError("unpaired game")
        if not b["order_ms"]:
            continue
        start, seat, seed = (int(b[k]) for k in ("order_ms", "seat", "seed"))
        if int(b["offset"]) or start+WINDOW > int(b["sample_ms"]):
            raise ValueError("need an unshifted, complete five-minute window")
        for game in (a, b):
            policy = game["policy"]
            key = seed, seat, policy
            if key not in verified:
                arm, source = OBSERVERS[policy]
                run = m.cf.audit.load(root, seed, arm, ("militia.lua", "units.lua"), 0, seen)
                expected = {module: sha256((scripts/f"{label}.lua").read_bytes()).hexdigest()
                            for module, label in (("militia.lua", m.TOWER), ("units.lua", source))}
                actual = m.cf.audit.verified_modules(run.path/"scripts", seat)
                if run.seat != seat or any(actual[k] != v for k, v in expected.items()):
                    raise ValueError("wrong observer")
                exact(root/f"rng{policy}00"/str(seed), run.path, seat)
                verified[key] = run.path
            tag = dict(seed=seed, seat=seat, trial=b["policy"], policy=policy, order_ms=start)
            summary, rows = roster(m.economy.log.path_lines(verified[key]/"game.log"), seat, start, names)
            totals.append(tag | summary)
            detail.extend(tag | row for row in rows)
    return totals, detail


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("scripts", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("games", type=Path, nargs="+")
    args = parser.parse_args()
    games = []
    for path in args.games:
        with path.open() as f:
            games.extend(csv.DictReader(f))
    totals, detail = panels(games, args.root, args.scripts)
    m.cf.panel.write(args.output, totals)
    m.cf.panel.write(args.output.with_suffix(".units.csv"), detail)
    print(len(totals)//2, "paired windows,", len(detail), "soldier observations")


if __name__ == "__main__":
    main()
