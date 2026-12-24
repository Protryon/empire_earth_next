"""Trace actual mine diversions through a raid, on the paired clock and after it."""
import argparse
from collections import defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_miner_return as recovery
import copper_panel as panel
import raid_parties as parties

LOG = panel.audit.LOG
EVENT = parties.worker_orders.EVENT
TOTALS = ("sent", "citizens", "gold", "iron", "metal_at_work_or_recent", "killed",
          "lost", "killed_value", "lost_value", "buildings", "hits")


def point(pair):
    x, y = map(int, pair.split(","))
    return x, y


def diversions(lines, seat):
    """Require the group's own next-destination receipt in the same batch."""
    active = None
    for line in lines:
        if "party.mine " not in line and "group next " not in line:
            continue
        m = EVENT.match(line)
        if not m or int(m[2]) != seat or m[4] != "next.print":
            continue
        ms = int(m[1])
        d = LOG.kv(m[5])
        if "party.mine " in line:
            if active or d["from"] == d["to"]:
                raise ValueError("overlapping or unchanged diversion")
            x, y = point(d["to"])
            active = dict(at_ms=ms, group=d["id"], count=int(d.get("busy", d.get("crew"))),
                          old=d["from"], x=x, y=y, age_ms=int(d.get("age", 0)))
        elif active:
            if (ms, d["id"], d["task"], *point(d["to"])) != (
                    active["at_ms"], active["group"], "raid", active["x"], active["y"]):
                raise ValueError("wrong group destination")
            yield active
            active = None
    if active:
        raise ValueError("missing group destination")


def contacts(lines, seat, goal, stop):
    """Hit coordinates belong to the victim. Incoming damage locates the raider itself."""
    start = goal["at_ms"]
    roster = set()
    incoming, outgoing = [], []
    end = min(stop, start+600_000)
    same_group = False
    first_goal = None
    for line in lines:
        if "party." not in line and "group " not in line and "combat hit " not in line and "army.raid done " not in line:
            continue
        m = EVENT.match(line)
        if not m:
            continue
        ms, actor, verb = int(m[1]), int(m[2]), m[4]
        if ms > end:
            break
        if verb == "next.print" and actor == seat:
            d = LOG.kv(m[5])
            if "army.raid done " in line and same_group:
                end = ms
                break
            if d.get("id") != goal["group"]:
                continue
            if "party.sent " in line:
                roster.update(d["members"].split(","))
                same_group = True
            elif "party.swap " in line and d["old"] in roster:
                roster.remove(d["old"])
                roster.add(d["new"])
            elif "group gone " in line and same_group:
                end = ms
                break
            elif "group next " in line and ms >= start:
                x, y = point(d["to"])
                if (x-goal["x"])**2+(y-goal["y"])**2 <= 9 and first_goal is None:
                    first_goal = ms-start
        if ms < start or verb != "hit":
            continue
        d = LOG.kv(m[5])
        distance = (int(d["x"])-goal["x"])**2 + (int(d["y"])-goal["y"])**2
        if actor == seat and d["source"] in roster and int(d["owner"]) == 3-seat:
            outgoing.append(distance)
        if actor == 3-seat and d["victim"] in roster and int(d["owner"]) == seat:
            incoming.append(distance)
    return dict(roster=int(same_group), target_wait_ms=first_goal, tracking_ms=end-start,
                closest_taken2=min(incoming, default=None), closest_dealt2=min(outgoing, default=None),
                hits_taken_near=sum(d <= 9 for d in incoming), hits_dealt_near=sum(d <= 9 for d in outgoing))


def payments(goal, stop, sites, loads):
    patches = [k for k, (_, x, y) in sites.items() if (x, y) == (goal["x"], goal["y"])]
    if len(patches) > 1:
        raise ValueError("ambiguous mine")
    patch = patches[0] if patches else None
    t = goal["at_ms"]
    def amount(i):
        return sum(r.amount for r in loads if r.patch == patch and t+i*300_000 < r.time <= t+(i+1)*300_000)
    return dict(patch=patch, kind=sites[patch][0] if patch else None,
                paid_before=amount(-1) if patch else None, follow_ms=min(stop-t, 600_000),
                paid_five=amount(0) if patch and stop-t >= 300_000 else None,
                paid_ten=amount(1) if patch and stop-t >= 600_000 else None)


def analyze(root, games, policy):
    games = list(games)
    catalog = recovery.map_sites(root, games)
    panels = defaultdict(dict)
    for row in games:
        key = (row["seed"], row["offset"], row["seat"], row["sample_ms"])
        pair = panels[key]
        if row["policy"] in pair:
            raise ValueError("duplicate game")
        pair[row["policy"]] = row
    for (seed, _, seat, end), pair in panels.items():
        if set(pair) != {"home", policy}:
            raise ValueError("missing matched game")
        seat, end = int(seat), int(end)
        logs = {k: list(LOG.path_lines(recovery.folder(root, g)/"game.log")) for k, g in pair.items()}
        goals = list(diversions(logs[policy], seat))
        if list(diversions(logs["home"], seat)):
            raise ValueError("unexpected diversion in control")
        when = int(pair[policy]["order_ms"] or 0)
        if when and (not goals or goals[0]["at_ms"] > when):
            raise ValueError(f"unexplained divergence on {key}")
        for k, g in pair.items():
            identity = {name: g[name] for name in recovery.KEYS}
            deaths = []
            raids = list(parties.measure(logs[k], seat, end, miner_deaths=deaths))
            sites = catalog[seed]
            _, commands, loads = recovery.ledger(logs[k], 3-seat, end, sites)
            for kind in recovery.METAL.values():
                if sum(r.amount for r in loads if r.kind == kind) != int(g["enemy_deposited_"+kind]):
                    raise ValueError(f"wrong metal payments in {g}")
            linked = list(recovery.link(deaths, int(g["roll_ms"] or 0), 3-seat, sites, commands, loads))
            summary = identity | dict(parties=len(raids), redirected=len(goals) if k == policy else 0,
                                      in_time=sum(d["at_ms"] <= end for d in goals) if k == policy else 0,
                                      linked=sum(v["patch"] is not None for v in linked),
                                      near=sum(v["patch"] is not None and v["distance2"] <= 9 for v in linked))
            summary.update({name: sum(r[name] for r in raids) for name in TOTALS})
            if summary["metal_at_work_or_recent"] != len(linked):
                raise ValueError("lost a victim")
            # The first diverted destination is fixed before the orders diverge.
            focus = []
            if goals and goals[0]["at_ms"] <= end:
                goal = goals[0]
                focus.append(identity | goal | contacts(logs[k], seat, goal, end) | payments(goal, end, sites, loads))
            yield summary, focus


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("policy")
    args = p.parse_args()
    samples, changes = [], []
    for s, rows in analyze(args.root, panel.stats.read([args.out/"games.csv"]), args.policy):
        samples.append(s)
        changes.extend(rows)
    panel.write(args.out/"raids.csv", samples)
    panel.write(args.out/"goals.csv", changes, recovery.KEYS)
