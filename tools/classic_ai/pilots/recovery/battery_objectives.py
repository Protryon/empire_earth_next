"""Compare a matched siege column with two destinations, with and without a raid transfer."""
import argparse
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (0, 2, 3)]
import battery_transfers as transfers
from retreat_audit import fingerprint

march = transfers.march
rolls = transfers.decision_rolls
PAIRS = (("home", "townGoal"), ("helpBattery", "helpTown"))


def latest_roster(lines, seat, group, departure, time):
    """A group can drop a member before its upgraded ID appears in the death log."""
    header = f" p{seat} next next.print group id={group} "
    roster = f" p{seat} next next.print group.roster id={group} "
    stamp, count, units = None, 0, []
    for line in lines:
        if header not in line and roster not in line:
            continue
        ms = int(line.split()[1])
        if not departure <= ms < time:
            continue
        data = march.cf.play.KV(line.partition(" |")[0])
        if header in line:
            if data["task"] == "attack":
                stamp, count, units = ms, int(data["units"]), []
        elif ms == stamp:
            units.extend(data["units"].split(","))
    if stamp is None:
        return None
    if len(units) != count or len(set(units)) != count:
        raise ValueError("incomplete or duplicate attack roster")
    return units


def active_members(lines, seat, group, departure, team, time):
    """Keep the latest roster in formation order, following upgrades and deaths."""
    if iter(lines) is lines:
        lines = list(lines)
    # Upgrades replace a unit's ID in place. Overwrite that slot without
    # sorting the formation or appending upgraded troops to its tail.
    prior = (line for line in lines if "army.swap " in line and int(line.split()[1]) <= time)
    classes, original = march.members_after_upgrades(prior, seat, group, departure, team)
    slots = {original[uid]: (uid, name) for uid, name in classes.items()}
    roster = latest_roster(lines, seat, group, departure, time)
    if roster is not None:
        # Preserve original slots across upgrades on either side of the snapshot.
        live = [original.get(uid) for uid in roster]
        active = set(live)
        slots = {uid: pair for uid, pair in slots.items() if uid in active}
        if list(slots) != live:
            raise ValueError("unrecognized or reordered members in attack roster")
    for ms, player, verb, _, data in march.escort.events(lines, time):
        if ms >= departure and player == seat and verb in ("unit.death", "next.death"):
            slots.pop(original.get(data["id"]), None)
    return dict(slots.values())


def survivors(lines, seat, group, departure, team, time):
    """Allow a new destination in the field only for an independently verified roster."""
    if iter(lines) is lines:
        lines = list(lines)
    members = active_members(lines, seat, group, departure, team, time)
    # The command includes the size, first unit and the checksum of
    # the complete ordered selection. Do not infer who survived from
    # the reported group size alone.
    prefix = f"EE-AI {time} p{seat} next next.cmd move "
    moves = [march.cf.play.KV(s.partition(" |")[0]) for s in lines if s.startswith(prefix)]
    candidates = [m for m in moves if members and m["first"] == next(iter(members))]
    if len(candidates) != 1:
        raise ValueError("need exactly one receipt for the surviving column")
    order = candidates[0]
    # An attack can be down to one soldier. The first ID was checked above.
    if (order["result"] != "ok" or int(order["n"]) != len(members)
            or fingerprint(map(int, members)) != order["ids"]):
        raise ValueError(f"selection disagrees with command receipt at {time}")
    return members


def column(lines, seat, time, *, retask=False):
    orders = [d for t, body, d in march.decisions(lines, seat, prefixes=("army.task ",))
              if t == time and " territory " in body and d["mission"] == "2"]
    if len(orders) != 1:
        raise ValueError("expected one territorial attack at the changed order")
    group = int(orders[0]["id"])
    teams = transfers.copper_batteries.teams(lines, seat)
    team = teams.get((time, group))
    goal = tuple(map(int, orders[0]["at"].split(",")))
    positions = {d["at"] for t, _, d in march.decisions(lines, seat, prefixes=("army.roster ",))
                 if t == time and int(d["id"]) == group}
    if retask:
        earlier = [(t, ids) for (t, gid), ids in teams.items() if gid == group and t < time]
        if len(earlier) != 1 or team or positions:
            raise ValueError("expected a single previous departure")
        team = survivors(lines, seat, group, *earlier[0], time)
    elif positions != {orders[0]["at"]}:
        raise ValueError("position differs from departure order")
    if not team or len(team) != int(orders[0]["units"]) or len(goal) != 2 or min(goal) < 0:
        raise ValueError("incomplete departure")
    return group, team, goal


def matched(logs, seat, at, *, retask=False):
    a, b = [column(lines, seat, at, retask=retask) for lines in logs]
    if (a[0] != b[0] or list(a[1].items()) != list(b[1].items()) or a[2] == b[2]):
        raise ValueError("expected only a change of destination")
    return a[0], a[1], (a[2], b[2])


def cohort(logs, seat, at):
    """Keep the men left with the independent raid in both ordinary cases."""
    usual, redirected = [
        transfers.transfer(older, newer, seat, at, "helpBattery")
        for older, newer in zip(logs[:2], logs[2:], strict=True)
    ]
    if usual != redirected:
        raise ValueError("a different party or handoff would change the comparison")
    return usual


def last_observation(choices, seat):
    # The outer keys count half-minute samples. Use the timestamps
    # recorded inside them, including the last short game.
    return min(max(point["ms"] for point in run.game[2][seat].values()) for _, run, _ in choices)


def whole_party(root, seed, seat, at, counts, periods=(900, 1800)):
    """Measure all four possible orders from the same instant and roster."""
    prices = march.escort.exchange.prices()
    schedules = [rolls.load_pairs(root, seed, seat, at, {"policy": left}, {"policy": right},
                                  counts, decision="rally") for left, right in PAIRS]
    for n in counts:
        choices = [entry for schedule in schedules for entry in schedule[n]]
        if len({tuple(draws) for _, _, draws in choices}) != 1:
            raise ValueError("different intervention draws")
        logs = [(run.path/"game.log").read_text().splitlines() for _, run, _ in choices]
        detail, team = cohort(logs, seat, at)
        until = last_observation(choices, seat)
        for sec in periods:
            stop = at + 1000*sec
            if stop > until:
                continue
            for (name, _, _), lines in zip(choices, logs, strict=True):
                walls = transfers.wall_targets(lines, seat, at, stop)
                combat = march.fight(lines, seat, team, at, stop, prices, follow=True, walls=walls, structures=True)
                yield dict(seed=seed, seat=seat, intervention_ms=at, count=n, policy=name, units=len(team),
                           handoff_size=detail["joined"], seconds=sec, **combat)


def measure(root, seed, seat, at, counts, *, both=True, retask=False, periods=(600, 900, 1800), seconds=9000):
    if retask and (both or list(counts) != [0]):
        raise ValueError("a reassignment has no departure draw")
    prices = march.escort.exchange.prices()
    sequences = {}
    for policies in PAIRS[:2 if both else 1]:
        a, b = (dict(policy=p) for p in policies)
        schedules = rolls.load_pairs(root, seed, seat, at, a, b, counts, seconds,
                                     decision="rally" if both else "departure")
        for n, pair in schedules.items():
            runs = [r for _, r, _ in pair]
            draws = tuple(pair[0][2])
            if sequences.setdefault(n, draws) != draws:
                raise ValueError("different draw sequence for the two column sizes")
            outcomes = rolls.cf.opening_rows(runs)
            time = outcomes[1]["order_ms"]
            if time is None or time < at:
                raise ValueError("no distinct move after the intervention")
            logs = [(r.path/"game.log").read_text().splitlines() for r in runs]
            group, team, goals = matched(logs, seat, time, retask=retask)
            guns = sum(name in march.GUNS for name in team.values())
            for sec in periods:
                stop = time + sec*1000
                if stop > int(outcomes[0]["sample_ms"]):
                    continue
                for policy, lines, goal, game in zip(policies, logs, goals, outcomes, strict=True):
                    walls = transfers.wall_targets(lines, seat, time, stop)
                    combat = march.fight(lines, seat, team, time, stop, prices, follow=True, walls=walls, structures=True)
                    summary = {k:game[k] for k in ("result", "land_combat_deaths", "enemy_land_combat_deaths",
                                                   "military_exchange", "deposited", "deposit_net_advantage",
                                                   "workers", "army", "sample_ms")}
                    yield dict(seed=seed, seat=seat, intervention_ms=at, count=n, draws="/".join(map(str, draws)),
                               policy=policy, order_ms=time, retask=int(retask), group=group, goal_x=goal[0], goal_y=goal[1],
                               units=len(team), guns=guns, seconds=sec, **combat, **summary)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("seed", type=int)
    parser.add_argument("seat", type=int, choices=(1, 2))
    parser.add_argument("at", type=int, help="common raid decision or ordinary departure in milliseconds")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--departure", action="store_true", help="ordinary column only, draw at departure")
    mode.add_argument("--retask", action="store_true", help="verify survivors of an earlier march, with --counts 0")
    mode.add_argument("--whole-party", action="store_true", help="include soldiers left with the separate raid")
    parser.add_argument("--counts", nargs="+", type=int, default=[0, 1, 5, 10])
    parser.add_argument("--prepare", type=Path, help="write the paired private arms")
    args = parser.parse_args()
    if 0 not in args.counts or len(set(args.counts)) != len(args.counts) or not all(0 <= i <= 10 for i in args.counts):
        parser.error("use different counts between zero and ten, including zero")
    if args.retask and (args.prepare or args.counts != [0]):
        parser.error("reassignment only works on previously recorded games with --counts 0")
    if args.prepare:
        for policies in PAIRS[:1 if args.departure else 2]:
            a, b = (dict(policy=p) for p in policies)
            mode = "departure" if args.departure else "rally"
            rolls.prepare(args.prepare, rolls.plan(args.root, args.seed, args.seat, args.at, a, b,
                                                   args.counts, decision=mode))
        return
    if args.whole_party:
        rows = list(whole_party(args.root, args.seed, args.seat, args.at, args.counts))
    else:
        rows = list(measure(args.root, args.seed, args.seat, args.at, args.counts,
                            both=not (args.departure or args.retask), retask=args.retask))
    if not rows:
        parser.error("no complete observation windows")
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
