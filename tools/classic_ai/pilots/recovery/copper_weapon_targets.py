"""Verify zero-damage aims and follow only units present before the games diverge."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_decisions as decisions
from copper_decisions import panel, confirm

MARK = " next.print classic_lua attack.immune "
AIM = re.compile(r"id=(\d+) class=(\w+) at=(-?\d+),(-?\d+) target=(\d+) enemy=(\w+)"
                 r" kind=(\w+) task=(\w+) role=([\w-]+) aim=(-?\d+) send=([01])")
HIT = re.compile(r"combat hit source=(\d+) victim=(\d+) owner=(-?\d+) x=-?\d+ y=-?\d+ hp=(\d+)\b")
DEPOSIT = re.compile(r"- deposit .*?\bstore=(\d+)\b")
LOSS = re.compile(r"(?:cp (?:unit\.death|building\.lost)|next next\.death) unit=(\w+) .*?\bid=(\d+) ")
COMMAND = re.compile(r"next next.cmd (attack|move|stop) n=(\d+) a=(-?\d+) .*?first=(\d+) result=ok ")
STRUCTURES = {"building", "towers", "walls", "aa_building", "tower_space_turret"}


def table(path):
    with path.open() as stream:
        return {r["id"]: r for r in csv.DictReader(line for line in stream if not line.startswith("#"))}


def receipts(lines, seat, objects, families):
    for line in lines:
        if MARK not in line:
            continue
        prefix, value = line.split(MARK, 1)
        who, time, player, phase = prefix.split()
        match = AIM.fullmatch(value.split(" |", 1)[0].strip())
        if not match or (who, player, phase) != ("EE-AI", f"p{seat}", "next"):
            raise ValueError(f"unexpected decision: {line}")
        unit, kind, x, y, site, enemy, target, task, role, aim, send = match.groups()
        ammo = int(objects[kind]["mAmmoType"])
        family = objects[enemy]["mFamily"]
        if ammo < 0 or float(families[family][f"mDamage[{ammo}]"]) != 0:
            raise ValueError(f"damage table disagrees with {kind} attacking {enemy}")
        if send == "0" and aim != site:
            raise ValueError("a new target requires an order")
        yield dict(time=int(time), unit=int(unit), kind=kind, x=int(x), y=int(y), site=int(site),
                   enemy=enemy, target=target, task=task, role=role, aim=int(aim), sent=int(send),
                   ammo=ammo, family=family)


def activity(lines, seat, event, end):
    """For group orders the log names only the first member. Damage is per source."""
    start, unit, site = event["time"], event["unit"], event["site"]
    if end < start:
        raise ValueError("the first aim is outside the matched window")
    hits, damage, stores = Counter(), Counter(), set()
    orders = Counter()
    lost = {}
    first_hit = first_order = None
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, time, player, rest = line.split(" ", 3)
        at = int(time)
        if at > end:
            continue
        if player == f"p{3-seat}":
            store = DEPOSIT.match(rest)
            if store:
                stores.add(int(store[1]))
        if at < start:
            continue
        loss = LOSS.match(rest)
        if loss and int(loss[2]) in (unit, site):
            lost[int(loss[2])] = at
        if player != f"p{seat}":
            continue
        hit = HIT.match(rest)
        if hit and int(hit[1]) == unit and int(hit[3]) == 3 - seat and int(hit[4]) > 0:
            hits[int(hit[2])] += 1
            damage[int(hit[2])] += int(hit[4])
            if first_hit is None:
                first_hit = at - start
        cmd = COMMAND.match(rest)
        if cmd and int(cmd[4]) == unit:
            if first_order is None:
                first_order = cmd[1]
            orders[cmd[1]] += 1
            if cmd[1] == "attack" and int(cmd[3]) == site:
                orders["repeat"] += 1
    return dict(window_ms=end-start, attack_first=orders["attack"], repeat_first=orders["repeat"],
                move_first=orders["move"], stop_first=orders["stop"], first_order=first_order,
                first_hit_ms=first_hit, hits=sum(hits.values()), victims=len(hits), site_hits=hits[site],
                damage=sum(damage.values()), store_damage=sum(damage[x] for x in stores),
                attacker_death=lost.get(unit), target_death=lost.get(site))


def score(root, seeds, policy, offsets, observer="aimwatch", *, seat=None, verify=None):
    costs = confirm.battles.exchange.prices()
    directory = confirm.battles.exchange.TREE.parent
    ships = confirm.battles.classes(directory/"dbobjects.csv")
    objects = table(directory/"dbobjects.csv")
    families = table(directory/"dbfamily.csv")
    seen = {}
    aims, units, games = [], [], []
    for seed in seeds:
        for offset in offsets:
            control, watch, trial = [panel.audit.load(
                root, seed, arm, () if arm == "home" else ("lib/groups.lua",), offset, seen,
                keep_openings=True) for arm in ("home", observer, policy)]
            pair = [control, trial]
            for g in (control, watch, trial):
                if g.seconds != 9000 or (seat is not None and g.seat != seat):
                    raise ValueError(f"wrong seat or duration on {g.path}")
            panel.audit.check_replay(watch, control.path, observation="attack.immune")
            if verify:
                second = panel.audit.load(root, seed, verify, ("lib/groups.lua",), offset, seen,
                                          keep_openings=True)
                panel.audit.check_replay(second, trial.path, observation="attack.immune")
                seen_events = receipts(panel.audit.LOG.path_lines(second.path/"game.log"),
                                       trial.seat, objects, families)
                if next(seen_events, None) is not None:
                    raise ValueError(f"invalid target retained by {trial.path}")
            events = list(receipts(panel.audit.LOG.path_lines(watch.path/"game.log"),
                                   control.seat, objects, families))
            if policy == "letdog":
                events = [e for e in events if e["kind"] != "domestic_wolf"]
            where = dict(seed=seed, seat=control.seat, offset=offset)
            aims.extend(where | event for event in events)
            rows = list(panel.audit.score(pair, versus="home"))
            decision = rows[1]
            check = decisions.check(decision, events)
            if events and (control.roll_ms is None or events[0]["time"] < control.roll_ms):
                raise ValueError(f"unexpected aim before Copper on {watch.path}")
            if decision.get("order_ms") is None:
                panel.audit.check_replay(trial, control.path)
            # A unit seen before the first different order and tick is shared.
            # Later IDs can be unrelated even when the classes agree.
            limit = min([r["end_ms"] for r in rows] + [decision[k] for k in (
                "order_ms", "opponent_ms", "tick_ms") if decision.get(k) is not None])
            first = {}
            for event in events:
                if event["time"] <= limit:
                    first.setdefault(event["unit"], event)
            for g, row in zip(pair, rows, strict=True):
                lines = list(panel.audit.LOG.path_lines(g.path/"game.log"))
                for e in first.values():
                    end = min(e["time"] + 600000, *(r["end_ms"] for r in rows))
                    result = activity(lines, g.seat, e, end)
                    only = e["ammo"] == 19 and all(
                        not float(r["mDamage[19]"]) or name in STRUCTURES for name, r in families.items())
                    units.append(where | dict(policy=g.arm) | e | result |
                                 dict(structure_hits=result["hits"] if only else None))
                forces = confirm.military(lines, row, costs, ships)
                losses = confirm.structures.breakdown(lines, row, completed=True, both=True)
                games.append(row | {"control_" + key: value for key, value in check.items()} | forces | losses)
    return games, aims, units


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("policy")
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0])
    parser.add_argument("--seat", type=int, choices=(1, 2))
    parser.add_argument("--verify", help="second observer on the corrected script")
    args = parser.parse_args()
    rows, aims, traces = score(args.root, args.seeds, args.policy, args.offsets,
                               seat=args.seat, verify=args.verify)
    args.out.mkdir(parents=True, exist_ok=True)
    panel.write(args.out/"games.csv", rows)
    panel.write(args.out/"aims.csv", aims, default=["seed", "seat", "offset", "time", "unit", "site"])
    panel.write(args.out/"units.csv", traces, default=["seed", "seat", "offset", "policy", "unit"])
    print(len(rows)//2, "pairs,", sum(bool(r["control_receipts"]) for r in rows)//2, "active,",
          sum(r.get("order_ms") is not None for r in rows), "changed,", len(aims), "decisions,",
          sum(i["sent"] for i in aims), "offered,", len(traces)//2, "matched units")
