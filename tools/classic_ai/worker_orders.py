"""Audit citizen orders in one seat of a Classic game log.

The repair counts use normal game logs. The optional orders and roads
patches under pilots/territory add worker identities and route estimates.
Only single-worker receipts identify individuals in an unpatched log.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log

EVENT = re.compile(r"EE-AI (\d+) p(\d+) (\S+) (\S+) (.*)")
MINERALS = {"4": "stone", "5": "gold", "6": "iron"}
LOADS = {"3": "wood", **MINERALS}


def last_before(history, ms):
    return next((item for item in reversed(history) if item[0] < ms), None)


def order_summary(lines, player, *, capacity_patch=False):
    hits = defaultdict(dict)
    struck, individuals, jobs, witnesses = (defaultdict(list) for _ in range(4))
    deaths, repairs, dispatches = [], [], []
    arrivals = Counter()
    active = {}
    wood, withdrawals = [], []
    batch = []
    traced = deposits = False

    def job(t, worker, kind):
        jobs[worker].append((t, kind))
        if worker in active:
            active.pop(worker).update(end=t, reason=kind)

    for line in lines:
        event = EVENT.match(line)
        if not event:
            continue
        t, seat = int(event[1]), int(event[2])
        manager, verb, body = event.group(3, 4, 5)
        if (manager, verb) == ("combat", "hit") and seat != player:
            hit = game_log.kv(body)
            if hit.get("owner") == str(player):
                victim = int(hit["victim"])
                struck[victim].append(t)
                hits[t, seat, hit["x"], hit["y"]][victim] = int(hit["source"])
            continue
        if seat != player:
            continue
        if match := game_log.CITIZEN_DEATH.match(line):
            killer = int(match[3])
            if killer and killer != player:
                death = game_log.kv(body)
                age = int(death.get("hit", -1))
                deaths.append((t, killer, death.get("x"), death.get("y"), age, death.get("now")))
        elif (manager, verb) == ("next", "next.cmd"):
            receipt = game_log.kv(body)
            action = body.partition(" ")[0]
            if receipt.get("result") != "ok":
                if batch and action in ("attack", "move"):
                    batch.clear()
                continue
            if batch and action in ("move", "attack"):
                # The patch prints up to ten members per line immediately
                # before issuing the order. Never attribute a partial list.
                expected = "flee" if action == "move" else "fight"
                if (len(batch) != int(receipt["n"]) or batch[0][2] != int(receipt["first"])
                        or any((ms, kind) != (t, expected) for ms, kind, _ in batch)):
                    raise ValueError(f"group members disagree with receipt at {t}")
                for _, kind, worker in batch:
                    job(t, worker, kind)
                batch.clear()
            if receipt.get("n") == "1" and action in ("repair", "build", "stop", "move", "attack", "gather"):
                worker, target = int(receipt["first"]), int(receipt["a"])
                individuals[worker].append((t, action, target))
                if action == "repair" and struck[target] and 0 <= t - struck[target][-1] < 30000:
                    repairs.append((t, worker, target))
        elif verb == "next.print" and body.startswith("J.") and not body.startswith("J.maintain "):
            traced = True
            kind, _, args = body.partition(" ")
            fields = game_log.kv(args)
            if kind == "J.run":
                # The militia marks the area around the victim even if
                # the move to the refuge fails. Other sources of danger
                # (and zones active at the checkpoint) aren't in J.run.
                withdrawals = [w for w in withdrawals if t - w[0] <= 30000]
                withdrawals.append((t, int(fields["x"]), int(fields["y"])))
            elif kind in ("J.flee", "J.fight"):
                batch.extend((t, kind[2:], int(w)) for w in fields["ids"].split(","))
            elif kind == "J.walk":
                arrivals[t, fields["target"]] += 1
            elif kind == "J.gather":
                worker, resource = int(fields["id"]), fields["res"]
                job(t, worker, resource)
                if resource in MINERALS.values():
                    count = int(fields["seen"])
                    if not capacity_patch:
                        count += arrivals[t, fields["target"]]
                    trip = dict(start=t, target=fields["target"], resource=resource, reserved=count + 1,
                                credited=0, reason="cutoff")
                    active[worker] = trip
                    dispatches.append(trip)
                elif resource == "wood":
                    x, y = int(fields["x"]), int(fields["y"])
                    recent = any(0 <= t - ms <= 30000 and (x - a) ** 2 + (y - b) ** 2 <= 100
                                 for ms, a, b in withdrawals)
                    trip = dict(start=t, resource=resource, recent=recent, credited=0, reason="cutoff")
                    active[worker] = trip
                    wood.append(trip)
            elif kind == "J.cover":
                trip = active[int(fields["id"])]
                if trip["start"] != t or trip["target"] != fields["target"]:
                    raise ValueError(f"route and assignment disagree at {t}")
                for key in ("guard", "home", "trip"):
                    trip[key] = tuple(map(int, fields[key].split(",")))
            elif kind == "J.death":
                worker = int(fields["id"])
                witnesses[worker].append((t, int(fields["killer"])))
                job(t, worker, "death")
            elif kind in ("J.stop", "J.build", "J.repair", "J.move"):
                # These diagnostic records are attempts. Gather is logged
                # after acceptance, group orders are checked above.
                job(t, int(fields["id"]), kind[2:])
        elif verb == "deposit":
            deposits = True
            load = game_log.kv(body)
            trip = active.get(int(load["unit"]))
            if trip and trip["resource"] == LOADS.get(load["res"]):
                trip["credited"] += int(load["amount"])

    if batch:
        raise ValueError("incomplete group order at end of log")

    hot = set(repairs)
    lost = Counter()
    last_jobs = Counter()
    for t, killer, x, y, age, now in deaths:
        possible = hits[t, killer, x, y]
        # A worker can share the tile and game tick of another death.
        # Require the same attacker/victim pair in the script event when
        # that information exists. The AI receives it a few ticks later.
        if witnesses:
            possible = [w for w, source in possible.items() if any(
                0 <= ms - t <= 250 and source == k for ms, k in witnesses[w])]
        if len(possible) != 1 or age < 0:
            continue
        worker = next(iter(possible))
        contact = t - age
        lost["matched"] += 1
        previous = last_before(individuals[worker], contact)
        if previous and previous[1] == "repair" and (previous[0], worker, previous[2]) in hot:
            lost["after_repair"] += 1
            if contact - previous[0] <= 60000:
                lost["within_minute"] += 1
        if traced:
            before = last_before(jobs[worker], contact)
            last_jobs[before[1] if before else "unknown"] += 1
            final = last_before(jobs[worker], t)
            if final and final[1] == "flee" and now == "move":
                lost["moving_after_flee"] += 1

    result = dict(player=player, combat_deaths=len(deaths), linked=lost["matched"],
                  repairs_under_fire=len(repairs), workers_sent=len({r[1] for r in repairs}),
                  repairs_by_target=dict(Counter(r[2] for r in repairs).most_common()),
                  died_after_repair_order=lost["after_repair"], contact_within_minute=lost["within_minute"])
    if traced:
        result.update(before_contact=dict(last_jobs), moving_after_flee=lost["moving_after_flee"],
                      mining=mine_totals(dispatches, deposits))
        if wood:
            result.update(wood=work_totals(wood, deposits),
                          wood_near_withdrawal=work_totals([a for a in wood if a["recent"]], deposits))
        covered = [a for a in dispatches if "trip" in a]
        if covered:
            result["enemy_near_route"] = mine_totals([a for a in covered if a["trip"][1] > 0], deposits)
            result["unobserved_route"] = sum(a["trip"][1] < 0 for a in covered)
    return result


def work_totals(trips, deposits):
    return dict(orders=len(trips),
                fled=sum(a["reason"] == "flee" for a in trips),
                fled_within_3s=sum(a["reason"] == "flee" and a["end"] - a["start"] <= 3000 for a in trips),
                without_delivery=sum(not a["credited"] for a in trips) if deposits else None,
                credited=sum(a["credited"] for a in trips) if deposits else None)


def mine_totals(trips, deposits):
    return dict(**work_totals(trips, deposits), above_six=sum(a["reserved"] > 6 for a in trips),
                most_reserved=max((a["reserved"] for a in trips), default=0))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--capacity-patch", action="store_true", help="the pilot already counted arrivals in J.gather")
    args = parser.parse_args()
    report = order_summary(game_log.path_lines(args.log), args.player, capacity_patch=args.capacity_patch)
    print(json.dumps(report, indent=2))
