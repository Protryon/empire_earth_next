"""Track siege in ordinary land attacks and count other parties launched while the group forms."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_batteries as battery

march, cf = battery.march, battery.cf


def plans(lines, seat):
    """Track the individual land subgroup. The original goal can include ships and aircraft."""
    started, early, raids = {}, {}, []
    for ms, body, data in march.decisions(lines, seat):
        if body.startswith("army.attack ") and "mission" in data:
            if data["mission"] != "2" or body.endswith((" navy", " sub", " air", " space", " spaceship")):
                continue
            group, size, held, slots, player = (int(data[k]) for k in ("id", "size", "held", "slots", "target"))
            if group in started or min(slots, held) < 0 or held + slots != size:
                raise ValueError("invalid attack request")
            started[group] = ms, size, held, player
        elif body.startswith("army.release "):
            group = int(data["id"])
            if group in early:
                raise ValueError("duplicate early departure")
            early[group] = ms
        elif body.startswith("army.raid sent="):
            n = int(data["sent"])
            if n < 1:
                raise ValueError("empty raid")
            raids.append((ms, int(data["enemy"]), n))
    return started, early, raids


def origins(lines, seat, start, stop):
    """Count departures, not unique people. A survivor may serve on another mission."""
    started, early, raids = plans(lines, seat)
    used = set()
    for (ms, group), team in battery.teams(lines, seat).items():
        if not start <= ms < stop or group not in started:
            continue
        begin, size, held, player = started[group]
        if group in used or not begin <= early.get(group, ms) <= ms:
            raise ValueError("duplicate march or invalid release time")
        used.add(group)
        other = [n for t, p, n in raids if begin <= t < ms and p == player]
        guns = sum(u in march.GUNS for u in team.values())
        yield dict(ms=ms, group=group, target=player, request_ms=begin, goal=size, held=held,
                   crew=len(team)-guns, guns=guns, wait_ms=ms-begin, early=int(group in early),
                   raids=len(other), sent=sum(other)), team


def support(lines, seat, end):
    for line in lines:
        if f" p{seat} next next.print classic_lua fort.join " not in line:
            continue
        event = cf.play.pressure.EVENT.match(line)
        if event is None:
            raise ValueError("invalid reinforcement record")
        ms, data = int(event[1]), cf.play.KV(event[5].partition(" |")[0])
        if ms >= end:
            continue
        group, crew, guns, add, extra, left = (int(data[k]) for k in ("group","crew","guns","joined","extra","hold"))
        raid = int(data.get("raid", 0))
        if (min(crew, guns, add, extra, left) < 0 or add+extra == 0 or guns+extra == 0 or
                (add and (left < 6 or crew+add > 30)) or
                (extra and (guns+extra > 4 or (guns+extra)*5 > crew+add)) or
                raid not in (0,1) or (raid and (not guns or crew >= 20 or add < 4))):
            raise ValueError("impossible reinforcement")
        yield dict(ms=ms, group=group, crew=crew, guns=guns, added=add, extra=extra, left=left, raid=raid)


def report(roots, games, horizon):
    if horizon < 1:
        raise ValueError("need a positive horizon")
    prices = march.escort.exchange.prices()
    observed = set()
    records, contacts, overview = [], [], []
    for row in games:
        seat, stop = int(row["seat"]), int(row["sample_ms"])
        info = {k: row[k] for k in ("seed", "seat", "offset", "policy")}
        key = tuple(info.values())
        if key in observed:
            raise ValueError("duplicate game")
        observed.add(key)
        path = cf.panel.folder_for(roots[0], row, roots[1])
        lines = list(cf.audit.LOG.path_lines(path / "game.log"))
        start = int(row["bronze_ms"] or stop)
        columns = {}
        for group, members in origins(lines, seat, start, stop):
            end = min(stop, group["ms"] + horizon*1000)
            fight = march.fight(lines, seat, members, group["ms"], end, prices, group=group["group"])
            record = info | group | dict(span_ms=end-group["ms"]) | fight
            columns[group["group"]] = record
            records.append(record)
        actions = list(support(lines, seat, stop))
        for action in actions:
            dispatch = columns.get(action["group"])
            if dispatch and (dispatch["ms"] < action["ms"] or
                             (not action["raid"] and dispatch["ms"] != action["ms"])):
                raise ValueError("reinforcement after departure or outside the final muster")
            contacts.append(info | action | dict(march_ms=dispatch and dispatch["ms"]))
        with_gun = [x for x in columns.values() if x["guns"]]
        overview.append(info | dict(sample_ms=stop, attacks=len(columns), armed=len(with_gun),
                        thin=sum(x["crew"] < 10 for x in with_gun),
                        alone=sum(not x["crew"] for x in with_gun),
                        big=sum(x["crew"] >= 30 and x["guns"] >= 2 for x in with_gun),
                        four=sum(x["crew"] >= 30 and x["guns"] >= 4 for x in with_gun),
                        joins=len(actions), raid_joins=sum(x["raid"] for x in actions),
                        first_ms=actions[0]["ms"] if actions else None,
                        **{k:sum(x[k] for x in with_gun) for k in (
                            "crew", "guns", "sent", "guns_lost", "gun_damage", "citizens", "towers",
                            "buildings", "dead", "exchange")}))
    return overview, records, contacts


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("roots", type=Path, nargs=2)
    p.add_argument("games", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--seconds", type=int, default=300)
    args = p.parse_args()
    with args.games.open(newline="") as f:
        overview, records, contacts = report(args.roots, csv.DictReader(f), args.seconds)
    cf.panel.write(args.out, overview)
    cf.panel.write(args.out.with_suffix(".marches.csv"), records)
    cf.panel.write(args.out.with_suffix(".joins.csv"), contacts,
                   ["seed","seat","offset","policy","ms","group","crew","guns","added","extra","left","raid","march_ms"])
    print(len(overview), "games,", len(records), "land attacks,", len(contacts), "reinforcements")
