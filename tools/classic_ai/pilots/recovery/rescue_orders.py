"""Follow the gun and the original escort separately from the whole army after a rescue order."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_objectives as objectives
import tower_orders as orders

march = objectives.march


def released(lines, seat, time, before, after):
    """An escort already attacking the assailant can rejoin a gun's move without a new attack."""
    one, two = (march.cf.play.KV(command) for command in (before, after))
    if (not all(command.startswith("move ") and "result=ok" in command.split()
                for command in (before, after)) or one["n"] != "1" or two["n"] != "2"
            or any(one[k] != two[k] for k in ("a", "b")) or one["first"] == two["first"]
            or one["ids"] != objectives.fingerprint([int(one["first"])])
            or two["ids"] != objectives.fingerprint([int(two["first"]), int(one["first"])])):
        raise ValueError("expected a single escort joining the same move")
    history = [cmd for ms, cmd in orders.rolls.cf.audit.orders(lines, seat)
               if time-8000 < ms < time and march.cf.play.KV(cmd).get("first") == two["first"]]
    if not history or "n=1" not in history[-1].split():
        raise ValueError("expected an earlier interception by the released escort")
    return history[-1]


def rescue(lines, seat, time, command, changed=""):
    """A call can be repeated for eight seconds without another fort.rescue event."""
    move = command if command.startswith("move ") else None
    if move:
        command = released(lines, seat, time, move, changed)
    if not command.startswith("attack ") or "result=ok" not in command.split():
        raise ValueError("expected an accepted interception")
    receipt = march.cf.play.KV(command)
    calls = [(ms, data) for ms, _, data in march.decisions(lines, seat, prefixes=("fort.rescue ",))
             if time-8000 < ms <= time and data["target"] == receipt["a"]]
    if not calls:
        raise ValueError("no rescue at the first changed order")
    _, request = calls[-1]
    group, gun = int(request["group"]), request["gun"]
    departures = [(ms, team) for (ms, gid), team in objectives.transfers.copper_batteries.teams(lines, seat).items()
                  if gid == group and ms <= time]
    if not departures:
        raise ValueError("no recorded land army for this rescue")
    start, team = max(departures)
    live = objectives.active_members(lines, seat, group, start, team, time)
    if move and live.get(march.cf.play.KV(move)["first"]) not in march.GUNS:
        raise ValueError("expected the released escort to move with a gun")
    if (live.get(gun) not in march.GUNS or receipt["first"] not in live
            or live[receipt["first"]] in march.GUNS or not 1 <= int(receipt["n"]) <= len(live)-1):
        raise ValueError("gun or interceptor missing from the roster")
    return group, gun, receipt["a"], tuple(live.items())


def losses(lines, seat, start, stop, roster, prices):
    """Continue following the same IDs through upgrades and later assignments."""
    group, gun, target, units = roster
    team = dict(units)
    # The army ledger includes the last millisecond. The march reader uses a half-open interval.
    result = march.fight(lines, seat, team, start, stop+1, prices, follow=True)
    _, member = march.members_after_upgrades(lines, seat, None, start, team)
    _, enemy = march.members_after_upgrades(lines, 3-seat, None, start, {target: ""})
    gun_death, target_death = None, None
    for ms, player, verb, _, data in march.escort.events(lines, stop+1):
        if ms < start or verb not in ("unit.death", "next.death"):
            continue
        if player == seat and member.get(data["id"]) == gun:
            gun_death = ms-start
        if player == 3-seat and enemy.get(data["id"]) == target:
            target_death = ms-start
    return dict(group=group, gun=gun, enemy=target, units=len(units),
                guns=sum(kind in march.GUNS for kind in team.values()),
                gun_death_ms=gun_death, enemy_death_ms=target_death, **result)


def attackers(lines, seat, time, target):
    """Identify a threat by its exact ID in the opponent's death ledger. Never borrow an upgrade."""
    prefix = f" p{3-seat} cp unit.death "
    return {march.cf.play.KV(line)["unit"] for line in lines
            if prefix in line and f" id={target} " in line and int(line.split()[1]) >= time}


def report(root, seed, seat, at, a, b, counts):
    prices = orders.losses.exchange.prices()
    roster, seen, rows = None, set(), []
    for n, pair, scores, order in orders.checked_pairs(root, seed, seat, at, a, b, counts):
        end = min(int(s["sample_ms"]) for s in scores)
        for arm, run, draws in pair:
            lines = (run.path/"game.log").read_text().splitlines()
            current = rescue(lines, seat, at, order["before"], order["after"])
            if roster is not None and current != roster:
                raise ValueError("different rescue call or roster")
            roster = current
            seen.update(attackers(lines, seat, at, current[2]))
            for seconds in (120, 300):
                stop = at+seconds*1000
                if stop <= end:
                    rows.append(dict(seed=seed, seat=seat, count=n, draws="/".join(map(str, draws)), policy=arm,
                                     order_ms=at, seconds=seconds, **order,
                                     **losses(lines, seat, at, stop, current, prices)))
    if len(seen) > 1:
        raise ValueError("conflicting attacker types for one rescue")
    for row in rows:
        yield dict(row, members=" ".join(kind for _, kind in roster[-1]), attacker=next(iter(seen), ""))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("table", type=Path)
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    args = parser.parse_args()
    if (args.counts[0] or len(set(args.counts)) != len(args.counts)
            or any(n not in range(11) for n in args.counts)):
        parser.error("start at zero and supply distinct counts through ten")
    with args.table.open(newline="") as stream:
        cases = list(orders.rolls.cases(list(csv.DictReader(stream)), set()))
    rows = [r for seed, seat, at, a, b in cases for r in report(
        Path(f"{args.root}{seat}"), seed, seat, at, a, b, args.counts)]
    if not rows:
        parser.error("no rescue with a shared follow-up")
    writer = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
