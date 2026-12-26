"""Break down both sides of the military exchange after a verified decision."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_draws as assault
import copper_battle_losses as costs


def tower_charges(lines, seat, start, stop, prices):
    """Each casualty gets at most one departure, the last one before it died."""
    dispatches = {}
    for (time, group), team in assault.batteries.teams(lines, seat).items():
        if start <= time <= stop:
            dispatches.setdefault(time, []).append(team)
    waiting = sorted(dispatches, reverse=True)
    out, active = Counter(), {}
    for line in lines:
        if ".death unit=" not in line:
            continue
        event = costs.panel.audit.bank.TRACE.match(line)
        if not event or int(event[2]) != seat or not start <= int(event[1]) <= stop:
            continue
        when = int(event[1])
        while waiting and waiting[-1] <= when:
            now = waiting.pop()
            for team in dispatches[now]:
                label = "guns" if set(team.values()) & assault.march.GUNS else "alone"
                for uid in team:
                    if active.get(uid, (0,))[0] == now:
                        raise ValueError("one unit in two simultaneous marches")
                    active[uid] = (now, label)
        killed = costs.exchange.DEATH.match(event[3])
        if not killed:
            continue
        fields = assault.log.kv(event[3])
        if not (fields["killer"].startswith(f"{3-seat}:") and fields["killer"].endswith(":t")):
            continue
        loss = Counter()
        costs.exchange.charge(loss, killed[1], prices)
        if loss["military"]:
            at, team = active.get(fields["id"], (0, "other"))
            if when - at >= 300_000:
                team = "other"
            out[team] += loss["military"]
    return out


def released(lines, seat, start, end, prices):
    """For tower deaths outside active parties, was the victim just sent back to the pool?"""
    groups, last = {}, {}
    dead = Counter()
    for line in lines:
        if not any(k in line for k in (".death unit=", "army.roster ", "party.sent ", "party.swap ",
                                       "push.sent ", "push.swap ", "army.raid done ", "army.push done ", "group gone ")):
            continue
        e = costs.panel.audit.bank.TRACE.match(line)
        if not e or int(e[2]) != seat or int(e[1]) > end:
            continue
        when, body = int(e[1]), e[3]
        if body.startswith("next next.print "):
            previous = {k:groups[k][1] for k in ("raid", "push") if k in groups}
            costs.roster(groups, body)
            for role, members in previous.items():
                if role not in groups:
                    for uid in members:
                        last[uid] = (when, role)
            continue
        killed = costs.exchange.DEATH.match(body)
        if not killed or when < start:
            continue
        d = assault.log.kv(body)
        if not (d["killer"].startswith(f"{3-seat}:") and d["killer"].endswith(":t")):
            continue
        bill = Counter()
        costs.exchange.charge(bill, killed[1], prices)
        if not bill["military"]:
            continue
        uid = d["id"]
        amount = bill["military"]
        active = [role for role in ("raid", "push") if role in groups and uid in groups[role][1]]
        if active:
            dead[active[0]] += amount
            continue
        if uid in groups.get("departed", ()):
            dead["march"] += amount
            continue
        if uid in last and when - last[uid][0] <= 300000:
            dead["after_"+last[uid][1]] += amount
            if when-last[uid][0] <= 60000:
                dead["first_minute"] += amount
        else:
            dead["untraced"] += amount
    return dead


def describe(lines, seat, start, stop, prices, ships, exchange):
    data = list(costs.observe(lines, seat, stop, prices, ships))
    total = sum(c["military"] * (-1 if own else 1) for _, own, c in data)
    if total != exchange:
        raise ValueError("full game exchange does not match the paired score")
    for label, t in (("five", start+300_000), ("fifteen", start+900_000), ("end", stop)):
        if t > stop:
            continue
        totals = {True:Counter(), False:Counter()}
        for when, own, row in data:
            if start <= when <= t:
                totals[own].update(row)
        by_team = tower_charges(lines, seat, start, t, prices)
        if sum(by_team.values()) != totals[True]["tower"]:
            raise ValueError("unattributed tower death")
        released_cost = released(lines, seat, start, t, prices)
        if (sum(released_cost.values()) - released_cost["first_minute"] != totals[True]["tower"]
                or any(released_cost[k] != totals[True][k+"_tower"] for k in ("raid", "push"))
                or released_cost["march"] != totals[True]["departed_tower"]):
            raise ValueError("released workers or soldiers do not reconcile with active parties")
        yield dict(window=label, stop_ms=t, exchange=totals[False]["military"]-totals[True]["military"],
                   tower_with_siege=by_team["guns"], tower_without_siege=by_team["alone"],
                   tower_other=by_team["other"],
                   **{k:released_cost[k] for k in ("after_raid","after_push","first_minute","untraced")},
                   **{prefix+k:totals[own][k] for own,prefix in ((True,""),(False,"enemy_"))
                      for k in costs.COSTS})


def report(roots, rows):
    prices = costs.exchange.prices()
    ships = costs.classes(costs.exchange.TREE.with_name("dbobjects.csv"))
    for (seed, seat, ms, n), pair in assault.pairs(rows):
        tail = f"At{ms}R{n}" if n else ""
        for source in pair:
            arm = source["policy"]
            path = roots[seat-1] / f"rng{arm}{tail}00" / str(seed)
            lines = list(assault.log.path_lines(path/"game.log"))
            for r in describe(lines, seat, ms, int(source["sample_ms"]), prices, ships, int(source["military_exchange"])):
                yield dict(seed=seed, seat=seat, policy=arm, count=n, start_ms=ms, **r)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("draws", type=Path, help="matched decision_rolls.py score")
    parser.add_argument("roots", type=Path, nargs=2)
    args = parser.parse_args()
    with args.draws.open() as f:
        results = list(report(args.roots, list(csv.DictReader(f))))
    writer = csv.DictWriter(sys.stdout, results[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
