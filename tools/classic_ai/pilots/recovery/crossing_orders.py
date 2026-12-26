"""Follow a marching Classic group after its first change of move at an opening."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_draws as assault
import decision_rolls

march = assault.march
ADDITIVE = ("dealt", "taken", "gun_damage", "buildings", "towers", "guns_lost", "by_tower",
            "citizens", "dead", "lost", "killed", "exchange")


def orders(lines, seat, at):
    """The advance follows the passage report immediately. Ignore unrelated moves."""
    tag = f"EE-AI {at} p{seat} next "
    records = [line[len(tag):].split(" |")[0].strip() for line in lines if line.startswith(tag)]
    for i, body in enumerate(records):
        if not body.startswith("next.print classic_lua fort.passage "):
            continue
        fields = march.cf.play.KV(body)
        if fields["task"] != "attack" or i+1 == len(records) or not records[i+1].startswith("next.cmd move "):
            continue
        move = records[i+1].removeprefix("next.cmd ")
        lead = march.cf.play.KV(move)
        if lead["result"] != "ok":
            continue
        trail = ""
        if i+3 < len(records) and records[i+3].startswith("next.print classic_lua fort.trailing "):
            trail = records[i+2].removeprefix("next.cmd ")
            party = march.cf.play.KV(trail)
            receipt = march.cf.play.KV(records[i+3])
            if (not trail.startswith("move ") or party["result"] != "ok" or
                    fields["at"] != receipt["wall"] or receipt["group"] != fields["group"] or
                    receipt["at"] != f'{party["a"]},{party["b"]}' or int(party["n"]) < 3 or
                    receipt["n"] != party["n"] or int(lead["n"]) < 2 or receipt["guns"] != lead["n"] or
                    lead["first"] == party["first"]):
                raise ValueError("trailing order disagrees with the opening")
        yield (int(fields["group"]), fields["target"], fields["at"]), (move, trail)


def match(a, b, seat, at, cases):
    old_orders, new_orders = (list(orders(lines, seat, at)) for lines in (a, b))
    original, trial = dict(old_orders), dict(new_orders)
    if len(old_orders) != len(original) or len(new_orders) != len(trial):
        raise ValueError("ambiguous passage orders")
    changes = [k for k in original.keys() & trial.keys() if original[k] != trial[k]]
    if len(changes) != 1:
        raise ValueError("expected one changed move immediately after a passage report")
    key = changes[0]
    (old, prior), (new, trail) = original[key], trial[key]
    if prior or (trail and old != new):
        raise ValueError("the trailing escort must keep the original gun move")
    if trail:
        changed = {"changed": trail}
    else:
        decision_rolls.formation(old, new)
        changed = {"original": old, "changed": new}
    for k, move in changed.items():
        if cases[1].get(k, move) != move:
            raise ValueError("move disagrees with the comparison")
    return key, (original[key], trial[key])


def departure(lines, seat, group, at):
    arrivals = [(ms, ids) for (ms, g), ids in assault.batteries.teams(lines, seat).items()
                if g == group and ms < at]
    if len(arrivals) != 1:
        raise ValueError("expected one departure")
    return arrivals[0]


def combat(lines, seat, group, start, team, at, stop, seconds, prices):
    """Subtract combat before the changed order, using the common end of both runs."""
    if not start < at < stop or not seconds or min(seconds) < 1:
        raise ValueError("expected a positive observation window after departure")
    before = march.fight(lines, seat, team, start, at, prices, group=group)
    common = dict(group=group, march_ms=start, size=len(team),
                  guns=sum(k in march.GUNS for k in team.values()), before_dead=before["dead"],
                  before_exchange=before["exchange"], before_guns_lost=before["guns_lost"])
    scores = []
    for duration in seconds:
        end = min(at + duration*1000, stop)
        after = march.fight(lines, seat, team, start, end, prices, group=group)
        scores.append(dict(**common, seconds=duration, observed_ms=end-at, complete=int(end == at + duration*1000),
                           **{k: after[k]-before[k] for k in ADDITIVE}))
    return (start, tuple(team.items()), before), scores


def trace(lines, seat, key, move, at, stop, seconds, prices, *, trail=""):
    group, target, pos = key
    start, team = departure(lines, seat, group, at)
    units, _ = march.members_after_upgrades(lines, seat, group, start, team)
    order = march.cf.play.KV(move)
    if units.get(order["first"]) not in march.GUNS:
        raise ValueError("lead unit is not a departing gun")
    moving = int(order["n"])
    if trail:
        party = march.cf.play.KV(trail)
        if party["first"] not in units or units[party["first"]] in march.GUNS:
            raise ValueError("trailing unit is not an escort")
        moving += int(party["n"])
    prior, scores = combat(lines, seat, group, start, team, at, stop, seconds, prices)
    volleys = [line for line in lines if " fort.volley " in line]
    towers = [ms for ms, player, verb, body, d in march.escort.events(volleys, stop)
              if player == seat and ms >= at and verb == "next.print" and d["group"] == str(group)
              and d["type"].startswith("b_guard_tower_")]
    for row in scores:
        end = at + row["observed_ms"]
        row.update(target=target, at=pos, moving=moving, move=move, trail=trail,
                   tower_ms=towers[0] if towers and towers[0] < end else None)
    return prior, scores


def score(roots, rows, seconds=(60, 300, 900)):
    prices = march.escort.exchange.prices()
    for key, cases in assault.decisions(rows):
        seed, seat, at, count = key
        lines = [assault.draw_lines(roots, key, case) for case in cases]
        crossing, moves = match(*lines, seat, at, cases)
        control, trial = [trace(log, seat, crossing, move, at, int(case["sample_ms"]), seconds,
                                prices, trail=trail)
                          for log, (move, trail), case in zip(lines, moves, cases, strict=True)]
        if control[0] != trial[0]:
            raise ValueError("roster or prior combat changed before the opening")
        for pair in zip(control[1], trial[1], strict=True):
            for case, data in zip(cases, pair, strict=True):
                yield dict(seed=seed, seat=seat, order_ms=at, count=count, draws=case["draws"],
                           policy=case["policy"], **data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("comparison", type=Path, help="decision_rolls or copper_counterfire table")
    parser.add_argument("roots", nargs=2, type=Path)
    parser.add_argument("--seconds", type=int, nargs="+", default=(60, 300, 900))
    args = parser.parse_args()
    with args.comparison.open() as f:
        rows = list(score(args.roots, list(csv.DictReader(f)), args.seconds))
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
