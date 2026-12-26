"""Follow the members of a town push when it changes targets after opening a wall."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_follow as breach
import tower_orders as orders


def geometry(reuse, order):
    """Check that the firing position and both goals are on opposite sides of this wall."""
    if (order["task"] != "push" or order["group"] != reuse["group"] or order["goal"] != reuse["from"]
            or order["at"] != reuse["at"] or reuse["from"] == reuse["goal"] or reuse["axis"] not in ("x", "y")):
        raise ValueError("not a new goal for the original push")
    dim = 1 if reuse["axis"] == "x" else 0
    at, start, old, new = (int(reuse[key].split(",")[dim]) for key in ("at", "origin", "from", "goal"))
    if (start-at)*(old-at) >= 0 or (start-at)*(new-at) >= 0:
        raise ValueError("the push would not cross this wall")


def reference(lines, seat, at, reuse):
    """Identify the wall by its recorded ID. Other fights can be happening at the same time."""
    notices = [(ms, d) for ms, tag, d in breach.messages(lines, seat)
               if tag == "fort.passage" and d["group"] == reuse["group"] and d["at"] == reuse["at"]
               and 0 <= at-ms < 180000]
    if len(notices) != 1:
        raise ValueError("missing or ambiguous opening")
    ms, notice = notices[0]
    matches = [int(line.split()[1]) for line in lines if f" p{3-seat} cp building.lost " in line
               and f" id={notice['target']} " in line and int(line.split()[1]) <= ms]
    if len(matches) != 1:
        raise ValueError("unverified destruction of the wall")
    wall = matches[0]
    assignment = breach.assignment(lines, seat, wall)
    lost, order, team, departed = assignment
    if not lost[4] or order["target"] != notice["target"]:
        raise ValueError("not the completed wall under fire")
    positions = [d["origin"] for t, tag, d in breach.messages(lines, seat)
                 if tag == "fort.volley" and t <= wall and d["group"] == order["group"]
                 and d["target"] == lost[0]]
    if reuse["origin"] not in positions:
        raise ValueError("unverified firing position")
    geometry(reuse, order)
    alive = breach.surviving(lines, seat, at-1, assignment)
    return wall, assignment, alive


def follow(logs, seat, at, end, prices):
    calls = [[d for ms, tag, d in breach.messages(lines, seat) if ms == at and tag == "fort.reuse"]
             for lines in logs]
    if calls[0] or len(calls[1]) != 1:
        raise ValueError("expected a single change of target at the order")
    reuse, = calls[1]
    left, right = [reference(lines, seat, at, reuse) for lines in logs]
    if left != right:
        raise ValueError("different opening, target, roster or survivors")
    wall, (lost, order, team, departed), alive = left
    for seconds in (120, 300):
        last = at+seconds*1000
        if last > end:
            continue
        for i, lines in enumerate(logs):
            party = breach.march.fight(lines, seat, team, at, last+1, prices, follow=True, departed=departed,
                                       structures=True)
            if party["dead"] > alive:
                raise ValueError("excess deaths in push")
            later = breach.passages(lines, seat, wall, last+1, order, lost)
            yield i, dict(seconds=seconds, group=order["group"], sent=departed, members=len(team), alive=alive,
                          wall_ms=wall, xy=order["at"], origin=reuse["origin"], old_goal=reuse["from"],
                          new_goal=reuse["goal"], axis=reuse["axis"], **later,
                          **{k: party[k] for k in ("dead", "lost", "killed", "exchange", "citizens", "buildings",
                                                   "barriers", "towers", "farms", "other_buildings", "dealt", "taken")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("table", type=Path)
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    args = parser.parse_args()
    if (args.counts[0] or len(set(args.counts)) != len(args.counts)
            or any(n not in range(11) for n in args.counts)):
        parser.error("start with zero and use distinct counts up to ten")
    with args.table.open(newline="") as stream:
        games = list(csv.DictReader(stream))
    rows = []
    prices = orders.losses.exchange.prices()
    for seed, seat, at, a, b in orders.rolls.cases(games, set()):
        root = Path(f"{args.root}{seat}")
        for n, pair, scores, _ in orders.checked_pairs(root, seed, seat, at, a, b, args.counts):
            logs = [(run.path/"game.log").read_text().splitlines() for _, run, _ in pair]
            stop = min(int(r["sample_ms"]) for r in scores)
            for i, row in follow(logs, seat, at, stop, prices):
                policy, _, draws = pair[i]
                rows.append(dict(seed=seed, seat=seat, count=n, draws="/".join(map(str, draws)),
                                 policy=policy, order_ms=at, **row))
    if not rows:
        parser.error("no changed pushes with follow-up")
    writer = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
