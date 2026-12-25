"""Audit each direct anti-siege order and follow the named responders to the target."""
import argparse
from collections import defaultdict
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2)]
import center_exits
import counter_orders
import copper_panel
import worker_orders

log = worker_orders.game_log
MARKS = ("order", "candidate", "enemy")


def orders(lines, seat):
    command = order = None
    ranks, enemies = {}, {}
    for raw in lines:
        event = worker_orders.EVENT.match(raw)
        if not event or int(event[2]) != seat:
            continue
        t, verb, body = int(event[1]), event[4], event[5].partition(" |")[0]
        if verb == "next.cmd":
            if order:
                raise ValueError("another order before response")
            command = t, body.split(" ", 1)[0], log.kv(body)
        if verb != "next.print":
            continue
        if body.startswith("classic_lua dispatch."):
            if not command or command[:2] != (t, "attack"):
                raise ValueError("missing attack receipt")
            kind = body.split()[1].partition(".")[2]
            d = log.kv(body)
            if d["target"] != command[2]["a"]:
                raise ValueError("wrong target")
            if kind == "order":
                if order:
                    raise ValueError("duplicate order")
                order = d
            elif kind in ("candidate", "enemy") and order:
                group = ranks if kind == "candidate" else enemies
                rank = int(d["rank"])
                if rank < 1 or rank in group or any(row["unit"] == d["unit"] for row in group.values()):
                    raise ValueError("duplicate or invalid rank or unit")
                group[rank] = d
            else:
                raise ValueError("unexpected list")
        elif body.startswith(counter_orders.TAG):
            decision = counter_orders.check(t, log.kv(body), command)
            if not order or sorted(ranks) != list(range(1, decision["eligible"]+1)):
                raise ValueError("incomplete list")
            roster = list(map(int, order["roster"].split(",")))
            if len(roster) > 1:
                cmd = command[2]
                worker_orders.selection([(t, "attack", cmd["ids"], roster)], t, "attack", cmd)
            elif roster != [decision["first"]] or decision["accepted"] != 1:
                raise ValueError("wrong single response")
            target = int(order["target"])
            selected = [ranks[i+1] for i in range(decision["selected"])]
            new = [int(r["unit"]) for r in selected if r["task"] != "attack" or int(r["aim"]) != target]
            if new != roster:
                raise ValueError("sort order or continuing assignment disagrees")
            yield decision, order, ranks, enemies, roster
            command = order = None
            ranks, enemies = {}, {}
    if order:
        raise ValueError("missing summary")


def history(lines, seat):
    deaths, strikes, fire = {}, defaultdict(list), defaultdict(list)
    for line in lines:
        ev = worker_orders.EVENT.match(line)
        if not ev:
            continue
        t, who, group, kind = int(ev[1]), int(ev[2]), ev[3], ev[4]
        if kind == "unit.death":
            d = log.kv(ev[5])
            deaths[int(d["id"])] = (t, d.get("killer", "-"))
        elif group == "combat" and kind == "hit":
            d = log.kv(ev[5])
            src, victim, owner = (int(d[k]) for k in ("source", "victim", "owner"))
            if who == seat and owner != seat and owner > 0:
                strikes[src, victim].append((t, int(d["hp"])))
            elif owner == seat and who != seat and who > 0:
                fire[src].append((t, int(d["hp"])))
    return deaths, strikes, fire


def panels(lines, seat):
    deaths, strikes, fire = history(lines, seat)
    first, sent = {}, defaultdict(list)
    roster, members = [], []
    for event, order, candidates, visible, ids in orders(lines, seat):
        ms, target = event["ms"], event["target"]
        first.setdefault(target, ms)
        x, y = map(int, order["at"].split(","))
        def close(d):
            a, b = map(int, d["at"].split(","))
            return int(d["unit"]) != target and (x-a)**2 + (y-b)**2 <= 8**2

        nearby = [e for e in visible.values() if close(e)]
        roster.append(event | dict(hp=order["hp"], x=x, y=y, ranged_only=order["ranged"],
                                   nearby_troops=order["troops"], new=order["roster"],
                                   eligible_ids=",".join(candidates[i]["unit"] for i in sorted(candidates)),
                                   other_visible_armed=len(nearby),
                                   nearby_types="/".join(sorted(e["name"] for e in nearby)) or "-"))
        for i in ids:
            actor = next(d for d in candidates.values() if int(d["unit"]) == i)
            sent[target, i].append((ms, actor))
    for (target, unit), calls in sent.items():
        start, actor = calls[0]
        died, killer = deaths.get(unit, (None, None))
        end = deaths.get(target, (None,))[0]
        if died is not None and died < calls[-1][0] or end is not None and end < calls[-1][0]:
            raise ValueError("attack after death")
        hits = [h for h in strikes[unit, target] if h[0] >= start]
        fired = [h for h in fire[target] if h[0] >= first[target]]
        members.append(dict(target=target, unit=unit, name=actor["name"], first_ms=start, orders=len(calls),
                            at=actor["at"], action=actor["task"], previous=actor["aim"], hp=actor["hp"],
                            first_hit=hits[0][0] if hits else None, landed=len(hits), hp_taken=sum(n for _, n in hits),
                            death_ms=died, killer=killer, target_dead_ms=end, target_hits_after_first_order=len(fired)))
    return roster, members


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("observer", type=Path)
    parser.add_argument("seat", type=int, choices=(1, 2))
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    center_exits.verify(args.original, args.observer, args.seat, MARKS, group="dispatch")
    orders_seen, members = panels(list(log.path_lines(args.observer / "game.log")), args.seat)
    if not members:
        parser.error("no direct responses")
    copper_panel.write(args.output, orders_seen)
    copper_panel.write(args.output.with_suffix(".members.csv"), members)
    print(len(orders_seen), "orders,", len(members), "soldier and target pairs")


if __name__ == "__main__":
    main()
