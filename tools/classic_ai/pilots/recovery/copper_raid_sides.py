"""Who would benefit from a second destination when the militia orders a large withdrawal?"""
import argparse
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as victims
import copper_guided as guided
import retreat_audit
import withdrawal_routes

log = victims.LOG
checks = guided.panel.audit.extension_rows


def verify(ordinary, observer, seat, *, labels=("path", "foes", "sites", "option")):
    a, a_build, report, *_ = guided.inputs(ordinary)
    b, b_build, repeated, *_ = guided.inputs(observer)
    if (not b["candidate"].pop("militia.lua") or a != b or a_build != b_build
            or a.get("candidate_seat", 1) != seat or report != repeated
            or (ordinary/"ticks").read_bytes() != (observer/"ticks").read_bytes()):
        raise ValueError("probe changed game or settings")
    ticks = checks.checked_ticks(ordinary, report, a["seconds"])
    tags = tuple(f" p{seat} {context} next.print classic_lua militia.{name} "
                 for name in labels for context in ("-", "next"))
    events = (line for line in checks.events(observer) if not any(tag in line for tag in tags))
    count = 0
    for x, y in zip_longest(checks.events(ordinary), events):
        if x != y:
            raise ValueError(f"different event {count+1} in {observer}")
        count += 1
    if not count:
        raise ValueError("empty event stream")
    return dict(ticks=ticks, events=count, end_ms=report["game_ms"])


def options(lines, seat):
    result = {}
    for line in lines:
        if f" p{seat} " not in line or " next.print classic_lua militia." not in line:
            continue
        event = line.split()[6]
        if event not in ("militia.sites", "militia.option"):
            continue
        t = int(line.split()[1])
        fields = log.kv(line)
        if event == "militia.sites":
            if t in result:
                raise ValueError("multiple decisions with one clock")
            x, y = map(int, fields["from"].split(","))
            result[t] = fields["kind"], (x, y), []
        else:
            if t not in result:
                raise ValueError("missing decision")
            x, y = map(int, fields["pos"].split(","))
            result[t][2].append((x, y))
    return result


def opposite(workers, enemies, picked, hit, sites):
    """Only change a direction toward the enemy centre to one away from it."""
    if not enemies or not workers:
        raise ValueError("no units")
    rx = sum(x for x, y, radius in enemies)
    ry = sum(y for x, y, radius in enemies)
    n = len(enemies)

    def direction(point, goal):
        x, y = point[:2]
        return (goal[0]-x)*(x*n-rx) + (goal[1]-y)*(y*n-ry)
    inbound = [uid for uid, unit in workers.items() if direction(unit, picked) < 0]
    winner, moved, distance = None, [], None
    for site in sites:
        diverted = [uid for uid in inbound if direction(workers[uid], site) > 0]
        cost = (site[0]-hit[0])**2 + (site[1]-hit[1])**2
        if diverted and (len(diverted) > len(moved) or len(diverted) == len(moved) and cost < distance):
            winner, moved, distance = site, diverted, cost
    return inbound, winner, moved


def inspect(ordinary, observer, seat, offset):
    identity = dict(seed=int(observer.name), seat=seat, offset=offset)
    record = verify(ordinary, observer, seat)
    lines = list(log.path_lines(observer/"game.log"))
    sites = options(lines, seat)
    groups = withdrawal_routes.raiders(lines, seat)
    deaths = {int(d[1]): d[0] for d in victims.deaths(lines, seat, record["end_ms"])}
    moves = list(retreat_audit.orders(lines, seat))
    if {m[0] for m in moves} != set(groups) or not sites.keys() <= groups.keys():
        raise ValueError("unmatched roster")
    details = []
    for t, picked, workers in moves:
        if t not in sites:
            continue
        enemies = list(groups[t].values())
        kind, hit, candidates = sites[t]
        incoming, better, moved = opposite(workers, enemies, picked, hit, candidates)
        at_risk = {uid for uid in workers if t < deaths.get(uid, 0) <= t+120_000}
        row = dict(identity, ms=t, kind=kind, x=hit[0], y=hit[1], dest_x=picked[0], dest_y=picked[1],
                   workers=len(workers), enemies=len(enemies), toward=len(incoming), options=len(candidates),
                   best_x=better[0] if better else None, best_y=better[1] if better else None, divert=len(moved),
                   died=len(at_risk), toward_died=len(at_risk.intersection(incoming)),
                   divert_died=len(at_risk.intersection(moved)), complete=int(t+120_000 <= record["end_ms"]))
        details.append(row)
    return dict(identity, **record, moves=len(moves), groups=len(details)), details


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("seed", type=int)
    parser.add_argument("seat", type=int, choices=(1, 2))
    parser.add_argument("--draws", type=int, nargs="+", default=(0, 1, 5, 10))
    args = parser.parse_args()
    all_games, selections = [], []
    for off in args.draws:
        game, batches = inspect(*(args.bank/f"rng{tag}{off:02d}"/str(args.seed)
                                  for tag in ("mining", "sidescan")), args.seat, off)
        all_games.append(game)
        selections.extend(batches)
    args.out.mkdir(exist_ok=True, parents=True)
    guided.panel.write(args.out/"games.csv", all_games)
    guided.panel.write(args.out/"decisions.csv", selections)
