"""Check the location of each siege engine and escort when the group first marches."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrival_paths
import center_exits
import copper_batteries as batteries

march = batteries.march
log = batteries.cf.audit.LOG
d2 = arrival_paths.distance


def positions(lines, seat):
    """Require every observed member in the same order as the actual march receipt."""
    by_id, fields = defaultdict(dict), {}
    for ms, body, data in march.decisions(lines, seat):
        if not body.startswith("army.staging "):
            continue
        key = ms, int(data["id"])
        stage = int(data["n"]), data["home"], int(data["wait"])
        team = by_id[key]
        if (stage != fields.setdefault(key, stage) or stage[2] < 0
                or int(data["at"]) != len(team)+1):
            raise ValueError("inconsistent muster details")
        for entry in data["members"].split(","):
            uid, x, y, inside, action = entry.split(":")
            if uid in team or not uid.isdecimal() or int(inside) < 0 or not action:
                raise ValueError("invalid location record")
            at = f"{int(x)},{int(y)}" if int(inside) == 0 and min(int(x), int(y)) >= 0 else None
            team[uid] = at, action
    groups = batteries.teams(lines, seat)
    if groups.keys() != by_id.keys():
        raise ValueError("every attack needs an observed lineup")
    for key, team in groups.items():
        n, home, elapsed = fields[key]
        places = by_id[key]
        if len(team) != n or list(team) != list(places):
            raise ValueError("muster and march rosters differ")
        escorts = [places[k][0] for k, t in team.items() if t not in march.GUNS and places[k][0]]
        guns = [k for k, t in team.items() if t in march.GUNS]
        for uid in guns:
            at, action = places[uid]
            distances = [d2(at, p) for p in escorts] if at else []
            yield dict(ms=key[0], group=key[1], size=n, guns=len(guns), outside_others=len(escorts),
                       home=home, wait_ms=elapsed, uid=uid, gun=team[uid], at=at, action=action,
                       home_d2=d2(home, at) if at else None, closest_d2=min(distances, default=None),
                       within4=sum(x <= 16 for x in distances), within8=sum(x <= 64 for x in distances))


def outcomes(lines, seat, end):
    """Attribute each hit and death to the last departure of this individual engine."""
    records = list(positions(lines, seat))
    latest = {}
    by_time = defaultdict(list)
    for row in records:
        start = row["ms"]
        if start >= end:
            continue
        by_time[start].append(row)
        row.update(observed_ms=min(end-start, 300_000), fired_ms=None, damage=0, taken=0,
                   death_ms=None, killer=None)
    waiting = sorted(by_time, reverse=True)
    for ms, player, verb, _, data in march.escort.events(lines, end):
        while waiting and waiting[-1] <= ms:
            now = waiting.pop()
            for row in by_time[now]:
                previous = latest.get(row["uid"])
                if previous:
                    if previous["ms"] == now:
                        raise ValueError("gun assigned to two groups")
                    previous["observed_ms"] = min(previous["observed_ms"], now-previous["ms"])
                latest[row["uid"]] = row
        if verb == "hit" and player != int(data["owner"]):
            outgoing = player == seat
            uid = data["source" if outgoing else "victim"]
            if not outgoing and int(data["owner"]) != seat:
                continue
        elif verb == "unit.death" and player == seat:
            uid = data["id"]
        else:
            continue
        row = latest.get(uid)
        if row is None or ms-row["ms"] >= row["observed_ms"]:
            continue
        elapsed = ms-row["ms"]
        if verb == "unit.death":
            if row["death_ms"] is not None:
                raise ValueError("duplicate weapon death")
            row.update(death_ms=elapsed, killer=data["killer"])
        elif outgoing:
            if row["fired_ms"] is None:
                row["fired_ms"] = elapsed
            row["damage"] += int(data["hp"])
        else:
            row["taken"] += int(data["hp"])
    yield from (r for r in records if r["ms"] < end)


def verified(reference, observer, seat, end):
    center_exits.verify(reference, observer, seat, ("staging",), group="army")
    lines = list(log.path_lines(observer / "game.log"))
    return list(outcomes(lines, seat, end))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("observer", type=Path)
    parser.add_argument("--seat", required=True, choices=(1, 2), type=int)
    parser.add_argument("--end-ms", required=True, type=int)
    args = parser.parse_args()
    rows = verified(args.reference, args.observer, args.seat, args.end_ms)
    if not rows:
        parser.error("no observed siege departures")
    writer = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
