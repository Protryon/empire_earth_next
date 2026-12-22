"""Attribute damage to dispatched land raids during their observed lifetimes."""
import argparse
import csv
import json
import math
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import exchange
import scorecard


EVENT = re.compile(r"debugstring EE-AI (\d+) p([23]) (.*)")
HIT = re.compile(r"combat hit source=(\d+) victim=(\d+) owner=(\d+) x=(-?\d+) y=(-?\d+) hp=(\d+)")
DEATH = re.compile(r"(?:cp unit|next next)\.death unit=(\w+) x=(-?\d+) y=(-?\d+) .* killer=([23]):")
ROSTER = re.compile(r"trial\.roster id=(\d+) units=([\d,]+)")
SWAP = re.compile(r"trial\.swap old=(\d+) new=(\d+)")
SEND = re.compile(r"army\.raid sent=(\d+)")
CONTACT = re.compile(r"trial\.contact id=(\d+) front=(\d+) rear=(\d+) siege=(\d+) front2=(-?\d+) rear2=(-?\d+)")
FLEE = re.compile(r"group flee id=(\d+) ")
GONE = re.compile(r"group gone id=(\d+) ")
LAND_TOWER = re.compile(r"cp unit\.death unit=(?:arch|inf|cav)\d.* killer=[23]:b_guard_tower_\w+:t ")
WORKER = re.compile(r"next\.death unit=citizen .* tower=(-?\d+) ")
CIVILIAN = re.compile(r"\bnext\.death unit=(citizen|female_citizen|boat) .*?killer=(-?\d+):[^: ]+:([^ ]+) ")
BUILD = re.compile(r"next next\.cmd build n=\d+ a=\d+ b=(\d+) .* result=ok ")
INCOME = re.compile(r"cp income got=-?\d+/-?\d+/-?\d+/(-?\d+)/-?\d+ ")
COUNTER = re.compile(r"trial\.counter id=(\d+) tower=(\d+) ")
VOLLEY = re.compile(r"trial\.volley id=(\d+) tower=(\d+) n=(\d+) hp=(\d+) code=(\w+)")
RESPONSE = re.compile(r"army\.raid response id=(\d+) tower=")
TASK = re.compile(r"army\.task id=(\d+) .* at=(-?\d+,-?\d+) units=\d+( navy\b)?")
SAIL = re.compile(r"trial\.sail id=(\d+) phase=(\w+) goal=([01]) leg=([01])")
ARRIVE = re.compile(r"trial\.arrive id=(\d+) at=(-?\d+,-?\d+)")
POSITION = re.compile(r"group id=(\d+) task=(\w+) state=(\w+) units=\d+ str=\d+ "
                      r"x=(-?\d+) y=(-?\d+) tx=(-?\d+) ty=(-?\d+)")
STOP = re.compile(r"next next\.cmd stop n=(\d+) .* result=ok ")

FLAG_FIELDS = ("naval_flagged_tasks", "naval_flagged_reached")
HELM_FIELDS = ("naval_reached", "naval_replaced", "naval_gone", "naval_pending",
               "naval_arrival_ms", "naval_moves", "naval_wrong_rally", "naval_wrong_goal", "naval_wrong_leg",
               *FLAG_FIELDS)


def low_progress(samples, at, sample):
    """Flag two minutes on a single movement leg with under three tiles gained."""
    x, y, tx, ty = map(int, sample.groups()[3:])
    if sample[3] != "moving" or tx < 0:
        samples.clear()
        return False
    goal = sample[2], tx, ty
    if samples and (samples[-1][1] != goal or at - samples[-1][0] > 35000):
        samples.clear()
    samples.append((at, goal, math.hypot(x - tx, y - ty)))
    del samples[:-5]
    return (len(samples) == 5 and at - samples[0][0] >= 119000
            and samples[0][2] - samples[-1][2] < 3 and min(p[2] for p in samples) > 6)


def inspect(lines, seat, end):
    counts = dict.fromkeys((
        "raids", "requested", "dispatched", "ended", "ended_no_damage", "fled", "stopped_within_5s",
        "raid_damage", "attackers", "contacts", "mixed_contacts", "rear_closer", "siege_contacts",
        "blocked_contacts", "single_melee_contacts", "rear_only_contacts", "gold_tower_deaths",
        "rank_moves", "siege_moves", "flanks", "avoid_samples", "worksite_starts",
        "new_towers", "new_towers_hit", "new_tower_damage", "worksite_towers_hit",
        "worksite_damage", "worksite_land_kills",
        "worker_deaths", "boat_deaths", "enemy_worker_deaths", "enemy_boat_deaths",
        "naval_worker_kills", "naval_boat_kills",
        "land_tower_deaths", "enemy_land_tower_deaths", "citizen_deaths_far_from_tower",
        "matched_land_tower_deaths", "raid_tower_deaths", "released_tower_deaths",
        "raid_worker_kills", "released_worker_kills",
        "escapes", "complete_flee_windows", "flee_tower_deaths", "flee_worker_kills",
        "gold_income", "mine_warnings", "response_raids", "counter_raids", "counter_damage", "counter_cleared",
        "counter_first_orders", "counter_first_refused", "counter_attackers", "counter_hits",
        "raid_upgrades", "low_progress_raids", "released_within_5s",
        "stopped_at_home_5s", "stopped_retreating_5s",
        "naval_tasks", "low_progress_naval_tasks",
        *HELM_FIELDS,
    ), 0)
    group, roster, hits = None, set(), set()
    counter, strikers = None, set()
    building, new_towers, worksites, fired = None, set(), set(), set()
    active, contact, blocked, flee = False, False, False, None
    released, fleeing, last_hit = {}, {}, None
    positions, stalled, quick_release = [], False, None
    naval, awaiting = {}, {}
    for line in lines:
        previous, last_hit = last_hit, None
        pending, quick_release = quick_release, None
        event = EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        at, player, msg = int(event[1]), int(event[2]), event[3]
        if pending and player == seat and (stop := STOP.match(msg)):
            # A soldier can die between the last roster refresh and the
            # command. The engine logs only the IDs it could still order.
            if at == pending[0] and 0 < int(stop[1]) <= pending[1]:
                counts["stopped_within_5s"] += 1
                # Older traces do not report the task at disband. A raid
                # can already be back inside its home radius within 5 s.
                counts["stopped_at_home_5s"] += " task=defend " in pending[2]
                counts["stopped_retreating_5s"] += " task=retreat " in pending[2]
        if hit := HIT.match(msg):
            source, victim, owner, x, y, damage = map(int, hit.groups())
            last_hit = (at, owner, x, y, player), source, victim
            if player == seat and source in new_towers and damage > 0:
                counts["new_towers_hit"] += source not in fired
                counts["new_tower_damage"] += damage
                if source in worksites:
                    counts["worksite_towers_hit"] += source not in fired
                    counts["worksite_damage"] += damage
                fired.add(source)
            if player == seat and active and source in roster and damage > 0:
                counts["raid_damage"] += damage
                if victim == counter:
                    counts["counter_damage"] += damage
                    counts["counter_attackers"] += source not in strikers
                    counts["counter_hits"] += 1
                    strikers.add(source)
                counts["attackers"] += source not in hits
                hits.add(source)
            continue
        if LAND_TOWER.match(msg):
            counts["land_tower_deaths" if player == seat else "enemy_land_tower_deaths"] += 1
        # The campaign's citizen-loss total also includes fishing boats.
        # Distinguish naval kills on both types from a change in land raids.
        if civilian := CIVILIAN.search(msg):
            kind = "boat" if civilian[1] == "boat" else "worker"
            counts[("" if player == seat else "enemy_") + kind + "_deaths"] += 1
            if player != seat and int(civilian[2]) == seat and civilian[3] == "n":
                counts["naval_" + kind + "_kills"] += 1
        # Death events omit unit IDs. Only link adjacent events when time,
        # victim owner, tile and killer owner agree. Leave others unattributed.
        if previous and (death := DEATH.match(msg)):
            key, source, victim = previous
            if key == (at, player, *map(int, death.groups()[1:])):
                if player == seat and LAND_TOWER.match(msg):
                    counts["matched_land_tower_deaths"] += 1
                    counts["flee_tower_deaths"] += at <= fleeing.get(victim, -1)
                    if active and victim in roster:
                        counts["raid_tower_deaths"] += 1
                    elif at <= released.get(victim, -1):
                        counts["released_tower_deaths"] += 1
                elif player != seat and source in worksites and LAND_TOWER.match(msg):
                    counts["worksite_land_kills"] += 1
                elif player != seat and death[1] == "citizen" and key[-1] == seat:
                    counts["flee_worker_kills"] += at <= fleeing.get(source, -1)
                    if active and source in roster:
                        counts["raid_worker_kills"] += 1
                    elif at <= released.get(source, -1):
                        counts["released_worker_kills"] += 1
        if player != seat:
            continue
        if "army.task " in msg and (order := TASK.search(msg)):
            gid = int(order[1])
            counts["naval_replaced"] += awaiting.pop(gid, None) is not None
            naval.pop(gid, None)
            if order[3]:
                counts["naval_tasks"] += 1
                naval[gid] = []
                awaiting[gid] = at, order[2], False
        if "group gone " in msg and (lost := GONE.search(msg)):
            gid = int(lost[1])
            counts["naval_gone"] += awaiting.pop(gid, None) is not None
            naval.pop(gid, None)
        if arrival := ARRIVE.search(msg):
            # A fleet can be diverted, or get a second destination from
            # the land attack fallback. Only count the original point once.
            gid = int(arrival[1])
            if gid in awaiting and awaiting[gid][1] == arrival[2]:
                assigned, _, flagged = awaiting.pop(gid)
                counts["naval_reached"] += 1
                counts["naval_arrival_ms"] += at - assigned
                counts["naval_flagged_reached"] += flagged
        if sail := SAIL.search(msg):
            group_id, phase, goal_ok, leg_ok = sail.groups()
            gid = int(group_id)
            counts["naval_moves"] += 1
            if goal_ok == "0":
                rally = phase in ("wait", "gather")
                counts["naval_wrong_rally" if rally else "naval_wrong_goal"] += 1
                # A ship straddling two regions can flag every reissue
                # and still arrive. Count each affected assignment once.
                if phase == "task" and gid in awaiting and not awaiting[gid][2]:
                    assigned, target, _ = awaiting[gid]
                    awaiting[gid] = assigned, target, True
                    counts["naval_flagged_tasks"] += 1
            elif leg_ok == "0":
                counts["naval_wrong_leg"] += 1
        if "group id=" in msg and (sample := POSITION.search(msg)):
            gid = int(sample[1])
            if gid in naval and low_progress(naval[gid], at, sample):
                counts["low_progress_naval_tasks"] += 1
                del naval[gid]
            if active and not stalled and gid == group and sample[2] == "raid":
                stalled = low_progress(positions, at, sample)
                counts["low_progress_raids"] += stalled
        # Upgrades can replace a soldier while marching or just after
        # release. Track the same dispatch, attacker and exposure windows.
        if swap := SWAP.search(msg):
            old, new = map(int, swap.groups())
            counts["raid_upgrades"] += old in roster
            for ids in (roster, hits, strikers, new_towers, worksites, fired):
                if old in ids:
                    ids.remove(old)
                    ids.add(new)
            for windows in (released, fleeing):
                if old in windows:
                    windows[new] = windows.pop(old)
            if counter == old:
                counter = new
            continue
        if income := INCOME.match(msg):
            counts["gold_income"] += int(income[1])
        if "tower.mine " in msg:
            counts["mine_warnings"] += 1
        if response := RESPONSE.search(msg):
            if int(response[1]) != group:
                raise ValueError("worksite response outside raid roster")
            counts["response_raids"] += 1
        if strike := COUNTER.search(msg):
            if int(strike[1]) != group:
                raise ValueError("counterattack outside raid roster")
            counter = int(strike[2])
            counts["counter_raids"] += 1
        if volley := VOLLEY.search(msg):
            if not active or int(volley[1]) != group or int(volley[2]) != counter:
                raise ValueError("tower attack outside assigned raid")
            counts["counter_first_orders"] += 1
            counts["counter_first_refused"] += volley[5] != "ok"
        if active and counter and f"trial.cleared id={group} tower={counter} " in msg:
            counts["counter_cleared"] += 1
            counter = None
        if worker := WORKER.search(msg):
            distance = int(worker[1])
            counts["citizen_deaths_far_from_tower"] += distance < 0 or distance > 8
            if f"killer={5 - seat}:b_guard_tower_" in msg and " doing=gold " in msg:
                counts["gold_tower_deaths"] += 1
        # The build command's b field is the new building ID. Credit that
        # tower's own hits separately from changes in older towers' activity.
        if cmd := BUILD.match(msg):
            building = at, int(cmd[1])
        elif "trial.worksite " in msg:
            if not building or building[0] != at:
                raise ValueError("missing worksite build command")
            worksites.add(building[1])
            counts["worksite_starts"] += 1
        elif "build.start b_guard_tower_" in msg and building and building[0] == at:
            new_towers.add(building[1])
            counts["new_towers"] += 1
            building = None
        if "trial.escape " in msg or "army.raid escape " in msg:
            counts["escapes"] += 1
        if chunk := ROSTER.search(msg):
            if active:
                raise ValueError("new roster before previous raid ended")
            group = int(chunk[1])
            roster.update(map(int, chunk[2].split(",")))
        elif sent := SEND.search(msg):
            # army.raid prints the pool selection before groups.add drops dead
            # members. Use the actual surviving roster for damage attribution.
            if group is None or len(roster) > int(sent[1]):
                raise ValueError("missing or oversized raid roster")
            active, contact, blocked, flee = True, False, False, None
            positions, stalled = [], False
            counts["raids"] += 1
            counts["requested"] += int(sent[1])
            counts["dispatched"] += len(roster)
            for unit in roster:
                released.pop(unit, None)
                fleeing.pop(unit, None)
        elif active:
            if entry := CONTACT.search(msg):
                if int(entry[1]) == group and not contact:
                    front, rear, siege, f2, r2 = map(int, entry.groups()[1:])
                    # A sighting when the entire group is committed elsewhere
                    # gives no ordering information. Wait for available units.
                    if front + rear == 0:
                        counts["blocked_contacts"] += not blocked
                        blocked = True
                        continue
                    contact = True
                    counts["contacts"] += 1
                    counts["siege_contacts"] += siege > 0
                    counts["rear_only_contacts"] += front == 0
                    if front and rear:
                        counts["mixed_contacts"] += 1
                        counts["single_melee_contacts"] += front == 1
                        counts["rear_closer"] += r2 < f2
            elif "trial.ranks " in msg:
                counts["rank_moves"] += 1
                counts["siege_moves"] += " siege=0 " not in msg
            elif "trial.flank " in msg:
                counts["flanks"] += 1
            elif "trial.avoid " in msg:
                counts["avoid_samples"] += 1
            elif retreat := FLEE.search(msg):
                if int(retreat[1]) == group:
                    flee = at
                    counts["fled"] += 1
                    # The escape trial changes disband timing. Hold the window
                    # fixed to the original flee order, even after release.
                    if at + 30000 <= end:
                        counts["complete_flee_windows"] += 1
                        fleeing.update(dict.fromkeys(roster, at + 30000))
            elif "army.raid done " in msg or ((gone := GONE.search(msg)) and int(gone[1]) == group):
                counts["ended"] += 1
                counts["ended_no_damage"] += not hits
                if flee is not None and "why=fled" in msg:
                    if 0 <= at - flee <= 5000:
                        counts["released_within_5s"] += 1
                        if back := re.search(r" back=(\d+) ", msg):
                            quick_release = at, int(back[1]), msg
                    released.update(dict.fromkeys(roster, at + 30000))
                group, roster, hits, active = None, set(), set(), False
                counter, strikers = None, set()
    counts["naval_pending"] = len(awaiting)
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("trial", help="one candidate directory name in the bank")
    parser.add_argument("--tree", type=Path, default=exchange.TREE)
    parser.add_argument("--full", action="store_true", help="use full.py's checked Prehistoric runs")
    args = parser.parse_args()
    if not args.full:
        checked = {row["seed"]: row for row in json.loads((args.bank / "probe/checked.json").read_text())}
    folders = [args.bank / "verified", args.bank / args.trial]
    # Earlier runs and the post-Copper policy screen do not log each
    # intermediate fleet move. A missing observer cannot mean zero arrivals.
    observer = folders[0] / "scripts/classic_lua/trial_groups.lua"
    helm = args.full and observer.is_file() and b"trial.sail " in observer.read_bytes()
    costs = exchange.prices(args.tree)
    writer = None
    for seed, seat, games, end in exchange.matched(folders):
        if args.full:
            if games[0]["start_ms"] != 0:
                raise ValueError(f"expected uninterrupted controls for {seed}")
        elif (checked[seed]["sha256"] != games[0]["sha256"]
              or checked[seed]["ticks"] != games[0]["verified_ticks"] or games[0]["uninterrupted_drift"]):
            raise ValueError(f"missing checked probe for {seed}")
        for i, folder in enumerate(folders):
            name = f"{seed}-p{seat}" if i else str(seed)
            row = scorecard.position(folder, name, games[i], seat, end, costs)
            if i == 0:
                baseline = row["net_advantage"]
            row["change_vs_control"] = row["net_advantage"] - baseline
            run = (folder if i or args.full else args.bank / "probe") / name
            with (run / "trace").open(errors="replace") as stream:
                row.update(inspect(stream, seat, end))
            if not helm:
                for key in HELM_FIELDS:
                    del row[key]
            if writer is None:
                writer = csv.DictWriter(sys.stdout, row.keys(), lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)


if __name__ == "__main__":
    main()
